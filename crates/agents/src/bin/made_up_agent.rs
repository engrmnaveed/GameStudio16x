//! The made-up agent: a small program that speaks the same stream as Claude Code and as Codex,
//! so that the studio's adapters are proven without either installed. Only the tests use it.
//!
//! What it plays is its own file name: copied as `claude` it plays Claude Code, as `codex` it
//! plays Codex. Its settings are in `made-up.json` beside it (the version it prints, whether it
//! is signed in, a flag its help leaves out, a tool server it starts besides the bridge). It
//! writes what it was started with into `started-<pid>.json` beside it, for the tests to read.
//!
//! Each message's words choose what it does, `play:<name>`: `conversation` (the default),
//! `bridge` (a tool call through the studio's bridge, over HTTP, with the token it was given),
//! `permission` and `edit` (it asks, and waits for the answer), `withdraw` (it asks and takes it
//! back), `error`, `slow` (until it is interrupted), `crash` (it dies in the middle of an
//! answer), `garbage` (lines that are not its stream), `hang`.
//!
//! The shapes it prints are the ones decision 0007 cites from each maker's documentation. It
//! proves that the adapters read those shapes; only the real programs can prove the shapes.

use std::cell::RefCell;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

fn main() {
    let exe = std::env::current_exe().expect("the made-up agent knows where it is");
    let folder = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = exe.file_stem().map(|stem| stem.to_string_lossy().to_lowercase()).unwrap_or_default();
    let settings: Value = std::fs::read_to_string(folder.join("made-up.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(json!({}));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let agent = Agent { folder, settings, args };
    match name.as_str() {
        "claude" => agent.claude(),
        "codex" => agent.codex(),
        other => {
            eprintln!("the made-up agent plays `claude` or `codex`, not `{other}`");
            std::process::exit(2);
        }
    }
}

struct Agent {
    folder: PathBuf,
    settings: Value,
    args: Vec<String>,
}

/// One line read from the studio, or the end of its input.
type Incoming = Option<Value>;

fn out(value: Value) {
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{value}");
    let _ = stdout.flush();
}

fn raw(line: &str) {
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
}

/// The studio's lines, on a thread of their own, so a slow answer still hears an interruption.
fn input() -> Receiver<Incoming> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                let _ = send.send(Some(value));
            }
        }
        let _ = send.send(None);
    });
    receive
}

/// How the studio's prepared request for a report's small project begins.
const SMALL_PROJECT_ASKED: &str = "Make the smallest project that shows a limit of the engine";

/// What `studio-edit` appends to a file: a comment line, which a TOML file reads as nothing.
const NOTE: &str = "\n# A note the made-up agent added.\n";

/// Copy a folder and all it holds.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn words_of(text: &str) -> &str {
    text.split_whitespace().find_map(|word| word.strip_prefix("play:")).unwrap_or("conversation")
}

impl Agent {
    fn setting(&self, key: &str) -> Option<&str> {
        self.settings.get(key).and_then(Value::as_str)
    }

    fn signed_in(&self) -> bool {
        self.settings.get("signed_in").and_then(Value::as_bool).unwrap_or(true)
    }

    fn lacks(&self, word: &str) -> bool {
        self.settings
            .get("help_lacks")
            .and_then(Value::as_array)
            .is_some_and(|lacks| lacks.iter().any(|lack| lack.as_str() == Some(word)))
    }

    fn record(&self, more: Value) {
        let cwd = std::env::current_dir().map(|cwd| cwd.to_string_lossy().into_owned()).unwrap_or_default();
        let mut record = json!({
            "args": self.args,
            "cwd": cwd,
            "token_variable": std::env::var("GS16X_BRIDGE_TOKEN").ok(),
            "path": std::env::var("PATH").ok(),
            "inside_claude": std::env::var("CLAUDECODE").ok(),
        });
        if let (Some(record), Some(more)) = (record.as_object_mut(), more.as_object()) {
            record.extend(more.clone());
        }
        let _ = std::fs::write(
            self.folder.join(format!("started-{}.json", std::process::id())),
            record.to_string(),
        );
    }

    // Claude Code.

    fn claude(&self) {
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        match args.as_slice() {
            ["--version"] => {
                println!("{}", self.setting("version").unwrap_or("2.1.330 (Claude Code)"));
                return;
            }
            ["--help"] => {
                println!("Usage: claude [options] [command] [prompt]\n\nOptions:");
                for flag in [
                    "-p, --print",
                    "--output-format <format>",
                    "--input-format <format>",
                    "--verbose",
                    "--mcp-config <configs...>",
                    "--strict-mcp-config",
                    "--permission-mode <mode>",
                    "--permission-prompt-tool <tool>",
                    "-r, --resume [value]",
                    "--session-id <uuid>",
                ] {
                    if !flag.split([' ', ',']).any(|word| self.lacks(word)) {
                        println!("  {flag}");
                    }
                }
                return;
            }
            ["auth", "status"] => {
                if self.signed_in() {
                    // A decoy, when the settings give one: the studio must read the kind of sign-in
                    // and keep nothing else of what this prints.
                    let decoy = self.setting("secret").unwrap_or("");
                    println!(
                        "{}",
                        json!({"authMethod": "claude.ai", "configDirectory": "~/.claude", "secret": decoy})
                    );
                    return;
                }
                println!(r#"{{"authMethod":"none"}}"#);
                std::process::exit(1);
            }
            _ => {}
        }
        // The bridge, from the configuration Claude Code was given for this run.
        let config_file = args.iter().position(|arg| *arg == "--mcp-config").and_then(|at| args.get(at + 1));
        let config: Value = config_file
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null);
        let server = config.pointer("/mcpServers/gamestudio16x").cloned().unwrap_or(Value::Null);
        let url = server.get("url").and_then(Value::as_str).unwrap_or("").to_owned();
        let authorization =
            server.pointer("/headers/Authorization").and_then(Value::as_str).unwrap_or("").to_owned();
        self.record(json!({ "tool_servers": config }));
        let session = args
            .iter()
            .find_map(|arg| arg.strip_prefix("--resume="))
            .map(str::to_owned)
            .unwrap_or_else(|| format!("made-up-session-{}", std::process::id()));
        let mut claude = Claude {
            session,
            bridge: RefCell::new(Mcp::new(&url, &authorization, &self.folder)),
            input: input(),
            started: false,
            settings: &self.settings,
        };
        claude.run();
    }

    // Codex.

    fn codex(&self) {
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        match args.as_slice() {
            ["--version"] => {
                println!("{}", self.setting("version").unwrap_or("codex-cli 0.162.1"));
                return;
            }
            ["--help"] => {
                let help = "Codex CLI\n\nUsage: codex [OPTIONS] [PROMPT]\n\nCommands:\n  exec        Run Codex non-interactively\n  login       Manage login\n  app-server  [experimental] Run the app server\n\nOptions:\n  -c, --config <key=value>  Override a configuration value\n";
                for line in help.lines() {
                    if !line.split_whitespace().any(|word| self.lacks(word)) {
                        println!("{line}");
                    }
                }
                return;
            }
            ["app-server", "--help"] => {
                if self.settings.get("no_app_server").and_then(Value::as_bool).unwrap_or(false) {
                    eprintln!("error: unrecognized subcommand 'app-server'");
                    std::process::exit(2);
                }
                println!("Run the app server");
                return;
            }
            ["login", "status"] => {
                if self.signed_in() {
                    println!("Logged in using ChatGPT");
                    return;
                }
                println!("Not logged in");
                std::process::exit(1);
            }
            _ => {}
        }
        let table =
            args.iter().position(|arg| *arg == "-c").and_then(|at| args.get(at + 1)).copied().unwrap_or("");
        let url =
            table.split("url=\"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or("").to_owned();
        let token = std::env::var("GS16X_BRIDGE_TOKEN").unwrap_or_default();
        self.record(json!({ "table": table }));
        let mut codex = Codex {
            bridge: RefCell::new(Mcp::new(&url, &format!("Bearer {token}"), &self.folder)),
            input: input(),
            thread: String::new(),
            turn: 0,
            settings: &self.settings,
            folder: self.folder.clone(),
        };
        codex.run();
    }
}

/// A client of the studio's bridge, as an agent is one: MCP over HTTP in the 2025-06-18 way,
/// `initialize` first, then its session in `Mcp-Session-Id` on each request. What each exchange
/// answered is written to `bridge-<pid>.json` beside the program, for the tests and the acceptance
/// run to read.
struct Mcp {
    url: String,
    authorization: String,
    folder: PathBuf,
    session: Option<String>,
    connected: bool,
    next: u64,
    log: Vec<Value>,
}

/// An HTTP answer: its status, its headers (names in lower case) and its body.
type Answered = (u16, Vec<(String, String)>, String);

impl Mcp {
    fn new(url: &str, authorization: &str, folder: &Path) -> Mcp {
        Mcp {
            url: url.to_owned(),
            authorization: authorization.to_owned(),
            folder: folder.to_path_buf(),
            session: None,
            connected: false,
            next: 0,
            log: Vec::new(),
        }
    }

    fn post(&self, body: &Value) -> std::io::Result<Answered> {
        let bad = || std::io::Error::other(format!("not an address: {}", self.url));
        let rest = self.url.strip_prefix("http://").ok_or_else(bad)?;
        let (host, path) =
            rest.split_once('/').map_or((rest, "/".to_string()), |(host, path)| (host, format!("/{path}")));
        let body = body.to_string();
        let mut head = format!(
            "POST {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\n",
            self.authorization
        );
        if let Some(session) = &self.session {
            head.push_str(&format!("Mcp-Session-Id: {session}\r\nMCP-Protocol-Version: 2025-06-18\r\n"));
        }
        head.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()));
        let mut stream = std::net::TcpStream::connect(host)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        // In one write, as a client sends a request.
        stream.write_all(format!("{head}{body}").as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        let (top, body) = answer.split_once("\r\n\r\n").unwrap_or((answer.as_str(), ""));
        let mut lines = top.lines();
        let status =
            lines.next().and_then(|line| line.split_whitespace().nth(1)).and_then(|code| code.parse().ok());
        let headers = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.trim().to_lowercase(), value.trim().to_owned()))
            .collect();
        Ok((status.unwrap_or(0), headers, body.to_owned()))
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn keep(&mut self, entry: Value) {
        self.log.push(entry);
        let file = self.folder.join(format!("bridge-{}.json", std::process::id()));
        let _ = std::fs::write(file, Value::Array(self.log.clone()).to_string());
    }

    /// `initialize`, then `notifications/initialized`, as an MCP client of that era does.
    fn connect(&mut self) -> Result<(), String> {
        self.connected = true;
        let id = self.id();
        let init = json!({"jsonrpc": "2.0", "id": id, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "made-up-agent", "version": env!("CARGO_PKG_VERSION")}}});
        let (status, headers, body) =
            self.post(&init).map_err(|error| format!("the bridge could not be reached: {error}"))?;
        let answer: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        self.session =
            headers.iter().find(|(name, _)| name == "mcp-session-id").map(|(_, value)| value.clone());
        self.keep(json!({"method": "initialize", "status": status, "session": self.session,
                         "server": answer.pointer("/result/serverInfo/name")}));
        if status != 200 {
            return Err(format!("initialize was answered {status}: {body}"));
        }
        let (status, _, _) = self
            .post(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .map_err(|error| format!("the bridge could not be reached: {error}"))?;
        self.keep(json!({"method": "notifications/initialized", "status": status}));
        Ok(())
    }

    /// Call one tool of the bridge. Whether it worked, and the text it gave.
    fn call(&mut self, tool: &str, arguments: Value) -> (bool, String) {
        if !self.connected
            && let Err(error) = self.connect()
        {
            return (false, error);
        }
        let id = self.id();
        let call = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": arguments}});
        match self.post(&call) {
            Ok((status, _, body)) => {
                let answer: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let text =
                    answer.pointer("/result/content/0/text").and_then(Value::as_str).map(str::to_owned);
                let failed = answer.pointer("/result/isError").and_then(Value::as_bool).unwrap_or(false);
                let ok = status == 200 && text.is_some() && !failed;
                self.keep(json!({"method": "tools/call", "tool": tool, "status": status, "ok": ok,
                                 "text": text.as_deref().map(|text| text.chars().take(2000).collect::<String>())}));
                (ok, text.unwrap_or(body))
            }
            Err(error) => (false, format!("the bridge could not be reached: {error}")),
        }
    }
}

struct Claude<'a> {
    session: String,
    bridge: RefCell<Mcp>,
    input: Receiver<Incoming>,
    started: bool,
    settings: &'a Value,
}

/// How a wait for the studio ended.
enum Heard {
    Answer(Value),
    Interrupted,
}

impl Claude<'_> {
    fn run(&mut self) {
        loop {
            let Ok(Some(message)) = self.input.recv() else { return };
            match message.get("type").and_then(Value::as_str) {
                Some("control_request") => self.control(&message),
                Some("user") => {
                    if !self.started {
                        self.started = true;
                        self.init();
                    }
                    let text =
                        message.pointer("/message/content").and_then(Value::as_str).unwrap_or("").to_owned();
                    // The studio's prepared request for a small project carries no `play:` word.
                    let play =
                        if text.contains(SMALL_PROJECT_ASKED) { "small-project" } else { words_of(&text) };
                    self.play(play, &text);
                }
                _ => {}
            }
        }
    }

    fn control(&self, message: &Value) {
        let id = message.get("request_id").cloned().unwrap_or(Value::Null);
        out(
            json!({"type": "control_response", "response": {"subtype": "success", "request_id": id, "response": {}}}),
        );
    }

    fn init(&self) {
        let mut servers = vec![json!({
            "name": "gamestudio16x",
            "status": self.settings.get("bridge_status").and_then(Value::as_str).unwrap_or("connected"),
        })];
        if let Some(extra) = self.settings.get("extra_server").and_then(Value::as_str) {
            servers.push(json!({"name": extra, "status": "connected"}));
        }
        let version = self.settings.get("version").and_then(Value::as_str).unwrap_or("2.1.330 (Claude Code)");
        out(json!({
            "type": "system",
            "subtype": "init",
            "uuid": "u-init",
            "session_id": self.session,
            "claude_code_version": version.split_whitespace().next().unwrap_or(""),
            "cwd": std::env::current_dir().map(|cwd| cwd.to_string_lossy().into_owned()).unwrap_or_default(),
            "tools": ["Bash", "Edit", "Read", "mcp__gamestudio16x__test"],
            "mcp_servers": servers,
            "model": "made-up",
            "permissionMode": "default",
        }));
    }

    fn assistant(&self, content: Value) {
        out(json!({
            "type": "assistant",
            "uuid": "u-a",
            "session_id": self.session,
            "parent_tool_use_id": null,
            "message": {"role": "assistant", "content": content},
        }));
    }

    fn say(&self, text: &str) {
        self.assistant(json!([{"type": "text", "text": text}]));
    }

    fn tool_use(&self, id: &str, name: &str, input: &Value) {
        self.assistant(json!([{"type": "tool_use", "id": id, "name": name, "input": input}]));
    }

    fn tool_result(&self, id: &str, content: &str, is_error: bool) {
        out(json!({
            "type": "user",
            "uuid": "u-u",
            "session_id": self.session,
            "parent_tool_use_id": null,
            "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": id, "content": content, "is_error": is_error}
            ]},
        }));
    }

    fn done(&self) {
        out(json!({
            "type": "result",
            "subtype": "success",
            "uuid": "u-r",
            "session_id": self.session,
            "is_error": false,
            "result": "done",
            "duration_ms": 900,
            "duration_api_ms": 700,
            "num_turns": 1,
            "total_cost_usd": 0.0123,
            "usage": {"input_tokens": 10, "output_tokens": 5},
            "permission_denials": [],
        }));
    }

    fn failed(&self, subtype: &str, errors: &[&str]) {
        out(json!({
            "type": "result",
            "subtype": subtype,
            "uuid": "u-r",
            "session_id": self.session,
            "is_error": true,
            "duration_ms": 300,
            "num_turns": 1,
            "total_cost_usd": 0.001,
            "usage": {"input_tokens": 3, "output_tokens": 0},
            "permission_denials": [],
            "errors": errors,
        }));
    }

    fn ask(&self, id: &str, tool: &str, input: &Value) {
        out(json!({
            "type": "control_request",
            "request_id": id,
            "request": {"subtype": "can_use_tool", "tool_name": tool, "input": input, "tool_use_id": "toolu-asked",
                        "decision_reason": "This needs your approval."},
        }));
    }

    /// Wait for the answer to `id`, or an interruption. The end of the input ends the program.
    fn wait(&self, id: &str) -> Heard {
        loop {
            let Ok(Some(message)) = self.input.recv() else { std::process::exit(0) };
            match message.get("type").and_then(Value::as_str) {
                Some("control_response")
                    if message.pointer("/response/request_id").and_then(Value::as_str) == Some(id) =>
                {
                    return Heard::Answer(
                        message.pointer("/response/response").cloned().unwrap_or(Value::Null),
                    );
                }
                Some("control_request") => {
                    self.control(&message);
                    if message.pointer("/request/subtype").and_then(Value::as_str) == Some("interrupt") {
                        return Heard::Interrupted;
                    }
                }
                _ => {}
            }
        }
    }

    fn play(&self, play: &str, words: &str) {
        let cwd = std::env::current_dir().unwrap_or_default();
        match play {
            "bridge" => {
                self.tool_use("toolu-b", "mcp__gamestudio16x__test", &json!({}));
                let (ok, body) = self.bridge.borrow_mut().call("test", json!({}));
                self.tool_result("toolu-b", &body, !ok);
                self.say("The playtests ran.");
                self.done();
            }
            "permission" => {
                let input = json!({"command": "rm -rf build", "description": "Remove the build folder"});
                self.tool_use("toolu-p", "Bash", &input);
                self.ask("perm-1", "Bash", &input);
                match self.wait("perm-1") {
                    Heard::Answer(answer)
                        if answer.get("behavior").and_then(Value::as_str) == Some("allow") =>
                    {
                        self.tool_result("toolu-p", "removed build/", false);
                        self.say("Done.");
                    }
                    Heard::Answer(answer) => {
                        let message = answer.get("message").and_then(Value::as_str).unwrap_or("denied");
                        self.tool_result("toolu-p", message, true);
                        self.say("I did not run it.");
                    }
                    Heard::Interrupted => return self.failed("error_during_execution", &["Interrupted"]),
                }
                self.done();
            }
            "edit" => {
                let file = cwd.join("scenes").join("valley.toml").to_string_lossy().into_owned();
                let input = json!({"file_path": file, "old_string": "hause", "new_string": "house"});
                self.tool_use("toolu-e", "Edit", &input);
                self.ask("perm-2", "Edit", &input);
                match self.wait("perm-2") {
                    Heard::Answer(answer)
                        if answer.get("behavior").and_then(Value::as_str) == Some("allow") =>
                    {
                        self.tool_result("toolu-e", "The file was changed.", false);
                    }
                    Heard::Answer(_) => self.tool_result("toolu-e", "The producer did not allow this.", true),
                    Heard::Interrupted => return self.failed("error_during_execution", &["Interrupted"]),
                }
                self.done();
            }
            // A limit of the engine, recorded through the bridge's `report_limit`, as an agent that met one.
            "report-limit" => {
                self.say("The engine cannot do what you asked. I will record it for a report.");
                let input = json!({
                    "need": "A scene that says its mood, calm or tense, for the music to follow.",
                    "limit": "A scene cannot say its mood: `mood` is an unknown key in [scene].",
                    "workaround": "The music is chosen by the scene's name instead.",
                    "files": ["scenes/valley.toml"],
                });
                self.tool_use("toolu-limit", "mcp__gamestudio16x__report_limit", &input);
                let (ok, text) = self.bridge.borrow_mut().call("report_limit", input);
                self.tool_result("toolu-limit", &text, !ok);
                self.say(if ok { "Recorded." } else { "The studio did not record it." });
                self.done();
            }
            // The studio's request for the small project of a limit: the folder it names, filled with the
            // small project the settings point at (made by the run with the engine), once allowed.
            "small-project" => {
                let folder = words
                    .split('`')
                    .find(|part| part.contains("/reports/"))
                    .unwrap_or("")
                    .trim_end_matches('/');
                let template = self.settings.get("small_project").and_then(Value::as_str).map(PathBuf::from);
                let target = cwd.join(folder);
                // The file it asks to write first: the small project's first file at its top, by name.
                let first = template
                    .as_ref()
                    .and_then(|template| std::fs::read_dir(template).ok())
                    .map(|entries| {
                        let mut files: Vec<String> = entries
                            .flatten()
                            .filter(|entry| entry.path().is_file())
                            .map(|entry| entry.file_name().to_string_lossy().into_owned())
                            .collect();
                        files.sort();
                        files.into_iter().next().unwrap_or_default()
                    })
                    .unwrap_or_default();
                let input = json!({"file_path": target.join(first).to_string_lossy(), "content": "…"});
                self.tool_use("toolu-small", "Write", &input);
                self.ask("perm-small", "Write", &input);
                match self.wait("perm-small") {
                    Heard::Answer(answer)
                        if answer.get("behavior").and_then(Value::as_str) == Some("allow") =>
                    {
                        let made = match (&template, folder.is_empty()) {
                            (Some(template), false) => copy_tree(template, &target),
                            _ => Err(std::io::Error::other("no folder named, or no small project to copy")),
                        };
                        match made {
                            Ok(()) => self.tool_result(
                                "toolu-small",
                                &format!("Made the small project in {folder}."),
                                false,
                            ),
                            Err(error) => {
                                self.tool_result("toolu-small", &format!("{folder}: {error}"), true)
                            }
                        }
                        self.say("The small project is made.");
                    }
                    Heard::Answer(_) => {
                        self.tool_result("toolu-small", "The producer did not allow this.", true);
                        self.say("I did not make it.");
                    }
                    Heard::Interrupted => return self.failed("error_during_execution", &["Interrupted"]),
                }
                self.done();
            }
            // The acceptance run's script: the studio's tools through the real bridge, then a file of the
            // game changed once the producer allows it. `file=` names the file, relative to the project.
            "studio-edit" => {
                let file = words
                    .split_whitespace()
                    .find_map(|word| word.strip_prefix("file="))
                    .unwrap_or("notes.md");
                self.say("I will check the project, and see what you are looking at.");
                for (id, tool) in [("toolu-check", "check"), ("toolu-look", "looking_at")] {
                    self.tool_use(id, &format!("mcp__gamestudio16x__{tool}"), &json!({}));
                    let (ok, text) = self.bridge.borrow_mut().call(tool, json!({}));
                    self.tool_result(id, &text, !ok);
                }
                let path = cwd.join(file);
                let input =
                    json!({"file_path": path.to_string_lossy(), "old_string": "", "new_string": NOTE});
                self.tool_use("toolu-edit", "Edit", &input);
                self.ask("perm-edit", "Edit", &input);
                match self.wait("perm-edit") {
                    Heard::Answer(answer)
                        if answer.get("behavior").and_then(Value::as_str) == Some("allow") =>
                    {
                        let changed = std::fs::OpenOptions::new()
                            .append(true)
                            .open(&path)
                            .and_then(|mut opened| opened.write_all(NOTE.as_bytes()));
                        match changed {
                            Ok(()) => self.tool_result(
                                "toolu-edit",
                                &format!("The file {file} has been updated."),
                                false,
                            ),
                            Err(error) => self.tool_result("toolu-edit", &format!("{file}: {error}"), true),
                        }
                        self.say("Done.");
                    }
                    Heard::Answer(_) => {
                        self.tool_result("toolu-edit", "The producer did not allow this.", true);
                        self.say("I did not change it.");
                    }
                    Heard::Interrupted => return self.failed("error_during_execution", &["Interrupted"]),
                }
                self.done();
            }
            "withdraw" => {
                let input = json!({"command": "make clean"});
                self.tool_use("toolu-w", "Bash", &input);
                self.ask("perm-3", "Bash", &input);
                std::thread::sleep(Duration::from_millis(100));
                out(json!({"type": "control_cancel_request", "request_id": "perm-3"}));
                self.tool_result("toolu-w", "Cancelled.", true);
                self.say("I will not do that after all.");
                self.done();
            }
            "error" => {
                out(json!({"type": "system", "subtype": "api_retry", "attempt": 1, "max_retries": 3,
                           "retry_delay_ms": 500, "error_status": 529, "error": "overloaded", "session_id": self.session}));
                self.failed("error_during_execution", &["The model is overloaded."]);
            }
            "slow" => {
                self.say("Starting a long task.");
                let started = Instant::now();
                while started.elapsed() < Duration::from_secs(60) {
                    match self.input.recv_timeout(Duration::from_millis(50)) {
                        Ok(Some(message))
                            if message.get("type").and_then(Value::as_str) == Some("control_request") =>
                        {
                            self.control(&message);
                            return self.failed("error_during_execution", &["Interrupted"]);
                        }
                        Ok(Some(_)) | Err(RecvTimeoutError::Timeout) => {}
                        Ok(None) | Err(RecvTimeoutError::Disconnected) => std::process::exit(0),
                    }
                }
                self.done();
            }
            "crash" => {
                self.say("Working.");
                eprintln!("made-up agent: something broke");
                std::process::exit(3);
            }
            "garbage" => {
                raw("this is not json");
                raw("{not json either");
                out(json!({"type": "weather", "sky": "grey"}));
                self.say("Still here.");
                self.done();
            }
            "hang" => loop {
                if !matches!(self.input.recv(), Ok(Some(_))) {
                    std::process::exit(0);
                }
            },
            _ => {
                self.say("Hello. I read the request.");
                self.done();
            }
        }
    }
}

struct Codex<'a> {
    bridge: RefCell<Mcp>,
    input: Receiver<Incoming>,
    thread: String,
    turn: u64,
    settings: &'a Value,
    folder: PathBuf,
}

impl Codex<'_> {
    fn run(&mut self) {
        loop {
            let Ok(Some(message)) = self.input.recv() else { return };
            let id = message.get("id").cloned();
            let params = message.get("params").cloned().unwrap_or(Value::Null);
            match (message.get("method").and_then(Value::as_str), id) {
                (Some("initialize"), Some(id)) => {
                    out(json!({"id": id, "result": {"userAgent": "made-up/0.0.0"}}))
                }
                (Some("initialized"), None) => {}
                (Some("thread/start"), Some(id)) => {
                    let _ = std::fs::write(
                        self.folder.join(format!("thread-{}.json", std::process::id())),
                        params.to_string(),
                    );
                    self.thread = format!("thr-made-up-{}", std::process::id());
                    self.opened(id);
                }
                (Some("thread/resume"), Some(id)) => {
                    self.thread = params.get("threadId").and_then(Value::as_str).unwrap_or("").to_owned();
                    self.opened(id);
                }
                (Some("turn/start"), Some(id)) => {
                    self.turn += 1;
                    out(
                        json!({"id": id, "result": {"turn": {"id": self.turn_id(), "status": "inProgress"}}}),
                    );
                    self.notify(
                        "turn/started",
                        json!({"turn": {"id": self.turn_id(), "status": "inProgress"}}),
                    );
                    let text =
                        params.pointer("/input/0/text").and_then(Value::as_str).unwrap_or("").to_owned();
                    self.play(words_of(&text));
                }
                (Some("turn/interrupt"), Some(id)) => out(json!({"id": id, "result": {}})),
                (Some(method), Some(id)) => out(
                    json!({"id": id, "error": {"code": -32601, "message": format!("unknown method {method}")}}),
                ),
                _ => {}
            }
        }
    }

    fn opened(&self, id: Value) {
        out(json!({"id": id, "result": {"thread": {"id": self.thread}}}));
        self.notify("thread/started", json!({"thread": {"id": self.thread}}));
        self.notify("mcpServer/startupStatus/updated", json!({"name": "gamestudio16x", "status": "ready"}));
        if let Some(extra) = self.settings.get("extra_server").and_then(Value::as_str) {
            self.notify("mcpServer/startupStatus/updated", json!({"name": extra, "status": "ready"}));
        }
    }

    fn turn_id(&self) -> String {
        format!("turn-{}", self.turn)
    }

    fn notify(&self, method: &str, params: Value) {
        out(json!({"method": method, "params": params}));
    }

    fn item(&self, started: bool, item: Value) {
        let method = if started { "item/started" } else { "item/completed" };
        self.notify(method, json!({"threadId": self.thread, "turnId": self.turn_id(), "item": item}));
    }

    fn say(&self, text: &str) {
        self.item(false, json!({"id": format!("msg-{}", self.turn), "type": "agentMessage", "text": text}));
    }

    fn turn_ended(&self, status: &str, error: Option<&str>) {
        let mut turn = json!({"id": self.turn_id(), "status": status, "items": []});
        if let Some(error) = error {
            turn["error"] = json!({"message": error});
        }
        self.notify("turn/completed", json!({"threadId": self.thread, "turn": turn}));
    }

    fn ask(&self, id: u64, method: &str, params: Value) {
        out(json!({"id": id, "method": method, "params": params}));
    }

    /// Wait for the answer to request `id`, or an interruption.
    fn wait(&self, id: u64) -> Heard {
        loop {
            let Ok(Some(message)) = self.input.recv() else { std::process::exit(0) };
            if message.get("method").is_none() && message.get("id").and_then(Value::as_u64) == Some(id) {
                return Heard::Answer(message.get("result").cloned().unwrap_or(Value::Null));
            }
            if message.get("method").and_then(Value::as_str) == Some("turn/interrupt") {
                out(json!({"id": message.get("id"), "result": {}}));
                return Heard::Interrupted;
            }
        }
    }

    fn play(&self, play: &str) {
        let cwd = std::env::current_dir().unwrap_or_default().to_string_lossy().into_owned();
        match play {
            "bridge" => {
                let mut item = json!({"id": "item-t", "type": "mcpToolCall", "server": "gamestudio16x", "tool": "test",
                                      "status": "inProgress", "arguments": {}});
                self.item(true, item.clone());
                let (ok, body) = self.bridge.borrow_mut().call("test", json!({}));
                item["status"] = json!(if ok { "completed" } else { "failed" });
                if ok {
                    item["result"] = json!({"content": [{"type": "text", "text": body}]});
                } else {
                    item["error"] = json!({"message": body});
                }
                self.item(false, item);
                self.say("The playtests ran.");
                self.turn_ended("completed", None);
            }
            "permission" => {
                let item = json!({"id": "item-c", "type": "commandExecution", "command": "rm -rf build", "cwd": cwd,
                                  "status": "inProgress"});
                self.item(true, item.clone());
                self.ask(
                    900,
                    "item/commandExecution/requestApproval",
                    json!({
                        "threadId": self.thread, "turnId": self.turn_id(), "itemId": "item-c",
                        "command": "rm -rf build", "cwd": cwd, "reason": "Remove the build folder",
                    }),
                );
                match self.wait(900) {
                    Heard::Answer(answer)
                        if answer.get("decision").and_then(Value::as_str) == Some("accept") =>
                    {
                        let mut done = item;
                        done["status"] = json!("completed");
                        done["exitCode"] = json!(0);
                        done["aggregatedOutput"] = json!("removed build/\n");
                        self.item(false, done);
                        self.say("Done.");
                    }
                    Heard::Answer(_) => {
                        let mut declined = item;
                        declined["status"] = json!("declined");
                        self.item(false, declined);
                        self.say("I did not run it.");
                    }
                    Heard::Interrupted => return self.turn_ended("interrupted", None),
                }
                self.turn_ended("completed", None);
            }
            "edit" => {
                let file = Path::new(&cwd).join("scenes").join("valley.toml").to_string_lossy().into_owned();
                let item = json!({"id": "item-f", "type": "fileChange", "status": "inProgress",
                                  "changes": [{"path": file, "kind": "update"}]});
                self.item(true, item.clone());
                self.ask(901, "item/fileChange/requestApproval", json!({
                    "threadId": self.thread, "turnId": self.turn_id(), "itemId": "item-f", "reason": "Rename the house",
                }));
                let mut done = item;
                match self.wait(901) {
                    Heard::Answer(answer)
                        if answer.get("decision").and_then(Value::as_str) == Some("accept") =>
                    {
                        done["status"] = json!("completed");
                    }
                    Heard::Answer(_) => done["status"] = json!("declined"),
                    Heard::Interrupted => return self.turn_ended("interrupted", None),
                }
                self.item(false, done);
                self.turn_ended("completed", None);
            }
            "withdraw" => {
                let item = json!({"id": "item-w", "type": "commandExecution", "command": "make clean", "cwd": cwd,
                                  "status": "inProgress"});
                self.item(true, item.clone());
                self.ask(950, "item/commandExecution/requestApproval", json!({
                    "threadId": self.thread, "turnId": self.turn_id(), "itemId": "item-w", "command": "make clean",
                }));
                std::thread::sleep(Duration::from_millis(100));
                self.notify("serverRequest/resolved", json!({"threadId": self.thread, "requestId": 950}));
                let mut declined = item;
                declined["status"] = json!("declined");
                self.item(false, declined);
                self.turn_ended("completed", None);
            }
            "error" => {
                self.notify(
                    "error",
                    json!({"error": {"message": "The model is overloaded."}, "willRetry": true}),
                );
                self.turn_ended("failed", Some("The model is overloaded."));
            }
            "slow" => {
                self.say("Starting a long task.");
                let started = Instant::now();
                while started.elapsed() < Duration::from_secs(60) {
                    match self.input.recv_timeout(Duration::from_millis(50)) {
                        Ok(Some(message))
                            if message.get("method").and_then(Value::as_str) == Some("turn/interrupt") =>
                        {
                            out(json!({"id": message.get("id"), "result": {}}));
                            return self.turn_ended("interrupted", None);
                        }
                        Ok(Some(_)) | Err(RecvTimeoutError::Timeout) => {}
                        Ok(None) | Err(RecvTimeoutError::Disconnected) => std::process::exit(0),
                    }
                }
                self.turn_ended("completed", None);
            }
            "crash" => {
                self.say("Working.");
                eprintln!("made-up agent: something broke");
                std::process::exit(3);
            }
            "garbage" => {
                raw("this is not json");
                raw("[1, 2, 3]");
                self.notify("weather/updated", json!({"sky": "grey"}));
                self.say("Still here.");
                self.turn_ended("completed", None);
            }
            "hang" => loop {
                if !matches!(self.input.recv(), Ok(Some(_))) {
                    std::process::exit(0);
                }
            },
            _ => {
                self.say("Hello. I read the request.");
                self.notify(
                    "thread/tokenUsage/updated",
                    json!({
                        "threadId": self.thread, "turnId": self.turn_id(),
                        "tokenUsage": {"total": {"inputTokens": 10, "outputTokens": 5}},
                    }),
                );
                self.turn_ended("completed", None);
            }
        }
    }
}
