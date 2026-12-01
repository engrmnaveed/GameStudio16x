//! Both adapters against the made-up agent (`src/bin/made_up_agent.rs`), which speaks each real
//! agent's stream as its maker documents it: a conversation, a tool call through the bridge, a
//! request for permission allowed, refused and taken back, an error, a slow answer stopped, a
//! crash in the middle of an answer, output that is not the stream, resuming, a tool server
//! besides the bridge. After every test that starts an agent, no agent process is left running.
//!
//! This proves that the adapters read the shapes decision 0007 cites and keep their promises
//! about processes. Only the real programs can prove the shapes; `docs/agents-checklist.md` says
//! how, on the day they are installed.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use agents::{Adapter, ClaudeCode, Codex, Decision, Event, Found, Installed, Session, SignIn, Start, bridge};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Claude,
    Codex,
}

impl Kind {
    fn adapter(self) -> Box<dyn Adapter> {
        match self {
            Kind::Claude => Box::new(ClaudeCode::default()),
            Kind::Codex => Box::new(Codex::default()),
        }
    }
    fn command(self) -> &'static str {
        match self {
            Kind::Claude => "claude",
            Kind::Codex => "codex",
        }
    }
    fn version(self) -> &'static str {
        match self {
            Kind::Claude => "2.1.330",
            Kind::Codex => "0.162.1",
        }
    }
    fn printed(self, version: &str) -> String {
        match self {
            Kind::Claude => format!("{version} (Claude Code)"),
            Kind::Codex => format!("codex-cli {version}"),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Kind::Claude => "Claude Code",
            Kind::Codex => "Codex",
        }
    }
}

/// What the fake bridge was asked: the `Authorization` header and the body of each call.
type Calls = Arc<Mutex<Vec<(String, String)>>>;

/// A bridge that answers every call of a tool, over HTTP on this machine, when the token is right.
fn fake_bridge(token: &str) -> (String, Calls) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    let calls: Calls = Arc::default();
    let kept = calls.clone();
    let wanted = format!("Bearer {token}");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            // A caller that says nothing more must not hold the next one.
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut authorization, mut length) = (String::new(), 0usize);
            loop {
                let mut line = String::new();
                let read = reader.read_line(&mut line).unwrap_or_else(|error| {
                    eprintln!("the fake bridge could not read a header: {error}");
                    0
                });
                if read == 0 || line == "\r\n" {
                    break;
                }
                let lower = line.to_lowercase();
                if let Some(value) = lower.strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
                if lower.starts_with("authorization:") {
                    authorization = line["authorization:".len()..].trim().to_owned();
                }
            }
            let mut body = vec![0; length];
            if let Err(error) = reader.read_exact(&mut body) {
                eprintln!("the fake bridge could not read the body of {length} bytes: {error}");
            }
            let (status, answer) = if authorization == wanted {
                (
                    "200 OK",
                    r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"7 of 7 playtests pass."}]}}"#,
                )
            } else {
                ("401 Unauthorized", r#"{"error":"wrong token"}"#)
            };
            kept.lock().unwrap().push((authorization, String::from_utf8_lossy(&body).into_owned()));
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            );
            let _ = stream.write_all(reply.as_bytes());
            // Say that nothing more comes, then wait for the caller to close. Closing while bytes of
            // its request are unread or on the way resets the connection, and Windows then drops the
            // answer.
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = std::io::copy(&mut reader, &mut std::io::sink());
        }
    });
    (url, calls)
}

struct Stage {
    kind: Kind,
    folder: PathBuf,
    program: PathBuf,
    project: PathBuf,
    scratch: PathBuf,
    token: String,
    calls: Calls,
    _temp: tempfile::TempDir,
}

/// Copy a program a test will run. On Unix `cp` does it: a file this process holds open for writing,
/// Linux may refuse to run while another test starts a program ("Text file busy").
fn copy_program(from: &str, to: &Path) {
    #[cfg(unix)]
    assert!(std::process::Command::new("cp").arg(from).arg(to).status().unwrap().success());
    #[cfg(not(unix))]
    std::fs::copy(from, to).unwrap();
}

/// A made-up agent playing `kind` with `settings`, a project whose bridge is the fake one, and a
/// scratch folder of the studio's own.
fn stage(kind: Kind, settings: Value) -> Stage {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("agent");
    let project = temp.path().join("tiny");
    let scratch = temp.path().join("scratch");
    for made in [&folder, &project.join("scenes"), &project.join(".gamestudio16x")] {
        std::fs::create_dir_all(made).unwrap();
    }
    let program = folder.join(format!("{}{}", kind.command(), std::env::consts::EXE_SUFFIX));
    copy_program(env!("CARGO_BIN_EXE_made-up-agent"), &program);
    std::fs::write(folder.join("made-up.json"), settings.to_string()).unwrap();
    let token = format!("token-{}", std::process::id());
    let (url, calls) = fake_bridge(&token);
    std::fs::write(project.join(bridge::FILE), json!({"format": 1, "url": url, "token": token}).to_string())
        .unwrap();
    let project = project.canonicalize().unwrap();
    Stage { kind, folder, program, project, scratch, token, calls, _temp: temp }
}

impl Stage {
    fn adapter(&self) -> Box<dyn Adapter> {
        let adapter = self.kind.adapter();
        adapter.use_program(Some(&self.program));
        adapter
    }

    fn installed(&self) -> Installed {
        match self.adapter().find() {
            Found::Installed(installed) => installed,
            other => panic!("expected the made-up agent to be found, got {other:?}"),
        }
    }

    fn start(&self, resume: Option<String>) -> (Box<dyn Session>, Heard) {
        let heard = Heard::default();
        let start = Start {
            project: self.project.clone(),
            bridge: bridge::read(&self.project).unwrap(),
            scratch: self.scratch.clone(),
            resume,
            on_event: heard.listener(),
        };
        let session = self.adapter().start(&self.installed(), start).unwrap();
        (session, heard)
    }

    /// What the made-up agent wrote about how it was started.
    fn started(&self, pid: u32) -> Value {
        let text = std::fs::read_to_string(self.folder.join(format!("started-{pid}.json"))).unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

/// Everything the adapter told, in order.
#[derive(Clone, Default)]
struct Heard(Arc<(Mutex<Vec<Event>>, Condvar)>);

impl Heard {
    fn listener(&self) -> Box<dyn Fn(Event) + Send + Sync> {
        let heard = self.0.clone();
        Box::new(move |event| {
            heard.0.lock().unwrap().push(event);
            heard.1.notify_all();
        })
    }

    fn all(&self) -> Vec<Event> {
        self.0.0.lock().unwrap().clone()
    }

    /// The first event `wanted` picks, waiting for it up to ten seconds.
    fn wait(&self, what: &str, wanted: impl Fn(&Event) -> bool) -> Event {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut events = self.0.0.lock().unwrap();
        loop {
            if let Some(found) = events.iter().find(|event| wanted(event)) {
                return found.clone();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "never heard {what}; heard {events:#?}");
            events = self.0.1.wait_timeout(events, left).unwrap().0;
        }
    }

    fn turn_ended(&self) -> (bool, Option<String>) {
        match self.wait("the end of the turn", |event| matches!(event, Event::TurnEnded { .. })) {
            Event::TurnEnded { ok, reason } => (ok, reason),
            _ => unreachable!(),
        }
    }

    fn ended(&self) -> Option<String> {
        match self.wait("the end of the process", |event| matches!(event, Event::Ended { .. })) {
            Event::Ended { reason } => reason,
            _ => unreachable!(),
        }
    }

    fn asks(&self) -> (String, agents::Action, Option<String>) {
        match self.wait("a request for permission", |event| matches!(event, Event::Asks { .. })) {
            Event::Asks { id, action, reason, .. } => (id, action, reason),
            _ => unreachable!(),
        }
    }

    fn said(&self, text: &str) -> bool {
        self.all().iter().any(|event| matches!(event, Event::Said { text: said } if said == text))
    }
}

/// Is the process still there? Asked of the system, not of the adapter.
fn alive(pid: u32) -> bool {
    if cfg!(windows) {
        let output = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .expect("tasklist runs");
        String::from_utf8_lossy(&output.stdout).contains(&pid.to_string())
    } else {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }
}

/// The process must be gone, at most a second after the adapter says so.
fn gone(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(1);
    while alive(pid) {
        assert!(Instant::now() < deadline, "the agent's process {pid} is still running");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn reason_of(found: Found) -> String {
    match found {
        Found::Unusable { reason } => reason,
        other => panic!("expected the agent to be refused, got {other:?}"),
    }
}

// What is installed, and whether it is signed in.

fn found_with_a_known_version(kind: Kind) {
    let stage = stage(kind, json!({}));
    let installed = stage.installed();
    assert_eq!(installed.version, kind.version());
    assert_eq!(installed.program, stage.program);
}

fn not_installed(kind: Kind) {
    let adapter = kind.adapter();
    adapter.use_program(Some(Path::new("/no/such/folder/agent")));
    assert_eq!(adapter.find(), Found::NotInstalled);
}

fn an_unknown_version_is_refused_with_what_was_found_and_what_is_known(kind: Kind) {
    let (newer, older, known) = match kind {
        Kind::Claude => ("2.2.0", "2.1.100", "2.1.268 and later 2.1 versions"),
        Kind::Codex => ("1.0.0", "0.98.0", "0.162.0 and later 0.x versions"),
    };
    for version in [newer, older] {
        let stage = stage(kind, json!({"version": kind.printed(version)}));
        assert_eq!(
            reason_of(stage.adapter().find()),
            format!("{} {version} is installed. The studio knows {} {known}.", kind.name(), kind.name())
        );
    }
    let stage = stage(kind, json!({"version": "a build of my own"}));
    assert_eq!(
        reason_of(stage.adapter().find()),
        format!(
            "{} printed `a build of my own` as its version, which the studio cannot read. The studio knows {} {known}.",
            kind.name(),
            kind.name()
        )
    );
}

fn a_command_line_without_what_the_studio_needs_is_refused(kind: Kind) {
    let missing = match kind {
        Kind::Claude => "--strict-mcp-config",
        Kind::Codex => "app-server",
    };
    let stage = stage(kind, json!({"help_lacks": [missing]}));
    let reason = reason_of(stage.adapter().find());
    assert!(
        reason.starts_with(&format!("{} {} does not offer `{missing}`", kind.name(), kind.version())),
        "{reason}"
    );
}

fn signed_in_is_asked_of_the_agent(kind: Kind) {
    let yes = stage(kind, json!({"signed_in": true}));
    let answer = yes.adapter().signed_in(&yes.installed());
    let how = if kind == Kind::Claude { Some("claude.ai".to_string()) } else { None };
    assert_eq!(answer, SignIn::Yes { how });
    let no = stage(kind, json!({"signed_in": false}));
    assert_eq!(no.adapter().signed_in(&no.installed()), SignIn::No);
}

// A conversation.

fn a_conversation_in_the_project_with_the_bridge_alone(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("Make the river wider. play:conversation").unwrap();
    assert_eq!(heard.turn_ended(), (true, None));
    assert!(heard.said("Hello. I read the request."));
    let session_id = match heard.wait("the start", |event| matches!(event, Event::Started { .. })) {
        Event::Started { session, .. } => session,
        _ => unreachable!(),
    };
    assert_eq!(session.resume_id().as_deref(), Some(session_id.as_str()));
    let reported = heard.wait("a report", |event| matches!(event, Event::Reported { .. }));
    let Event::Reported { items } = reported else { unreachable!() };
    let names: Vec<&str> = items.iter().map(|(name, _)| name.as_str()).collect();
    match kind {
        Kind::Claude => assert!(names.contains(&"total_cost_usd") && names.contains(&"usage.output_tokens")),
        Kind::Codex => assert!(names.contains(&"tokenUsage.total.outputTokens"), "{names:?}"),
    }

    // How it was started: in the project, with the bridge alone, asking before it acts.
    let started = stage.started(session.pid());
    assert_eq!(Path::new(started["cwd"].as_str().unwrap()).canonicalize().unwrap(), stage.project);
    let args: Vec<&str> = started["args"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let bridge = bridge::read(&stage.project).unwrap();
    match kind {
        Kind::Claude => {
            for expected in [
                &["-p"][..],
                &["--output-format", "stream-json"],
                &["--input-format", "stream-json"],
                &["--strict-mcp-config"],
                &["--permission-mode", "default"],
                &["--permission-prompt-tool", "stdio"],
            ] {
                assert!(
                    args.windows(expected.len()).any(|window| window == expected),
                    "{expected:?} in {args:?}"
                );
            }
            let servers = &started["tool_servers"]["mcpServers"];
            assert_eq!(servers.as_object().unwrap().len(), 1, "the bridge alone: {servers}");
            assert_eq!(servers["gamestudio16x"]["url"], bridge.url.as_str());
            assert_eq!(
                servers["gamestudio16x"]["headers"]["Authorization"],
                format!("Bearer {}", stage.token)
            );
            assert!(
                !args.iter().any(|arg| arg.contains(&stage.token)),
                "the token is never on the command line"
            );
            // The configuration of the run is gone once Claude Code has read it.
            let left: Vec<_> = std::fs::read_dir(&stage.scratch).unwrap().collect();
            assert!(left.is_empty(), "{left:?}");
        }
        Kind::Codex => {
            assert_eq!(args.last(), Some(&"app-server"));
            assert_eq!(
                args[1],
                format!(
                    r#"mcp_servers={{gamestudio16x={{url="{}",bearer_token_env_var="GS16X_BRIDGE_TOKEN",required=true}}}}"#,
                    bridge.url
                )
            );
            assert_eq!(started["token_variable"], stage.token.as_str());
            assert!(
                !args.iter().any(|arg| arg.contains(&stage.token)),
                "the token is never on the command line"
            );
            let thread =
                std::fs::read_to_string(stage.folder.join(format!("thread-{}.json", session.pid()))).unwrap();
            let thread: Value = serde_json::from_str(&thread).unwrap();
            assert_eq!(Path::new(thread["cwd"].as_str().unwrap()), stage.project);
            assert_eq!(
                (thread["approvalPolicy"].as_str(), thread["sandbox"].as_str()),
                (Some("on-request"), Some("workspace-write"))
            );
        }
    }
    let pid = session.pid();
    session.stop();
    assert_eq!(heard.ended(), None, "stopped by the studio, so no reason");
    gone(pid);
}

fn a_tool_call_through_the_bridge(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("Run the playtests. play:bridge").unwrap();
    assert_eq!(heard.turn_ended(), (true, None));
    let Event::Ran { id, action, .. } =
        heard.wait("the tool call", |event| matches!(event, Event::Ran { .. }))
    else {
        unreachable!()
    };
    assert_eq!((action.ask.as_str(), action.subject.as_deref()), ("use the studio's tool", Some("test")));
    let came_back = heard
        .wait("what came back", |event| matches!(event, Event::CameBack { id: back, .. } if *back == id));
    let Event::CameBack { ok, text, .. } = came_back else { unreachable!() };
    // An MCP client's exchange: `initialize`, `notifications/initialized`, then the call.
    let calls = stage.calls.lock().unwrap().clone();
    assert!(ok && text.contains("7 of 7 playtests pass."), "{text}\nthe bridge heard: {calls:?}");
    let methods: Vec<String> = calls
        .iter()
        .map(|(_, body)| {
            serde_json::from_str::<Value>(body).unwrap()["method"].as_str().unwrap_or("").to_owned()
        })
        .collect();
    assert_eq!(methods, ["initialize", "notifications/initialized", "tools/call"]);
    assert!(
        calls.iter().all(|(authorization, _)| *authorization == format!("Bearer {}", stage.token)),
        "the bridge was given its token on every request"
    );
    let pid = session.pid();
    drop(session);
    gone(pid);
}

fn a_request_for_permission_waits_for_the_producer_and_is_allowed(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("Clean up. play:permission").unwrap();
    let (id, action, reason) = heard.asks();
    assert_eq!((action.ask.as_str(), action.subject.as_deref()), ("run the command", Some("rm -rf build")));
    assert_eq!(reason.as_deref().map(|reason| !reason.is_empty()), Some(true));
    // Nothing is approved by the studio on its own: the agent waits.
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !heard.all().iter().any(|event| matches!(event, Event::TurnEnded { .. } | Event::CameBack { .. }))
    );
    session.answer(&id, Decision::Allow).unwrap();
    assert_eq!(heard.turn_ended(), (true, None));
    let Event::CameBack { ok, text, .. } =
        heard.wait("what came back", |event| matches!(event, Event::CameBack { .. }))
    else {
        unreachable!()
    };
    assert!(ok && text.contains("removed build/"), "{text}");
    assert!(heard.said("Done."));
    assert!(session.answer(&id, Decision::Allow).is_err(), "an answer is given once");
    let pid = session.pid();
    drop(session);
    gone(pid);
}

fn a_request_for_permission_refused(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("Clean up. play:permission").unwrap();
    let (id, _, _) = heard.asks();
    session.answer(&id, Decision::Deny).unwrap();
    assert_eq!(heard.turn_ended(), (true, None));
    let Event::CameBack { ok, .. } =
        heard.wait("what came back", |event| matches!(event, Event::CameBack { .. }))
    else {
        unreachable!()
    };
    assert!(!ok);
    assert!(heard.said("I did not run it."));
    let pid = session.pid();
    drop(session);
    gone(pid);
}

fn an_edit_allowed_is_a_change_to_the_file(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("Fix the name. play:edit").unwrap();
    let (id, action, _) = heard.asks();
    assert_eq!(action.subject.as_deref(), Some("scenes/valley.toml"));
    assert!(!action.outside_project);
    session.answer(&id, Decision::Allow).unwrap();
    assert_eq!(heard.turn_ended(), (true, None));
    let changed = heard.wait("the change", |event| matches!(event, Event::Changed { .. }));
    assert_eq!(changed, Event::Changed { files: vec!["scenes/valley.toml".into()] });
    let pid = session.pid();
    drop(session);
    gone(pid);
}

fn a_request_taken_back_is_withdrawn(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("play:withdraw").unwrap();
    let (id, _, _) = heard.asks();
    let withdrawn = heard.wait("the withdrawal", |event| matches!(event, Event::Withdrawn { .. }));
    assert_eq!(withdrawn, Event::Withdrawn { id: id.clone() });
    assert!(heard.turn_ended().0);
    assert!(session.answer(&id, Decision::Allow).is_err(), "no answer to what is no longer asked");
    let pid = session.pid();
    drop(session);
    gone(pid);
}

// What goes wrong.

fn an_error_is_told_in_words(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("play:error").unwrap();
    let (ok, reason) = heard.turn_ended();
    assert!(!ok);
    assert!(reason.as_deref().unwrap_or("").contains("The model is overloaded."), "{reason:?}");
    heard.wait(
        "the note that it tries again",
        |event| matches!(event, Event::Note { text } if text.contains("trying again")),
    );
    let pid = session.pid();
    drop(session);
    gone(pid);
}

fn a_slow_answer_is_stopped_at_once(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("play:slow").unwrap();
    heard.wait("the start of the answer", |event| matches!(event, Event::Said { .. }));
    let pid = session.pid();
    let asked = Instant::now();
    session.stop();
    assert!(asked.elapsed() < Duration::from_secs(3), "stopping took {:?}", asked.elapsed());
    assert_eq!(heard.ended(), None);
    gone(pid);
    assert!(session.send("anything").is_err(), "a stopped agent takes no message");
}

fn a_crash_in_the_middle_of_an_answer_is_told_with_its_last_words(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("play:crash").unwrap();
    let reason = heard.ended().expect("a crash has a reason");
    assert!(reason.contains("exit code 3") && reason.contains("something broke"), "{reason}");
    assert!(!heard.all().iter().any(|event| matches!(event, Event::TurnEnded { .. })));
    gone(session.pid());
}

fn output_that_is_not_the_stream_is_told_once_and_skipped(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("play:garbage").unwrap();
    assert_eq!(heard.turn_ended(), (true, None));
    assert!(heard.said("Still here."));
    let notes = heard
        .all()
        .into_iter()
        .filter(|event| matches!(event, Event::Note { text } if text.contains("not its stream")))
        .count();
    assert_eq!(notes, 1);
    let pid = session.pid();
    drop(session);
    gone(pid);
}

fn a_stopped_conversation_is_resumed(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("play:conversation").unwrap();
    heard.turn_ended();
    let id = session.resume_id().expect("an id to resume by");
    let first = session.pid();
    session.stop();
    gone(first);

    let (mut again, heard) = stage.start(Some(id.clone()));
    again.send("And now the bridge. play:conversation").unwrap();
    heard.turn_ended();
    let Event::Started { session: resumed, .. } =
        heard.wait("the start", |event| matches!(event, Event::Started { .. }))
    else {
        unreachable!()
    };
    assert_eq!(resumed, id);
    if kind == Kind::Claude {
        let started = stage.started(again.pid());
        assert!(
            started["args"]
                .as_array()
                .unwrap()
                .iter()
                .any(|arg| arg.as_str() == Some(&format!("--resume={id}")))
        );
    }
    let pid = again.pid();
    drop(again);
    gone(pid);
}

fn another_tool_server_stops_the_agent(kind: Kind) {
    let stage = stage(kind, json!({"extra_server": "figma"}));
    let (mut session, heard) = stage.start(None);
    session.send("play:hang").unwrap();
    let reason = heard.ended().expect("a reason");
    assert!(reason.contains("`figma`") && reason.contains("bridge alone"), "{reason}");
    gone(session.pid());
}

fn dropping_a_session_ends_the_agent(kind: Kind) {
    let stage = stage(kind, json!({}));
    let (mut session, heard) = stage.start(None);
    session.send("play:hang").unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let pid = session.pid();
    assert!(alive(pid));
    drop(session);
    gone(pid);
    assert_eq!(heard.ended(), None);
}

macro_rules! for_both {
    ($($name:ident),* $(,)?) => {
        mod claude_code {
            $( #[test] fn $name() { super::$name(super::Kind::Claude) } )*
        }
        mod codex {
            $( #[test] fn $name() { super::$name(super::Kind::Codex) } )*
        }
    };
}

for_both!(
    found_with_a_known_version,
    not_installed,
    an_unknown_version_is_refused_with_what_was_found_and_what_is_known,
    a_command_line_without_what_the_studio_needs_is_refused,
    signed_in_is_asked_of_the_agent,
    a_conversation_in_the_project_with_the_bridge_alone,
    a_tool_call_through_the_bridge,
    a_request_for_permission_waits_for_the_producer_and_is_allowed,
    a_request_for_permission_refused,
    an_edit_allowed_is_a_change_to_the_file,
    a_request_taken_back_is_withdrawn,
    an_error_is_told_in_words,
    a_slow_answer_is_stopped_at_once,
    a_crash_in_the_middle_of_an_answer_is_told_with_its_last_words,
    output_that_is_not_the_stream_is_told_once_and_skipped,
    a_stopped_conversation_is_resumed,
    another_tool_server_stops_the_agent,
    dropping_a_session_ends_the_agent,
);

#[test]
fn codex_without_its_app_server_is_refused() {
    let stage = stage(Kind::Codex, json!({"no_app_server": true}));
    let reason = reason_of(stage.adapter().find());
    assert!(reason.contains("codex app-server --help"), "{reason}");
}
