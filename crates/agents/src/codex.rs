//! Codex, by its command line: `codex app-server`, read as a stream.
//!
//! NEVER RUN AGAINST THE REAL PROGRAM. Codex was not installed where this was
//! written. Every flag, method and field below is taken from its maker's
//! documentation, read on 2026-12-01 (cited in decision 0007), and proven only
//! against the made-up agent in `src/bin/made_up_agent.rs`. Two things the
//! documentation read did not settle are marked GUESSED where they are used:
//! how a `-c` override of a whole table behaves, and the form of the reply to a
//! request for approval. `docs/agents-checklist.md` lists what to run on the
//! day Codex is installed.
//!
//! Why the app server and not `codex exec --json`: `exec` cannot ask anyone for
//! approval (it runs in a sandbox, or sends approvals to an automatic review),
//! and the studio must pass every request for permission to the producer. The
//! app server sends those requests to its client and waits for the answer.
//!
//! How it is started, for one project:
//!
//! ```text
//! codex -c 'mcp_servers={gamestudio16x={url="…",bearer_token_env_var="GS16X_BRIDGE_TOKEN",required=true}}' app-server
//! ```
//!
//! with the bridge's token in that variable of the agent's environment only, so
//! it is never on a command line. The `-c` value replaces the whole table of
//! tool servers for this run, so the bridge is the only one (GUESSED, see
//! above); the adapter also watches which tool servers start, and stops Codex if
//! any other does.
//!
//! The conversation is JSON-RPC, one object a line, without the `"jsonrpc"`
//! field: `initialize`, `initialized`, then `thread/start` (or `thread/resume`)
//! in the project folder with Codex's own posture for asking (`on-request`, in a
//! `workspace-write` sandbox), then a `turn/start` for each message. Codex tells
//! what it does with `item/started` and `item/completed`, ends a turn with
//! `turn/completed`, and asks with `item/commandExecution/requestApproval` and
//! `item/fileChange/requestApproval`. Anything else it asks is answered "no",
//! never "yes".

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{Value, json};

use crate::bridge::{self, Bridge};
use crate::process::{GRACE, Line, Running};
use crate::program::{self, SHORT};
use crate::version::{self, Known, Version};
use crate::{
    Action, Adapter, Decision, Event, Found, Installed, Refusal, Session, SignIn, Start, clip, words,
};

const NAME: &str = "Codex";

/// The versions the studio knows. The documentation of 2026-12-01 names no version; the latest
/// release found that day was 0.162.1, so the studio knows the 0.x line from 0.162.
const KNOWN: Known = Known { from: Version(0, 162, 0), below: Version(1, 0, 0) };

/// What `codex --help` must list.
const OFFERS: [&str; 3] = ["app-server", "login", "--config"];

/// The variable of Codex's environment that holds the bridge's token, for this run only.
const TOKEN_VARIABLE: &str = "GS16X_BRIDGE_TOKEN";

const CAME_BACK_LIMIT: usize = 4000;

/// Ids of the studio's own requests.
const INITIALIZE: u64 = 0;
const THREAD: u64 = 1;

#[derive(Default)]
pub struct Codex {
    program: Mutex<Option<PathBuf>>,
}

impl Codex {
    fn program(&self) -> Option<PathBuf> {
        if let Some(chosen) = self.program.lock().ok().and_then(|program| program.clone()) {
            return chosen.is_file().then_some(chosen);
        }
        // After the `PATH`: where npm and Homebrew put it.
        let mut places: Vec<PathBuf> = program::home()
            .map(|home| [".npm-global/bin", ".local/bin"].iter().map(|place| home.join(place)).collect())
            .unwrap_or_default();
        places.extend([PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")]);
        program::locate("codex", &places)
    }
}

impl Adapter for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn name(&self) -> &'static str {
        NAME
    }

    fn install_page(&self) -> &'static str {
        "https://developers.openai.com/codex/cli"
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
        if let Some(missing) = OFFERS.iter().find(|word| !help.contains(*word)) {
            return unusable(format!(
                "{NAME} {version} does not offer `{missing}`, which the studio needs to start it. The studio knows {NAME} {}.",
                KNOWN.words()
            ));
        }
        match program::ask(&program, &["app-server", "--help"], SHORT) {
            Ok(output) if output.code == Some(0) => {}
            _ => {
                return unusable(format!(
                    "{NAME} {version} does not answer `codex app-server --help`, so the studio cannot hold a conversation with it."
                ));
            }
        }
        Found::Installed(Installed { program, version: version.to_string() })
    }

    /// `codex login status` exits with 0 when it is signed in. What it prints is for people and is
    /// not read.
    fn signed_in(&self, installed: &Installed) -> SignIn {
        match program::ask(&installed.program, &["login", "status"], SHORT) {
            Ok(output) if output.code == Some(0) => SignIn::Yes { how: None },
            Ok(output) if output.code.is_some() => SignIn::No,
            Ok(_) => SignIn::Unknown { reason: "`codex login status` was ended by the system.".into() },
            Err(error) => SignIn::Unknown { reason: format!("`codex login status` {error}.") },
        }
    }

    fn start(&self, installed: &Installed, start: Start) -> Result<Box<dyn Session>, Refusal> {
        if !start.project.is_dir() {
            return Err(Refusal("The project's folder is not there, so no agent is started in it.".into()));
        }
        if let Some(id) = &start.resume
            && !plain_id(id)
        {
            return Err(Refusal("The conversation's id is not one the studio can pass on.".into()));
        }
        let args = vec!["-c".to_string(), tool_servers(&start.bridge), "app-server".to_string()];
        let running = Running::spawn(
            &installed.program,
            &args,
            &start.project,
            &[(TOKEN_VARIABLE, &start.bridge.token)],
        )
        .map_err(|error| Refusal(format!("{NAME} could not be started: {error}.")))?;
        let shared = Arc::new(Mutex::new(State {
            next_id: THREAD + 1,
            thread: None,
            turn: None,
            waiting: Vec::new(),
            asks: HashMap::new(),
            items: HashMap::new(),
            told_unreadable: false,
            failure: None,
        }));
        let reader =
            Reader { shared: shared.clone(), running: running.clone(), project: start.project.clone() };
        let on_event = start.on_event;
        running.read(move |line| reader.line(line, &on_event));
        let project = start.project.to_string_lossy().into_owned();
        let thread = match &start.resume {
            Some(id) => json!({"method": "thread/resume", "id": THREAD, "params": {"threadId": id}}),
            None => json!({
                "method": "thread/start",
                "id": THREAD,
                "params": { "cwd": project, "approvalPolicy": "on-request", "sandbox": "workspace-write" },
            }),
        };
        let opening = [
            json!({
                "method": "initialize",
                "id": INITIALIZE,
                "params": { "clientInfo": {
                    "name": "gamestudio16x",
                    "title": "GameStudio16x",
                    "version": env!("CARGO_PKG_VERSION"),
                } },
            }),
            json!({"method": "initialized", "params": {}}),
            thread,
        ];
        for message in opening {
            running
                .write(&message)
                .map_err(|error| Refusal(format!("{NAME} did not start a conversation: {error}.")))?;
        }
        Ok(Box::new(CodexSession { running, shared }))
    }
}

/// The bridge as Codex's table of tool servers, in TOML, for `-c`. The bridge's address was
/// checked to hold no quote or backslash, so it is written as it is.
fn tool_servers(bridge: &Bridge) -> String {
    format!(
        "mcp_servers={{{}={{url=\"{}\",bearer_token_env_var=\"{TOKEN_VARIABLE}\",required=true}}}}",
        bridge::SERVER_NAME,
        bridge.url
    )
}

fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

struct Ask {
    /// The id of Codex's request, to answer it by.
    rpc: Value,
}

struct State {
    next_id: u64,
    thread: Option<String>,
    turn: Option<String>,
    /// Messages sent before the thread was known, sent as soon as it is.
    waiting: Vec<String>,
    asks: HashMap<String, Ask>,
    /// Items Codex started, by id, for the words of a request about them.
    items: HashMap<String, Value>,
    told_unreadable: bool,
    failure: Option<String>,
}

impl State {
    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn turn_start(&mut self, thread: &str, words: &str) -> Value {
        json!({
            "method": "turn/start",
            "id": self.id(),
            "params": { "threadId": thread, "input": [{ "type": "text", "text": words }] },
        })
    }
}

fn lock(shared: &Mutex<State>) -> MutexGuard<'_, State> {
    shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct CodexSession {
    running: Arc<Running>,
    shared: Arc<Mutex<State>>,
}

impl Session for CodexSession {
    fn send(&mut self, words: &str) -> Result<(), Refusal> {
        let message = {
            let mut state = lock(&self.shared);
            match state.thread.clone() {
                Some(thread) => state.turn_start(&thread, words),
                None => {
                    state.waiting.push(words.to_owned());
                    return Ok(());
                }
            }
        };
        self.running
            .write(&message)
            .map_err(|error| Refusal(format!("{NAME} did not take the message: {error}.")))
    }

    fn answer(&mut self, ask: &str, decision: Decision) -> Result<(), Refusal> {
        let Some(found) = lock(&self.shared).asks.remove(ask) else {
            return Err(Refusal(format!("{NAME} is not asking that any more.")));
        };
        // GUESSED: the reply's form, `{"decision": …}`, is not in the pages read; the decisions'
        // words (`accept`, `decline`) are.
        let decision = match decision {
            Decision::Allow => "accept",
            Decision::Deny => "decline",
        };
        let reply = json!({"id": found.rpc, "result": {"decision": decision}});
        self.running
            .write(&reply)
            .map_err(|error| Refusal(format!("{NAME} did not take the answer: {error}.")))
    }

    fn stop(&mut self) {
        let interrupt = {
            let mut state = lock(&self.shared);
            match (state.thread.clone(), state.turn.clone()) {
                (Some(thread), Some(turn)) => Some(json!({
                    "method": "turn/interrupt",
                    "id": state.id(),
                    "params": { "threadId": thread, "turnId": turn },
                })),
                _ => None,
            }
        };
        if let Some(interrupt) = interrupt {
            let _ = self.running.write(&interrupt);
        }
        self.running.stop(GRACE);
    }

    fn resume_id(&self) -> Option<String> {
        lock(&self.shared).thread.clone()
    }

    fn pid(&self) -> u32 {
        self.running.pid()
    }
}

impl Drop for CodexSession {
    fn drop(&mut self) {
        self.running.stop(GRACE);
    }
}

struct Reader {
    shared: Arc<Mutex<State>>,
    running: Arc<Running>,
    project: PathBuf,
}

impl Reader {
    fn line(&self, line: Line, tell: &dyn Fn(Event)) {
        match line {
            Line::Text(text) => match serde_json::from_str::<Value>(&text) {
                Ok(message) if message.is_object() => self.message(&message, tell),
                _ => self.unreadable(tell),
            },
            Line::TooLong(bytes) => tell(Event::Note {
                text: format!(
                    "{NAME} printed a line of {bytes} bytes, longer than the studio reads; it was skipped."
                ),
            }),
            Line::End { code, stopped, last_words } => {
                let failure = lock(&self.shared).failure.take();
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
        let mut state = lock(&self.shared);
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

    fn fail(&self, reason: String) {
        lock(&self.shared).failure = Some(reason);
        self.running.stop(GRACE);
    }

    fn message(&self, message: &Value, tell: &dyn Fn(Event)) {
        let method = message.get("method").and_then(Value::as_str);
        let id = message.get("id");
        match (method, id) {
            (Some(method), Some(id)) => self.request(method, id, message.get("params"), tell),
            (Some(method), None) => {
                self.notification(method, message.get("params").unwrap_or(&Value::Null), tell)
            }
            (None, Some(id)) => self.response(id, message, tell),
            (None, None) => self.unreadable(tell),
        }
    }

    /// The answer to one of the studio's own requests.
    fn response(&self, id: &Value, message: &Value, tell: &dyn Fn(Event)) {
        if let Some(error) = message.get("error") {
            let said = error.get("message").and_then(Value::as_str).unwrap_or("no reason given");
            let what = match id.as_u64() {
                Some(INITIALIZE) => "refused to start a conversation with the studio",
                Some(THREAD) => "could not open the conversation in the project",
                _ => "refused a request of the studio",
            };
            let reason = format!("{NAME} {what}. It said: {}", clip(said, 300));
            if matches!(id.as_u64(), Some(INITIALIZE | THREAD)) {
                self.fail(reason);
            } else {
                tell(Event::TurnEnded { ok: false, reason: Some(reason) });
            }
            return;
        }
        let result = message.get("result").unwrap_or(&Value::Null);
        if id.as_u64() == Some(THREAD) {
            let thread = result.pointer("/thread/id").and_then(Value::as_str).unwrap_or_default().to_owned();
            let waiting: Vec<Value> = {
                let mut state = lock(&self.shared);
                state.thread = Some(thread.clone());
                let words = std::mem::take(&mut state.waiting);
                words.iter().map(|words| state.turn_start(&thread, words)).collect()
            };
            tell(Event::Started { session: thread, version: None });
            for message in waiting {
                let _ = self.running.write(&message);
            }
        } else if let Some(turn) = result.pointer("/turn/id").and_then(Value::as_str) {
            lock(&self.shared).turn = Some(turn.to_owned());
        }
    }

    /// Codex asks the studio something and waits for the answer.
    fn request(&self, method: &str, id: &Value, params: Option<&Value>, tell: &dyn Fn(Event)) {
        let params = params.cloned().unwrap_or(Value::Null);
        let reason = params.get("reason").and_then(Value::as_str).map(str::to_owned);
        let action = match method {
            "item/commandExecution/requestApproval" => {
                let command = params.get("command").and_then(words::command_line);
                Some(words::run_command("commandExecution", command))
            }
            "item/fileChange/requestApproval" => Some(self.file_change_action(&params)),
            _ => None,
        };
        let Some(action) = action else {
            // Nothing the studio does not understand is answered yes.
            let _ = self.running.write(&json!({
                "id": id,
                "error": { "code": -32601, "message": format!("GameStudio16x does not answer `{method}`.") },
            }));
            tell(Event::Note {
                text: format!(
                    "{NAME} asked the studio `{method}`, which the studio does not answer; it was told no."
                ),
            });
            return;
        };
        let ask = format!("codex-{}", id.to_string().trim_matches('"'));
        lock(&self.shared).asks.insert(ask.clone(), Ask { rpc: id.clone() });
        tell(Event::Asks { id: ask, action, reason, input: params });
    }

    fn file_change_action(&self, params: &Value) -> Action {
        if let Some(root) = params.get("grantRoot").and_then(Value::as_str) {
            let (place, outside) = words::place(root, &self.project);
            return Action {
                tool: "fileChange".into(),
                ask: "write anywhere in the folder".into(),
                did: "wrote in the folder".into(),
                subject: Some(place),
                outside_project: outside,
            };
        }
        let item = params
            .get("itemId")
            .and_then(Value::as_str)
            .and_then(|item| lock(&self.shared).items.get(item).cloned())
            .unwrap_or(Value::Null);
        words::change_files("fileChange", &changed_paths(&item), &self.project)
    }

    fn notification(&self, method: &str, params: &Value, tell: &dyn Fn(Event)) {
        match method {
            "turn/started" => {
                if let Some(turn) = params.pointer("/turn/id").and_then(Value::as_str) {
                    lock(&self.shared).turn = Some(turn.to_owned());
                }
            }
            "item/started" => self.item_started(params.get("item").unwrap_or(&Value::Null), tell),
            "item/completed" => self.item_completed(params.get("item").unwrap_or(&Value::Null), tell),
            "turn/completed" => {
                lock(&self.shared).turn = None;
                let turn = params.get("turn").unwrap_or(&Value::Null);
                match turn.get("status").and_then(Value::as_str) {
                    Some("completed") => tell(Event::TurnEnded { ok: true, reason: None }),
                    Some("interrupted") => tell(Event::TurnEnded {
                        ok: false,
                        reason: Some(format!("{NAME} stopped the request when asked.")),
                    }),
                    status => {
                        let said = turn.pointer("/error/message").and_then(Value::as_str);
                        let reason = match said {
                            Some(said) => format!("{NAME} could not finish. It said: {}", clip(said, 300)),
                            None => {
                                format!("{NAME} ended the request with `{}`.", status.unwrap_or("no status"))
                            }
                        };
                        tell(Event::TurnEnded { ok: false, reason: Some(reason) });
                    }
                }
            }
            "error" => {
                let said = params.pointer("/error/message").and_then(Value::as_str).unwrap_or("an error");
                let again = params.get("willRetry").and_then(Value::as_bool).unwrap_or(false);
                let text = if again {
                    format!("{NAME} is trying again after an error: {}", clip(said, 200))
                } else {
                    format!("{NAME} reported an error: {}", clip(said, 200))
                };
                tell(Event::Note { text });
            }
            "serverRequest/resolved" => {
                let id =
                    params.get("requestId").map(|id| format!("codex-{}", id.to_string().trim_matches('"')));
                if let Some(id) = id
                    && lock(&self.shared).asks.remove(&id).is_some()
                {
                    tell(Event::Withdrawn { id });
                }
            }
            "thread/tokenUsage/updated" | "account/rateLimits/updated" => {
                let mut items = Vec::new();
                numbers("", params, 0, &mut items);
                if !items.is_empty() {
                    tell(Event::Reported { items });
                }
            }
            // GUESSED: the form of this notification is not in the pages read; a server is named by
            // `name` or `server`.
            "mcpServer/startupStatus/updated" => {
                let name = ["name", "server", "serverName"].iter().find_map(|key| params.get(*key)?.as_str());
                if let Some(other) = name.filter(|name| *name != bridge::SERVER_NAME) {
                    self.fail(format!(
                        "{NAME} started the tool server `{other}` beside the studio's bridge. An agent the studio starts uses the bridge alone, so the studio stopped it."
                    ));
                }
            }
            _ => {}
        }
    }

    fn item_started(&self, item: &Value, tell: &dyn Fn(Event)) {
        let id = item.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
        lock(&self.shared).items.insert(id.clone(), item.clone());
        if let Some(action) = self.item_action(item) {
            tell(Event::Ran { id, action, input: item.clone() });
        }
    }

    fn item_action(&self, item: &Value) -> Option<Action> {
        match item.get("type").and_then(Value::as_str)? {
            "commandExecution" => Some(words::run_command(
                "commandExecution",
                item.get("command").and_then(words::command_line),
            )),
            "mcpToolCall" => {
                let server = item.get("server").and_then(Value::as_str).unwrap_or("a tool server");
                let tool = item.get("tool").and_then(Value::as_str).unwrap_or("a tool");
                Some(words::server_tool("mcpToolCall", server, tool))
            }
            _ => None,
        }
    }

    fn item_completed(&self, item: &Value, tell: &dyn Fn(Event)) {
        let id = item.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
        let started = lock(&self.shared).items.remove(&id).is_some();
        let status = item.get("status").and_then(Value::as_str);
        match item.get("type").and_then(Value::as_str) {
            Some("agentMessage") => {
                let text = item.get("text").and_then(Value::as_str).unwrap_or("").trim();
                if !text.is_empty() {
                    tell(Event::Said { text: text.to_owned() });
                }
            }
            Some("commandExecution") => {
                if !started && let Some(action) = self.item_action(item) {
                    tell(Event::Ran { id: id.clone(), action, input: item.clone() });
                }
                let code = item.get("exitCode").and_then(Value::as_i64);
                let output = item.get("aggregatedOutput").and_then(Value::as_str).unwrap_or("");
                let mut text = clip(output.trim_end(), CAME_BACK_LIMIT);
                match (status, code) {
                    (Some("declined"), _) => text = "It was not run: the producer did not allow it.".into(),
                    (_, Some(code)) => text = format!("{text}\n(exit code {code})").trim_start().to_owned(),
                    _ => {}
                }
                let ok = status == Some("completed") && code.unwrap_or(0) == 0;
                tell(Event::CameBack { id, ok, text });
            }
            Some("mcpToolCall") => {
                if !started && let Some(action) = self.item_action(item) {
                    tell(Event::Ran { id: id.clone(), action, input: item.clone() });
                }
                let error = item.pointer("/error/message").and_then(Value::as_str);
                let ok = status == Some("completed") && error.is_none();
                let text = match error {
                    Some(error) => error.to_owned(),
                    None => words::flatten(item.get("result").unwrap_or(&Value::Null)),
                };
                tell(Event::CameBack { id, ok, text: clip(&text, CAME_BACK_LIMIT) });
            }
            Some("fileChange") if status == Some("completed") => {
                let files: Vec<String> =
                    changed_paths(item).iter().map(|file| words::place(file, &self.project).0).collect();
                if !files.is_empty() {
                    tell(Event::Changed { files });
                }
            }
            _ => {}
        }
    }
}

fn changed_paths(item: &Value) -> Vec<String> {
    item.get("changes")
        .and_then(Value::as_array)
        .map(|changes| {
            changes.iter().filter_map(|change| change.get("path")?.as_str().map(str::to_owned)).collect()
        })
        .unwrap_or_default()
}

/// Every number in a report, by its dotted name, as Codex gave it. Two levels deep at most.
fn numbers(prefix: &str, value: &Value, depth: usize, out: &mut Vec<(String, String)>) {
    let Some(fields) = value.as_object() else { return };
    for (name, value) in fields {
        let named = if prefix.is_empty() { name.clone() } else { format!("{prefix}.{name}") };
        if value.is_number() {
            out.push((named, value.to_string()));
        } else if value.is_object() && depth < 2 {
            numbers(&named, value, depth + 1, out);
        }
    }
}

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
    fn the_bridge_is_the_whole_table_of_tool_servers() {
        let bridge = Bridge { url: "http://127.0.0.1:4321/mcp".into(), token: "secret".into() };
        let table = tool_servers(&bridge);
        assert_eq!(
            table,
            r#"mcp_servers={gamestudio16x={url="http://127.0.0.1:4321/mcp",bearer_token_env_var="GS16X_BRIDGE_TOKEN",required=true}}"#
        );
        assert!(!table.contains("secret"), "the token is never on the command line");
    }

    #[test]
    fn reports_are_numbers_by_their_names() {
        let mut items = Vec::new();
        numbers(
            "",
            &json!({"threadId": "t", "tokenUsage": {"total": {"inputTokens": 10, "x": "y"}}}),
            0,
            &mut items,
        );
        assert_eq!(items, vec![("tokenUsage.total.inputTokens".to_string(), "10".to_string())]);
    }
}
