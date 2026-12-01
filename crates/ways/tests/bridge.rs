//! The bridge against the real engine: each tool through the bridge gives what the engine
//! prints when run directly. Skipped, with one line saying so, when `GS16X_RWGPU` is not set.
//!
//! One test, run in order, so that at its end no engine process of this test program can be
//! left running unnoticed.

mod common;

use std::io::Cursor;
use std::net::SocketAddr;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use common::{engine_given, median_and_p95, program, river_town, snapshot, ways};
use serde_json::{Value, json};
use studio_core::bridge::records::BridgeFile;
use studio_core::bridge::{http, relay, text};
use studio_core::model::Answer;
use studio_core::project::OpenProject;

fn address(file: &BridgeFile) -> SocketAddr {
    let port =
        file.url.trim_start_matches("http://127.0.0.1:").trim_end_matches("/mcp").parse::<u16>().unwrap();
    SocketAddr::from(([127, 0, 0, 1], port))
}

/// A tools/call of the 2026-07-28 era, as a client of that era sends it.
fn call(file: &BridgeFile, tool: &str, arguments: Value) -> Value {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": arguments,
        "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": {"name": "bridge-test", "version": "1"}}}});
    let headers: Vec<(String, String)> = [
        ("Content-Type", "application/json"),
        ("Authorization", &format!("Bearer {}", file.token)),
        ("MCP-Protocol-Version", "2026-07-28"),
        ("Mcp-Method", "tools/call"),
        ("Mcp-Name", tool),
    ]
    .iter()
    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
    .collect();
    let response = http::post(
        address(file),
        "/mcp",
        &headers,
        &serde_json::to_vec(&body).unwrap(),
        Duration::from_secs(120),
    )
    .unwrap();
    assert_eq!(response.status, 200, "{}", String::from_utf8_lossy(&response.body));
    serde_json::from_slice(&response.body).unwrap()
}

fn text_of(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("no text in {answer}"))
}

/// What the engine prints for the same command, run directly in the project.
fn direct(root: &Path, args: &[&str]) -> (String, f64) {
    let started = Instant::now();
    let output = Command::new(program()).args(args).arg("--json").current_dir(root).output().unwrap();
    let took = started.elapsed().as_secs_f64() * 1000.0;
    (text::compact_json(String::from_utf8(output.stdout).unwrap().trim()), took)
}

#[test]
fn every_tool_through_the_bridge_gives_what_the_engine_prints() {
    if !engine_given("every_tool_through_the_bridge…") {
        return;
    }
    let copy = river_town();
    let before = snapshot(&copy.root);
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let file = match project.start_bridge(|_| {}) {
        Answer::Ok { value } => value,
        other => panic!("the bridge did not start: {other:?}"),
    };

    // The list: the engine's seven commands, then the studio's own two, in the engine's words.
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let headers = vec![
        ("Content-Type".to_owned(), "application/json".to_owned()),
        ("Authorization".to_owned(), format!("Bearer {}", file.token)),
    ];
    let response = http::post(
        address(&file),
        "/mcp",
        &headers,
        &serde_json::to_vec(&list).unwrap(),
        Duration::from_secs(10),
    )
    .unwrap();
    let listed: Value = serde_json::from_slice(&response.body).unwrap();
    let tools = listed["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["check", "run", "test", "shot", "inspect", "explain", "docs", "looking_at", "report_limit"]
    );
    let help: Value = serde_json::from_str(&direct(&copy.root, &["help"]).0).unwrap();
    let summary = |name: &str| {
        help["commands"].as_array().unwrap().iter().find(|command| command["name"] == name).unwrap()["summary"].clone()
    };
    assert_eq!(tools[0]["description"], summary("check"));
    assert_eq!(
        tools[3]["description"],
        format!("{}. The picture comes back with the answer.", summary("shot").as_str().unwrap())
    );
    // This engine's `docs` takes no topic: the tool answers what the engine answers, as it says it.
    assert_eq!(tools[6]["description"], summary("docs"));
    let docs_inputs: Vec<&String> =
        tools[6]["inputSchema"]["properties"].as_object().unwrap().keys().collect();
    assert_eq!(docs_inputs, ["agents"]);
    let run_inputs: Vec<&String> =
        tools[1]["inputSchema"]["properties"].as_object().unwrap().keys().collect();
    assert_eq!(run_inputs, ["events", "frames", "hash-every", "input", "path", "seed", "track", "watch"]);
    let size = serde_json::to_string(&listed["result"]["tools"]).unwrap().len();
    println!("the tool list: {size} characters, about {} tokens at 4 characters a token", size / 4);

    // Each tool against the engine run directly.
    let cases: [(&str, Value, Vec<&str>); 8] = [
        ("check", json!({}), vec!["check", "."]),
        (
            "run",
            json!({"input": "tests/hamlet.toml", "events": true}),
            vec!["run", ".", "--input", "tests/hamlet.toml", "--events"],
        ),
        ("test", json!({"filter": "hamlet"}), vec!["test", ".", "--filter", "hamlet"]),
        (
            "inspect",
            json!({"input": "./tests/hamlet.toml", "frame": 71, "entity": "player"}),
            vec!["inspect", ".", "--input", "tests/hamlet.toml", "--frame", "71", "--entity", "player"],
        ),
        ("explain", json!({"topic": "E0201"}), vec!["explain", "E0201"]),
        ("explain", json!({"topic": "nonsense_xyz"}), vec!["explain", "nonsense_xyz"]),
        ("docs", json!({"agents": true}), vec!["docs", "--agents"]),
        ("check", json!({"path": "scenes/valley.toml"}), vec!["check", "scenes/valley.toml"]),
    ];
    for (tool, arguments, args) in cases {
        let answer = call(&file, tool, arguments.clone());
        let (printed, _) = direct(&copy.root, &args);
        assert_eq!(text_of(&answer), printed, "{tool} {arguments}");
        // An unknown topic is the engine refusing the command line: its answer, marked as an error.
        assert_eq!(answer["result"]["isError"], json!(args.contains(&"nonsense_xyz")), "{tool} {arguments}");
    }
    // `shot`: the same JSON as the engine drawing into the same file, and the picture with it.
    let answer = call(&file, "shot", json!({"input": "tests/hamlet.toml"}));
    let printed: Value = serde_json::from_str(text_of(&answer)).unwrap();
    let out = printed["path"].as_str().unwrap().to_owned();
    assert!(
        Path::new(&out).starts_with(copy.cache.path().canonicalize().unwrap())
            || out.replace('\\', "/").contains("bridge/shot-"),
        "{out}"
    );
    assert!(!Path::new(&out).starts_with(&copy.root), "a picture never goes into the project");
    let (direct_shot, _) = direct(&copy.root, &["shot", ".", "--input", "tests/hamlet.toml", "--out", &out]);
    assert_eq!(text_of(&answer), direct_shot);
    let picture = &answer["result"]["content"][1];
    assert_eq!(picture["mimeType"], "image/png");
    assert_eq!(text::unbase64(picture["data"].as_str().unwrap()).unwrap(), std::fs::read(&out).unwrap());
    assert_eq!(printed["state_hash"], "182c90eca3fc7328");

    // Hostile inputs, refused in words before the engine is started.
    let outside = copy.folder.path().join("secret.toml");
    std::fs::write(&outside, "").unwrap();
    let hostile = [
        ("run", json!({"input": "../secret.toml"}), "`../secret.toml` may not hold `..`."),
        // With `/`, as the studio takes paths: one with `\` is refused for that before anything else.
        (
            "check",
            json!({"path": outside.to_string_lossy().replace('\\', "/")}),
            "must be relative to its folder.",
        ),
        (
            "test",
            json!({"filter": "--update-refs"}),
            "cannot be given to the engine: it is empty or starts with `-`.",
        ),
        (
            "inspect",
            json!({"entity": "-x"}),
            "cannot be given to the engine: it is empty or starts with `-`.",
        ),
        ("test", json!({"update-refs": true}), "`update-refs` is not an input of `test`."),
        ("shot", json!({"out": "scenes/valley.png"}), "`out` is not an input of `shot`."),
        (
            "explain",
            json!({"topic": "E".repeat(2000)}),
            "`topic` is 2000 characters; the studio takes up to 1024.",
        ),
    ];
    for (tool, arguments, words) in hostile {
        let answer = call(&file, tool, arguments.clone());
        assert_eq!(answer["result"]["isError"], true, "{tool} {arguments}");
        assert!(text_of(&answer).contains(words), "{tool} {arguments}: {}", text_of(&answer));
    }
    let nothing = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "serve", "arguments": {}}});
    let response = http::post(
        address(&file),
        "/mcp",
        &headers,
        &serde_json::to_vec(&nothing).unwrap(),
        Duration::from_secs(10),
    )
    .unwrap();
    let refused: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(refused["error"]["code"], -32602);

    // The pass-through, end to end.
    let lines = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "stdio"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "check", "arguments": {}}}),
    ];
    let input: String = lines.iter().map(|line| format!("{line}\n")).collect();
    let mut output = Vec::new();
    assert_eq!(relay::relay(&copy.root, Cursor::new(input), &mut output, std::io::sink()), 0);
    let answers: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(text_of(&answers[1]), direct(&copy.root, &["check", "."]).0);

    // The time of one call through the bridge against the engine's own time for it.
    let (mut through, mut engine, mut alone) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..20 {
        let started = Instant::now();
        call(&file, "check", json!({}));
        through.push(started.elapsed().as_secs_f64() * 1000.0);
        engine.push(project.bridge_calls().last().unwrap().engine_ms.unwrap());
        alone.push(direct(&copy.root, &["check", "."]).1);
    }
    let (through, engine, alone) =
        (median_and_p95(&mut through), median_and_p95(&mut engine), median_and_p95(&mut alone));
    println!(
        "check of River Town, 20 times, median and p95 in ms: through the bridge {:.1} and {:.1}; the engine inside the call {:.1} and {:.1}; the engine run directly {:.1} and {:.1}",
        through.0, through.1, engine.0, engine.1, alone.0, alone.1
    );
    // The same through the pass-through, one line after another, the handshake included.
    let mut input = format!("{}\n", lines[0]);
    for id in 0..20 {
        input.push_str(&format!(
            "{}\n",
            json!({"jsonrpc": "2.0", "id": id + 10, "method": "tools/call", "params": {"name": "check"}})
        ));
    }
    let started = Instant::now();
    let mut output = Vec::new();
    relay::relay(&copy.root, Cursor::new(input), &mut output, std::io::sink());
    let each = started.elapsed().as_secs_f64() * 1000.0 / 21.0;
    assert_eq!(String::from_utf8(output).unwrap().lines().count(), 21);
    println!(
        "the same through the pass-through: {each:.1} ms a call on average, 20 checks and the handshake"
    );

    // Every call was kept, with who made it.
    let calls = project.bridge_calls();
    assert!(calls.iter().any(|call| call.by.as_deref() == Some("bridge-test 1")));
    assert!(calls.iter().any(|call| call.by.as_deref() == Some("stdio")));
    assert!(calls.iter().any(|call| call.tool == "shot" && call.pictures.len() == 1));

    // The project: only the engine's own output and the studio's folder are new.
    let after = snapshot(&copy.root);
    for (path, bytes) in &before {
        assert_eq!(after.get(path), Some(bytes), "{path} changed");
    }
    for path in after.keys().filter(|path| !before.contains_key(*path)) {
        assert!(path.starts_with("out/") || path.starts_with(".gamestudio16x/"), "{path} was written");
    }
    let file_path = copy.root.join(".gamestudio16x/bridge.json");
    assert!(file_path.exists());
    project.close();
    assert!(!file_path.exists(), "the file goes with the project");

    // No engine process is left running.
    #[cfg(unix)]
    {
        let children = Command::new("pgrep").args(["-P", &std::process::id().to_string()]).output().unwrap();
        assert!(children.stdout.is_empty(), "left running: {}", String::from_utf8_lossy(&children.stdout));
    }
}
