//! The tools a way to build offers an agent through the bridge.
//!
//! Each tool is a thin cover over one command of the way to build, named in
//! plain words, and returns what the engine printed as it printed it. The way
//! lists its tools with their descriptions and input, from the installed
//! engine, and runs them; the bridge checks the input against the list before
//! the way sees it, and names no engine.
//!
//! An input is a JSON Schema object of a small kind, so that the bridge can
//! check it without a library: `"type": "object"`, `"properties"` whose types
//! are `string`, `integer` (with `"minimum": 0`), `boolean` or an `array` of
//! strings, an optional `"required"` list, and `"additionalProperties": false`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::model::{Answer, Failure, FailureKind};

/// The longest string the bridge passes in an input, in characters.
pub const STRING_LIMIT: usize = 1024;
/// The most strings in one array of an input.
pub const ARRAY_LIMIT: usize = 64;
/// The largest input of one call, as JSON, in bytes.
pub const INPUT_LIMIT: usize = 16 * 1024;

/// A tool, as an agent is told about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    /// One plain word: `check`, `run`.
    pub name: String,
    /// One short line, in the engine's words where it has them.
    pub description: String,
    /// The JSON Schema of the tool's input. See the module's note for what it may hold.
    pub input: Value,
    /// True when the tool writes no file of the project, not even the engine's own output. A tool
    /// that does write runs one at a time with the studio's own runs of the playtests.
    pub read_only: bool,
}

/// What one run of a tool gave.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRun {
    /// What the engine printed: one JSON object, as it printed it.
    pub json: String,
    /// True when the engine refused the request itself (it did not understand it), not when it
    /// answered that the project has problems.
    pub refused: bool,
    /// The pictures the tool drew, each a file in the folder it was given for them.
    pub pictures: Vec<std::path::PathBuf>,
    /// How long the engine took, start of its program included, in milliseconds.
    pub took_ms: f64,
}

/// An input with an object of properties, for a way's tool list.
pub fn object(properties: Map<String, Value>) -> Value {
    serde_json::json!({ "type": "object", "properties": properties, "additionalProperties": false })
}

/// Check an input against the tool's schema: only its properties, each of its type, within
/// the limits above. The way checks what the values mean (a path inside the project, a value
/// that is not a flag); this checks their form. The message names what was wrong, in words.
pub fn check_input(tool: &Tool, input: &Value) -> Result<Map<String, Value>, Failure> {
    let Value::Object(input) = input else {
        return Err(bad(format!("The input of `{}` must be an object of named values.", tool.name)));
    };
    let size = serde_json::to_string(input).map(|text| text.len()).unwrap_or(usize::MAX);
    if size > INPUT_LIMIT {
        return Err(bad(format!("The input is {size} bytes; the studio takes up to {INPUT_LIMIT}.")));
    }
    let empty = Map::new();
    let properties = tool.input.get("properties").and_then(Value::as_object).unwrap_or(&empty);
    for (key, value) in input {
        let Some(schema) = properties.get(key) else {
            let known: Vec<&str> = properties.keys().map(String::as_str).collect();
            let takes = if known.is_empty() {
                "It takes no input.".to_owned()
            } else {
                format!("It takes: {}.", known.join(", "))
            };
            return Err(bad(format!("`{key}` is not an input of `{}`. {takes}", tool.name)));
        };
        check_value(key, value, schema)?;
    }
    let required = tool.input.get("required").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    for key in required.iter().filter_map(Value::as_str) {
        if !input.contains_key(key) {
            return Err(bad(format!("`{}` needs `{key}`.", tool.name)));
        }
    }
    Ok(input.clone())
}

fn check_value(key: &str, value: &Value, schema: &Value) -> Result<(), Failure> {
    match schema.get("type").and_then(Value::as_str) {
        Some("string") => check_string(key, value),
        Some("integer") => match value.as_u64() {
            Some(_) => Ok(()),
            None => Err(bad(format!("`{key}` must be a whole number, 0 or more."))),
        },
        Some("boolean") => match value {
            Value::Bool(_) => Ok(()),
            _ => Err(bad(format!("`{key}` must be true or false."))),
        },
        Some("array") => {
            let Value::Array(items) = value else {
                return Err(bad(format!("`{key}` must be a list of text.")));
            };
            if items.len() > ARRAY_LIMIT {
                return Err(bad(format!(
                    "`{key}` has {} items; the studio takes up to {ARRAY_LIMIT}.",
                    items.len()
                )));
            }
            items.iter().try_for_each(|item| check_string(key, item))
        }
        _ => Err(bad(format!("`{key}` has no type the studio can check."))),
    }
}

fn check_string(key: &str, value: &Value) -> Result<(), Failure> {
    let Value::String(text) = value else {
        return Err(bad(format!("`{key}` must be text.")));
    };
    let length = text.chars().count();
    if length > STRING_LIMIT {
        return Err(bad(format!("`{key}` is {length} characters; the studio takes up to {STRING_LIMIT}.")));
    }
    if text.contains('\0') {
        return Err(bad(format!("`{key}` holds a NUL character.")));
    }
    Ok(())
}

/// The answer a way gives when it offers an agent no tools.
pub fn none<T>() -> Answer<T> {
    Answer::unanswered("This way to build offers an agent no tools.")
}

fn bad(message: String) -> Failure {
    Failure { kind: FailureKind::BadRequest, message, hint: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tool() -> Tool {
        let properties = json!({
            "path": {"type": "string"},
            "frames": {"type": "integer", "minimum": 0},
            "events": {"type": "boolean"},
            "files": {"type": "array", "items": {"type": "string"}},
        });
        let mut input = object(properties.as_object().unwrap().clone());
        input["required"] = json!(["path"]);
        Tool { name: "run".into(), description: "Run it".into(), input, read_only: true }
    }

    #[test]
    fn a_good_input_passes_as_it_is() {
        let input = json!({"path": "tests/a.toml", "frames": 30, "events": true, "files": ["a", "b"]});
        assert_eq!(Value::Object(check_input(&tool(), &input).unwrap()), input);
    }

    #[test]
    fn a_bad_input_is_refused_in_words() {
        let long = "x".repeat(STRING_LIMIT + 1);
        let cases = [
            (json!([1, 2]), "The input of `run` must be an object of named values."),
            (
                json!({"path": "a", "out": "/x"}),
                "`out` is not an input of `run`. It takes: events, files, frames, path.",
            ),
            (json!({"frames": 3}), "`run` needs `path`."),
            (json!({"path": 3}), "`path` must be text."),
            (json!({"path": "a", "frames": -1}), "`frames` must be a whole number, 0 or more."),
            (json!({"path": "a", "frames": 1.5}), "`frames` must be a whole number, 0 or more."),
            (json!({"path": "a", "events": "yes"}), "`events` must be true or false."),
            (json!({"path": "a", "files": "a"}), "`files` must be a list of text."),
            (json!({"path": "a\u{0}b"}), "`path` holds a NUL character."),
            (json!({"path": long}), "`path` is 1025 characters; the studio takes up to 1024."),
        ];
        for (input, message) in cases {
            let failure = check_input(&tool(), &input).unwrap_err();
            assert_eq!((failure.kind, failure.message.as_str()), (FailureKind::BadRequest, message));
        }
        let many: Vec<String> = (0..20).map(|_| "y".repeat(1000)).collect();
        let failure = check_input(&tool(), &json!({"path": "a", "files": many})).unwrap_err();
        assert!(failure.message.starts_with("The input is "), "{}", failure.message);
    }
}
