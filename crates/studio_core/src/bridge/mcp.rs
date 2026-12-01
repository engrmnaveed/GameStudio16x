//! The Model Context Protocol, as much of it as the bridge needs: list the tools, call one.
//!
//! Two eras of the protocol are served on the one address, as its specification allows:
//!
//! - **2026-07-28**: every request carries its protocol version and the client's capabilities
//!   in `_meta`, and the headers `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` repeat
//!   them. No handshake and no session. `server/discover` says what the server is.
//! - **2025-11-25 and 2025-06-18**: `initialize` first, which starts a session named by the
//!   header `Mcp-Session-Id`; then `tools/list`, `tools/call`, `ping`.
//!
//! One JSON-RPC message per request, answered with one JSON object. Notifications are
//! accepted and need nothing. Nothing here names an engine: the tools come from a `Host`.

use std::collections::VecDeque;
use std::sync::Mutex;

use serde_json::{Map, Value, json};

use super::http::{Request, Response};
use super::text;
use crate::tools::Tool;

/// The versions served without a handshake, newest first.
pub const MODERN: [&str; 1] = ["2026-07-28"];
/// The versions served after `initialize`, newest first.
pub const LEGACY: [&str; 2] = ["2025-11-25", "2025-06-18"];

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_CLIENT: &str = "io.modelcontextprotocol/clientInfo";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

/// How many sessions of the older era are remembered. A session is an agent's connection; a
/// studio sees a handful at once.
const SESSIONS: usize = 64;

/// How long a client may keep the tool list, in milliseconds. The list changes only when the
/// engine does.
const TOOLS_TTL_MS: u64 = 60_000;

/// What the protocol asks of the bridge.
pub trait Host: Send + Sync {
    /// The tools, in the order they are listed. `fresh` asks again rather than using the list
    /// given last. An error is one line for people.
    fn tools(&self, fresh: bool) -> Result<Vec<Tool>, String>;
    /// Run a tool from the list with the arguments as the agent sent them.
    fn call(&self, tool: &Tool, arguments: &Value, by: Option<&str>) -> Called;
}

/// What a tool call gave: MCP content blocks, and whether it is an error the agent should read.
#[derive(Debug, Clone, PartialEq)]
pub struct Called {
    pub content: Vec<Value>,
    pub is_error: bool,
}

impl Called {
    pub fn text(text: impl Into<String>, is_error: bool) -> Called {
        Called { content: vec![json!({"type": "text", "text": text.into()})], is_error }
    }
}

struct Session {
    id: String,
    version: &'static str,
    by: Option<String>,
}

pub struct Protocol {
    name: String,
    version: String,
    instructions: String,
    sessions: Mutex<VecDeque<Session>>,
}

impl Protocol {
    pub fn new(name: &str, version: &str, instructions: &str) -> Protocol {
        Protocol {
            name: name.into(),
            version: version.into(),
            instructions: instructions.into(),
            sessions: Mutex::new(VecDeque::new()),
        }
    }

    /// Answer one request whose transport was already checked (address, token, method).
    pub fn handle(&self, host: &dyn Host, request: &Request) -> Response {
        let message: Value = match serde_json::from_slice(&request.body) {
            Ok(message) => message,
            Err(_) => return error(400, Value::Null, -32700, "The body is not JSON.", None),
        };
        let Value::Object(message) = message else {
            let words = if message.is_array() {
                "Send one message per request; the bridge does not take batches."
            } else {
                "A message is a JSON object."
            };
            return error(400, Value::Null, -32600, words, None);
        };
        let method = message.get("method").and_then(Value::as_str);
        let id = message.get("id").cloned();
        match (method, id) {
            // A response or an error from the client: the bridge never asks, so there is nothing
            // to match it to.
            (None, _) if message.contains_key("result") || message.contains_key("error") => {
                Response::new(202)
            }
            (None, id) => error(400, id.unwrap_or(Value::Null), -32600, "A message needs a `method`.", None),
            (Some(_), None) => Response::new(202),
            (Some(_), Some(id)) if !(id.is_string() || id.is_number()) => {
                error(400, Value::Null, -32600, "A request's `id` is a string or a number.", None)
            }
            (Some(method), Some(id)) => self.request(host, request, method, id, message.get("params")),
        }
    }

    fn request(
        &self,
        host: &dyn Host,
        http: &Request,
        method: &str,
        id: Value,
        params: Option<&Value>,
    ) -> Response {
        let empty = Map::new();
        let params = params.and_then(Value::as_object).unwrap_or(&empty);
        let meta = params.get("_meta").and_then(Value::as_object);
        if method == "initialize" {
            return self.initialize(id, params);
        }
        match meta.and_then(|meta| meta.get(META_VERSION)) {
            Some(version) => self.modern(host, http, method, id, params, version),
            None if method == "server/discover" => error(
                400,
                id,
                -32602,
                "server/discover needs `_meta` with the protocol version and the client's capabilities.",
                None,
            ),
            None => self.legacy(host, http, method, id, params),
        }
    }

    /// A request of 2026-07-28: everything it needs is in the request itself.
    fn modern(
        &self,
        host: &dyn Host,
        http: &Request,
        method: &str,
        id: Value,
        params: &Map<String, Value>,
        version: &Value,
    ) -> Response {
        let Some(version) =
            version.as_str().and_then(|asked| MODERN.into_iter().find(|known| *known == asked))
        else {
            let data = json!({"supported": MODERN, "requested": version});
            return error(400, id, -32022, "Unsupported protocol version.", Some(data));
        };
        let meta = params.get("_meta").and_then(Value::as_object).cloned().unwrap_or_default();
        if !meta.get(META_CAPABILITIES).is_some_and(Value::is_object) {
            return error(400, id, -32602, "`_meta` needs the client's capabilities.", None);
        }
        if http.header("mcp-protocol-version") != Some(version) {
            return error(400, id, -32020, "The MCP-Protocol-Version header does not match `_meta`.", None);
        }
        if http.header("mcp-method") != Some(method) {
            return error(400, id, -32020, "The Mcp-Method header does not match the method.", None);
        }
        if method == "tools/call" {
            let named = params.get("name").and_then(Value::as_str);
            if named.is_none() || http.header("mcp-name").map(decode_header) != named.map(str::to_owned) {
                return error(400, id, -32020, "The Mcp-Name header does not match the tool's name.", None);
            }
        }
        let by = client_name(meta.get(META_CLIENT));
        let server = json!({ "name": self.name, "version": self.version });
        let answer = match method {
            "server/discover" => Ok(json!({
                "supportedVersions": MODERN,
                "capabilities": {"tools": {}},
                "instructions": self.instructions,
                "ttlMs": TOOLS_TTL_MS,
                "cacheScope": "private",
            })),
            "tools/list" => tool_list(host)
                .map(|tools| json!({"tools": tools, "ttlMs": TOOLS_TTL_MS, "cacheScope": "private"})),
            "tools/call" => call(host, params, by.as_deref()),
            _ => return error(404, id, -32601, &format!("The bridge has no method `{method}`."), None),
        };
        match answer {
            Ok(mut result) => {
                result["resultType"] = json!("complete");
                result["_meta"] = json!({ META_SERVER: server });
                Response::json(200, &json!({"jsonrpc": "2.0", "id": id, "result": result}))
            }
            Err((code, words)) => error(200, id, code, &words, None),
        }
    }

    /// `initialize` of the older era: the version both sides speak, and a session.
    fn initialize(&self, id: Value, params: &Map<String, Value>) -> Response {
        let asked = params.get("protocolVersion").and_then(Value::as_str);
        let version = LEGACY.into_iter().find(|known| Some(*known) == asked).unwrap_or(LEGACY[0]);
        let by = client_name(params.get("clientInfo"));
        let session = match text::random_hex(16) {
            Ok(session) => session,
            Err(problem) => {
                return error(200, id, -32603, &format!("No session could be made: {problem}."), None);
            }
        };
        if let Ok(mut sessions) = self.sessions.lock() {
            if sessions.len() >= SESSIONS {
                sessions.pop_front();
            }
            sessions.push_back(Session { id: session.clone(), version, by });
        }
        let result = json!({
            "protocolVersion": version,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": self.name, "version": self.version},
            "instructions": self.instructions,
        });
        Response::json(200, &json!({"jsonrpc": "2.0", "id": id, "result": result}))
            .with("Mcp-Session-Id", &session)
    }

    /// A request of the older era, inside a session or without one.
    fn legacy(
        &self,
        host: &dyn Host,
        http: &Request,
        method: &str,
        id: Value,
        params: &Map<String, Value>,
    ) -> Response {
        let mut by = None;
        if let Some(asked) = http.header("mcp-session-id") {
            let known = self.sessions.lock().ok().and_then(|sessions| {
                sessions
                    .iter()
                    .find(|session| text::same_secret(&session.id, asked))
                    .map(|session| (session.version, session.by.clone()))
            });
            let Some((_, name)) = known else {
                return error(
                    404,
                    id,
                    -32600,
                    "The bridge does not know this session; start again with initialize.",
                    None,
                );
            };
            by = name;
        }
        if let Some(version) = http.header("mcp-protocol-version")
            && !LEGACY.contains(&version)
        {
            let words = format!("The bridge speaks MCP {} and {} here, not {version}.", LEGACY[0], LEGACY[1]);
            return error(400, id, -32600, &words, None);
        }
        let answer = match method {
            "ping" => Ok(json!({})),
            "tools/list" => tool_list(host).map(|tools| json!({"tools": tools})),
            "tools/call" => call(host, params, by.as_deref()),
            _ => Err((-32601, format!("The bridge has no method `{method}`."))),
        };
        match answer {
            Ok(result) => Response::json(200, &json!({"jsonrpc": "2.0", "id": id, "result": result})),
            Err((code, words)) => error(200, id, code, &words, None),
        }
    }
}

/// The tools as MCP lists them.
fn tool_list(host: &dyn Host) -> Result<Vec<Value>, (i64, String)> {
    let tools = host.tools(true).map_err(|problem| (-32603, problem))?;
    Ok(tools.iter().map(listed).collect())
}

/// One tool as MCP lists it.
pub fn listed(tool: &Tool) -> Value {
    let mut listed = json!({"name": tool.name, "description": tool.description, "inputSchema": tool.input});
    if tool.read_only {
        listed["annotations"] = json!({"readOnlyHint": true});
    }
    listed
}

fn call(host: &dyn Host, params: &Map<String, Value>, by: Option<&str>) -> Result<Value, (i64, String)> {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return Err((-32602, "tools/call needs the tool's `name`.".into()));
    };
    let tools = host.tools(false).map_err(|problem| (-32603, problem))?;
    let Some(tool) = tools.iter().find(|tool| tool.name == name) else {
        let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_str()).collect();
        return Err((-32602, format!("Unknown tool: {name}. The tools are {}.", names.join(", "))));
    };
    let arguments =
        params.get("arguments").filter(|value| !value.is_null()).cloned().unwrap_or_else(|| json!({}));
    let called = host.call(tool, &arguments, by);
    Ok(json!({"content": called.content, "isError": called.is_error}))
}

/// `claude-code 2.1.330`: the client's name and version as it gave them, kept short.
fn client_name(info: Option<&Value>) -> Option<String> {
    let info = info?.as_object()?;
    let name = info.get("name")?.as_str()?;
    let words = match info.get("version").and_then(Value::as_str) {
        Some(version) => format!("{name} {version}"),
        None => name.to_owned(),
    };
    Some(words.chars().filter(|c| !c.is_control()).take(80).collect())
}

/// A header value as sent, or decoded when it is in the form `=?base64?…?=`.
fn decode_header(value: &str) -> String {
    value
        .strip_prefix("=?base64?")
        .and_then(|rest| rest.strip_suffix("?="))
        .and_then(text::unbase64)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| value.to_owned())
}

/// A JSON-RPC error with its HTTP status.
pub fn error(status: u16, id: Value, code: i64, message: &str, data: Option<Value>) -> Response {
    let mut error = json!({"code": code, "message": message});
    if let Some(data) = data {
        error["data"] = data;
    }
    let mut body = json!({"jsonrpc": "2.0", "error": error});
    if !id.is_null() {
        body["id"] = id;
    }
    Response::json(status, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo;

    impl Host for Echo {
        fn tools(&self, _fresh: bool) -> Result<Vec<Tool>, String> {
            Ok(vec![Tool {
                name: "check".into(),
                description: "Check it".into(),
                input: crate::tools::object(Map::new()),
                read_only: true,
            }])
        }
        fn call(&self, tool: &Tool, arguments: &Value, by: Option<&str>) -> Called {
            Called::text(json!({"tool": tool.name, "arguments": arguments, "by": by}).to_string(), false)
        }
    }

    fn post(protocol: &Protocol, body: Value, headers: &[(&str, &str)]) -> (u16, Value, Response) {
        let request = Request {
            method: "POST".into(),
            target: "/mcp".into(),
            headers: headers.iter().map(|(name, value)| ((*name).into(), (*value).into())).collect(),
            body: serde_json::to_vec(&body).unwrap(),
        };
        let response = protocol.handle(&Echo, &request);
        let json = serde_json::from_slice(&response.body).unwrap_or(Value::Null);
        (response.status, json, response)
    }

    fn protocol() -> Protocol {
        Protocol::new("GameStudio16x", "0.1.0", "Tools of the open project.")
    }

    fn meta() -> Value {
        json!({META_VERSION: "2026-07-28", META_CAPABILITIES: {}, META_CLIENT: {"name": "agent", "version": "9"}})
    }

    fn modern_headers<'a>(method: &'a str, name: Option<&'a str>) -> Vec<(&'a str, &'a str)> {
        let mut headers = vec![("MCP-Protocol-Version", "2026-07-28"), ("Mcp-Method", method)];
        if let Some(name) = name {
            headers.push(("Mcp-Name", name));
        }
        headers
    }

    #[test]
    fn a_modern_client_discovers_lists_and_calls_without_a_handshake() {
        let p = protocol();
        let discover =
            json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": {"_meta": meta()}});
        let (status, json, _) = post(&p, discover, &modern_headers("server/discover", None));
        assert_eq!(status, 200);
        assert_eq!(json["result"]["supportedVersions"], json!(["2026-07-28"]));
        assert_eq!(json["result"]["resultType"], "complete");
        assert_eq!(json["result"]["_meta"][META_SERVER]["name"], "GameStudio16x");
        assert_eq!(json["result"]["cacheScope"], "private");

        let list = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {"_meta": meta()}});
        let (_, json, _) = post(&p, list, &modern_headers("tools/list", None));
        assert_eq!(json["result"]["tools"][0]["name"], "check");
        assert_eq!(json["result"]["tools"][0]["annotations"]["readOnlyHint"], true);
        assert_eq!(json["result"]["ttlMs"], 60000);

        let call = json!({"jsonrpc": "2.0", "id": "c", "method": "tools/call",
            "params": {"name": "check", "arguments": {"path": "."}, "_meta": meta()}});
        let (status, json, _) = post(&p, call.clone(), &modern_headers("tools/call", Some("check")));
        assert_eq!((status, json["id"].clone()), (200, json!("c")));
        let text: Value =
            serde_json::from_str(json["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text, json!({"tool": "check", "arguments": {"path": "."}, "by": "agent 9"}));
        assert_eq!(json["result"]["isError"], false);
        // The name may come encoded.
        let (status, _, _) = post(&p, call, &modern_headers("tools/call", Some("=?base64?Y2hlY2s=?=")));
        assert_eq!(status, 200);
    }

    #[test]
    fn a_modern_request_is_checked_against_its_headers_and_version() {
        let p = protocol();
        let list = |meta: Value| json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"_meta": meta}});
        let (status, json, _) = post(&p, list(meta()), &[]);
        assert_eq!((status, json["error"]["code"].clone()), (400, json!(-32020)));
        let (status, json, _) = post(&p, list(meta()), &modern_headers("tools/call", None));
        assert_eq!((status, json["error"]["code"].clone()), (400, json!(-32020)));
        let mut old = meta();
        old[META_VERSION] = json!("2099-01-01");
        let (status, json, _) = post(&p, list(old), &modern_headers("tools/list", None));
        assert_eq!((status, json["error"]["code"].clone()), (400, json!(-32022)));
        assert_eq!(json["error"]["data"], json!({"supported": ["2026-07-28"], "requested": "2099-01-01"}));
        let (status, json, _) =
            post(&p, list(json!({META_VERSION: "2026-07-28"})), &modern_headers("tools/list", None));
        assert_eq!((status, json["error"]["code"].clone()), (400, json!(-32602)));
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "check", "_meta": meta()}});
        let (status, json, _) = post(&p, call, &modern_headers("tools/call", Some("test")));
        assert_eq!((status, json["error"]["code"].clone()), (400, json!(-32020)));
        let other =
            json!({"jsonrpc": "2.0", "id": 1, "method": "resources/list", "params": {"_meta": meta()}});
        let (status, json, _) = post(&p, other, &modern_headers("resources/list", None));
        assert_eq!((status, json["error"]["code"].clone()), (404, json!(-32601)));
        let bare = json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover"});
        assert_eq!(post(&p, bare, &[]).0, 400);
    }

    #[test]
    fn an_older_client_initializes_and_keeps_its_session() {
        let p = protocol();
        let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "old-agent", "version": "1"}}});
        let (status, json, response) = post(&p, init, &[]);
        assert_eq!(status, 200);
        assert_eq!(json["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(json["result"]["serverInfo"]["name"], "GameStudio16x");
        let session = response.header("mcp-session-id").unwrap().to_owned();
        assert_eq!(session.len(), 32);

        let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert_eq!(post(&p, initialized, &[("Mcp-Session-Id", &session)]).0, 202);
        let headers = [("Mcp-Session-Id", session.as_str()), ("MCP-Protocol-Version", "2025-06-18")];
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "check"}});
        let (_, json, _) = post(&p, call, &headers);
        let text: Value =
            serde_json::from_str(json["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text["by"], "old-agent 1");
        assert_eq!(text["arguments"], json!({}));
        let (_, json, _) = post(&p, json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}), &headers);
        assert_eq!(json["result"], json!({}));

        // A session the bridge never made, a version it does not speak, a newer version asked
        // for by initialize.
        let list = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"});
        assert_eq!(post(&p, list.clone(), &[("Mcp-Session-Id", "nope")]).0, 404);
        assert_eq!(post(&p, list.clone(), &[("MCP-Protocol-Version", "2024-11-05")]).0, 400);
        assert_eq!(post(&p, list, &[]).0, 200, "no session at all is served");
        let newer = json!({"jsonrpc": "2.0", "id": 4, "method": "initialize", "params": {"protocolVersion": "2030-01-01"}});
        assert_eq!(post(&p, newer, &[]).1["result"]["protocolVersion"], "2025-11-25");
    }

    #[test]
    fn what_is_not_one_request_is_answered_in_words() {
        let p = protocol();
        let request = Request {
            method: "POST".into(),
            target: "/mcp".into(),
            headers: vec![],
            body: b"{nope".to_vec(),
        };
        let response = p.handle(&Echo, &request);
        assert_eq!(response.status, 400);
        let batch = json!([{"jsonrpc": "2.0", "id": 1, "method": "ping"}]);
        let (status, json, _) = post(&p, batch, &[]);
        assert_eq!((status, json["error"]["code"].clone()), (400, json!(-32600)));
        assert!(json["error"]["message"].as_str().unwrap().contains("batches"));
        assert_eq!(post(&p, json!({"jsonrpc": "2.0", "id": 1, "result": {}}), &[]).0, 202);
        assert_eq!(post(&p, json!({"jsonrpc": "2.0", "id": null, "method": "ping"}), &[]).0, 400);
        let unknown = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "rm"}});
        let (status, json, _) = post(&p, unknown, &[]);
        assert_eq!((status, json["error"]["code"].clone()), (200, json!(-32602)));
        assert_eq!(json["error"]["message"], "Unknown tool: rm. The tools are check.");
        let nameless = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {}});
        assert_eq!(post(&p, nameless, &[]).1["error"]["code"], -32602);
    }
}
