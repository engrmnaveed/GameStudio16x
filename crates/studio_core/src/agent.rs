//! The conversation with an agent the studio started, in one open project.
//!
//! The `agents` crate starts an agent and reads its stream. This module keeps
//! what the Agent screen shows: each request the producer sent, what the agent
//! said and did for it, what it waits for, and where it stands. It never answers
//! a request for permission itself: an answer reaches the agent only from
//! `AgentDesk::answer`, which the producer's click calls, one request at a time.
//! There is no setting that answers for the producer.
//!
//! At the start and the end of each request it calls `RequestHooks`, the two
//! calls the changes package (roadmap F3) offers to take its snapshots. Until
//! that package lands, `NoChanges` does nothing.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use agents::{Adapter, Decision, Event, Found, Session, SignIn, Start};
use serde_json::Value;

use crate::bridge::records::LookingAt;
use crate::model::{
    AgentAction, AgentInfo, AgentRequest, AgentState, Answer, CameBack, Conversation, Failure, FailureKind,
    PermissionAnswer, PermissionAsk, Reported, Request, RequestOutcome, Turn,
};
use crate::project::OpenProject;

/// What the studio does at the start and at the end of each request to an agent.
///
/// In the app it is `Snapshots`: the changes package (F3, record 0008) takes a snapshot of the
/// project at both ends, so what the agent changed is grouped by request and can be rejected.
pub trait RequestHooks: Send + Sync {
    /// Before the request's words reach the agent. An error stops the request: without its
    /// snapshot the producer could not reject what the agent changes. One line for people.
    fn request_started(&self, request: &Request) -> Result<(), String>;
    /// When the agent finished it, could not, or was stopped.
    fn request_ended(&self, request: &str) -> Result<(), String>;
}

/// The changes package's two calls on the open project: a snapshot at each end of a request.
pub struct Snapshots(pub Weak<OpenProject>);

fn result<T>(answer: Answer<T>) -> Result<(), String> {
    match answer {
        Answer::Ok { .. } => Ok(()),
        Answer::Unanswered { reason } => Err(reason),
        Answer::Failed { error } => Err(error.message),
    }
}

impl RequestHooks for Snapshots {
    fn request_started(&self, request: &Request) -> Result<(), String> {
        let project = self.0.upgrade().ok_or("The project is closed.")?;
        result(project.request_started(request))
    }
    fn request_ended(&self, request: &str) -> Result<(), String> {
        let project = self.0.upgrade().ok_or("The project is closed.")?;
        result(project.request_ended(request))
    }
}

/// Hooks that do nothing, for a desk without a project's snapshots (the tests).
pub struct NoChanges;

impl RequestHooks for NoChanges {
    fn request_started(&self, _request: &Request) -> Result<(), String> {
        Ok(())
    }
    fn request_ended(&self, _request: &str) -> Result<(), String> {
        Ok(())
    }
}

/// Milliseconds since 1970-01-01 UTC, for a request's id and its snapshot.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// The longest text kept of one value an agent gave, in a tool's input.
const VALUE_LIMIT: usize = 4000;

type Listener<T> = Arc<dyn Fn(T) + Send + Sync>;

/// Each agent and where it stands, asked of its own command. For Home and for a project with no
/// conversation yet.
pub fn describe(adapters: &[Arc<dyn Adapter>]) -> Vec<AgentInfo> {
    // The person's PATH first: agents are looked for on it (`login_path`).
    crate::login_path::wait();
    adapters.iter().map(|adapter| info(adapter.as_ref())).collect()
}

fn info(adapter: &dyn Adapter) -> AgentInfo {
    let mut info = AgentInfo {
        id: adapter.id().into(),
        name: adapter.name().into(),
        state: AgentState::NotInstalled,
        version: None,
        signed_in_with: None,
        install_page: adapter.install_page().into(),
    };
    match adapter.find() {
        Found::NotInstalled => {}
        Found::Unusable { reason } => info.state = AgentState::Failed { reason },
        Found::Installed(installed) => {
            info.version = Some(installed.version.clone());
            info.state = match adapter.signed_in(&installed) {
                SignIn::Yes { how } => {
                    info.signed_in_with = how;
                    AgentState::Ready
                }
                SignIn::No => AgentState::NotSignedIn,
                SignIn::Unknown { reason } => AgentState::Failed {
                    reason: format!(
                        "The studio could not ask {} whether it is signed in: {reason}",
                        adapter.name()
                    ),
                },
            };
        }
    }
    info
}

/// The agent of one open project: at most one conversation at a time.
pub struct AgentDesk {
    root: PathBuf,
    scratch: PathBuf,
    /// The running agent. Kept apart from the conversation, so that writing to the agent never
    /// waits on the thread that reads it.
    session: Mutex<Option<Box<dyn Session>>>,
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    talk: Mutex<Option<Talk>>,
    on_conversation: Mutex<Option<Listener<Conversation>>>,
}

struct Talk {
    conversation: Conversation,
    adapter: Arc<dyn Adapter>,
    hooks: Arc<dyn RequestHooks>,
    /// The id the agent saved the conversation under.
    resume: Option<String>,
    sent: u32,
    /// Grows with each start of the agent: what an agent started before says no longer counts.
    generation: u64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn refused<T>(message: impl Into<String>) -> Answer<T> {
    Answer::failed(FailureKind::BadRequest, message)
}

impl AgentDesk {
    /// The agent desk of the project in `root`. `scratch` is a folder of the studio's own, outside
    /// the project, for what an agent is given for one run.
    pub fn new(root: &Path, scratch: &Path) -> AgentDesk {
        AgentDesk {
            root: root.to_path_buf(),
            scratch: scratch.to_path_buf(),
            session: Mutex::new(None),
            shared: Arc::new(Shared::default()),
        }
    }

    /// Be told each time the conversation changes. Listening again replaces the listener before.
    /// The calls through the bridge are the bridge's own (`OpenProject::bridge_calls`).
    pub fn listen(&self, on_conversation: impl Fn(Conversation) + Send + Sync + 'static) {
        *lock(&self.shared.on_conversation) = Some(Arc::new(on_conversation));
    }

    /// Each agent and where it stands. The agent of the conversation stands where it does.
    pub fn agents(&self, adapters: &[Arc<dyn Adapter>]) -> Vec<AgentInfo> {
        let mut agents = describe(adapters);
        if let Some(talk) = lock(&self.shared.talk).as_ref() {
            for agent in agents.iter_mut().filter(|agent| agent.id == talk.conversation.agent) {
                if !matches!(
                    agent.state,
                    AgentState::NotInstalled | AgentState::NotSignedIn | AgentState::Failed { .. }
                ) {
                    agent.state = talk.conversation.state.clone();
                }
            }
        }
        agents
    }

    pub fn conversation(&self) -> Option<Conversation> {
        lock(&self.shared.talk).as_ref().map(|talk| talk.conversation.clone())
    }

    /// Start `adapter`'s agent in the project, with the bridge, for a new conversation. A
    /// conversation before is stopped first.
    pub fn start(&self, adapter: Arc<dyn Adapter>, hooks: Arc<dyn RequestHooks>) -> Answer<Conversation> {
        // A conversation before ends first, with the snapshot of its last request.
        if let Some((id, before)) = self.end_active() {
            self.shared.ended(&id, before.as_ref());
        }
        drop(lock(&self.session).take());
        let installed = match ready(adapter.as_ref()) {
            Ok(installed) => installed,
            Err(error) => return Answer::Failed { error },
        };
        let generation = lock(&self.shared.talk).as_ref().map_or(0, |talk| talk.generation) + 1;
        let talk = Talk {
            conversation: Conversation {
                agent: adapter.id().into(),
                agent_name: adapter.name().into(),
                version: installed.version.clone(),
                state: AgentState::Ready,
                requests: Vec::new(),
                resumable: false,
                reported: Vec::new(),
                notes: Vec::new(),
            },
            adapter: adapter.clone(),
            hooks,
            resume: None,
            sent: 0,
            generation,
        };
        *lock(&self.shared.talk) = Some(talk);
        self.run(adapter.as_ref(), &installed, None, generation)
    }

    /// Take up a stopped or failed conversation where the agent saved it.
    pub fn resume(&self) -> Answer<Conversation> {
        if lock(&self.session).is_some() {
            return refused("The agent is running; there is nothing to resume.");
        }
        let (adapter, resume, generation) = {
            let mut talk = lock(&self.shared.talk);
            let Some(talk) = talk.as_mut() else { return refused("No agent was started in this project.") };
            let Some(resume) = talk.resume.clone() else {
                return refused(format!(
                    "{} did not say under which id it saved the conversation, so it cannot be resumed. Start it again.",
                    talk.conversation.agent_name
                ));
            };
            talk.generation += 1;
            (talk.adapter.clone(), resume, talk.generation)
        };
        let installed = match ready(adapter.as_ref()) {
            Ok(installed) => installed,
            Err(error) => return Answer::Failed { error },
        };
        self.run(adapter.as_ref(), &installed, Some(resume), generation)
    }

    fn run(
        &self,
        adapter: &dyn Adapter,
        installed: &agents::Installed,
        resume: Option<String>,
        generation: u64,
    ) -> Answer<Conversation> {
        let bridge = match agents::bridge::read(&self.root) {
            Ok(bridge) => bridge,
            Err(reason) => return self.failed_to_start(reason),
        };
        let shared = self.shared.clone();
        let start = Start {
            project: self.root.clone(),
            bridge,
            scratch: self.scratch.clone(),
            resume,
            on_event: Box::new(move |event| shared.apply(generation, event)),
        };
        match adapter.start(installed, start) {
            Ok(session) => {
                *lock(&self.session) = Some(session);
                self.shared.change(|talk| {
                    talk.conversation.state = AgentState::Ready;
                    talk.conversation.resumable = false;
                    talk.conversation.version = installed.version.clone();
                })
            }
            Err(refusal) => self.failed_to_start(refusal.0),
        }
    }

    fn failed_to_start(&self, reason: String) -> Answer<Conversation> {
        let _ = self
            .shared
            .change(|talk| talk.conversation.state = AgentState::Failed { reason: reason.clone() });
        Answer::failed(FailureKind::Io, reason)
    }

    /// Send the producer's next request, with what they are looking at.
    pub fn send(&self, words: &str, looking_at: Option<LookingAt>) -> Answer<Conversation> {
        let words = words.trim();
        if words.is_empty() {
            return refused("A request needs words.");
        }
        let (request, hooks, name) = {
            let mut talk = lock(&self.shared.talk);
            let Some(talk) = talk.as_mut() else { return refused("Start an agent first.") };
            let name = talk.conversation.agent_name.clone();
            match &talk.conversation.state {
                AgentState::Ready => {}
                AgentState::Working | AgentState::WaitingForProducer => {
                    return refused(format!(
                        "{name} is still working on the last request. Wait for it, or stop it."
                    ));
                }
                _ => return refused(format!("{name} is not running. Resume it or start it again.")),
            }
            talk.sent += 1;
            // Unique in the project, across conversations and runs of the studio: the snapshots
            // group changes by it.
            let at_ms = now_ms();
            let id = format!("req-{at_ms}-{}", talk.sent);
            (Request { id, words: words.to_owned(), at_ms, by_studio: false }, talk.hooks.clone(), name)
        };
        // The snapshot before the agent touches anything. It may run the playtests.
        if let Err(reason) = hooks.request_started(&request) {
            return Answer::failed(
                FailureKind::Io,
                format!(
                    "The studio could not take its snapshot before the request, so it was not sent: {reason}"
                ),
            );
        }
        let id = request.id.clone();
        let _ = self.shared.change(|talk| {
            talk.conversation.requests.push(AgentRequest {
                id: id.clone(),
                words: words.to_owned(),
                looking_at: looking_at.clone(),
                turns: Vec::new(),
                outcome: None,
            });
            talk.conversation.state = AgentState::Working;
        });
        let message = match looking_at.as_ref().and_then(pointing) {
            Some(line) => format!("{words}\n\n{line}"),
            None => words.to_owned(),
        };
        let sent = match lock(&self.session).as_mut() {
            Some(session) => session.send(&message).map_err(|refusal| refusal.0),
            None => Err(format!("{name} is not running.")),
        };
        if let Err(reason) = sent {
            let _ = self.shared.change(|talk| {
                if let Some(request) = talk.conversation.requests.last_mut() {
                    request.outcome = Some(RequestOutcome::Failed { reason: reason.clone() });
                }
                talk.conversation.state = AgentState::Failed { reason: reason.clone() };
            });
            self.shared.ended(&id, hooks.as_ref());
            return Answer::failed(FailureKind::Io, reason);
        }
        self.shared.notify();
        self.conversation().map_or_else(|| refused("The conversation is gone."), Answer::ok)
    }

    /// The producer's answer to one request for permission.
    pub fn answer(&self, ask: &str, allow: bool) -> Answer<Conversation> {
        let waiting = lock(&self.shared.talk).as_ref().is_some_and(|talk| {
            talk.conversation.requests.iter().flat_map(|request| &request.turns).any(|turn| {
                matches!(turn, Turn::Asked { ask: asked } if asked.id == ask && asked.answer.is_none())
            })
        });
        if !waiting {
            return refused("The agent is not asking that.");
        }
        let decision = if allow { Decision::Allow } else { Decision::Deny };
        let sent = match lock(&self.session).as_mut() {
            Some(session) => session.answer(ask, decision).map_err(|refusal| refusal.0),
            None => Err("The agent is not running.".into()),
        };
        if let Err(reason) = sent {
            return Answer::failed(FailureKind::Io, reason);
        }
        let answer = if allow { PermissionAnswer::Allowed } else { PermissionAnswer::Denied };
        self.shared.change(|talk| {
            set_answer(&mut talk.conversation, ask, answer);
            if waits(&talk.conversation) {
                talk.conversation.state = AgentState::WaitingForProducer;
            } else if talk.conversation.state == AgentState::WaitingForProducer {
                talk.conversation.state = AgentState::Working;
            }
        })
    }

    /// Stop the agent now. The request it works on ends as stopped; the conversation can be resumed.
    pub fn stop(&self) -> Answer<Conversation> {
        let ended = {
            let mut talk = lock(&self.shared.talk);
            let Some(talk) = talk.as_mut() else { return refused("No agent was started in this project.") };
            let ended = stop_request(&mut talk.conversation, RequestOutcome::Stopped);
            talk.conversation.state = AgentState::Stopped;
            talk.conversation.resumable = talk.resume.is_some();
            ended.map(|id| (id, talk.hooks.clone()))
        };
        // Taken out first, so the agent is stopped without holding the lock.
        let session = lock(&self.session).take();
        if let Some(mut session) = session {
            session.stop();
        }
        if let Some((id, hooks)) = ended {
            self.shared.ended(&id, hooks.as_ref());
        }
        // The agent may say its id only as it stops.
        self.shared.change(|talk| talk.conversation.resumable = talk.resume.is_some())
    }

    /// Stop the agent, if one runs: the project is closing. The id of the request it worked on,
    /// which ended as stopped: the project takes the snapshot of its end itself, since the hooks
    /// cannot reach a project that is going.
    pub fn close(&self) -> Option<String> {
        let ended = self.end_active();
        let session = lock(&self.session).take();
        drop(session);
        ended.map(|(id, _)| id)
    }

    /// The request the agent works on ends as stopped, and the agent is no longer running.
    fn end_active(&self) -> Option<(String, Arc<dyn RequestHooks>)> {
        let mut talk = lock(&self.shared.talk);
        let talk = talk.as_mut()?;
        let ended = stop_request(&mut talk.conversation, RequestOutcome::Stopped);
        if lock(&self.session).is_some() {
            talk.conversation.state = AgentState::Stopped;
            talk.conversation.resumable = talk.resume.is_some();
        }
        ended.map(|id| (id, talk.hooks.clone()))
    }
}

impl Drop for AgentDesk {
    fn drop(&mut self) {
        drop(lock(&self.session).take());
    }
}

/// The agent installed in a version the studio knows and signed in, or the answer that says why not.
fn ready(adapter: &dyn Adapter) -> Result<agents::Installed, Failure> {
    crate::login_path::wait();
    let name = adapter.name();
    match adapter.find() {
        Found::NotInstalled => Err(failure_of(
            FailureKind::BadRequest,
            format!(
                "{name} is not installed. Install it from its maker's page; the studio never installs or signs in for you."
            ),
        )),
        Found::Unusable { reason } => Err(failure_of(FailureKind::BadRequest, reason)),
        Found::Installed(installed) => match adapter.signed_in(&installed) {
            SignIn::Yes { .. } => Ok(installed),
            SignIn::No => Err(failure_of(
                FailureKind::BadRequest,
                format!(
                    "{name} is not signed in. Sign in with {name} itself; the studio never signs in for you."
                ),
            )),
            SignIn::Unknown { reason } => Err(failure_of(
                FailureKind::Io,
                format!("The studio could not ask {name} whether it is signed in: {reason}"),
            )),
        },
    }
}

fn failure_of(kind: FailureKind, message: impl Into<String>) -> Failure {
    Failure { kind, message: message.into(), hint: None }
}

/// What the producer is looking at, as a line the agent reads after the producer's words. The
/// same record answers the bridge's `looking_at`; this line spares the agent the call. None when
/// it says nothing.
pub fn pointing(looking_at: &LookingAt) -> Option<String> {
    let mut selected = Vec::new();
    if let Some(problem) = &looking_at.problem {
        let place = match (&problem.file, problem.line) {
            (Some(file), Some(line)) => format!(" in {file}:{line}"),
            (Some(file), None) => format!(" in {file}"),
            _ => String::new(),
        };
        selected.push(format!("the problem `{}`{place}", problem.code));
    }
    if let Some(playtest) = &looking_at.playtest {
        selected.push(format!("the playtest `{playtest}`"));
    }
    if let Some(moment) = &looking_at.moment {
        if let Some(scene) = &moment.scene {
            selected.push(format!("the scene `{scene}`"));
        }
        if let Some(frame) = moment.frame {
            selected.push(format!("frame {frame}"));
        }
    }
    if let Some(entity) = &looking_at.entity {
        selected.push(format!("the entity `{entity}`"));
    }
    let area = looking_at.area.as_deref();
    match (area, selected.is_empty()) {
        (None, true) => None,
        (Some(area), true) => Some(format!("(GameStudio16x: the producer is looking at the {area} area.)")),
        (area, false) => Some(format!(
            "(GameStudio16x: the producer is looking at {}{}.)",
            selected.join(", "),
            area.map_or(String::new(), |area| format!(", in the {area} area"))
        )),
    }
}

impl Shared {
    /// Change the conversation, tell the listener, and give the conversation back.
    fn change(&self, edit: impl FnOnce(&mut Talk)) -> Answer<Conversation> {
        let conversation = {
            let mut talk = lock(&self.talk);
            let Some(talk) = talk.as_mut() else { return refused("No agent was started in this project.") };
            edit(talk);
            talk.conversation.clone()
        };
        self.tell(conversation.clone());
        Answer::ok(conversation)
    }

    fn notify(&self) {
        let conversation = lock(&self.talk).as_ref().map(|talk| talk.conversation.clone());
        if let Some(conversation) = conversation {
            self.tell(conversation);
        }
    }

    fn tell(&self, conversation: Conversation) {
        let listener = lock(&self.on_conversation).clone();
        if let Some(listener) = listener {
            listener(conversation);
        }
    }

    /// What the agent said or did, on the adapter's reading thread.
    fn apply(&self, generation: u64, event: Event) {
        let ended = {
            let mut talk = lock(&self.talk);
            let Some(talk) = talk.as_mut().filter(|talk| talk.generation == generation) else { return };
            let ended = talk.apply(event);
            ended.map(|id| (id, talk.hooks.clone()))
        };
        if let Some((id, hooks)) = ended {
            self.ended(&id, hooks.as_ref());
        }
        self.notify();
    }

    /// A request ended: the snapshot of its end. If it cannot be taken, the request says so.
    fn ended(&self, id: &str, hooks: &dyn RequestHooks) {
        if let Err(reason) = hooks.request_ended(id) {
            let mut talk = lock(&self.talk);
            if let Some(request) = talk
                .as_mut()
                .and_then(|talk| talk.conversation.requests.iter_mut().find(|request| request.id == id))
            {
                request.turns.push(Turn::Note {
                    text: format!("The studio could not take its snapshot after this request: {reason}"),
                });
            }
        }
    }
}

impl Talk {
    /// Apply one event. The id of the request it ended, if it ended one.
    fn apply(&mut self, event: Event) -> Option<String> {
        let conversation = &mut self.conversation;
        match event {
            Event::Started { session, version } => {
                if !session.is_empty() {
                    self.resume = Some(session);
                }
                if let Some(version) = version.filter(|version| !version.is_empty()) {
                    conversation.version = version;
                }
            }
            Event::Said { text } => push(conversation, Turn::Said { text }),
            Event::Ran { id, action, input } => push(
                conversation,
                Turn::Ran { id, action: action_of(action), input: clip_value(input), came_back: None },
            ),
            Event::CameBack { id, ok, text } => {
                let ran = conversation
                    .requests
                    .iter_mut()
                    .rev()
                    .flat_map(|request| request.turns.iter_mut().rev())
                    .find_map(|turn| match turn {
                        Turn::Ran { id: ran, came_back, .. } if *ran == id && came_back.is_none() => {
                            Some(came_back)
                        }
                        _ => None,
                    });
                if let Some(came_back) = ran {
                    *came_back = Some(CameBack { ok, text, summary: None });
                }
            }
            Event::Changed { files } => push(conversation, Turn::Changed { files }),
            Event::Asks { id, action, reason, input } => {
                push(
                    conversation,
                    Turn::Asked {
                        ask: PermissionAsk {
                            id,
                            action: action_of(action),
                            reason,
                            input: clip_value(input),
                            answer: None,
                        },
                    },
                );
                if !matches!(conversation.state, AgentState::Stopped | AgentState::Failed { .. }) {
                    conversation.state = AgentState::WaitingForProducer;
                }
            }
            Event::Withdrawn { id } => {
                set_answer(conversation, &id, PermissionAnswer::Withdrawn);
                if conversation.state == AgentState::WaitingForProducer && !waits(conversation) {
                    conversation.state = AgentState::Working;
                }
            }
            Event::Note { text } => match active(conversation) {
                Some(request) => request.turns.push(Turn::Note { text }),
                None => conversation.notes.push(text),
            },
            Event::Reported { items } => {
                for (name, value) in items {
                    match conversation.reported.iter_mut().find(|reported| reported.name == name) {
                        Some(reported) => reported.value = value,
                        None => conversation.reported.push(Reported { name, value }),
                    }
                }
            }
            Event::TurnEnded { ok, reason } => {
                let outcome = if ok {
                    RequestOutcome::Done
                } else {
                    RequestOutcome::Failed {
                        reason: reason
                            .unwrap_or_else(|| format!("{} could not finish.", conversation.agent_name)),
                    }
                };
                let ended = stop_request(conversation, outcome);
                if matches!(conversation.state, AgentState::Working | AgentState::WaitingForProducer) {
                    conversation.state = AgentState::Ready;
                }
                return ended;
            }
            Event::Ended { reason } => {
                conversation.resumable = self.resume.is_some();
                return match reason {
                    // Asked to stop: `AgentDesk::stop` has said so already.
                    None => {
                        conversation.state = AgentState::Stopped;
                        stop_request(conversation, RequestOutcome::Stopped)
                    }
                    Some(reason) => {
                        conversation.state = AgentState::Failed { reason: reason.clone() };
                        stop_request(conversation, RequestOutcome::Failed { reason })
                    }
                };
            }
        }
        None
    }
}

fn action_of(action: agents::Action) -> AgentAction {
    AgentAction {
        tool: action.tool,
        ask: action.ask,
        did: action.did,
        subject: action.subject,
        outside_project: action.outside_project,
    }
}

/// The request the agent works on: the last one, while it has no outcome.
fn active(conversation: &mut Conversation) -> Option<&mut AgentRequest> {
    conversation.requests.last_mut().filter(|request| request.outcome.is_none())
}

fn push(conversation: &mut Conversation, turn: Turn) {
    match active(conversation) {
        Some(request) => request.turns.push(turn),
        // Said outside any request (when a conversation is resumed, say): kept with the last one.
        None => match conversation.requests.last_mut() {
            Some(request) => request.turns.push(turn),
            None => {
                if let Turn::Said { text } | Turn::Note { text } = turn {
                    conversation.notes.push(text);
                }
            }
        },
    }
}

/// End the active request with `outcome`. Requests for permission it left unanswered are withdrawn.
fn stop_request(conversation: &mut Conversation, outcome: RequestOutcome) -> Option<String> {
    let request = active(conversation)?;
    for turn in &mut request.turns {
        if let Turn::Asked { ask } = turn
            && ask.answer.is_none()
        {
            ask.answer = Some(PermissionAnswer::Withdrawn);
        }
    }
    request.outcome = Some(outcome);
    Some(request.id.clone())
}

fn set_answer(conversation: &mut Conversation, id: &str, answer: PermissionAnswer) {
    for turn in conversation.requests.iter_mut().flat_map(|request| request.turns.iter_mut()) {
        if let Turn::Asked { ask } = turn
            && ask.id == id
            && ask.answer.is_none()
        {
            ask.answer = Some(answer);
        }
    }
}

/// Does the agent wait for an answer from the producer?
fn waits(conversation: &Conversation) -> bool {
    conversation
        .requests
        .iter()
        .flat_map(|request| &request.turns)
        .any(|turn| matches!(turn, Turn::Asked { ask } if ask.answer.is_none()))
}

/// The same value with every long text cut, so one tool's input cannot fill the window.
fn clip_value(value: Value) -> Value {
    match value {
        Value::String(text) if text.chars().count() > VALUE_LIMIT => {
            Value::String(agents::clip(&text, VALUE_LIMIT))
        }
        Value::Array(items) => Value::Array(items.into_iter().map(clip_value).collect()),
        Value::Object(fields) => {
            Value::Object(fields.into_iter().map(|(key, value)| (key, clip_value(value))).collect())
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Diagnostic, Moment, Severity};
    use agents::{Action, Installed, Refusal};

    type Emit = Arc<Mutex<Option<Box<dyn Fn(Event) + Send + Sync>>>>;

    /// An agent without a process: the test plays what it says.
    struct Fake {
        found: Found,
        signed: SignIn,
        emit: Emit,
        sent: Arc<Mutex<Vec<String>>>,
        answers: Arc<Mutex<Vec<(String, Decision)>>>,
        resumed: Arc<Mutex<Vec<Option<String>>>>,
        stops: Arc<Mutex<u32>>,
    }

    impl Fake {
        fn ready() -> Fake {
            Fake {
                found: Found::Installed(Installed {
                    program: PathBuf::from("fake"),
                    version: "1.2.3".into(),
                }),
                signed: SignIn::Yes { how: Some("claude.ai".into()) },
                emit: Arc::default(),
                sent: Arc::default(),
                answers: Arc::default(),
                resumed: Arc::default(),
                stops: Arc::default(),
            }
        }
        fn say(&self, event: Event) {
            let emit = self.emit.lock().unwrap();
            (emit.as_ref().expect("the agent was started"))(event);
        }
    }

    struct FakeSession {
        sent: Arc<Mutex<Vec<String>>>,
        answers: Arc<Mutex<Vec<(String, Decision)>>>,
        stops: Arc<Mutex<u32>>,
    }

    impl Session for FakeSession {
        fn send(&mut self, words: &str) -> Result<(), Refusal> {
            self.sent.lock().unwrap().push(words.into());
            Ok(())
        }
        fn answer(&mut self, ask: &str, decision: Decision) -> Result<(), Refusal> {
            self.answers.lock().unwrap().push((ask.into(), decision));
            Ok(())
        }
        fn stop(&mut self) {
            *self.stops.lock().unwrap() += 1;
        }
        fn resume_id(&self) -> Option<String> {
            None
        }
        fn pid(&self) -> u32 {
            0
        }
    }

    impl Adapter for Fake {
        fn id(&self) -> &'static str {
            "fake"
        }
        fn name(&self) -> &'static str {
            "Fake"
        }
        fn install_page(&self) -> &'static str {
            "https://example.com/fake"
        }
        fn use_program(&self, _program: Option<&Path>) {}
        fn find(&self) -> Found {
            self.found.clone()
        }
        fn signed_in(&self, _installed: &Installed) -> SignIn {
            self.signed.clone()
        }
        fn start(&self, _installed: &Installed, start: Start) -> Result<Box<dyn Session>, Refusal> {
            self.resumed.lock().unwrap().push(start.resume.clone());
            *self.emit.lock().unwrap() = Some(start.on_event);
            Ok(Box::new(FakeSession {
                sent: self.sent.clone(),
                answers: self.answers.clone(),
                stops: self.stops.clone(),
            }))
        }
    }

    fn at_playtest(path: &str) -> LookingAt {
        LookingAt { area: Some("playtests".into()), playtest: Some(path.into()), ..LookingAt::default() }
    }

    /// Records each call; `refuse` makes the start or the end fail, as a snapshot can.
    #[derive(Default)]
    struct Hooks {
        calls: Mutex<Vec<String>>,
        refuse_start: Option<String>,
        refuse_end: Option<String>,
    }

    impl Hooks {
        /// The calls, with each request's id as `r1`, `r2` in the order the requests were sent.
        fn seen(&self) -> Vec<String> {
            let calls = self.calls.lock().unwrap().clone();
            let mut ids: Vec<String> = Vec::new();
            calls
                .iter()
                .map(|call| {
                    let (what, id) = call.split_once(' ').unwrap();
                    let n = ids.iter().position(|seen| seen == id).unwrap_or_else(|| {
                        ids.push(id.to_owned());
                        ids.len() - 1
                    });
                    format!("{what} r{}", n + 1)
                })
                .collect()
        }
    }

    impl RequestHooks for Hooks {
        fn request_started(&self, request: &Request) -> Result<(), String> {
            assert!(request.at_ms > 0);
            self.calls.lock().unwrap().push(format!("start {}", request.id));
            self.refuse_start.clone().map_or(Ok(()), Err)
        }
        fn request_ended(&self, request: &str) -> Result<(), String> {
            self.calls.lock().unwrap().push(format!("end {request}"));
            self.refuse_end.clone().map_or(Ok(()), Err)
        }
    }

    fn action(ask: &str, subject: &str) -> Action {
        Action {
            tool: "Bash".into(),
            ask: ask.into(),
            did: "ran the command".into(),
            subject: Some(subject.into()),
            outside_project: false,
        }
    }

    struct Setup {
        _folder: tempfile::TempDir,
        desk: AgentDesk,
        fake: Arc<Fake>,
        hooks: Arc<Hooks>,
        told: Arc<Mutex<Vec<Conversation>>>,
    }

    fn setup(bridge: bool) -> Setup {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("tiny");
        std::fs::create_dir_all(root.join(".gamestudio16x")).unwrap();
        if bridge {
            std::fs::write(
                root.join(".gamestudio16x/bridge.json"),
                r#"{"format":1,"url":"http://127.0.0.1:9/mcp","token":"t"}"#,
            )
            .unwrap();
        }
        let desk = AgentDesk::new(&root, &folder.path().join("scratch"));
        let told: Arc<Mutex<Vec<Conversation>>> = Arc::default();
        let kept = told.clone();
        desk.listen(move |conversation| kept.lock().unwrap().push(conversation));
        Setup { desk, fake: Arc::new(Fake::ready()), hooks: Arc::default(), told, _folder: folder }
    }

    fn value<T: std::fmt::Debug>(answer: Answer<T>) -> T {
        match answer {
            Answer::Ok { value } => value,
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    fn failure<T: std::fmt::Debug>(answer: Answer<T>) -> String {
        match answer {
            Answer::Failed { error } => error.message,
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn each_agent_is_listed_with_its_state_in_words() {
        let mut absent = Fake::ready();
        absent.found = Found::NotInstalled;
        let mut old = Fake::ready();
        old.found = Found::Unusable { reason: "Fake 0.1.0 is installed. The studio knows Fake 1.x.".into() };
        let mut out = Fake::ready();
        out.signed = SignIn::No;
        let adapters: Vec<Arc<dyn Adapter>> =
            vec![Arc::new(absent), Arc::new(old), Arc::new(out), Arc::new(Fake::ready())];
        let states: Vec<AgentState> = describe(&adapters).into_iter().map(|agent| agent.state).collect();
        assert_eq!(
            states,
            vec![
                AgentState::NotInstalled,
                AgentState::Failed { reason: "Fake 0.1.0 is installed. The studio knows Fake 1.x.".into() },
                AgentState::NotSignedIn,
                AgentState::Ready,
            ]
        );
        let ready = &describe(&adapters)[3];
        assert_eq!(
            (ready.version.as_deref(), ready.signed_in_with.as_deref()),
            (Some("1.2.3"), Some("claude.ai"))
        );
    }

    #[test]
    fn an_agent_that_is_not_signed_in_is_not_started() {
        let s = setup(true);
        let mut out = Fake::ready();
        out.signed = SignIn::No;
        let message = failure(s.desk.start(Arc::new(out), s.hooks.clone()));
        assert_eq!(
            message,
            "Fake is not signed in. Sign in with Fake itself; the studio never signs in for you."
        );
    }

    #[test]
    fn without_the_bridge_no_agent_is_started() {
        let s = setup(false);
        let message = failure(s.desk.start(s.fake.clone(), s.hooks.clone()));
        assert!(message.contains("bridge is not running"), "{message}");
        assert!(matches!(s.desk.conversation().unwrap().state, AgentState::Failed { .. }));
        assert!(s.fake.resumed.lock().unwrap().is_empty(), "the agent was never started");
    }

    #[test]
    fn a_request_and_what_the_agent_did_for_it() {
        let s = setup(true);
        let started = value(s.desk.start(s.fake.clone(), s.hooks.clone()));
        assert_eq!((started.state.clone(), started.version.as_str()), (AgentState::Ready, "1.2.3"));
        let pointed = at_playtest("tests/village.toml");
        let sent = value(s.desk.send("  Why does the village fail?  ", Some(pointed.clone())));
        assert_eq!(sent.state, AgentState::Working);
        assert!(
            sent.requests[0].id.starts_with("req-") && sent.requests[0].id.ends_with("-1"),
            "unique in the project"
        );
        assert_eq!(sent.requests[0].words, "Why does the village fail?");
        assert_eq!(sent.requests[0].looking_at, Some(pointed));
        assert_eq!(
            s.fake.sent.lock().unwrap().as_slice(),
            [
                "Why does the village fail?\n\n(GameStudio16x: the producer is looking at the playtest `tests/village.toml`, in the playtests area.)"
            ]
        );
        assert_eq!(s.hooks.seen().as_slice(), ["start r1"]);
        assert!(failure(s.desk.send("And another", None)).contains("still working"));

        s.fake.say(Event::Started { session: "s-1".into(), version: Some("1.2.4".into()) });
        s.fake.say(Event::Said { text: "Looking.".into() });
        s.fake.say(Event::Ran {
            id: "t1".into(),
            action: action("run the command", "cargo test"),
            input: serde_json::json!({"command": "cargo test"}),
        });
        s.fake.say(Event::CameBack { id: "t1".into(), ok: false, text: "1 failed".into() });
        s.fake.say(Event::Changed { files: vec!["scenes/valley.toml".into()] });
        s.fake.say(Event::Reported { items: vec![("total_cost_usd".into(), "0.01".into())] });
        s.fake.say(Event::TurnEnded { ok: true, reason: None });

        let conversation = s.desk.conversation().unwrap();
        assert_eq!(conversation.state, AgentState::Ready);
        assert_eq!(conversation.version, "1.2.4");
        let request = &conversation.requests[0];
        assert_eq!(request.outcome, Some(RequestOutcome::Done));
        assert_eq!(request.turns.len(), 3);
        assert!(matches!(&request.turns[1], Turn::Ran { came_back: Some(CameBack { ok: false, .. }), .. }));
        assert_eq!(request.turns[2], Turn::Changed { files: vec!["scenes/valley.toml".into()] });
        assert_eq!(
            conversation.reported,
            vec![Reported { name: "total_cost_usd".into(), value: "0.01".into() }]
        );
        assert_eq!(s.hooks.seen().as_slice(), ["start r1", "end r1"]);
        assert_eq!(s.told.lock().unwrap().last(), Some(&conversation), "the screens were told");
        let next = value(s.desk.send("Next", None));
        assert!(next.requests[1].id.ends_with("-2"));
        assert_ne!(next.requests[0].id, next.requests[1].id);
    }

    #[test]
    fn a_request_for_permission_waits_for_the_producer() {
        let s = setup(true);
        value(s.desk.start(s.fake.clone(), s.hooks.clone()));
        value(s.desk.send("Clean up", None));
        s.fake.say(Event::Asks {
            id: "perm-1".into(),
            action: action("run the command", "rm -rf build"),
            reason: Some("Remove the build folder".into()),
            input: serde_json::json!({"command": "rm -rf build"}),
        });
        let waiting = s.desk.conversation().unwrap();
        assert_eq!(waiting.state, AgentState::WaitingForProducer);
        assert!(matches!(&waiting.requests[0].turns[0], Turn::Asked { ask } if ask.answer.is_none()));
        assert!(s.fake.answers.lock().unwrap().is_empty(), "nothing is answered for the producer");

        assert!(failure(s.desk.answer("perm-9", true)).contains("not asking"));
        let answered = value(s.desk.answer("perm-1", false));
        assert_eq!(s.fake.answers.lock().unwrap().as_slice(), [("perm-1".to_string(), Decision::Deny)]);
        assert_eq!(answered.state, AgentState::Working);
        assert!(
            matches!(&answered.requests[0].turns[0], Turn::Asked { ask } if ask.answer == Some(PermissionAnswer::Denied))
        );
        assert!(failure(s.desk.answer("perm-1", true)).contains("not asking"), "an answer is given once");

        s.fake.say(Event::Asks {
            id: "perm-2".into(),
            action: action("run the command", "ls"),
            reason: None,
            input: Value::Null,
        });
        s.fake.say(Event::Withdrawn { id: "perm-2".into() });
        let withdrawn = s.desk.conversation().unwrap();
        assert_eq!(withdrawn.state, AgentState::Working);
        assert!(
            matches!(&withdrawn.requests[0].turns[1], Turn::Asked { ask } if ask.answer == Some(PermissionAnswer::Withdrawn))
        );
    }

    #[test]
    fn stopped_and_resumed() {
        let s = setup(true);
        value(s.desk.start(s.fake.clone(), s.hooks.clone()));
        value(s.desk.send("A long task", None));
        s.fake.say(Event::Started { session: "s-1".into(), version: None });
        let stopped = value(s.desk.stop());
        assert_eq!(stopped.state, AgentState::Stopped);
        assert!(stopped.resumable);
        assert_eq!(stopped.requests[0].outcome, Some(RequestOutcome::Stopped));
        assert_eq!(*s.fake.stops.lock().unwrap(), 1);
        assert_eq!(s.hooks.seen().as_slice(), ["start r1", "end r1"]);
        let old = s.fake.emit.lock().unwrap().take().unwrap();
        assert!(failure(s.desk.send("More", None)).contains("not running"));

        let resumed = value(s.desk.resume());
        assert_eq!(resumed.state, AgentState::Ready);
        assert_eq!(s.fake.resumed.lock().unwrap().as_slice(), [None, Some("s-1".to_string())]);
        // What the agent stopped before says no longer counts.
        old(Event::Ended { reason: Some("late".into()) });
        assert_eq!(s.desk.conversation().unwrap().state, AgentState::Ready);
        assert!(value(s.desk.send("More", None)).requests[1].id.ends_with("-2"));
    }

    #[test]
    fn an_agent_that_dies_fails_with_its_reason() {
        let s = setup(true);
        value(s.desk.start(s.fake.clone(), s.hooks.clone()));
        value(s.desk.send("Work", None));
        s.fake
            .say(Event::Ended { reason: Some("Fake stopped with exit code 3. It last wrote: broke".into()) });
        let conversation = s.desk.conversation().unwrap();
        let reason = "Fake stopped with exit code 3. It last wrote: broke".to_string();
        assert_eq!(conversation.state, AgentState::Failed { reason: reason.clone() });
        assert_eq!(conversation.requests[0].outcome, Some(RequestOutcome::Failed { reason }));
        assert_eq!(s.hooks.seen().as_slice(), ["start r1", "end r1"]);
    }

    #[test]
    fn what_the_producer_points_at_is_one_line_for_the_agent() {
        assert_eq!(pointing(&LookingAt::default()), None);
        let area = LookingAt { area: Some("live".into()), ..LookingAt::default() };
        assert_eq!(
            pointing(&area).as_deref(),
            Some("(GameStudio16x: the producer is looking at the live area.)")
        );
        let world = LookingAt {
            area: Some("world".into()),
            playtest: Some("tests/hamlet.toml".into()),
            moment: Some(Moment { playtest: Some("tests/hamlet.toml".into()), scene: None, frame: Some(71) }),
            entity: Some("17".into()),
            ..LookingAt::default()
        };
        assert_eq!(
            pointing(&world).as_deref(),
            Some(
                "(GameStudio16x: the producer is looking at the playtest `tests/hamlet.toml`, frame 71, the entity `17`, in the world area.)"
            )
        );
        let problem = LookingAt {
            area: Some("problems".into()),
            problem: Some(Diagnostic {
                code: "E0201".into(),
                severity: Severity::Error,
                message: "no prefab".into(),
                file: Some("scenes/valley.toml".into()),
                line: Some(12),
                column: None,
                hint: None,
                notes: Vec::new(),
            }),
            ..LookingAt::default()
        };
        assert_eq!(
            pointing(&problem).as_deref(),
            Some(
                "(GameStudio16x: the producer is looking at the problem `E0201` in scenes/valley.toml:12, in the problems area.)"
            )
        );
    }

    #[test]
    fn without_its_snapshot_a_request_is_not_sent() {
        let s = setup(true);
        let hooks = Arc::new(Hooks {
            refuse_start: Some("the words are longer than 64 KiB".into()),
            ..Hooks::default()
        });
        value(s.desk.start(s.fake.clone(), hooks.clone()));
        let message = failure(s.desk.send("Do it", None));
        assert_eq!(
            message,
            "The studio could not take its snapshot before the request, so it was not sent: the words are longer than 64 KiB"
        );
        assert!(s.fake.sent.lock().unwrap().is_empty(), "the agent was given nothing");
        let conversation = s.desk.conversation().unwrap();
        assert!(conversation.requests.is_empty());
        assert_eq!(conversation.state, AgentState::Ready);
    }

    #[test]
    fn a_snapshot_that_fails_at_the_end_is_told() {
        let s = setup(true);
        let hooks = Arc::new(Hooks { refuse_end: Some("the disk is full".into()), ..Hooks::default() });
        value(s.desk.start(s.fake.clone(), hooks.clone()));
        value(s.desk.send("Do it", None));
        s.fake.say(Event::TurnEnded { ok: true, reason: None });
        let request = &s.desk.conversation().unwrap().requests[0];
        assert_eq!(
            request.turns.last(),
            Some(&Turn::Note {
                text: "The studio could not take its snapshot after this request: the disk is full".into()
            })
        );
    }

    #[test]
    fn closing_the_project_ends_the_request_and_says_which() {
        let s = setup(true);
        value(s.desk.start(s.fake.clone(), s.hooks.clone()));
        let id = value(s.desk.send("A long task", None)).requests[0].id.clone();
        assert_eq!(s.desk.close(), Some(id));
        assert_eq!(s.desk.conversation().unwrap().requests[0].outcome, Some(RequestOutcome::Stopped));
        assert_eq!(s.desk.close(), None, "once");
    }

    /// With the real snapshots of an open project, what the agent changed during a request is
    /// grouped under that request, with the producer's words.
    #[test]
    fn the_agents_changes_are_grouped_by_its_request() {
        let games = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let root = games.path().join("tiny");
        std::fs::create_dir_all(root.join("scenes")).unwrap();
        std::fs::create_dir_all(root.join(".gamestudio16x")).unwrap();
        std::fs::write(root.join("game.txt"), "Tiny").unwrap();
        std::fs::write(root.join("scenes/main.toml"), "[scene]\n").unwrap();
        std::fs::write(
            root.join(".gamestudio16x/bridge.json"),
            r#"{"format":1,"url":"http://127.0.0.1:9/mcp","token":"t"}"#,
        )
        .unwrap();
        let ways: Vec<Arc<dyn crate::way::Way>> = vec![Arc::new(crate::testing::Plain::default())];
        let project = Arc::new(OpenProject::open(&root, &ways, cache.path()).unwrap());
        value(project.ensure_accepted());
        let fake = Arc::new(Fake::ready());
        value(project.agent().start(fake.clone(), Arc::new(Snapshots(Arc::downgrade(&project)))));
        let id = value(project.agent().send("Make the river wider", None)).requests[0].id.clone();
        std::fs::write(project.root().join("scenes/main.toml"), "[scene]\nwide = true\n").unwrap();
        fake.say(Event::TurnEnded { ok: true, reason: None });

        let changes = value(project.changes());
        let group = changes.groups.first().expect("a group of changes");
        let request = group.request.as_ref().expect("the request it belongs to");
        assert_eq!((request.id.as_str(), request.words.as_str()), (id.as_str(), "Make the river wider"));
        assert!(group.files.iter().any(|file| file.path == "scenes/main.toml"), "{:?}", group.files);
    }

    /// R5 of the audit of 0.2: the conversation is kept in memory only. Closed and opened again, the
    /// project has no conversation; the request's words and what changed during it stay, with the
    /// snapshots (the Agent screen says so).
    #[test]
    fn a_closed_project_keeps_the_requests_words_and_not_the_conversation() {
        let games = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let root = games.path().join("tiny");
        std::fs::create_dir_all(root.join("scenes")).unwrap();
        std::fs::create_dir_all(root.join(".gamestudio16x")).unwrap();
        std::fs::write(root.join("game.txt"), "Tiny").unwrap();
        std::fs::write(root.join("scenes/main.toml"), "[scene]\n").unwrap();
        std::fs::write(
            root.join(".gamestudio16x/bridge.json"),
            r#"{"format":1,"url":"http://127.0.0.1:9/mcp","token":"t"}"#,
        )
        .unwrap();
        let ways: Vec<Arc<dyn crate::way::Way>> = vec![Arc::new(crate::testing::Plain::default())];
        let project = Arc::new(OpenProject::open(&root, &ways, cache.path()).unwrap());
        value(project.ensure_accepted());
        let fake = Arc::new(Fake::ready());
        value(project.agent().start(fake.clone(), Arc::new(Snapshots(Arc::downgrade(&project)))));
        value(project.agent().send("Make the river wider", None));
        fake.say(Event::Said { text: "Done.".into() });
        std::fs::write(project.root().join("scenes/main.toml"), "[scene]\nwide = true\n").unwrap();
        fake.say(Event::TurnEnded { ok: true, reason: None });
        assert!(project.agent().conversation().is_some());
        drop(project);

        let again = OpenProject::open(&root, &ways, cache.path()).unwrap();
        assert_eq!(again.agent().conversation(), None, "what was asked and said is gone");
        let changes = value(again.changes());
        let words: Vec<&str> = changes
            .groups
            .iter()
            .filter_map(|group| group.request.as_ref().map(|request| request.words.as_str()))
            .collect();
        assert_eq!(words, ["Make the river wider"], "the request's words stay with the snapshots");
    }

    #[test]
    fn long_input_is_cut() {
        let clipped = clip_value(serde_json::json!({"content": "x".repeat(VALUE_LIMIT + 10), "n": 1}));
        let content = clipped["content"].as_str().unwrap();
        assert!(content.ends_with("… (10 more characters)"));
        assert_eq!(clipped["n"], 1);
    }

    /// The recorded answers of the Agent screen are the model's, made up as `fixtures/README.md` says.
    #[test]
    fn the_recorded_answers_read_into_the_model() {
        let ipc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ipc");
        let read = |name: &str| std::fs::read_to_string(ipc.join(name)).unwrap();
        for name in ["agents.json", "agents.none.json"] {
            let agents: Vec<AgentInfo> =
                serde_json::from_str(&read(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert_eq!(agents.len(), 2, "{name}");
        }
        for name in ["conversation.waiting.json", "conversation.failed.json"] {
            let conversation: Conversation =
                serde_json::from_str(&read(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(!conversation.requests.is_empty(), "{name}");
        }
    }
}
