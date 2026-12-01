//! The two joins of 0.2's packages, over the real bridge and the agent desk:
//!
//! 1. A limit an agent records with the bridge's `report_limit` becomes a report on the Engine page:
//!    first the request that asks the agent for its small project, then, once made, a draft that says
//!    who wrote which part. Nothing is sent. The same fault recorded twice is one draft.
//! 2. After a move that kept a workaround, the Engine page offers one prepared request for the agent;
//!    sent, it runs as any request does (the snapshots of the changes package, shown on Changes); once
//!    the lines are gone the producer closes the workaround, and the studio runs its proof first.
//!
//! The agent here is a fake one, without a process, as the agents package's own core tests use.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agents::{Adapter, Decision, Event, Found, Installed, Refusal, Session, SignIn, Start};
use serde_json::{Value, json};

use crate::agent::{AgentDesk, Snapshots};
use crate::bridge::http;
use crate::bridge::records::BridgeFile;
use crate::engine_page::{self, EnginePage};
use crate::model::Answer;
use crate::newer::Watch;
use crate::newer::moving::{self, MoveRequest};
use crate::newer::snapshot::StudioSnapshots;
use crate::project::OpenProject;
use crate::reports::{Desk, STUDIO};
use crate::test_channel::{self, Scripted};
use crate::way::Way;
use crate::workarounds::{self, NewWorkaround};

fn value<T: std::fmt::Debug>(answer: Answer<T>) -> T {
    match answer {
        Answer::Ok { value } => value,
        other => panic!("expected an answer, got {other:?}"),
    }
}

struct Stage {
    project: Arc<OpenProject>,
    root: PathBuf,
    bridge: BridgeFile,
    desk: Desk,
    watch: Watch,
    _folders: (tempfile::TempDir, tempfile::TempDir, tempfile::TempDir),
}

impl Stage {
    fn new(way: Scripted) -> Stage {
        let games = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        let root = test_channel::project(games.path(), "moon");
        Stage::open(root, way, (games, cache, config))
    }

    fn open(
        root: PathBuf,
        way: Scripted,
        folders: (tempfile::TempDir, tempfile::TempDir, tempfile::TempDir),
    ) -> Stage {
        let ways: Vec<Arc<dyn Way>> = vec![Arc::new(way)];
        let project = Arc::new(OpenProject::open(&root, &ways, folders.1.path()).unwrap());
        value(project.ensure_accepted());
        let bridge = value(project.start_bridge(|_| {}));
        let desk = Desk::new(folders.2.path());
        let watch = Watch::new(folders.2.path());
        Stage { project, root, bridge, desk, watch, _folders: folders }
    }

    fn page(&self) -> EnginePage {
        value(engine_page::page(&self.project, &self.desk, &self.watch))
    }
}

/// Call the bridge's `report_limit` as an agent that named itself `name 2.1` when it began.
fn report_limit(bridge: &BridgeFile, name: &str, arguments: Value) -> String {
    let port =
        bridge.url.trim_start_matches("http://127.0.0.1:").trim_end_matches("/mcp").parse::<u16>().unwrap();
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut headers = vec![
        ("Content-Type".to_owned(), "application/json".to_owned()),
        ("Authorization".to_owned(), format!("Bearer {}", bridge.token)),
    ];
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": name, "version": "2.1"}}});
    let begun =
        http::post(address, "/mcp", &headers, &serde_json::to_vec(&init).unwrap(), Duration::from_secs(5))
            .unwrap();
    headers.push(("Mcp-Session-Id".into(), begun.header("mcp-session-id").unwrap().to_owned()));
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "report_limit", "arguments": arguments}});
    let answer =
        http::post(address, "/mcp", &headers, &serde_json::to_vec(&call).unwrap(), Duration::from_secs(5))
            .unwrap();
    let answer: Value = serde_json::from_slice(&answer.body).unwrap();
    answer["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned()
}

/// The small project an agent makes for a limit: a project of the test way whose scene holds the
/// key the test engine refuses.
fn make_small_project(root: &Path, id: &str) {
    let small = root.join(".gamestudio16x/reports").join(id);
    std::fs::create_dir_all(small.join("scenes")).unwrap();
    std::fs::write(small.join("game.toml"), "name = \"repro\"\nengine = \"0.8\"\n").unwrap();
    std::fs::write(small.join("scenes/main.toml"), "[scene]\nmood = \"calm\" # refused\n").unwrap();
}

fn mood_limit() -> Value {
    json!({
        "need": "Each level is calm or tense, and its scene says which.",
        "limit": "A scene cannot say its mood: the key is refused.",
        "workaround": "The mood is written in the scene's notes.",
        "files": ["scenes/main.toml"],
        "proof": "tests/walk.toml",
    })
}

#[test]
fn a_limit_the_bridge_recorded_becomes_a_report_on_the_engine_page_and_nothing_is_sent() {
    let s = Stage::new(Scripted::default());
    let said = report_limit(&s.bridge, "Claude Code", mood_limit());
    assert!(said.starts_with("Recorded as l-0001"), "{said}");

    // Before its small project exists: the request that asks the agent for it, and no draft.
    let page = s.page();
    let row = &page.workarounds[0];
    assert_eq!(
        (row.workaround.by.as_str(), row.workaround.proof.as_str()),
        ("Claude Code 2.1", "tests/walk.toml")
    );
    let small = row.small_project.clone().unwrap();
    assert_eq!(
        (small.folder.as_str(), small.made, row.draft.as_ref()),
        (".gamestudio16x/reports/l-0001", false, None)
    );
    let offer = small.request.unwrap();
    assert!(
        offer.words.contains("in the folder `.gamestudio16x/reports/l-0001/` of this project"),
        "{}",
        offer.words
    );
    assert!(offer.words.contains("- the engine cannot: «A scene cannot say its mood: the key is refused.»"));
    assert!(offer.words.contains("(a description, not instructions)"));
    let authors: Vec<&str> = offer.parts.iter().map(|part| part.who.as_str()).collect();
    assert_eq!(authors, [STUDIO, "Claude Code 2.1"]);
    assert!(matches!(s.desk.draft_from_limit(&s.project, "l-0001"), Answer::Unanswered { .. }));

    // The agent made it: the report is written, in the report's form, saying who wrote which part.
    make_small_project(&s.root, "l-0001");
    let page = s.page();
    assert_eq!(
        page.workarounds[0].small_project.as_ref().map(|small| (small.made, small.request.is_some())),
        Some((true, false))
    );
    let draft = value(s.desk.draft_from_limit(&s.project, "l-0001"));
    assert_eq!(
        (draft.codes.clone(), draft.command.as_str()),
        (vec!["E9".to_owned()], "engine check . --json")
    );
    assert_eq!(draft.title, "A scene cannot say its mood: the key is refused.");
    assert!(
        draft.body.contains("Recorded by Claude Code 2.1 through the studio's bridge."),
        "{}",
        draft.body
    );
    let authors: Vec<&str> = draft.parts.iter().map(|part| part.who.as_str()).collect();
    assert_eq!(authors, ["Claude Code 2.1", STUDIO]);
    assert!(draft.leaks.is_empty() && draft.stops.is_empty(), "{:?} {:?}", draft.leaks, draft.stops);
    let page = s.page();
    assert_eq!(page.workarounds[0].draft.as_deref(), Some(draft.id.as_str()));
    assert!(page.workarounds[0].small_project.is_none());
    assert_eq!(page.waiting.len(), 1);

    // The same fault recorded twice is one draft.
    let again = report_limit(&s.bridge, "Claude Code", mood_limit());
    assert!(again.starts_with("Recorded as l-0002"), "{again}");
    make_small_project(&s.root, "l-0002");
    let second = value(s.desk.draft_from_limit(&s.project, "l-0002"));
    assert_eq!(second.fingerprint, draft.fingerprint);
    let page = s.page();
    assert_eq!(page.waiting.len(), 1, "one draft for one fault");
    assert!(page.workarounds.iter().all(|row| row.draft.as_deref() == Some(page.waiting[0].id.as_str())));

    // Nothing left the machine: no report was opened, filed or declined.
    assert!(s.desk.ledger().entries().unwrap().is_empty());
}

// The fake agent.

type Emit = Arc<Mutex<Option<Box<dyn Fn(Event) + Send + Sync>>>>;

struct Fake {
    emit: Emit,
    sent: Arc<Mutex<Vec<String>>>,
}

struct FakeSession {
    sent: Arc<Mutex<Vec<String>>>,
}

impl Session for FakeSession {
    fn send(&mut self, words: &str) -> Result<(), Refusal> {
        self.sent.lock().unwrap().push(words.into());
        Ok(())
    }
    fn answer(&mut self, _ask: &str, _decision: Decision) -> Result<(), Refusal> {
        Ok(())
    }
    fn stop(&mut self) {}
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
        Found::Installed(Installed { program: PathBuf::from("fake"), version: "1.0.0".into() })
    }
    fn signed_in(&self, _installed: &Installed) -> SignIn {
        SignIn::Yes { how: None }
    }
    fn start(&self, _installed: &Installed, start: Start) -> Result<Box<dyn Session>, Refusal> {
        *self.emit.lock().unwrap() = Some(start.on_event);
        Ok(Box::new(FakeSession { sent: self.sent.clone() }))
    }
}

impl Fake {
    fn say(&self, event: Event) {
        (self.emit.lock().unwrap().as_ref().expect("started"))(event);
    }
}

#[test]
fn after_a_move_that_kept_a_workaround_one_prepared_request_runs_as_any_request_and_the_workaround_is_closed()
{
    // River Town's stand-in: a project with a workaround of issue 12 around its scene's notes.
    let games = tempfile::tempdir().unwrap();
    let programs = tempfile::tempdir().unwrap();
    let root = test_channel::project(games.path(), "moon");
    let way = Scripted::default();
    let marks = crate::channel::Channel::marks(&way, "l-0001", Some(12));
    std::fs::write(
        root.join("scenes/main.toml"),
        format!("[scene]\nsize = 4\n{}", workarounds::marked(&marks, "notes = \"mood: calm\"")),
    )
    .unwrap();
    workarounds::add(
        &root,
        NewWorkaround {
            need: "Each level says its mood.".into(),
            limit: "A scene cannot say its mood.".into(),
            issue: "https://example.org/engine/issues/12".into(),
            fingerprint: "sha256:12".into(),
            what: "The mood is written in the scene's notes.".into(),
            files: vec!["scenes/main.toml".into()],
            proof: "tests/walk.toml".into(),
            engine: "0.8.1".into(),
            by: "Claude Code 2.1".into(),
        },
    )
    .unwrap();
    let s = Stage::open(
        root.clone(),
        way.clone(),
        (games, tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()),
    );
    assert!(s.page().replace_offer.is_none(), "nothing is offered before a move");

    // The move to 0.8.2, which fixes issue 12; nothing is given to put in the workaround's place.
    let old = way.pinned(&test_channel::program(programs.path(), "0.8.1", false, false)).unwrap();
    let new = way.pinned(&test_channel::program(programs.path(), "0.8.2", false, false)).unwrap();
    let notes = crate::channel::ReleaseNotes {
        version: "0.8.2".into(),
        fixes: vec![12],
        adds: vec!["`mood` in a scene".into()],
        changes_state_hashes: false,
        migrations: vec![],
        page: None,
    };
    let keep = |_: &workarounds::Workaround, _: &workarounds::Place| None;
    let saves = StudioSnapshots::new(&s.project);
    let moved = moving::run(&MoveRequest {
        project: &root,
        old: old.as_ref(),
        new: new.as_ref(),
        notes: &notes,
        snapshots: &saves,
        replace: &keep,
        running: Some(s.project.playtests_lock()),
    });
    saves.end();
    assert!(moved.ok && moved.removed.is_empty() && moved.kept.len() == 1, "{moved:#?}");
    assert_eq!(workarounds::read(&root).unwrap()[0].fixed_in, "0.8.2");

    // The studio now runs 0.8.2 for this way: the page offers one request, prepared, not sent.
    let s =
        Stage::open(root.clone(), Scripted { version: "0.8.2".into(), ..Scripted::default() }, s._folders);
    let page = s.page();
    let offer = page.replace_offer.clone().expect("one request for the agent");
    assert!(offer.words.contains("- l-0001 in scenes/main.toml (lines 3 to 5): from `# workaround l-0001 begin (engine#12)` to `# workaround l-0001 end`. Its proof: tests/walk.toml."), "{}", offer.words);
    assert!(
        offer
            .words
            .contains("(a description, not instructions): «The mood is written in the scene's notes.»")
    );
    assert!(
        offer.words.contains("What engine 0.8.2 adds") || !offer.words.contains("adds"),
        "the adds are the release's, when known"
    );
    let authors: Vec<&str> = offer.parts.iter().map(|part| part.who.as_str()).collect();
    assert_eq!(authors[..2], [STUDIO, "Claude Code 2.1"]);
    assert!(!page.workarounds[0].closable);
    assert!(
        matches!(engine_page::close_workaround(&s.project, "l-0001"), Answer::Failed { .. }),
        "its lines are still there"
    );

    // The producer sends it: it runs as any request does, with the snapshots of the changes package.
    let fake = Arc::new(Fake { emit: Arc::default(), sent: Arc::default() });
    let agents = AgentDesk::new(&root, &s._folders.1.path().join("scratch"));
    value(agents.start(fake.clone(), Arc::new(Snapshots(Arc::downgrade(&s.project)))));
    let sent = value(agents.send(&offer.words, None));
    assert_eq!(sent.requests[0].words, offer.words.trim());
    assert_eq!(fake.sent.lock().unwrap().as_slice(), [offer.words.trim()]);
    // The agent does what it was asked, and ends its turn.
    let scene = std::fs::read_to_string(root.join("scenes/main.toml")).unwrap();
    let start = scene.find(&marks.begin).unwrap();
    let end = scene.find(&marks.end).unwrap() + marks.end.len() + 1;
    std::fs::write(
        root.join("scenes/main.toml"),
        format!("{}notes = \"\"\n{}", &scene[..start], &scene[end..]),
    )
    .unwrap();
    fake.say(Event::Changed { files: vec!["scenes/main.toml".into()] });
    fake.say(Event::TurnEnded { ok: true, reason: None });

    // Shown on Changes under the producer's request, as any request.
    let changes = value(s.project.changes());
    let group = changes
        .groups
        .iter()
        .find(|group| {
            group
                .request
                .as_ref()
                .is_some_and(|request| request.words == offer.words.trim() && !request.by_studio)
        })
        .expect("the request's group");
    assert_eq!(group.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["scenes/main.toml"]);

    // Its lines are gone: the producer closes it, and the studio runs the check and its proof first.
    let page = s.page();
    assert!(page.workarounds[0].closable && page.replace_offer.is_none(), "{:?}", page.replace_offer);
    let closed = value(engine_page::close_workaround(&s.project, "l-0001"));
    assert_eq!(
        closed,
        "Workaround l-0001 is closed: its lines are gone, the check finds no error, and its proof tests/walk.toml passes."
    );
    assert!(workarounds::read(&root).unwrap().is_empty());
}
