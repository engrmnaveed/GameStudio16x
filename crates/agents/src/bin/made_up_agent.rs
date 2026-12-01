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
                    println!(r#"{{"authMethod":"claude.ai","configDirectory":"~/.claude"}}"#);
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
        let mut claude =
            Claude { session, url, authorization, input: input(), started: false, settings: &self.settings };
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
            url,
            authorization: format!("Bearer {token}"),
            input: input(),
            thread: String::new(),
            turn: 0,
            settings: &self.settings,
            folder: self.folder.clone(),
        };
        codex.run();
    }
}

/// A call of the bridge's tool over HTTP, as an agent makes it. Whether it was answered with 200,
/// and what came back.
fn call_bridge(url: &str, authorization: &str, tool: &str) -> (bool, String) {
    let Some(rest) = url.strip_prefix("http://") else { return (false, format!("not an address: {url}")) };
    let (host, path) =
        rest.split_once('/').map_or((rest, "/".to_string()), |(host, path)| (host, format!("/{path}")));
    let body =
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": {}}})
            .to_string();
    let attempt = || -> std::io::Result<String> {
        let mut stream = std::net::TcpStream::connect(host)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let request = format!(
            "POST {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {authorization}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        // In one write, as a client sends a request.
        stream.write_all(request.as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    };
    match attempt() {
        Ok(answer) => {
            let ok = answer.lines().next().is_some_and(|status| status.contains(" 200 "));
            let body = answer.split_once("\r\n\r\n").map_or("", |(_, body)| body).to_owned();
            (ok, body)
        }
        Err(error) => (false, format!("the bridge could not be reached: {error}")),
    }
}

struct Claude<'a> {
    session: String,
    url: String,
    authorization: String,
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
                    self.play(words_of(&text));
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

    fn play(&self, play: &str) {
        let cwd = std::env::current_dir().unwrap_or_default();
        match play {
            "bridge" => {
                self.tool_use("toolu-b", "mcp__gamestudio16x__test", &json!({}));
                let (ok, body) = call_bridge(&self.url, &self.authorization, "test");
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
    url: String,
    authorization: String,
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
                let (ok, body) = call_bridge(&self.url, &self.authorization, "test");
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
