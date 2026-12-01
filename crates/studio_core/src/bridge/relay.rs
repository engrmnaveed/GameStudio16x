//! The pass-through: `gamestudio16x --bridge PROJECT` for an agent that speaks MCP only over
//! standard input and output.
//!
//! It reads `.gamestudio16x/bridge.json` in the project, then passes each line it reads to the
//! studio's bridge and writes each answer back as one line. It keeps nothing but what HTTP
//! needs: the token, and for an agent of the older era its session and version. When the
//! studio restarts, the file names a new port and token; the pass-through reads it again and,
//! for the older era, starts the session again with the agent's own `initialize`.
//!
//! Standard output carries MCP messages only. What it says to people goes to standard error.
//!
//! Named no project, it works on the project of the folder the agent was started in: that folder
//! or the nearest one above it that a way to build recognises as a project, when the running
//! studio has that project open (`project_of`). It never goes further up to another project.

use std::io::{BufRead, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::way::Way;

use serde_json::{Value, json};

use super::http::{self, Response};
use super::records::BridgeFile;
use super::text;

/// What the pass-through says when no studio has the project open.
pub const NOT_RUNNING: &str = "GameStudio16x is not running with this project open. Open the project in the studio, then connect again.";

/// The longest a call may take through the pass-through: longer than the longest call of the
/// engine (the playtests, 10 minutes).
const CALL_LIMIT: Duration = Duration::from_secs(15 * 60);

/// Why no project was found for an agent that named none: the exit code and one line for people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoProject {
    /// 2 when the folder is inside no project, 1 when the studio does not have its project open.
    pub code: i32,
    pub words: String,
}

/// The project of an agent started in `folder` that named none: `folder` or the nearest folder
/// above it that one of `ways` recognises as a project, if the running studio has that project
/// open. The nearest project is the one the agent works on, so a project further up is never
/// used in its place.
pub fn project_of(folder: &Path, ways: &[Arc<dyn Way>]) -> Result<PathBuf, NoProject> {
    let start = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
    let Some(project) = start.ancestors().find(|candidate| ways.iter().any(|way| way.is_project(candidate)))
    else {
        return Err(NoProject {
            code: 2,
            words: format!(
                "{} is not inside a project. Start the agent in a project's folder, or name one: gamestudio16x --bridge PROJECT",
                start.display()
            ),
        });
    };
    let open = read_file(project)
        .is_ok_and(|(_, address)| TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_ok());
    if !open {
        return Err(NoProject {
            code: 1,
            words: format!(
                "GameStudio16x does not have the project in {} open. Open it in the studio, then connect again.",
                project.display()
            ),
        });
    }
    Ok(project.to_path_buf())
}

/// Pass messages between an agent and the studio's bridge until the agent closes its input.
/// The exit code: 0 when the agent closed its input, 1 when no studio has the project open.
pub fn relay(project: &Path, input: impl BufRead, mut output: impl Write, mut errors: impl Write) -> i32 {
    let mut link = match Link::find(project) {
        Ok(link) => link,
        Err(words) => {
            let _ = writeln!(errors, "{words}");
            return 1;
        }
    };
    for line in input.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = link.pass(&line)
            && writeln!(output, "{answer}").and_then(|()| output.flush()).is_err()
        {
            break;
        }
    }
    0
}

struct Link {
    project: PathBuf,
    file: BridgeFile,
    address: SocketAddr,
    /// The older era: the session the bridge gave, the version both sides speak, and the
    /// agent's `initialize`, to start again after the studio restarts.
    session: Option<String>,
    version: Option<String>,
    initialize: Option<Value>,
}

/// Why one post did not get an answer.
enum Missed {
    /// The studio did not answer at all.
    Gone,
    /// The studio answered with a status and no JSON.
    Status(u16, String),
}

impl Link {
    fn find(project: &Path) -> Result<Link, String> {
        let (file, address) = read_file(project)?;
        if TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_err() {
            return Err(NOT_RUNNING.into());
        }
        Ok(Link {
            project: project.to_path_buf(),
            file,
            address,
            session: None,
            version: None,
            initialize: None,
        })
    }

    /// Pass one line from the agent; the answer to write back, if it needs one.
    fn pass(&mut self, line: &str) -> Option<String> {
        let message: Value = match serde_json::from_str(line) {
            Ok(message) => message,
            Err(_) => return Some(error(&Value::Null, -32700, "The line is not JSON.")),
        };
        let id = message.get("id").cloned();
        let is_request = message.get("method").is_some() && id.is_some();
        if message.get("method").and_then(Value::as_str) == Some("initialize") {
            self.initialize = Some(message.clone());
            self.session = None;
            self.version = None;
        }
        let answer = match self.post(&message) {
            Ok(response) => response,
            Err(Missed::Gone) => {
                // The studio may have restarted with a new port and token: read the file again.
                if !self.reconnect() {
                    return is_request
                        .then(|| error(id.as_ref().unwrap_or(&Value::Null), -32603, NOT_RUNNING));
                }
                match self.post(&message) {
                    Ok(response) => response,
                    Err(missed) => return is_request.then(|| missed_words(&missed, id.as_ref())),
                }
            }
            Err(Missed::Status(status, words)) if (status == 401 || status == 404) && self.reconnect() => {
                match self.post(&message) {
                    Ok(response) => response,
                    Err(_) => {
                        return is_request.then(|| missed_words(&Missed::Status(status, words), id.as_ref()));
                    }
                }
            }
            Err(missed) => return is_request.then(|| missed_words(&missed, id.as_ref())),
        };
        let (status, body, session) = answer;
        if status == 202 || body.is_null() {
            return None;
        }
        if message.get("method").and_then(Value::as_str) == Some("initialize") {
            self.session = session;
            self.version = body["result"]["protocolVersion"].as_str().map(str::to_owned);
        }
        Some(body.to_string())
    }

    /// Read the file again; start the older era's session again if there was one. False when no
    /// studio answers.
    fn reconnect(&mut self) -> bool {
        let Ok((file, address)) = read_file(&self.project) else { return false };
        self.file = file;
        self.address = address;
        let Some(initialize) = self.initialize.clone() else { return true };
        self.session = None;
        self.version = None;
        let Ok((_, body, session)) = self.post(&initialize) else { return false };
        self.session = session;
        self.version = body["result"]["protocolVersion"].as_str().map(str::to_owned);
        let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        self.post(&initialized).is_ok()
    }

    /// Post one message. A response with a JSON body is an answer, whatever its status: the
    /// protocol's errors come that way. The session is the header a response gave, if any.
    fn post(&self, message: &Value) -> Result<(u16, Value, Option<String>), Missed> {
        let headers = self.headers(message);
        let body = serde_json::to_vec(message).unwrap_or_default();
        let response = http::post(self.address, path_of(&self.file.url), &headers, &body, CALL_LIMIT)
            .map_err(|_| Missed::Gone)?;
        if response.status == 202 {
            return Ok((202, Value::Null, None));
        }
        // A refused token, or a session the bridge no longer knows (the studio restarted), is
        // for the pass-through to mend, not an answer for the agent.
        let lost_session = response.status == 404
            && self.session.is_some()
            && headers.iter().any(|(name, _)| name == "Mcp-Session-Id");
        if response.status == 401 || lost_session {
            return Err(Missed::Status(response.status, words_of(&response)));
        }
        let session = response.header("mcp-session-id").map(str::to_owned);
        match serde_json::from_slice::<Value>(&response.body) {
            Ok(body) => Ok((response.status, body, session)),
            Err(_) => Err(Missed::Status(response.status, words_of(&response))),
        }
    }

    fn headers(&self, message: &Value) -> Vec<(String, String)> {
        let mut headers = vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Accept".to_owned(), "application/json, text/event-stream".to_owned()),
            ("Authorization".to_owned(), format!("Bearer {}", self.file.token)),
        ];
        let method = message.get("method").and_then(Value::as_str);
        let params = message.get("params");
        let modern = params
            .and_then(|params| params.get("_meta"))
            .and_then(|meta| meta.get("io.modelcontextprotocol/protocolVersion"))
            .and_then(Value::as_str);
        match modern {
            Some(version) => {
                headers.push(("MCP-Protocol-Version".into(), version.into()));
                if let Some(method) = method {
                    headers.push(("Mcp-Method".into(), method.into()));
                }
                let named = params.and_then(|params| params.get("name").or_else(|| params.get("uri")));
                if let Some(name) = named.and_then(Value::as_str) {
                    headers.push(("Mcp-Name".into(), header_value(name)));
                }
            }
            None => {
                if let Some(session) = &self.session {
                    headers.push(("Mcp-Session-Id".into(), session.clone()));
                }
                if let Some(version) = &self.version {
                    headers.push(("MCP-Protocol-Version".into(), version.clone()));
                }
            }
        }
        headers
    }
}

/// The bridge's file in a project, and the local address it names.
fn read_file(project: &Path) -> Result<(BridgeFile, SocketAddr), String> {
    if !project.is_dir() {
        return Err(format!(
            "{} is not a folder. Name the folder of a project the studio has open.",
            project.display()
        ));
    }
    let path = project.join(crate::PROJECT_FOLDER).join(super::FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(NOT_RUNNING.into()),
        Err(error) => return Err(format!("The studio's {} could not be read: {error}.", super::FILE)),
    };
    let file: BridgeFile = serde_json::from_str(&text)
        .map_err(|_| format!("The studio's {} is not one this version reads. {NOT_RUNNING}", super::FILE))?;
    // Only this machine: a file that names any other address is refused, so that nothing an
    // agent sends leaves it.
    let address = file
        .url
        .strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.strip_suffix(super::PATH))
        .and_then(|port| port.parse::<u16>().ok())
        .map(|port| SocketAddr::from(([127, 0, 0, 1], port)))
        .ok_or_else(|| format!("The studio's {} names an address that is not this machine.", super::FILE))?;
    Ok((file, address))
}

fn path_of(url: &str) -> &str {
    url.find("/mcp").map_or("/mcp", |at| &url[at..])
}

/// A header's value: as it is when it is plain ASCII, else in the form `=?base64?…?=`.
fn header_value(value: &str) -> String {
    let plain = value.bytes().all(|byte| (0x20..0x7f).contains(&byte)) && value.trim() == value;
    if plain { value.to_owned() } else { format!("=?base64?{}?=", text::base64(value.as_bytes())) }
}

fn words_of(response: &Response) -> String {
    serde_json::from_slice::<Value>(&response.body)
        .ok()
        .and_then(|body| body["error"]["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("The studio answered with HTTP {}.", response.status))
}

fn missed_words(missed: &Missed, id: Option<&Value>) -> String {
    let id = id.unwrap_or(&Value::Null);
    match missed {
        Missed::Gone => error(id, -32603, NOT_RUNNING),
        Missed::Status(_, words) => error(id, -32603, words),
    }
}

fn error(id: &Value, code: i64, message: &str) -> String {
    let mut body = json!({"jsonrpc": "2.0", "error": {"code": code, "message": message}});
    if !id.is_null() {
        body["id"] = id.clone();
    }
    body.to_string()
}
