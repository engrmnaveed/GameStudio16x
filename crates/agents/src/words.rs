//! What an agent does, in plain words: the tool, and exactly what it acts on.
//!
//! A request for permission is a button with the exact action. These words say
//! what kind of thing it is ("run the command", "change the file") and the
//! subject is what the agent gave, unchanged: the command, the file, the address.
//! A tool the studio has no words for is named by the agent's own name for it,
//! and its whole input is shown beside the button all the same.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::Action;
use crate::bridge::SERVER_NAME;

fn action(tool: &str, ask: &str, did: &str, subject: Option<String>, outside_project: bool) -> Action {
    Action { tool: tool.to_owned(), ask: ask.to_owned(), did: did.to_owned(), subject, outside_project }
}

/// A file as the producer reads it: relative to the project when it is inside, else as given.
/// The second value is true when it is outside the project folder.
pub fn place(file: &str, project: &Path) -> (String, bool) {
    let given = Path::new(file);
    let joined = if given.is_absolute() { given.to_path_buf() } else { project.join(given) };
    let tidy = tidy(&joined);
    // The agent may give the path through a link the project's own path does not use.
    let tidy = std::fs::canonicalize(&tidy)
        .ok()
        .or_else(|| {
            let parent = tidy.parent()?.canonicalize().ok()?;
            Some(parent.join(tidy.file_name()?))
        })
        .unwrap_or(tidy);
    match tidy.strip_prefix(project) {
        Ok(inside) if !inside.as_os_str().is_empty() => {
            let parts: Vec<String> =
                inside.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
            (parts.join("/"), false)
        }
        Ok(_) => (".".into(), false),
        Err(_) => (file.to_owned(), true),
    }
}

/// `a/b/../c` as `a/c`, without asking the file system.
fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn text<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str)
}

/// A command as one line, whether the agent gave it as text or as a list of words.
pub fn command_line(command: &Value) -> Option<String> {
    match command {
        Value::String(line) => Some(line.clone()),
        Value::Array(words) => {
            let words: Vec<&str> = words.iter().filter_map(Value::as_str).collect();
            (!words.is_empty()).then(|| words.join(" "))
        }
        _ => None,
    }
}

/// Running a command, from either agent.
pub fn run_command(tool: &str, command: Option<String>) -> Action {
    action(tool, "run the command", "ran the command", command, false)
}

/// Changing files, from either agent. `files` are as the agent gave them.
pub fn change_files(tool: &str, files: &[String], project: &Path) -> Action {
    let placed: Vec<(String, bool)> = files.iter().map(|file| place(file, project)).collect();
    let outside = placed.iter().any(|(_, outside)| *outside);
    let names: Vec<String> = placed.into_iter().map(|(name, _)| name).collect();
    match names.len() {
        0 => action(tool, "change files", "changed files", None, false),
        1 => action(tool, "change the file", "changed the file", names.into_iter().next(), outside),
        _ => action(tool, "change these files", "changed these files", Some(names.join(", ")), outside),
    }
}

/// A tool of a tool server: the studio's bridge, or another.
pub fn server_tool(full: &str, server: &str, tool: &str) -> Action {
    if server == SERVER_NAME {
        action(full, "use the studio's tool", "used the studio's tool", Some(tool.to_owned()), false)
    } else {
        action(
            full,
            &format!("use the tool of {server}"),
            &format!("used the tool of {server}"),
            Some(tool.to_owned()),
            false,
        )
    }
}

/// A tool of Claude Code, by its name and input as Claude Code gave them.
pub fn claude(tool: &str, input: &Value, project: &Path) -> Action {
    let file = |key: &str| text(input, key).map(|file| place(file, project));
    let on_file = |ask: &str, did: &str, key: &str| match file(key) {
        Some((name, outside)) => action(tool, ask, did, Some(name), outside),
        None => action(tool, ask, did, None, false),
    };
    if let Some(rest) = tool.strip_prefix("mcp__")
        && let Some((server, name)) = rest.split_once("__")
    {
        return server_tool(tool, server, name);
    }
    match tool {
        "Bash" => run_command(tool, text(input, "command").map(str::to_owned)),
        "Edit" | "MultiEdit" => on_file("change the file", "changed the file", "file_path"),
        "Write" => on_file("write the file", "wrote the file", "file_path"),
        "NotebookEdit" => on_file("change the notebook", "changed the notebook", "notebook_path"),
        "Read" => on_file("read the file", "read the file", "file_path"),
        "Glob" | "Grep" => action(
            tool,
            "search the files for",
            "searched the files for",
            text(input, "pattern").map(str::to_owned),
            false,
        ),
        "WebFetch" => action(
            tool,
            "fetch the web page",
            "fetched the web page",
            text(input, "url").map(str::to_owned),
            false,
        ),
        "WebSearch" => action(
            tool,
            "search the web for",
            "searched the web for",
            text(input, "query").map(str::to_owned),
            false,
        ),
        _ => action(tool, "use its tool", "used its tool", Some(tool.to_owned()), false),
    }
}

/// The files a Claude Code tool changes, when it is one that changes a file.
pub fn claude_changes(tool: &str, input: &Value) -> Option<String> {
    match tool {
        "Edit" | "MultiEdit" | "Write" => text(input, "file_path").map(str::to_owned),
        "NotebookEdit" => text(input, "notebook_path").map(str::to_owned),
        _ => None,
    }
}

/// What came back from a tool, as text: a string, or the text parts of a list of blocks.
pub fn flatten(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .map(|part| match part.get("text").and_then(Value::as_str) {
                Some(text) => text.to_owned(),
                None => part.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        other => match other.get("content") {
            Some(content) => flatten(content),
            None => other.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_file_inside_the_project_is_shown_relative_to_it() {
        let project = Path::new("/games/tiny");
        assert_eq!(place("/games/tiny/scenes/main.toml", project), ("scenes/main.toml".into(), false));
        assert_eq!(place("scenes/./a/../main.toml", project), ("scenes/main.toml".into(), false));
        assert_eq!(place("/etc/passwd", project), ("/etc/passwd".into(), true));
        assert_eq!(place("../other/x.toml", project), ("../other/x.toml".into(), true));
    }

    #[test]
    fn each_tool_says_what_it_acts_on() {
        let project = Path::new("/games/tiny");
        let bash = claude("Bash", &json!({"command": "rm -rf build", "description": "Remove"}), project);
        assert_eq!((bash.ask.as_str(), bash.subject.as_deref()), ("run the command", Some("rm -rf build")));
        let edit = claude("Edit", &json!({"file_path": "/games/tiny/scenes/valley.toml"}), project);
        assert_eq!(
            (edit.did.as_str(), edit.subject.as_deref()),
            ("changed the file", Some("scenes/valley.toml"))
        );
        let outside = claude("Write", &json!({"file_path": "/elsewhere/notes.txt"}), project);
        assert!(outside.outside_project);
        let bridge = claude("mcp__gamestudio16x__test", &json!({}), project);
        assert_eq!((bridge.ask.as_str(), bridge.subject.as_deref()), ("use the studio's tool", Some("test")));
        let other = claude("Frobnicate", &json!({"x": 1}), project);
        assert_eq!((other.ask.as_str(), other.subject.as_deref()), ("use its tool", Some("Frobnicate")));
        let files =
            change_files("fileChange", &["/games/tiny/a.toml".into(), "/games/tiny/b.toml".into()], project);
        assert_eq!(files.subject.as_deref(), Some("a.toml, b.toml"));
    }

    #[test]
    fn what_came_back_is_read_as_text() {
        assert_eq!(flatten(&json!("plain")), "plain");
        assert_eq!(flatten(&json!([{"type": "text", "text": "a"}, {"type": "text", "text": "b"}])), "a\nb");
        assert_eq!(flatten(&json!({"content": [{"type": "text", "text": "c"}]})), "c");
        assert_eq!(command_line(&json!(["cargo", "test"])).as_deref(), Some("cargo test"));
    }
}
