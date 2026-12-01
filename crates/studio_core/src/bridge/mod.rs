//! The bridge: the tool server a coding agent connects to.
//!
//! The running studio hosts it while a project is open: the Model Context Protocol over HTTP
//! on 127.0.0.1, on a port the system picks, guarded by a token made at each start.
//! `.gamestudio16x/bridge.json` in the project says where it is; an agent that speaks only
//! standard input and output reaches it through `relay` (`gamestudio16x --bridge PROJECT`).
//!
//! The tools are the way to build's, each a thin cover over one of its commands, and two of
//! the studio's own: `looking_at`, what the producer is looking at, and `report_limit`, a
//! limit of the engine the agent worked around. Nine at most. Every call is kept and told to
//! the screens. No tool writes a file of the project, starts another program than the engine,
//! or reaches the network.

pub mod http;
pub mod mcp;
pub mod records;
pub mod relay;
pub mod text;

#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::files::{read_toml, write_toml};
use crate::model::{Answer, Failure, FailureKind, ImageRef, ImageStore};
use crate::tools::{Tool, check_input};
use crate::way::Way;
use http::{Request, Response, Unread};
use mcp::{Called, Host, Protocol};
use records::{BridgeCall, BridgeFile, LimitClaim, Limits, LookingAt};

/// The file in the studio's folder of a project that says where the bridge is.
pub const FILE: &str = "bridge.json";
/// The file in the studio's folder of a project that keeps the limits agents reported, and the
/// workaround of each (record 0009).
pub const LIMITS_FILE: &str = "limits.toml";
/// The first lines of that file.
pub const LIMITS_HEADING: &str = "# Limits of the engine that agents reported, for the producer to read, each with its workaround, \
     its proof and the report behind it. Written by GameStudio16x.\n";
/// The path an agent posts to.
pub const PATH: &str = "/mcp";
/// The most tools an agent is shown: the way's and the studio's own two.
pub const MOST_TOOLS: usize = 9;
/// The studio's own tools.
pub const LOOKING_AT: &str = "looking_at";
pub const REPORT_LIMIT: &str = "report_limit";

/// How many calls are kept for the screens.
const KEPT_CALLS: usize = 1000;
/// How many connections are served at once. More wait for a refusal.
const CONNECTIONS: usize = 16;
/// How long a peer may take to send its request.
const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// How long stopping the bridge waits, at most, for its thread that accepts connections.
const STOP_TIME: Duration = Duration::from_secs(2);
/// How many limits a project keeps. The producer reads them; more is a flood.
const MOST_LIMITS: usize = 200;
/// The folder of the project's cache that holds the pictures tools draw.
const PICTURES: &str = "bridge";

const INSTRUCTIONS: &str = "Tools of the project open in GameStudio16x. Paths are relative to the project folder. \
A tool of the engine returns the engine's JSON as the engine printed it. `looking_at` tells what the producer \
is looking at in the studio. `report_limit` records a limit of the engine you worked around, for the producer \
to read. Edit the project's files with your own tools.";

/// What the bridge needs to serve a project.
pub struct Setup {
    /// The project's folder, canonical.
    pub root: PathBuf,
    pub way: Arc<dyn Way>,
    /// The studio's cache for this project, outside the project. Pictures go under `bridge/` in it.
    pub cache: PathBuf,
    /// The open project's lock on running the playtests. A tool of the way that is not read-only
    /// writes into the project (the playtests write the engine's own pictures), so it holds this
    /// lock: an agent's run and the studio's own (a snapshot) never overlap.
    pub testing: Arc<Mutex<()>>,
}

/// The bridge of an open project. Dropping it stops it and removes its file.
pub struct Bridge {
    file: BridgeFile,
    shared: Arc<Shared>,
    stopping: Arc<AtomicBool>,
    accepting: Option<JoinHandle<()>>,
}

struct Shared {
    root: PathBuf,
    way: Arc<dyn Way>,
    cache: PathBuf,
    testing: Arc<Mutex<()>>,
    address: SocketAddr,
    token: String,
    protocol: Protocol,
    looking: Mutex<LookingAt>,
    calls: Mutex<VecDeque<BridgeCall>>,
    next_call: AtomicU64,
    tools: Mutex<Option<Vec<Tool>>>,
    on_call: Box<dyn Fn(BridgeCall) + Send + Sync>,
    serving: AtomicUsize,
}

impl Bridge {
    /// Start the bridge for a project and write its file. `on_call` hears of every tool call,
    /// on the thread that served it.
    pub fn start(
        setup: Setup,
        on_call: impl Fn(BridgeCall) + Send + Sync + 'static,
    ) -> Result<Bridge, Failure> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|error| io(format!("The bridge could not listen on this machine: {error}.")))?;
        let address =
            listener.local_addr().map_err(|error| io(format!("The bridge has no address: {error}.")))?;
        let token = text::random_hex(32)
            .map_err(|error| io(format!("The bridge could not make its token: {error}.")))?;
        let file = BridgeFile {
            format: 1,
            studio: crate::NAME.into(),
            version: crate::VERSION.into(),
            url: format!("http://{address}{PATH}"),
            token: token.clone(),
            pid: std::process::id(),
            started: text::now(),
        };
        write_file(&setup.root, &file)?;
        let shared = Arc::new(Shared {
            root: setup.root,
            way: setup.way,
            cache: setup.cache,
            testing: setup.testing,
            address,
            token,
            protocol: Protocol::new(crate::NAME, crate::VERSION, INSTRUCTIONS),
            looking: Mutex::new(LookingAt::default()),
            calls: Mutex::new(VecDeque::new()),
            next_call: AtomicU64::new(1),
            tools: Mutex::new(None),
            on_call: Box::new(on_call),
            serving: AtomicUsize::new(0),
        });
        let stopping = Arc::new(AtomicBool::new(false));
        let accepting = {
            let (shared, stopping) = (shared.clone(), stopping.clone());
            std::thread::Builder::new()
                .name("bridge".into())
                .spawn(move || accept(listener, shared, stopping))
                .map_err(|error| io(format!("The bridge could not start: {error}.")))?
        };
        Ok(Bridge { file, shared, stopping, accepting: Some(accepting) })
    }

    /// Where the bridge is and its token: what `bridge.json` holds.
    pub fn file(&self) -> &BridgeFile {
        &self.file
    }

    /// The screens say what the producer is looking at now.
    pub fn look(&self, at: LookingAt) {
        if let Ok(mut looking) = self.shared.looking.lock() {
            *looking = at;
        }
    }

    /// The calls since the bridge started, oldest first, up to the last thousand.
    pub fn calls(&self) -> Vec<BridgeCall> {
        self.shared.calls.lock().map(|calls| calls.iter().cloned().collect()).unwrap_or_default()
    }

    /// Stop serving and remove the file. Dropping the bridge does the same, and waits for it at
    /// most `STOP_TIME`. A call that is running finishes on its own thread; its engine stops
    /// within the call's limit.
    pub fn stop(self) {}
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        if let Some(accepting) = self.accepting.take()
            && stop_accepting(&accepting, self.shared.address, STOP_TIME)
        {
            let _ = accepting.join();
        }
        remove_file(&self.shared.root, &self.file.token);
    }
}

/// Wake the thread that waits for a connection, so that it sees the bridge stop, and wait for it
/// to end: true when it ended within `limit`. The connection that wakes it can fail, for one when
/// the machine has no local port free, so a failed one is tried again. A thread still waiting at
/// the limit is left behind: it ends with the next connection that comes, and answers none.
fn stop_accepting(accepting: &JoinHandle<()>, address: SocketAddr, limit: Duration) -> bool {
    let until = Instant::now() + limit;
    let mut woken = false;
    while !accepting.is_finished() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        if !woken {
            woken = TcpStream::connect_timeout(&address, left.min(Duration::from_millis(250))).is_ok();
        }
        std::thread::sleep(Duration::from_millis(if woken { 1 } else { 20 }));
    }
    true
}

/// The `mcpServers` entry that points an agent that speaks HTTP at the bridge, as Claude Code's
/// `--mcp-config` and other clients read it.
pub fn http_config(file: &BridgeFile) -> Value {
    json!({"mcpServers": {"gamestudio16x": {
        "type": "http",
        "url": file.url,
        "headers": {"Authorization": format!("Bearer {}", file.token)},
    }}})
}

/// The `mcpServers` entry that starts the pass-through for an agent that speaks only standard
/// input and output, such as the Claude desktop app: `program --bridge project`.
pub fn stdio_config(program: &Path, project: &Path) -> Value {
    json!({"mcpServers": {"gamestudio16x": {
        "command": program.to_string_lossy(),
        "args": ["--bridge", project.to_string_lossy()],
    }}})
}

/// The limits agents reported in a project, oldest first.
pub fn limits(project: &Path) -> Result<Vec<LimitClaim>, Failure> {
    read_toml::<Limits>(&limits_path(project)).map(|limits| limits.unwrap_or_default().limits)
}

fn limits_path(project: &Path) -> PathBuf {
    project.join(crate::PROJECT_FOLDER).join(LIMITS_FILE)
}

fn accept(listener: TcpListener, shared: Arc<Shared>, stopping: Arc<AtomicBool>) {
    for stream in listener.incoming() {
        if stopping.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        if shared.serving.fetch_add(1, Ordering::SeqCst) >= CONNECTIONS {
            shared.serving.fetch_sub(1, Ordering::SeqCst);
            // Refused on this thread, so a flood of callers costs no more threads; each costs it
            // `DRAIN_TIME` at most.
            let busy = refusal(503, "The bridge is serving as many calls as it can; try again.");
            http::refuse(&stream, &busy);
            continue;
        }
        let shared = shared.clone();
        let spawned = std::thread::Builder::new().name("bridge call".into()).spawn(move || {
            serve(&shared, stream);
            shared.serving.fetch_sub(1, Ordering::SeqCst);
        });
        if spawned.is_err() {
            // The thread was never started, so it never counted itself out.
            continue;
        }
    }
}

fn serve(shared: &Shared, stream: TcpStream) {
    // Only this machine: the listener is on 127.0.0.1, and the peer must be too.
    if !stream.peer_addr().is_ok_and(|peer| peer.ip().is_loopback()) {
        return;
    }
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(READ_TIMEOUT));
    // A request read to its end is answered. One the bridge stopped reading is refused, and the
    // rest of it read and thrown away, so that the caller hears why rather than a reset.
    let refused = match http::read_request(&stream) {
        Ok(request) => {
            let _ = http::write_response(&stream, &shared.answer(&request));
            return;
        }
        Err(Unread::Gone) => return,
        Err(Unread::Bad(words)) => refusal(400, &words),
        Err(Unread::TooLarge(status)) => refusal(status, "The request is larger than the bridge reads."),
    };
    http::refuse(&stream, &refused);
}

impl Shared {
    /// Check the transport, then hand the message to the protocol.
    fn answer(&self, request: &Request) -> Response {
        let port = self.address.port();
        let host_ok = request
            .header("host")
            .is_some_and(|host| host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}"));
        if !host_ok {
            return refusal(403, "The bridge answers only requests addressed to this machine.");
        }
        if let Some(origin) = request.header("origin")
            && origin != format!("http://127.0.0.1:{port}")
            && origin != format!("http://localhost:{port}")
        {
            return refusal(403, "The bridge does not answer web pages.");
        }
        if request.target.split('?').next() != Some(PATH) {
            return refusal(404, "The bridge is at /mcp.");
        }
        let token_ok = request
            .header("authorization")
            .and_then(|value| value.strip_prefix("Bearer "))
            .is_some_and(|token| text::same_secret(token.trim(), &self.token));
        if !token_ok {
            return refusal(401, "The bridge needs the token in the project's .gamestudio16x/bridge.json.")
                .with("WWW-Authenticate", "Bearer realm=\"GameStudio16x\"");
        }
        if request.method != "POST" {
            return refusal(405, "The bridge takes POST only.").with("Allow", "POST");
        }
        if !request.header("content-type").is_some_and(|kind| kind.starts_with("application/json")) {
            return refusal(415, "The bridge takes JSON.");
        }
        self.protocol.handle(self, request)
    }

    /// The way's tools, at most seven, then the studio's own two.
    fn listed_tools(&self) -> Result<Vec<Tool>, String> {
        let mut tools = match self.way.tools() {
            Answer::Ok { value } => value,
            Answer::Unanswered { .. } => Vec::new(),
            Answer::Failed { error } => {
                return Err(match error.hint {
                    Some(hint) => format!("{} {hint}", error.message),
                    None => error.message,
                });
            }
        };
        tools.retain(|tool| tool.name != LOOKING_AT && tool.name != REPORT_LIMIT);
        tools.truncate(MOST_TOOLS - 2);
        tools.extend([looking_at_tool(), report_limit_tool()]);
        Ok(tools)
    }

    fn run(&self, tool: &Tool, arguments: &Value, by: Option<&str>) -> (Called, Option<f64>, Vec<ImageRef>) {
        let input = match check_input(tool, arguments) {
            Ok(input) => input,
            Err(error) => return (Called::text(error.message, true), None, Vec::new()),
        };
        match tool.name.as_str() {
            LOOKING_AT => (Called::text(self.looking_at().to_string(), false), None, Vec::new()),
            REPORT_LIMIT => match self.report_limit(&input, by) {
                Ok(claim) => {
                    let words = format!(
                        "Recorded as {} in .gamestudio16x/{LIMITS_FILE} for the producer to read. Nothing was sent.",
                        claim.id
                    );
                    (Called::text(words, false), None, Vec::new())
                }
                Err(error) => (Called::text(error.message, true), None, Vec::new()),
            },
            _ => self.run_way_tool(tool, &input),
        }
    }

    fn run_way_tool(
        &self,
        tool: &Tool,
        input: &serde_json::Map<String, Value>,
    ) -> (Called, Option<f64>, Vec<ImageRef>) {
        let name = tool.name.as_str();
        // One run that writes into the project at a time, the studio's own playtests included.
        let _running =
            (!tool.read_only).then(|| self.testing.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let pictures = self.cache.join(PICTURES);
        if let Err(error) = std::fs::create_dir_all(&pictures) {
            return (
                Called::text(format!("The studio's cache could not be made: {error}."), true),
                None,
                Vec::new(),
            );
        }
        match self.way.run_tool(&self.root, name, input, &pictures) {
            Answer::Ok { value: run } => {
                let mut content = vec![json!({"type": "text", "text": text::compact_json(&run.json)})];
                let mut kept = Vec::new();
                for picture in &run.pictures {
                    let bytes = picture
                        .starts_with(&pictures)
                        .then(|| {
                            std::fs::metadata(picture)
                                .ok()
                                .filter(|meta| meta.len() <= crate::project::IMAGE_LIMIT)
                        })
                        .flatten()
                        .and_then(|_| std::fs::read(picture).ok());
                    if let Some(bytes) = bytes {
                        content.push(
                            json!({"type": "image", "data": text::base64(&bytes), "mimeType": "image/png"}),
                        );
                        if let Some(file) = picture.file_name() {
                            kept.push(ImageRef {
                                store: ImageStore::Cache,
                                path: format!("{PICTURES}/{}", file.to_string_lossy()),
                            });
                        }
                    }
                }
                (Called { content, is_error: run.refused }, Some(run.took_ms), kept)
            }
            Answer::Unanswered { reason } => (Called::text(reason, true), None, Vec::new()),
            Answer::Failed { error } => {
                let words = match error.hint {
                    Some(hint) => format!("{} {hint}", error.message),
                    None => error.message,
                };
                (Called::text(words, true), None, Vec::new())
            }
        }
    }

    fn looking_at(&self) -> Value {
        let looking = self.looking.lock().map(|looking| looking.clone()).unwrap_or_default();
        let name = match self.way.facts(&self.root) {
            Answer::Ok { value } => Some(value.name),
            _ => None,
        };
        json!({
            "project": {"name": name, "folder": self.root.to_string_lossy(), "way": self.way.info().id},
            "area": looking.area,
            "problem": looking.problem,
            "playtest": looking.playtest,
            "moment": looking.moment,
            "entity": looking.entity,
        })
    }

    fn report_limit(
        &self,
        input: &serde_json::Map<String, Value>,
        by: Option<&str>,
    ) -> Result<LimitClaim, Failure> {
        let words =
            |key: &str| input.get(key).and_then(Value::as_str).map(str::trim).unwrap_or("").to_owned();
        let (need, limit) = (words("need"), words("limit"));
        if need.is_empty() || limit.is_empty() {
            return Err(bad("`report_limit` needs `need` and `limit` in words."));
        }
        let mut files = Vec::new();
        for file in
            input.get("files").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
        {
            files.push(crate::paths::inside(&self.root, file)?.relative);
        }
        let proof = match words("proof") {
            proof if proof.is_empty() => proof,
            proof => crate::paths::inside(&self.root, &proof)?.relative,
        };
        let path = limits_path(&self.root);
        let mut kept: Limits = read_toml(&path)?.unwrap_or_default();
        if kept.limits.len() >= MOST_LIMITS {
            return Err(bad(&format!(
                "The project already keeps {MOST_LIMITS} reported limits; the producer must read them first."
            )));
        }
        let engine = match self.way.engine() {
            Answer::Ok { value } => value.version,
            _ => String::new(),
        };
        let claim = LimitClaim {
            id: kept.next_id(),
            at: text::now(),
            by: by.unwrap_or("").into(),
            engine,
            need,
            limit,
            workaround: words("workaround"),
            files,
            proof,
            ..LimitClaim::default()
        };
        kept.limits.push(claim.clone());
        write_toml(&path, &kept, LIMITS_HEADING)?;
        Ok(claim)
    }
}

impl Host for Shared {
    fn tools(&self, fresh: bool) -> Result<Vec<Tool>, String> {
        if !fresh && let Some(kept) = self.tools.lock().ok().and_then(|kept| kept.clone()) {
            return Ok(kept);
        }
        let tools = self.listed_tools()?;
        if let Ok(mut kept) = self.tools.lock() {
            *kept = Some(tools.clone());
        }
        Ok(tools)
    }

    fn call(&self, tool: &Tool, arguments: &Value, by: Option<&str>) -> Called {
        let started = Instant::now();
        let at = text::now();
        let (called, engine_ms, pictures) = self.run(tool, arguments, by);
        let message = called.is_error.then(|| {
            called
                .content
                .first()
                .and_then(|block| block["text"].as_str())
                .map(first_line)
                .unwrap_or_default()
        });
        let call = BridgeCall {
            id: self.next_call.fetch_add(1, Ordering::SeqCst),
            at,
            by: by.map(str::to_owned),
            tool: tool.name.clone(),
            input: arguments.clone(),
            worked: !called.is_error,
            message,
            took_ms: (started.elapsed().as_secs_f64() * 10_000.0).round() / 10.0,
            engine_ms,
            pictures,
        };
        if let Ok(mut calls) = self.calls.lock() {
            if calls.len() >= KEPT_CALLS {
                calls.pop_front();
            }
            calls.push_back(call.clone());
        }
        (self.on_call)(call);
        called
    }
}

fn looking_at_tool() -> Tool {
    Tool {
        name: LOOKING_AT.into(),
        description: "What the producer is looking at in the studio now: the project, the area in view, and what is selected there.".into(),
        input: crate::tools::object(serde_json::Map::new()),
        read_only: true,
    }
}

fn report_limit_tool() -> Tool {
    let properties = json!({
        "need": {"type": "string", "description": "What the producer needed."},
        "limit": {"type": "string", "description": "What the engine cannot do."},
        "workaround": {"type": "string", "description": "What you did instead, if anything."},
        "files": {"type": "array", "items": {"type": "string"}, "description": "The project's files the workaround is in."},
        "proof": {"type": "string", "description": "The playtest that shows the need is met, before and after the workaround."},
    });
    let mut input = crate::tools::object(properties.as_object().cloned().unwrap_or_default());
    input["required"] = json!(["need", "limit"]);
    Tool {
        name: REPORT_LIMIT.into(),
        description: "Record that the engine cannot do what the producer needs, and what you did instead. The producer reads it; nothing is sent.".into(),
        input,
        read_only: false,
    }
}

/// Write `bridge.json` whole, readable by its owner only, and keep it out of the producer's git.
fn write_file(root: &Path, file: &BridgeFile) -> Result<(), Failure> {
    let folder = root.join(crate::PROJECT_FOLDER);
    std::fs::create_dir_all(&folder)
        .map_err(|error| io(format!("The studio's folder could not be made: {error}.")))?;
    let body = serde_json::to_string_pretty(file).map_err(|error| io(error.to_string()))?;
    let beside = folder.join(format!("{FILE}.writing"));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options.open(&beside).and_then(|mut out| {
        use std::io::Write;
        out.write_all(body.as_bytes())?;
        out.write_all(b"\n")
    });
    written.and_then(|()| std::fs::rename(&beside, folder.join(FILE))).map_err(|error| {
        let _ = std::fs::remove_file(&beside);
        io(format!("{FILE} could not be written: {error}."))
    })?;
    keep_out_of_git(&folder);
    Ok(())
}

/// The file holds a token and changes at every start: a line in the studio's own `.gitignore`
/// keeps it out of a project kept in git. A project opens all the same if this fails.
fn keep_out_of_git(folder: &Path) {
    let ignore = folder.join(".gitignore");
    let old = std::fs::read_to_string(&ignore).unwrap_or_default();
    if old.lines().any(|line| line.trim() == FILE) {
        return;
    }
    let mut new = old;
    if !new.is_empty() && !new.ends_with('\n') {
        new.push('\n');
    }
    new.push_str(FILE);
    new.push('\n');
    let _ = std::fs::write(&ignore, new);
}

/// Remove `bridge.json` if it is still this bridge's: another studio may have opened the
/// project since and written its own.
fn remove_file(root: &Path, token: &str) {
    let path = root.join(crate::PROJECT_FOLDER).join(FILE);
    let ours = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<BridgeFile>(&text).ok())
        .is_some_and(|file| file.token == token);
    if ours {
        let _ = std::fs::remove_file(&path);
    }
}

fn refusal(status: u16, words: &str) -> Response {
    mcp::error(status, Value::Null, -32600, words, None)
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").chars().take(300).collect()
}

fn io(message: String) -> Failure {
    Failure { kind: FailureKind::Io, message, hint: None }
}

fn bad(message: &str) -> Failure {
    Failure { kind: FailureKind::BadRequest, message: message.into(), hint: None }
}
