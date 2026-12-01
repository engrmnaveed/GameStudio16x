//! Claude Code, by its command line read as a stream.
//!
//! NEVER RUN AGAINST THE REAL PROGRAM. Claude Code was not installed where this
//! was written. Every flag and every message below is taken from its maker's
//! documentation and from the maker's published Agent SDK, read on 2026-12-01
//! (the pages are cited in decision 0007), and proven only against the made-up
//! agent in `src/bin/made_up_agent.rs`. `docs/agents-checklist.md` lists what
//! to run on the day it is installed.
//!
//! How it is started, for one project:
//!
//! ```text
//! claude -p --output-format stream-json --verbose --input-format stream-json
//!        --mcp-config <file> --strict-mcp-config
//!        --permission-mode default --permission-prompt-tool stdio [--resume=<id>]
//! ```
//!
//! - `--mcp-config <file>` with `--strict-mcp-config`: the bridge, for this run,
//!   and no other tool server. The file is written into the studio's own folder
//!   for the run, outside the project, so the bridge's token is not on the
//!   command line, and it is removed once Claude Code has read it.
//! - `--permission-mode default`: Claude Code asks before it changes a file or
//!   runs a command, whatever its own settings say.
//! - `--permission-prompt-tool stdio`: each request for permission arrives on
//!   the stream as a `control_request` of subtype `can_use_tool`, and the answer
//!   goes back as a `control_response`, as the maker's Agent SDK does it.
//!
//! What it prints, one JSON object a line: `system` (`init` names the session,
//! the version and the tool servers), `assistant` (text and `tool_use` blocks),
//! `user` (`tool_result` blocks), `result` (the end of a turn, with the costs it
//! reports), `control_request`, `control_cancel_request`, `control_response`.
//! Anything else is skipped; a line that is not JSON is told once.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::bridge::{self, Bridge};
use crate::process::{GRACE, Line, Running};
use crate::program::{self, SHORT};
use crate::version::{self, Known, Version};
use crate::{Adapter, Decision, Event, Found, Installed, Refusal, Session, SignIn, Start, clip, words};

const NAME: &str = "Claude Code";

/// The versions the studio knows. The documentation of 2026-12-01 describes the 2.1 line and
/// names 2.1.268 as the first with the `auth status` it asks; the handover saw 2.1.330.
const KNOWN: Known = Known { from: Version(2, 1, 268), below: Version(2, 2, 0) };

/// Each flag the studio passes. `--help` must list every one of them.
const FLAGS: [&str; 9] = [
    "--print",
    "--output-format",
    "--input-format",
    "--verbose",
    "--mcp-config",
    "--strict-mcp-config",
    "--permission-mode",
    "--permission-prompt-tool",
    "--resume",
];

/// The longest text kept of what came back from one tool.
const CAME_BACK_LIMIT: usize = 4000;

#[derive(Default)]
pub struct ClaudeCode {
    program: Mutex<Option<PathBuf>>,
}

impl ClaudeCode {
    fn program(&self) -> Option<PathBuf> {
        if let Some(chosen) = self.program.lock().ok().and_then(|program| program.clone()) {
            return chosen.is_file().then_some(chosen);
        }
        // Where the maker's installers put it, after the `PATH`: the same places its Agent SDK looks.
        let places: Vec<PathBuf> = program::home()
            .map(|home| {
                [".local/bin", ".claude/local", ".npm-global/bin", "node_modules/.bin", ".yarn/bin"]
                    .iter()
                    .map(|place| home.join(place))
                    .collect()
            })
            .unwrap_or_default();
        let fixed = [PathBuf::from("/usr/local/bin"), PathBuf::from("/opt/homebrew/bin")];
        program::locate("claude", &[places, fixed.to_vec()].concat())
    }
}

impl Adapter for ClaudeCode {
    fn id(&self) -> &'static str {
        "claude-code"
    }

    fn name(&self) -> &'static str {
        NAME
    }

    fn install_page(&self) -> &'static str {
        "https://code.claude.com/docs/en/setup"
    }

    fn use_program(&self, program: Option<&Path>) {
        if let Ok(mut chosen) = self.program.lock() {
            *chosen = program.map(Path::to_path_buf);
        }
    }

    fn find(&self) -> Found {
        let Some(program) = self.program() else { return Found::NotInstalled };
        let unusable = |reason: String| Found::Unusable { reason };
        let printed = match program::ask(&program, &["--version"], SHORT) {
            Ok(output) => output.stdout,
            Err(error) => return unusable(format!("{NAME} could not be asked its version: {error}.")),
        };
        let version = match version::check(NAME, &printed, KNOWN) {
            Ok(version) => version,
            Err(reason) => return unusable(reason),
        };
        let help = match program::ask(&program, &["--help"], SHORT) {
            Ok(output) => format!("{}\n{}", output.stdout, output.stderr),
            Err(error) => return unusable(format!("{NAME} could not be asked what it offers: {error}.")),
        };
        if let Some(missing) = FLAGS.iter().find(|flag| !offers(&help, flag)) {
            return unusable(format!(
                "{NAME} {version} does not offer `{missing}`, which the studio needs to start it. The studio knows {NAME} {}.",
                KNOWN.words()
            ));
        }
        Found::Installed(Installed { program, version: version.to_string() })
    }

    /// `claude auth status` prints JSON and exits with 0 when signed in, 1 when not. Only the exit
    /// code and the kind of sign-in (`authMethod`) are read; the rest of what it prints is dropped.
    fn signed_in(&self, installed: &Installed) -> SignIn {
        match program::ask(&installed.program, &["auth", "status"], SHORT) {
            Ok(output) if output.code == Some(0) => {
                let how = serde_json::from_str::<Value>(&output.stdout)
                    .ok()
                    .and_then(|status| status.get("authMethod").and_then(Value::as_str).map(str::to_owned))
                    .filter(|how| how != "none");
                SignIn::Yes { how }
            }
            Ok(output) if output.code == Some(1) => SignIn::No,
            Ok(output) => SignIn::Unknown {
                reason: format!(
                    "`claude auth status` ended with {}: {}",
                    output.code.map_or("a signal".to_string(), |code| format!("code {code}")),
                    program::first_line(&format!("{}\n{}", output.stderr, output.stdout))
                ),
            },
            Err(error) => SignIn::Unknown { reason: format!("`claude auth status` {error}.") },
        }
    }

    fn start(&self, installed: &Installed, start: Start) -> Result<Box<dyn Session>, Refusal> {
        if !start.project.is_dir() {
            return Err(Refusal("The project's folder is not there, so no agent is started in it.".into()));
        }
        let config = write_bridge_config(&start.scratch, &start.bridge)?;
        let mut args: Vec<String> = [
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--input-format",
            "stream-json",
            "--mcp-config",
        ]
        .iter()
        .map(|arg| arg.to_string())
        .collect();
        args.push(config.to_string_lossy().into_owned());
        args.extend(
            ["--strict-mcp-config", "--permission-mode", "default", "--permission-prompt-tool", "stdio"]
                .iter()
                .map(|arg| arg.to_string()),
        );
        if let Some(id) = &start.resume {
            if !plain_id(id) {
                let _ = std::fs::remove_file(&config);
                return Err(Refusal("The conversation's id is not one the studio can pass on.".into()));
            }
            // One word, so an id can never be read as a flag of its own.
            args.push(format!("--resume={id}"));
        }
        let running = match Running::spawn(&installed.program, &args, &start.project, &[]) {
            Ok(running) => running,
            Err(error) => {
                let _ = std::fs::remove_file(&config);
                return Err(Refusal(format!("{NAME} could not be started: {error}.")));
            }
        };
        let shared = Arc::new(Mutex::new(State {
            session: start.resume.clone(),
            asks: HashMap::new(),
            tools: HashMap::new(),
            config: Some(config),
            told_unreadable: false,
            failure: None,
        }));
        let reader =
            Reader { shared: shared.clone(), running: running.clone(), project: start.project.clone() };
        let on_event = start.on_event;
        running.read(move |line| reader.line(line, &on_event));
        let session = ClaudeSession { running, shared };
        // The control protocol starts with `initialize`, as the Agent SDK starts it.
        session.control(json!({"subtype": "initialize", "hooks": null}));
        Ok(Box::new(session))
    }
}

/// `--help` lists the flag as a word of its own.
fn offers(help: &str, flag: &str) -> bool {
    help.match_indices(flag).any(|(at, _)| {
        let next = help[at + flag.len()..].chars().next();
        !next.is_some_and(|c| c.is_alphanumeric() || c == '-')
    })
}

fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// The bridge, as Claude Code's own configuration of tool servers, in a file only the person can
/// read, in the studio's folder for this run.
fn write_bridge_config(scratch: &Path, bridge: &Bridge) -> Result<PathBuf, Refusal> {
    static RUN: AtomicU64 = AtomicU64::new(0);
    let failed =
        |error: std::io::Error| Refusal(format!("The bridge could not be handed to {NAME}: {error}."));
    std::fs::create_dir_all(scratch).map_err(failed)?;
    let path = scratch.join(format!(
        "claude-tool-servers-{}-{}.json",
        std::process::id(),
        RUN.fetch_add(1, Ordering::Relaxed)
    ));
    let config = json!({
        "mcpServers": {
            bridge::SERVER_NAME: {
                "type": "http",
                "url": bridge.url,
                "headers": { "Authorization": format!("Bearer {}", bridge.token) },
            }
        }
    });
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path).map_err(failed)?;
    std::io::Write::write_all(&mut file, config.to_string().as_bytes()).map_err(failed)?;
    Ok(path)
}

struct State {
    /// The session id Claude Code gave, to resume by.
    session: Option<String>,
    /// Requests for permission not answered yet: their input, to send back as it was.
    asks: HashMap<String, Value>,
    /// Tools in use, by `tool_use` id: the tool and the file it changes, if it changes one.
    tools: HashMap<String, Option<String>>,
    /// The configuration file of this run, until Claude Code has read it.
    config: Option<PathBuf>,
    told_unreadable: bool,
    /// Why the studio ended the run, when it ended it for a reason.
    failure: Option<String>,
}

impl State {
    fn forget_config(&mut self) {
        if let Some(config) = self.config.take() {
            let _ = std::fs::remove_file(config);
        }
    }
}

struct ClaudeSession {
    running: Arc<Running>,
    shared: Arc<Mutex<State>>,
}

static REQUESTS: AtomicU64 = AtomicU64::new(1);

impl ClaudeSession {
    fn control(&self, request: Value) {
        let id = format!("req_{}_{:08x}", REQUESTS.fetch_add(1, Ordering::Relaxed), std::process::id());
        let _ = self.running.write(&json!({"type": "control_request", "request_id": id, "request": request}));
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Session for ClaudeSession {
    fn send(&mut self, words: &str) -> Result<(), Refusal> {
        let session = self.state().session.clone().unwrap_or_else(|| "default".into());
        let message = json!({
            "type": "user",
            "message": { "role": "user", "content": words },
            "parent_tool_use_id": null,
            "session_id": session,
        });
        self.running
            .write(&message)
            .map_err(|error| Refusal(format!("{NAME} did not take the message: {error}.")))
    }

    fn answer(&mut self, ask: &str, decision: Decision) -> Result<(), Refusal> {
        let Some(input) = self.state().asks.remove(ask) else {
            return Err(Refusal(format!("{NAME} is not asking that any more.")));
        };
        let response = match decision {
            Decision::Allow => json!({"behavior": "allow", "updatedInput": input}),
            Decision::Deny => json!({"behavior": "deny", "message": "The producer did not allow this."}),
        };
        let reply = json!({
            "type": "control_response",
            "response": { "subtype": "success", "request_id": ask, "response": response },
        });
        self.running
            .write(&reply)
            .map_err(|error| Refusal(format!("{NAME} did not take the answer: {error}.")))
    }

    fn stop(&mut self) {
        self.control(json!({"subtype": "interrupt"}));
        self.running.stop(GRACE);
        self.state().forget_config();
    }

    fn resume_id(&self) -> Option<String> {
        self.state().session.clone()
    }

    fn pid(&self) -> u32 {
        self.running.pid()
    }
}

impl Drop for ClaudeSession {
    fn drop(&mut self) {
        self.running.stop(GRACE);
        self.state().forget_config();
    }
}

/// Reads Claude Code's stream on the reading thread and tells the studio what happened.
struct Reader {
    shared: Arc<Mutex<State>>,
    running: Arc<Running>,
    project: PathBuf,
}

impl Reader {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn line(&self, line: Line, tell: &dyn Fn(Event)) {
        match line {
            Line::Text(text) => match serde_json::from_str::<Value>(&text) {
                Ok(message) if message.get("type").and_then(Value::as_str).is_some() => {
                    self.message(&message, tell)
                }
                _ => self.unreadable(tell),
            },
            Line::TooLong(bytes) => tell(Event::Note {
                text: format!(
                    "{NAME} printed a line of {bytes} bytes, longer than the studio reads; it was skipped."
                ),
            }),
            Line::End { code, stopped, last_words } => {
                let failure = self.state().failure.take();
                self.state().forget_config();
                let reason = match (failure, stopped) {
                    (Some(failure), _) => Some(failure),
                    (None, true) => None,
                    (None, false) => Some(ended(code, &last_words)),
                };
                tell(Event::Ended { reason });
            }
        }
    }

    fn unreadable(&self, tell: &dyn Fn(Event)) {
        let mut state = self.state();
        if !state.told_unreadable {
            state.told_unreadable = true;
            drop(state);
            tell(Event::Note {
                text: format!(
                    "{NAME} printed something that is not its stream of events; the studio skipped it."
                ),
            });
        }
    }

    fn message(&self, message: &Value, tell: &dyn Fn(Event)) {
        let kind = message.get("type").and_then(Value::as_str).unwrap_or_default();
        let subtype = message.get("subtype").and_then(Value::as_str).unwrap_or_default();
        match (kind, subtype) {
            ("system", "init") => self.init(message, tell),
            ("system", "api_retry") => tell(Event::Note {
                text: format!(
                    "{NAME} is trying again ({}), attempt {} of {}.",
                    message.get("error").and_then(Value::as_str).unwrap_or("an error"),
                    number(message, "attempt"),
                    number(message, "max_retries"),
                ),
            }),
            ("system", "permission_denied") => tell(Event::Note {
                text: format!(
                    "{NAME} was not allowed to use `{}`.",
                    message.get("tool_name").and_then(Value::as_str).unwrap_or("a tool")
                ),
            }),
            ("assistant", _) => self.assistant(message, tell),
            ("user", _) => self.user(message, tell),
            ("result", _) => self.result(message, tell),
            ("control_request", _) => self.control_request(message, tell),
            ("control_cancel_request", _) => {
                if let Some(id) = message.get("request_id").and_then(Value::as_str)
                    && self.state().asks.remove(id).is_some()
                {
                    tell(Event::Withdrawn { id: id.to_owned() });
                }
            }
            ("control_response", _) => {
                let response = message.get("response");
                if response.and_then(|r| r.get("subtype")).and_then(Value::as_str) == Some("error") {
                    let error = response.and_then(|r| r.get("error")).and_then(Value::as_str).unwrap_or("");
                    tell(Event::Note {
                        text: format!("{NAME} refused a request of the studio: {}", clip(error, 200)),
                    });
                }
            }
            // Messages the studio has no use for: partial text, hooks, tasks, status.
            _ => {}
        }
    }

    fn init(&self, message: &Value, tell: &dyn Fn(Event)) {
        let session = message.get("session_id").and_then(Value::as_str).unwrap_or_default().to_owned();
        let version = message.get("claude_code_version").and_then(Value::as_str).map(str::to_owned);
        {
            let mut state = self.state();
            if !session.is_empty() {
                state.session = Some(session.clone());
            }
            // Claude Code has read the bridge's configuration by now.
            state.forget_config();
        }
        tell(Event::Started { session, version });
        let servers = message.get("mcp_servers").and_then(Value::as_array).cloned().unwrap_or_default();
        let named = |server: &Value| server.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
        if let Some(other) = servers.iter().map(named).find(|name| name != bridge::SERVER_NAME) {
            self.fail(format!(
                "{NAME} started the tool server `{other}` beside the studio's bridge. An agent the studio starts uses the bridge alone, so the studio stopped it."
            ));
            return;
        }
        let bridge = servers.iter().find(|server| named(server) == bridge::SERVER_NAME);
        let status = bridge.and_then(|server| server.get("status")).and_then(Value::as_str);
        if status != Some("connected") {
            tell(Event::Note {
                text: format!(
                    "The studio's bridge did not connect to {NAME} ({}). It can still work on the files, without the studio's tools.",
                    status.map_or("it was not listed".to_string(), |status| format!("it said `{status}`"))
                ),
            });
        }
    }

    /// End the run for a reason the producer is told.
    fn fail(&self, reason: String) {
        self.state().failure = Some(reason);
        // Stopping from the reading thread is safe: it waits for the process, never for itself.
        self.running.stop(GRACE);
    }

    fn assistant(&self, message: &Value, tell: &dyn Fn(Event)) {
        if let Some(error) = message.get("error").and_then(Value::as_str) {
            tell(Event::Note { text: format!("{NAME} reported `{error}`.") });
        }
        for block in blocks(message) {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => {
                    let text = block.get("text").and_then(Value::as_str).unwrap_or("").trim();
                    if !text.is_empty() {
                        tell(Event::Said { text: text.to_owned() });
                    }
                }
                Some("tool_use") => {
                    let id = block.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
                    let tool = block.get("name").and_then(Value::as_str).unwrap_or("a tool");
                    let input = block.get("input").cloned().unwrap_or(Value::Null);
                    self.state().tools.insert(id.clone(), words::claude_changes(tool, &input));
                    tell(Event::Ran { id, action: words::claude(tool, &input, &self.project), input });
                }
                // Its reasoning is its own; the studio shows what it does.
                _ => {}
            }
        }
    }

    fn user(&self, message: &Value, tell: &dyn Fn(Event)) {
        for block in blocks(message) {
            if block.get("type").and_then(Value::as_str) != Some("tool_result") {
                continue;
            }
            let id = block.get("tool_use_id").and_then(Value::as_str).unwrap_or_default().to_owned();
            let ok = !block.get("is_error").and_then(Value::as_bool).unwrap_or(false);
            let text = clip(&words::flatten(block.get("content").unwrap_or(&Value::Null)), CAME_BACK_LIMIT);
            let changed = self.state().tools.remove(&id).flatten();
            tell(Event::CameBack { id, ok, text });
            if let (true, Some(file)) = (ok, changed) {
                tell(Event::Changed { files: vec![words::place(&file, &self.project).0] });
            }
        }
    }

    fn result(&self, message: &Value, tell: &dyn Fn(Event)) {
        if let Some(session) = message.get("session_id").and_then(Value::as_str) {
            self.state().session = Some(session.to_owned());
        }
        let mut items = Vec::new();
        for name in ["total_cost_usd", "num_turns", "duration_ms"] {
            if let Some(value) = message.get(name).filter(|value| value.is_number()) {
                items.push((name.to_owned(), value.to_string()));
            }
        }
        if let Some(usage) = message.get("usage").and_then(Value::as_object) {
            for (name, value) in usage.iter().filter(|(_, value)| value.is_number()) {
                items.push((format!("usage.{name}"), value.to_string()));
            }
        }
        if !items.is_empty() {
            tell(Event::Reported { items });
        }
        let subtype = message.get("subtype").and_then(Value::as_str).unwrap_or("");
        let is_error = message.get("is_error").and_then(Value::as_bool).unwrap_or(subtype != "success");
        if subtype == "success" && !is_error {
            tell(Event::TurnEnded { ok: true, reason: None });
            return;
        }
        let errors: Vec<&str> = message
            .get("errors")
            .and_then(Value::as_array)
            .map(|errors| errors.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let detail = if errors.is_empty() {
            message.get("result").and_then(Value::as_str).map(|text| clip(text, 300)).unwrap_or_default()
        } else {
            clip(&errors.join(" "), 300)
        };
        let what = match subtype {
            "error_max_turns" => format!("{NAME} stopped: it reached its limit of turns."),
            "error_max_budget_usd" => format!("{NAME} stopped: it reached its budget."),
            "error_during_execution" => format!("{NAME} could not finish."),
            "success" => format!("{NAME} reported an error."),
            other => format!("{NAME} ended the request with `{other}`."),
        };
        let reason = if detail.is_empty() { what } else { format!("{what} It said: {detail}") };
        tell(Event::TurnEnded { ok: false, reason: Some(reason) });
    }

    fn control_request(&self, message: &Value, tell: &dyn Fn(Event)) {
        let id = message.get("request_id").and_then(Value::as_str).unwrap_or_default().to_owned();
        let request = message.get("request").cloned().unwrap_or(Value::Null);
        let subtype = request.get("subtype").and_then(Value::as_str).unwrap_or("");
        if subtype != "can_use_tool" {
            // Nothing the studio does not understand is answered yes.
            let _ = self.running.write(&json!({
                "type": "control_response",
                "response": {
                    "subtype": "error",
                    "request_id": id,
                    "error": format!("GameStudio16x does not answer `{subtype}`."),
                },
            }));
            return;
        }
        let tool = request.get("tool_name").and_then(Value::as_str).unwrap_or("a tool");
        let input = request.get("input").cloned().unwrap_or(Value::Null);
        let reason = ["decision_reason", "description", "title"]
            .iter()
            .find_map(|key| request.get(*key).and_then(Value::as_str))
            .map(str::to_owned);
        let mut action = words::claude(tool, &input, &self.project);
        if let Some(blocked) = request.get("blocked_path").and_then(Value::as_str) {
            let (place, outside) = words::place(blocked, &self.project);
            action.outside_project |= outside;
            if action.subject.is_none() {
                action.subject = Some(place);
            }
        }
        self.state().asks.insert(id.clone(), input.clone());
        tell(Event::Asks { id, action, reason, input });
    }
}

fn blocks(message: &Value) -> Vec<Value> {
    match message.get("message").and_then(|inner| inner.get("content")) {
        Some(Value::Array(blocks)) => blocks.clone(),
        Some(Value::String(text)) => vec![json!({"type": "text", "text": text})],
        _ => Vec::new(),
    }
}

fn number(message: &Value, key: &str) -> String {
    message.get(key).filter(|value| value.is_number()).map_or("?".to_string(), Value::to_string)
}

/// Why the process ended when nobody asked it to.
fn ended(code: Option<i32>, last_words: &[String]) -> String {
    let how = match code {
        Some(0) => format!("{NAME} ended by itself"),
        Some(code) => format!("{NAME} stopped with exit code {code}"),
        None => format!("{NAME} was ended by the system"),
    };
    match last_words.last() {
        Some(last) => format!("{how}. It last wrote: {last}"),
        None => format!("{how}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_is_offered_only_as_a_word_of_its_own() {
        let help = "  --mcp-config <configs...>  Load MCP servers\n  --strict-mcp-config  Only those\n";
        assert!(offers(help, "--mcp-config"));
        assert!(offers(help, "--strict-mcp-config"));
        assert!(!offers("  --mcp-config-file <x>\n", "--mcp-config"));
        assert!(!offers(help, "--resume"));
    }

    #[test]
    fn only_plain_ids_are_passed_on() {
        assert!(plain_id("1f0c9a3e-77b2-4f7e-9c4d-0e1a2b3c4d5e"));
        assert!(!plain_id("--dangerously-skip-permissions x"));
        assert!(!plain_id(""));
    }
}
