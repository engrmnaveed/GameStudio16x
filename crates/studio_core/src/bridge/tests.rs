//! The bridge over real sockets, with the core's test way. The engine's own tools are tested
//! against a real engine in `crates/ways/tests/bridge.rs`.

use std::io::Cursor;
use std::net::SocketAddr;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

use super::records::{BridgeCall, BridgeFile, LookingAt};
use super::*;
use crate::model::{Diagnostic, Moment, Severity};
use crate::project::OpenProject;
use crate::testing::Plain;

struct Open {
    _folders: (tempfile::TempDir, tempfile::TempDir),
    project: OpenProject,
    file: BridgeFile,
    heard: mpsc::Receiver<BridgeCall>,
}

fn open() -> Open {
    let games = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let root = games.path().join("tiny");
    std::fs::create_dir_all(root.join("scenes")).unwrap();
    std::fs::write(root.join("game.txt"), "Tiny").unwrap();
    std::fs::write(root.join("scenes/main.toml"), "[scene]\n").unwrap();
    std::fs::write(games.path().join("secret.txt"), "outside").unwrap();
    let ways: Vec<Arc<dyn Way>> = vec![Arc::new(Plain::default())];
    let project = OpenProject::open(&root, &ways, cache.path()).unwrap();
    let (send, heard) = mpsc::channel();
    let send = Mutex::new(send);
    let file = project.start_bridge(move |call| drop(send.lock().unwrap().send(call))).value().unwrap();
    Open { _folders: (games, cache), project, file, heard }
}

fn address(file: &BridgeFile) -> SocketAddr {
    let port =
        file.url.trim_start_matches("http://127.0.0.1:").trim_end_matches("/mcp").parse::<u16>().unwrap();
    SocketAddr::from(([127, 0, 0, 1], port))
}

/// Post a message as an MCP client of the older era does, with these headers on top.
fn post_with(file: &BridgeFile, body: &Value, headers: &[(&str, &str)]) -> (u16, Value) {
    let mut all: Vec<(String, String)> = vec![("Content-Type".into(), "application/json".into())];
    all.extend(headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())));
    let response =
        http::post(address(file), "/mcp", &all, &serde_json::to_vec(body).unwrap(), Duration::from_secs(10))
            .unwrap();
    (response.status, serde_json::from_slice(&response.body).unwrap_or(Value::Null))
}

fn post(file: &BridgeFile, body: &Value) -> (u16, Value) {
    let token = format!("Bearer {}", file.token);
    post_with(file, body, &[("Authorization", &token)])
}

fn call(file: &BridgeFile, tool: &str, arguments: Value) -> Value {
    let (status, json) = post(
        file,
        &json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}}),
    );
    assert_eq!(status, 200, "{json}");
    json
}

fn text_of(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("no text in {answer}"))
}

#[test]
fn the_file_says_where_the_bridge_is_and_goes_when_it_stops() {
    let open = open();
    let path = open.project.root().join(".gamestudio16x/bridge.json");
    let written: BridgeFile = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written, open.file);
    assert_eq!((written.format, written.studio.as_str()), (1, "GameStudio16x"));
    assert!(written.url.starts_with("http://127.0.0.1:") && written.url.ends_with("/mcp"), "{}", written.url);
    assert_eq!(written.token.len(), 64);
    assert_eq!(written.pid, std::process::id());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let ignore = std::fs::read_to_string(open.project.root().join(".gamestudio16x/.gitignore")).unwrap();
    assert_eq!(ignore, "bridge.json\n");
    // Only the studio's folder was written, and nothing is left beside the file.
    let mut names: Vec<String> = std::fs::read_dir(open.project.root().join(".gamestudio16x"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, [".gitignore", "bridge.json", "project.toml"]);

    // Started again: a new port and token, the same file, the line not written twice.
    let again = open.project.start_bridge(|_| {}).value().unwrap();
    assert_ne!(again.token, open.file.token);
    assert_eq!(
        std::fs::read_to_string(open.project.root().join(".gamestudio16x/.gitignore")).unwrap(),
        "bridge.json\n"
    );
    assert!(
        std::net::TcpStream::connect_timeout(&address(&open.file), Duration::from_millis(500)).is_err(),
        "the old bridge is gone"
    );
    let root = open.project.root().to_path_buf();
    open.project.close();
    assert!(!path.exists(), "the file is removed when the project closes");
    assert!(std::net::TcpStream::connect_timeout(&address(&again), Duration::from_millis(500)).is_err());
    assert!(root.join(".gamestudio16x/project.toml").exists());
}

#[test]
fn a_newer_studios_file_is_left_alone() {
    let open = open();
    let path = open.project.root().join(".gamestudio16x/bridge.json");
    let mut other = open.file.clone();
    other.token = "another studio".into();
    std::fs::write(&path, serde_json::to_string(&other).unwrap()).unwrap();
    open.project.close();
    assert!(path.exists());
}

#[test]
fn the_token_is_required_and_a_wrong_one_is_refused() {
    let open = open();
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    let (status, json) = post_with(&open.file, &ping, &[]);
    assert_eq!(status, 401);
    assert_eq!(
        json["error"]["message"],
        "The bridge needs the token in the project's .gamestudio16x/bridge.json."
    );
    let wrong = format!("Bearer {}", "0".repeat(64));
    assert_eq!(post_with(&open.file, &ping, &[("Authorization", &wrong)]).0, 401);
    let bare = open.file.token.clone();
    assert_eq!(post_with(&open.file, &ping, &[("Authorization", &bare)]).0, 401);
    assert_eq!(post(&open.file, &ping), (200, json!({"jsonrpc": "2.0", "id": 1, "result": {}})));
}

#[test]
fn only_this_machine_and_only_the_protocol_are_answered() {
    let open = open();
    let token = format!("Bearer {}", open.file.token);
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    // A page in a browser, or a name that was made to point here.
    let (status, json) =
        post_with(&open.file, &ping, &[("Authorization", &token), ("Origin", "https://evil.example")]);
    assert_eq!(
        (status, json["error"]["message"].as_str()),
        (403, Some("The bridge does not answer web pages."))
    );
    let local = format!("http://localhost:{}", address(&open.file).port());
    assert_eq!(post_with(&open.file, &ping, &[("Authorization", &token), ("Origin", &local)]).0, 200);

    let send = |head: String| {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(address(&open.file)).unwrap();
        stream.write_all(head.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer.split(' ').nth(1).unwrap_or("").to_owned()
    };
    let port = address(&open.file).port();
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let request = |method: &str, path: &str, host: &str, kind: &str| {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {token}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
    };
    let here = format!("127.0.0.1:{port}");
    assert_eq!(send(request("POST", "/mcp", &here, "application/json")), "200");
    assert_eq!(send(request("POST", "/mcp", "evil.example", "application/json")), "403");
    assert_eq!(send(request("POST", "/other", &here, "application/json")), "404");
    assert_eq!(send(request("GET", "/mcp", &here, "application/json")), "405");
    assert_eq!(send(request("DELETE", "/mcp", &here, "application/json")), "405");
    assert_eq!(send(request("POST", "/mcp", &here, "text/plain")), "415");
    assert_eq!(
        send(format!("POST /mcp HTTP/1.1\r\nHost: {here}\r\nContent-Length: 99999999\r\n\r\n")),
        "413"
    );
    assert_eq!(send("nonsense\r\n\r\n".into()), "400");

    // The bridge listens on 127.0.0.1 only: from this machine's address on a network, nothing.
    let outward = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| socket.connect("192.0.2.1:9").map(|()| socket))
        .and_then(|socket| socket.local_addr())
        .map(|address| address.ip())
        .ok()
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified());
    match outward {
        Some(ip) => {
            let there = SocketAddr::new(ip, port);
            assert!(
                std::net::TcpStream::connect_timeout(&there, Duration::from_millis(500)).is_err(),
                "{there}"
            );
        }
        None => eprintln!("skipped: this machine has no network address to try the bridge from"),
    }
}

/// A caller refused before its request was read still reads the refusal, not a reset: the
/// bridge reads what is left before it closes. A client that sends its whole request and only
/// then reads, as the pass-through does, is the strictest.
///
/// The test waits on the bridge's own count of the calls it serves, never on time: a refused
/// caller's thread counts until that caller closes, which a busy system can schedule after the
/// caller has its answer.
#[test]
fn a_refused_caller_reads_the_refusal_not_a_reset() {
    let (folder, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let setup = Setup {
        root: folder.path().canonicalize().unwrap(),
        way: Arc::new(Plain::default()),
        cache: cache.path().to_path_buf(),
        testing: Arc::default(),
    };
    let bridge = Bridge::start(setup, |_| {}).unwrap();
    let file = bridge.file().clone();
    let serving = || bridge.shared.serving.load(Ordering::SeqCst);
    let settled = |count: usize, what: &str| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while serving() != count {
            assert!(Instant::now() < deadline, "{what}: the bridge serves {} calls, not {count}", serving());
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let headers: Vec<(String, String)> = vec![
        ("Authorization".into(), format!("Bearer {}", file.token)),
        ("Content-Type".into(), "application/json".into()),
    ];
    let send = |body: &[u8]| http::post(address(&file), "/mcp", &headers, body, Duration::from_secs(10));
    let words = |response: &http::Response| {
        serde_json::from_slice::<Value>(&response.body).unwrap()["error"]["message"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    };
    let large = vec![b' '; 2 * http::BODY_LIMIT];
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});

    // Too large: the body is never read, but the caller hears why.
    for _ in 0..5 {
        let response = send(&large).expect("a caller with too large a body reads the refusal");
        assert_eq!(
            (response.status, words(&response).as_str()),
            (413, "The request is larger than the bridge reads.")
        );
    }

    // Busy: every connection the bridge serves at once is taken by a caller that sends nothing.
    settled(0, "the refused callers have closed");
    let quiet: Vec<std::net::TcpStream> =
        (0..CONNECTIONS).map(|_| std::net::TcpStream::connect(address(&file)).unwrap()).collect();
    settled(CONNECTIONS, "every quiet caller is served");
    for _ in 0..5 {
        let response = send(&large).expect("a caller the bridge is too busy for reads the refusal");
        assert_eq!(
            (response.status, words(&response).as_str()),
            (503, "The bridge is serving as many calls as it can; try again.")
        );
        assert_eq!(send(&serde_json::to_vec(&ping).unwrap()).expect("a small call too").status, 503);
    }
    assert_eq!(serving(), CONNECTIONS, "a refusal for being busy takes no connection");
    drop(quiet);
    settled(0, "the quiet callers have closed");
    assert_eq!(post(&file, &ping).0, 200, "the bridge serves again");
}

/// Stopping the bridge never waits forever for its thread that accepts connections. That thread
/// waits in `accept` until a connection wakes it. When that connection cannot be made, as on a
/// machine with no local port free, stopping gives up at its limit, and the thread left behind
/// ends with the next connection, answering it nothing.
#[test]
fn stopping_never_waits_forever_for_the_thread_that_accepts() {
    use std::io::Read;
    let (folder, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let setup = Setup {
        root: folder.path().canonicalize().unwrap(),
        way: Arc::new(Plain::default()),
        cache: cache.path().to_path_buf(),
        testing: Arc::default(),
    };
    let mut bridge = Bridge::start(setup, |_| {}).unwrap();
    let here = address(bridge.file());
    let accepting = bridge.accepting.take().unwrap();
    bridge.stopping.store(true, Ordering::SeqCst);

    // A wake that cannot be made: where nothing listens, a connection fails at once.
    let nowhere = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap();
    let (said, heard) = mpsc::channel();
    let began = Instant::now();
    let waiting = std::thread::spawn(move || {
        let _ = said.send(stop_accepting(&accepting, nowhere, Duration::from_millis(300)));
        accepting
    });
    let ended = heard
        .recv_timeout(Duration::from_secs(5))
        .expect("stopping gives up at its limit rather than waiting forever");
    assert!(!ended, "nothing woke the thread, so it still waits");
    assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    let accepting = waiting.join().unwrap();
    assert!(!accepting.is_finished());

    // The thread left behind ends with the next connection and answers it nothing.
    let mut late = std::net::TcpStream::connect(here).unwrap();
    late.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut answer = Vec::new();
    let _ = late.read_to_end(&mut answer);
    assert_eq!(String::from_utf8_lossy(&answer), "");
    assert!(stop_accepting(&accepting, here, Duration::from_secs(5)), "the thread ended");
    accepting.join().unwrap();
    assert!(std::net::TcpStream::connect_timeout(&here, Duration::from_millis(500)).is_err());
}

#[test]
fn the_way_tools_come_first_then_the_studios_own_two() {
    let open = open();
    let (status, json) = post(&open.file, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(status, 200);
    let tools = json["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["echo", "draw", "refuse", "looking_at", "report_limit"]);
    assert!(tools.len() <= MOST_TOOLS);
    assert_eq!(tools[0]["annotations"]["readOnlyHint"], true);
    assert!(tools[1].get("annotations").is_none());
    assert_eq!(tools[3]["description"], looking_at_tool().description);
    assert_eq!(tools[4]["inputSchema"]["required"], json!(["need", "limit"]));
}

#[test]
fn a_tool_returns_the_engines_json_and_its_pictures() {
    let open = open();
    let answer = call(&open.file, "echo", json!({"text": "hello  world", "count": 3}));
    assert_eq!(answer["result"]["isError"], false);
    assert_eq!(
        text_of(&answer),
        // The order the way printed (its JSON sorts keys), the spaces inside strings kept.
        r#"{"command":"echo","format":2,"input":{"count":3,"text":"hello  world"},"ok":true,"project":"tiny"}"#
    );
    let drawn = call(&open.file, "draw", json!({}));
    let picture = &drawn["result"]["content"][1];
    assert_eq!((picture["type"].as_str(), picture["mimeType"].as_str()), (Some("image"), Some("image/png")));
    assert_eq!(text::unbase64(picture["data"].as_str().unwrap()).unwrap(), b"\x89PNG plain");
    let refused = call(&open.file, "refuse", json!({}));
    assert_eq!(refused["result"]["isError"], true);

    let calls = open.project.bridge_calls();
    assert_eq!(calls.len(), 3);
    assert_eq!((calls[0].id, calls[0].tool.as_str(), calls[0].worked), (1, "echo", true));
    assert_eq!(calls[0].input, json!({"text": "hello  world", "count": 3}));
    assert_eq!(calls[0].engine_ms, Some(0.5));
    assert_eq!(calls[1].pictures[0].path, "bridge/draw-1.png");
    assert_eq!(open.project.image(&calls[1].pictures[0]).value().unwrap(), b"\x89PNG plain");
    assert!(!calls[2].worked);
    let heard: Vec<BridgeCall> = open.heard.try_iter().collect();
    assert_eq!(heard, calls);
    // The picture is in the studio's cache, never in the project.
    assert!(!open.project.root().join("draw-1.png").exists());
}

#[test]
fn hostile_inputs_are_refused_in_words() {
    let open = open();
    let cases = [
        ("echo", json!({"out": "/etc/passwd"}), "`out` is not an input of `echo`. It takes: count, text."),
        ("echo", json!({"text": "--write-everything"}), "`--write-everything` starts with `-`."),
        ("echo", json!({"count": "3; rm -rf"}), "`count` must be a whole number, 0 or more."),
        (
            "echo",
            json!({"text": "x".repeat(5000)}),
            "`text` is 5000 characters; the studio takes up to 1024.",
        ),
        (
            "report_limit",
            json!({"need": "a", "limit": "b", "files": ["../secret.txt"]}),
            "`../secret.txt` may not hold `..`.",
        ),
        ("report_limit", json!({"need": "a"}), "`report_limit` needs `limit`."),
        ("looking_at", json!({"x": 1}), "`x` is not an input of `looking_at`. It takes no input."),
    ];
    for (tool, arguments, words) in cases {
        let answer = call(&open.file, tool, arguments);
        assert_eq!(answer["result"]["isError"], true, "{answer}");
        assert_eq!(text_of(&answer), words);
    }
    let big: Vec<String> = (0..60).map(|_| "y".repeat(1000)).collect();
    let answer = call(&open.file, "report_limit", json!({"need": "a", "limit": "b", "files": big}));
    assert!(text_of(&answer).starts_with("The input is "), "{answer}");
    let (_, unknown) = post(
        &open.file,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "shell"}}),
    );
    assert_eq!(unknown["error"]["code"], -32602);
    assert!(unknown["error"]["message"].as_str().unwrap().starts_with("Unknown tool: shell."));
    let calls = open.project.bridge_calls();
    assert_eq!(calls.len(), 8, "every call is kept, refused or not; an unknown tool is not a call");
    assert!(calls.iter().all(|call| !call.worked && call.message.is_some()));
    assert!(!open.project.root().join(".gamestudio16x/limits.toml").exists());
}

#[test]
fn looking_at_tells_what_the_screens_said() {
    let open = open();
    let answer: Value = serde_json::from_str(text_of(&call(&open.file, "looking_at", json!({})))).unwrap();
    assert_eq!(answer["project"]["name"], "Tiny");
    assert_eq!(answer["project"]["way"], "plain");
    assert_eq!(answer["project"]["folder"], open.project.root().to_string_lossy().as_ref());
    assert_eq!(answer["area"], Value::Null);
    let problem = Diagnostic {
        code: "E0201".into(),
        severity: Severity::Error,
        message: "unknown prefab `hause`".into(),
        file: Some("scenes/main.toml".into()),
        line: Some(41),
        column: Some(10),
        hint: None,
        notes: vec![],
    };
    open.project.look(LookingAt {
        area: Some("world".into()),
        problem: Some(problem),
        playtest: Some("tests/hamlet.toml".into()),
        moment: Some(Moment { playtest: Some("tests/hamlet.toml".into()), scene: None, frame: Some(71) }),
        entity: Some("17".into()),
    });
    let answer: Value = serde_json::from_str(text_of(&call(&open.file, "looking_at", json!({})))).unwrap();
    assert_eq!(answer["area"], "world");
    assert_eq!(answer["problem"]["code"], "E0201");
    assert_eq!(answer["moment"], json!({"playtest": "tests/hamlet.toml", "scene": null, "frame": 71}));
    assert_eq!(answer["entity"], "17");
}

#[test]
fn a_reported_limit_is_kept_for_the_producer() {
    let open = open();
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "agent", "version": "2"}}});
    let token = format!("Bearer {}", open.file.token);
    let mut all = vec![
        ("Content-Type".to_owned(), "application/json".to_owned()),
        ("Authorization".to_owned(), token.clone()),
    ];
    let response = http::post(
        address(&open.file),
        "/mcp",
        &all,
        &serde_json::to_vec(&init).unwrap(),
        Duration::from_secs(5),
    )
    .unwrap();
    let session = response.header("mcp-session-id").unwrap().to_owned();
    all.push(("Mcp-Session-Id".into(), session));
    let report = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "report_limit", "arguments": {
        "need": "A button for every tool but the chosen one.", "limit": "A `when` cannot say 'not equal'.",
        "workaround": " One connection per other tool. ", "files": ["./scenes/main.toml"]}}});
    let response = http::post(
        address(&open.file),
        "/mcp",
        &all,
        &serde_json::to_vec(&report).unwrap(),
        Duration::from_secs(5),
    )
    .unwrap();
    let answer: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(
        text_of(&answer),
        "Recorded as l-0001 in .gamestudio16x/limits.toml for the producer to read. Nothing was sent."
    );
    let kept = limits(open.project.root()).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (kept[0].id.as_str(), kept[0].by.as_str(), kept[0].engine.as_str()),
        ("l-0001", "agent 2", "1.2.3")
    );
    assert_eq!(kept[0].workaround, "One connection per other tool.");
    assert_eq!(kept[0].files, ["scenes/main.toml"]);
    assert_eq!(open.project.bridge_calls()[0].by.as_deref(), Some("agent 2"));
    let second = call(&open.file, "report_limit", json!({"need": "x", "limit": "y"}));
    assert!(text_of(&second).starts_with("Recorded as l-0002"));
    assert_eq!(limits(open.project.root()).unwrap()[1].by, "");
}

#[test]
fn an_agents_run_that_writes_and_the_studios_own_runs_take_turns() {
    use std::sync::atomic::Ordering;
    use std::time::Instant;
    let games = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let root = games.path().join("tiny");
    std::fs::create_dir_all(root.join("scenes")).unwrap();
    std::fs::write(root.join("game.txt"), "Tiny").unwrap();
    std::fs::write(root.join("scenes/main.toml"), "[scene]\n").unwrap();
    let plain = Arc::new(Plain::default());
    let ways: Vec<Arc<dyn Way>> = vec![plain.clone()];
    let project = Arc::new(OpenProject::open(&root, &ways, cache.path()).unwrap());
    let file = project.start_bridge(|_| {}).value().unwrap();
    plain.slow.store(true, Ordering::SeqCst);
    let started = |runs: usize| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while plain.runs.load(Ordering::SeqCst) < runs || plain.running.load(Ordering::SeqCst) == 0 {
            assert!(Instant::now() < deadline, "the run did not start");
            std::thread::sleep(Duration::from_millis(1));
        }
    };

    // The agent's `draw` (a tool that writes) first; a snapshot asked for while it runs waits.
    let agent = {
        let file = file.clone();
        std::thread::spawn(move || call(&file, "draw", json!({})))
    };
    started(1);
    let snapshot = {
        let project = project.clone();
        std::thread::spawn(move || project.ensure_accepted())
    };
    assert_eq!(agent.join().unwrap()["result"]["isError"], false);
    let taken = snapshot.join().unwrap();
    assert!(!format!("{taken:?}").contains("kept changing"), "{taken:?}");

    // The studio's own run first, as the Playtests screen asks for it; the agent's waits.
    let studio = {
        let project = project.clone();
        std::thread::spawn(move || project.playtests(None))
    };
    started(3);
    // A tool that writes nothing does not wait for the lock: it answers while the run goes on.
    assert_eq!(call(&file, "echo", json!({}))["result"]["isError"], false);
    assert_eq!(plain.running.load(Ordering::SeqCst), 1, "echo waited for the studio's run");
    assert_eq!(call(&file, "draw", json!({}))["result"]["isError"], false);
    studio.join().unwrap();

    assert_eq!(plain.runs.load(Ordering::SeqCst), 4, "two runs of the agent's, two of the studio's");
    assert_eq!(plain.most_running.load(Ordering::SeqCst), 1, "two runs overlapped");
    let calls = project.bridge_calls();
    assert_eq!(calls.iter().filter(|call| call.tool == "draw" && call.worked).count(), 2);
}

#[test]
fn the_pass_through_carries_both_eras_end_to_end() {
    let open = open();
    let modern_meta = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {}, "io.modelcontextprotocol/clientInfo": {"name": "stdio-agent"}});
    let lines = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "old"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "echo", "arguments": {"text": "é"}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "echo", "_meta": modern_meta}}),
    ];
    let mut input: String = lines.iter().map(|line| format!("{line}\n")).collect();
    input.push_str("\nnot json\n");
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    let code = relay::relay(open.project.root(), Cursor::new(input), &mut output, &mut errors);
    assert_eq!(code, 0);
    assert!(errors.is_empty(), "{}", String::from_utf8_lossy(&errors));
    let answers: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(answers.len(), 5, "{answers:?}");
    assert_eq!(answers[0]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(answers[1]["result"]["tools"].as_array().unwrap().len(), 5);
    assert!(text_of(&answers[2]).contains(r#""text":"é""#));
    assert_eq!(answers[3]["result"]["resultType"], "complete");
    assert_eq!(answers[4]["error"]["code"], -32700);
    let calls = open.project.bridge_calls();
    assert_eq!(
        calls.iter().map(|call| call.by.as_deref()).collect::<Vec<_>>(),
        [Some("old"), Some("stdio-agent")]
    );
}

#[test]
fn the_pass_through_follows_the_studio_when_it_starts_again() {
    let open = open();
    let (send, receive) = mpsc::channel::<String>();
    let reader = ChannelReader { receive, buffer: Vec::new() };
    let root = open.project.root().to_path_buf();
    let (out_send, out_receive) = mpsc::channel::<String>();
    let relaying = std::thread::spawn(move || {
        let mut output = LineWriter(out_send, Vec::new());
        relay::relay(&root, std::io::BufReader::new(reader), &mut output, std::io::sink())
    });
    let next = || {
        serde_json::from_str::<Value>(&out_receive.recv_timeout(Duration::from_secs(10)).unwrap()).unwrap()
    };
    send.send(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}}}).to_string()).unwrap();
    assert_eq!(next()["result"]["protocolVersion"], "2025-06-18");
    // The studio starts the bridge again: a new port, a new token, no session.
    let again = open.project.start_bridge(|_| {}).value().unwrap();
    assert_ne!(again.url, open.file.url);
    send.send(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "echo", "arguments": {}}}).to_string()).unwrap();
    assert_eq!(next()["result"]["isError"], false);
    // The studio closes: the agent hears so in words, and the pass-through stays for it.
    let root = open.project.root().to_path_buf();
    open.project.close();
    send.send(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}).to_string()).unwrap();
    assert_eq!(next()["error"]["message"], relay::NOT_RUNNING);
    drop(send);
    assert_eq!(relaying.join().unwrap(), 0);
    assert!(!root.join(".gamestudio16x/bridge.json").exists());
}

#[test]
fn an_agent_that_names_no_project_works_on_the_project_it_started_in() {
    let open = open();
    let ways: Vec<Arc<dyn Way>> = vec![Arc::new(Plain::default())];
    let root = open.project.root().to_path_buf();
    // The project's folder, or any folder inside it.
    assert_eq!(relay::project_of(&root, &ways), Ok(root.clone()));
    assert_eq!(relay::project_of(&root.join("scenes"), &ways), Ok(root.clone()));
    assert_eq!(relay::project_of(&root.join("scenes/../scenes"), &ways), Ok(root.clone()));
    // A project inside it that the studio does not have open is the agent's project, and the one
    // above is never used in its place.
    let inner = root.join("scenes/inner");
    std::fs::create_dir_all(inner.join("deeper")).unwrap();
    std::fs::write(inner.join("game.txt"), "Inner").unwrap();
    let refused = relay::project_of(&inner.join("deeper"), &ways).unwrap_err();
    assert_eq!(refused.code, 1);
    assert_eq!(
        refused.words,
        format!(
            "GameStudio16x does not have the project in {} open. Open it in the studio, then connect again.",
            inner.canonicalize().unwrap().display()
        )
    );
    // A folder inside no project at all.
    let elsewhere = tempfile::tempdir().unwrap();
    let refused = relay::project_of(elsewhere.path(), &ways).unwrap_err();
    assert_eq!(refused.code, 2);
    assert!(refused.words.ends_with(" is not inside a project. Start the agent in a project's folder, or name one: gamestudio16x --bridge PROJECT"), "{}", refused.words);
    assert!(!refused.words.contains('\n'));
    // Once the studio closes the project, its folder finds nothing open.
    open.project.close();
    assert_eq!(relay::project_of(&root.join("scenes"), &ways).unwrap_err().code, 1);
}

#[test]
fn the_pass_through_says_so_when_no_studio_runs() {
    let open = open();
    let root = open.project.root().to_path_buf();
    open.project.close();
    let mut errors = Vec::new();
    assert_eq!(relay::relay(&root, Cursor::new(""), std::io::sink(), &mut errors), 1);
    assert_eq!(String::from_utf8(errors).unwrap(), format!("{}\n", relay::NOT_RUNNING));
    // A file left by a studio that stopped without removing it says the same.
    std::fs::write(root.join(".gamestudio16x/bridge.json"), serde_json::to_string(&open.file).unwrap())
        .unwrap();
    let mut errors = Vec::new();
    assert_eq!(relay::relay(&root, Cursor::new(""), std::io::sink(), &mut errors), 1);
    assert_eq!(String::from_utf8(errors).unwrap(), format!("{}\n", relay::NOT_RUNNING));
    // A file that names another machine is refused.
    let mut far = open.file.clone();
    far.url = "http://192.0.2.1:80/mcp".into();
    std::fs::write(root.join(".gamestudio16x/bridge.json"), serde_json::to_string(&far).unwrap()).unwrap();
    let mut errors = Vec::new();
    assert_eq!(relay::relay(&root, Cursor::new(""), std::io::sink(), &mut errors), 1);
    assert_eq!(
        String::from_utf8(errors).unwrap(),
        "The studio's bridge.json names an address that is not this machine.\n"
    );
}

/// Standard input for a pass-through on another thread: one line per message sent.
struct ChannelReader {
    receive: mpsc::Receiver<String>,
    buffer: Vec<u8>,
}

impl std::io::Read for ChannelReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.buffer.is_empty() {
            match self.receive.recv() {
                Ok(line) => self.buffer = format!("{line}\n").into_bytes(),
                Err(_) => return Ok(0),
            }
        }
        let n = out.len().min(self.buffer.len());
        out[..n].copy_from_slice(&self.buffer[..n]);
        self.buffer.drain(..n);
        Ok(n)
    }
}

/// Standard output for a pass-through on another thread: each line it writes, sent.
struct LineWriter(mpsc::Sender<String>, Vec<u8>);

impl std::io::Write for LineWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.1.extend_from_slice(bytes);
        while let Some(end) = self.1.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.1.drain(..=end).collect();
            let _ = self.0.send(String::from_utf8_lossy(&line).trim_end().to_owned());
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
