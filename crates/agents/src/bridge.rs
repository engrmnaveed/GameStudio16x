//! Where the studio's bridge is, as an agent is given it.
//!
//! The running studio hosts the bridge, a tool server over HTTP on this machine
//! with a token made at each start, and writes where it is into the open
//! project's `.gamestudio16x/bridge.json`. An adapter reads it here and hands it
//! to the agent for this run only, in the agent's own way of being pointed at a
//! tool server.
//!
//! `read` is the one place in this crate that knows that file's form, layout 1
//! as the bridge (roadmap F1, `docs/bridge.md`) writes it: `format`, `url`,
//! `token`, and fields this crate does not need. Another layout is refused with
//! one line. If the bridge's form changes, this function changes and nothing else.

use std::fmt;
use std::path::Path;

use serde_json::Value;

/// The name the bridge has among an agent's tool servers. Its tools are named after it
/// (`mcp__gamestudio16x__test` in Claude Code).
pub const SERVER_NAME: &str = "gamestudio16x";

/// The bridge's file, inside the studio's own folder of a project.
pub const FILE: &str = ".gamestudio16x/bridge.json";

/// The largest bridge file the studio reads. The real one is a few hundred bytes.
const LIMIT: u64 = 64 * 1024;

/// The layout of the bridge's file this crate knows.
const FORMAT: u64 = 1;

/// Where the bridge listens, and the token it asks for.
#[derive(Clone, PartialEq, Eq)]
pub struct Bridge {
    /// An address on this machine: `http://127.0.0.1:PORT/...`.
    pub url: String,
    pub token: String,
}

/// The token is never printed, not even in a test's failure.
impl fmt::Debug for Bridge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bridge").field("url", &self.url).field("token", &"…").finish()
    }
}

/// The bridge of the project in `project`, or one line that says why there is none.
pub fn read(project: &Path) -> Result<Bridge, String> {
    let path = project.join(FILE);
    let not_running =
        "The studio's bridge is not running for this project, so an agent cannot be started with it.";
    let size = std::fs::metadata(&path).map_err(|_| not_running.to_string())?.len();
    if size > LIMIT {
        return Err(format!("`{FILE}` is larger than the studio reads ({size} bytes)."));
    }
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("`{FILE}` could not be read: {error}."))?;
    let value: Value = serde_json::from_str(&text).map_err(|_| format!("`{FILE}` is not JSON."))?;
    match value.get("format").and_then(Value::as_u64) {
        Some(FORMAT) => {}
        Some(other) => {
            return Err(format!("`{FILE}` is in layout {other}; this studio knows layout {FORMAT}."));
        }
        None => return Err(format!("`{FILE}` does not say its layout; this studio knows layout {FORMAT}.")),
    }
    let field = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
    let (Some(url), Some(token)) = (field("url"), field("token")) else {
        return Err(format!("`{FILE}` does not say where the bridge is: it needs `url` and `token`."));
    };
    let bridge = Bridge { url, token };
    check(&bridge)?;
    Ok(bridge)
}

/// The bridge must be on this machine, and both values must be safe to put into an agent's
/// configuration as they are.
fn check(bridge: &Bridge) -> Result<(), String> {
    let local = ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"];
    let plain = |text: &str| text.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'\\'));
    if !local.iter().any(|start| bridge.url.starts_with(start)) || !plain(&bridge.url) {
        return Err(format!(
            "`{FILE}` names a bridge that is not on this machine; the studio gives an agent only its own bridge."
        ));
    }
    if bridge.token.is_empty() || bridge.token.len() > 512 || !plain(&bridge.token) {
        return Err(format!("`{FILE}` holds a token the studio cannot pass on."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project_with(text: &str) -> tempfile::TempDir {
        let project = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(project.path().join(".gamestudio16x")).unwrap();
        std::fs::write(project.path().join(FILE), text).unwrap();
        project
    }

    #[test]
    fn the_bridge_is_read_from_the_project() {
        let project =
            project_with(r#"{"format":1,"url":"http://127.0.0.1:4321/mcp","token":"t0k3n","pid":7}"#);
        let bridge = read(project.path()).unwrap();
        assert_eq!(bridge.url, "http://127.0.0.1:4321/mcp");
        assert_eq!(bridge.token, "t0k3n");
        assert!(!format!("{bridge:?}").contains("t0k3n"), "the token is never printed");
    }

    #[test]
    fn no_file_means_no_bridge() {
        let project = tempfile::tempdir().unwrap();
        assert!(read(project.path()).unwrap_err().contains("bridge is not running"));
    }

    #[test]
    fn a_bridge_elsewhere_or_a_strange_value_is_refused() {
        for text in [
            r#"{"format":1,"url":"http://example.com:80/mcp","token":"t"}"#,
            r#"{"format":1,"url":"https://127.0.0.1:1/mcp","token":"t"}"#,
            r#"{"format":1,"url":"http://127.0.0.1:1/m\"cp","token":"t"}"#,
            r#"{"format":1,"url":"http://127.0.0.1:1/mcp","token":"a b"}"#,
            r#"{"format":1,"url":"http://127.0.0.1:1/mcp","token":""}"#,
            r#"{"format":1,"url":"http://127.0.0.1:1/mcp"}"#,
            r#"{"url":"http://127.0.0.1:1/mcp","token":"t"}"#,
            r#"{"format":2,"url":"http://127.0.0.1:1/mcp","token":"t"}"#,
            r#"not json"#,
        ] {
            assert!(read(project_with(text).path()).is_err(), "{text}");
        }
    }
}
