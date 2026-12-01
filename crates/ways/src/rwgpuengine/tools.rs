//! The tools this engine offers an agent through the studio's bridge.
//!
//! Each tool is one command of `rwgpu`, under the command's own name, and returns the JSON
//! the command printed. What each tool says and which inputs it has come from the installed
//! program's `help --json`; what is kept here is the studio's decision of which of those
//! inputs are safe for an agent to pass, and what kind of value each takes:
//!
//! - a **path** is a file inside the project, checked by the core, given relative to it;
//! - a **word** is text that does not start with `-`, so it is never read as a flag;
//! - a **count** is a whole number; a **switch** is on or off.
//!
//! Left out on purpose: every flag that writes a file the studio does not choose (`--out` of
//! `docs`, `--update-refs` of `test`, which would accept new reference pictures without the
//! producer's yes), `--compare`, which writes beside its picture, and `--json`, always given.
//! `shot` draws into the folder the bridge names, in the studio's cache, never the project.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};
use studio_core::files::fnv1a;
use studio_core::model::{Failure, FailureKind};
use studio_core::tools::{Tool, ToolRun, object};

use super::call::{self, LIMIT_PLAYTESTS, LIMIT_PROBE, LIMIT_QUESTION};
use super::{argument, not_a_project};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Path,
    Word,
    Count,
    Switch,
}

struct Offered {
    command: &'static str,
    /// The command's one argument, by the name the help gives it in lower case, if it is offered.
    argument: Option<(&'static str, Kind)>,
    flags: &'static [(&'static str, Kind)],
    /// True when the command changes no file of the project, the engine's own output included.
    read_only: bool,
    limit: Duration,
}

const MOMENT: [(&str, Kind); 3] =
    [("--frame", Kind::Count), ("--input", Kind::Path), ("--seed", Kind::Count)];

const OFFERED: [Offered; 7] = [
    Offered {
        command: "check",
        argument: Some(("path", Kind::Path)),
        flags: &[],
        read_only: true,
        limit: LIMIT_QUESTION,
    },
    Offered {
        command: "run",
        argument: Some(("path", Kind::Path)),
        flags: &[
            ("--frames", Kind::Count),
            ("--input", Kind::Path),
            ("--seed", Kind::Count),
            ("--events", Kind::Switch),
            ("--watch", Kind::Word),
            ("--hash-every", Kind::Count),
            ("--track", Kind::Word),
        ],
        read_only: true,
        limit: LIMIT_QUESTION,
    },
    // `test` writes its new pictures and their differences into the engine's own `out/tests/`.
    Offered {
        command: "test",
        argument: Some(("path", Kind::Path)),
        flags: &[("--filter", Kind::Word)],
        read_only: false,
        limit: LIMIT_PLAYTESTS,
    },
    Offered {
        command: "shot",
        argument: Some(("path", Kind::Path)),
        flags: &MOMENT,
        read_only: true,
        limit: LIMIT_QUESTION,
    },
    Offered {
        command: "inspect",
        argument: Some(("path", Kind::Path)),
        flags: &[
            MOMENT[0],
            MOMENT[1],
            MOMENT[2],
            ("--entity", Kind::Word),
            ("--component", Kind::Word),
            ("--events", Kind::Switch),
            ("--since", Kind::Count),
            ("--watch", Kind::Word),
            ("--place", Kind::Word),
        ],
        read_only: true,
        limit: LIMIT_QUESTION,
    },
    Offered {
        command: "explain",
        argument: Some(("topic", Kind::Word)),
        flags: &[],
        read_only: true,
        limit: LIMIT_QUESTION,
    },
    // The whole reference is about 100 KB. When the installed engine's `docs` takes a topic, it is
    // offered and the agent is told to ask for one; without one, the tool answers what the engine
    // answers, whole. The bridge never cuts an answer.
    Offered {
        command: "docs",
        argument: Some(("topic", Kind::Word)),
        flags: &[("--agents", Kind::Switch)],
        read_only: true,
        limit: LIMIT_QUESTION,
    },
];

/// What `shot` adds to the command's own words: where its picture goes.
const SHOT_NOTE: &str = "The picture comes back with the answer.";

/// What `docs` adds when the engine's `docs` takes a topic.
const DOCS_NOTE: &str = "The whole reference is long: ask for a `topic`.";

/// The tools, as the installed program describes its commands. A command or flag it does not
/// list, or lists with another kind of value than the studio expects, is not offered.
pub fn tools(program: &Path) -> Result<Vec<Tool>, Failure> {
    let reply = call::call(program, None, "help", &[], LIMIT_PROBE)?;
    let commands = reply.json.get("commands").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut tools = Vec::new();
    for offered in &OFFERED {
        let Some(help) = commands.iter().find(|command| command["name"] == offered.command) else { continue };
        let mut properties = Map::new();
        if let Some((name, kind)) = offered.argument {
            let listed = help["args"].as_array().into_iter().flatten().find(|arg| {
                arg["name"].as_str().map(|listed| listed.trim_matches(['[', ']']).to_lowercase())
                    == Some(name.to_owned())
            });
            if let Some(listed) = listed {
                properties.insert(name.into(), property(kind, listed["doc"].as_str()));
            }
        }
        for (flag, kind) in offered.flags {
            let listed =
                help["flags"].as_array().into_iter().flatten().find(|listed| listed["name"] == *flag);
            if let Some(listed) = listed.filter(|listed| kind_of(&listed["value"]) == Some(*kind)) {
                properties
                    .insert(flag.trim_start_matches('-').into(), property(*kind, listed["doc"].as_str()));
            }
        }
        let mut description = help["summary"].as_str().unwrap_or(offered.command).to_owned();
        if offered.command == "shot" {
            add_note(&mut description, SHOT_NOTE);
        }
        if offered.command == "docs" && properties.contains_key("topic") {
            add_note(&mut description, DOCS_NOTE);
        }
        tools.push(Tool {
            name: offered.command.into(),
            description,
            input: object(properties),
            read_only: offered.read_only,
        });
    }
    Ok(tools)
}

/// Run one tool for a project. Every value is checked for what it means before the program
/// is started; anything else is refused in words.
pub fn run(
    program: &Path,
    project: &Path,
    tool: &str,
    input: &Map<String, Value>,
    pictures: &Path,
) -> Result<ToolRun, Failure> {
    let Some(offered) = OFFERED.iter().find(|offered| offered.command == tool) else {
        return Err(bad(format!("`{tool}` is not a tool of rwgpuengine.")));
    };
    let known = |key: &str| {
        offered.argument.is_some_and(|(name, _)| name == key)
            || offered.flags.iter().any(|(flag, _)| flag.trim_start_matches('-') == key)
    };
    if let Some(key) = input.keys().find(|key| !known(key)) {
        return Err(bad(format!("`{key}` is not an input of `{tool}`.")));
    }
    let mut args: Vec<OsString> = Vec::new();
    if let Some((name, kind)) = offered.argument {
        match input.get(name) {
            Some(value) => args.extend(value_of(project, name, kind, value)?),
            // The project itself, said plainly: the engine would otherwise look in parent folders.
            None if kind == Kind::Path => args.push(".".into()),
            None => {}
        }
    }
    for (flag, kind) in offered.flags {
        let Some(value) = input.get(flag.trim_start_matches('-')) else { continue };
        match kind {
            Kind::Switch if value == &Value::Bool(true) => args.push(flag.into()),
            Kind::Switch if value == &Value::Bool(false) => {}
            Kind::Switch => {
                return Err(bad(format!("`{}` must be true or false.", flag.trim_start_matches('-'))));
            }
            kind => {
                args.push(flag.into());
                args.extend(value_of(project, flag.trim_start_matches('-'), *kind, value)?);
            }
        }
    }
    let mut drawn = None;
    if tool == "shot" {
        // The same input draws the same picture, so it replaces the one drawn before.
        let key = serde_json::to_string(input).unwrap_or_default();
        let out = pictures.join(format!("shot-{:016x}.png", fnv1a(key.as_bytes())));
        args.extend(["--out".into(), out.as_os_str().to_owned()]);
        drawn = Some(out);
    }
    if !project.join(super::PROJECT_FILE).is_file() {
        return Err(not_a_project());
    }
    let output = call::run(program, Some(project), offered.command, &args, offered.limit)?;
    // A command line the engine refuses (exit code 2) is still its answer, for the agent to read.
    let refused = output.code == Some(2);
    if refused {
        call::envelope(offered.command, &output)?;
    } else {
        call::read(offered.command, &output)?;
    }
    let json = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let pictures: Vec<PathBuf> = drawn.into_iter().filter(|out| out.is_file()).collect();
    Ok(ToolRun { json, refused, pictures, took_ms: output.took_ms })
}

/// The engine's summary, ended as a sentence, then the studio's note.
fn add_note(description: &mut String, note: &str) {
    if !description.ends_with(['.', '!', '?']) {
        description.push('.');
    }
    description.push(' ');
    description.push_str(note);
}

fn value_of(project: &Path, key: &str, kind: Kind, value: &Value) -> Result<Option<OsString>, Failure> {
    match kind {
        Kind::Path => {
            let text = value.as_str().ok_or_else(|| bad(format!("`{key}` must be text.")))?;
            let checked = studio_core::paths::inside(project, text)?;
            Ok(Some(argument(&checked.relative)?.into()))
        }
        Kind::Word => {
            let text = value.as_str().ok_or_else(|| bad(format!("`{key}` must be text.")))?;
            Ok(Some(argument(text)?.into()))
        }
        Kind::Count => {
            let count =
                value.as_u64().ok_or_else(|| bad(format!("`{key}` must be a whole number, 0 or more.")))?;
            Ok(Some(count.to_string().into()))
        }
        Kind::Switch => Ok(None),
    }
}

fn property(kind: Kind, doc: Option<&str>) -> Value {
    let mut property = match kind {
        Kind::Path | Kind::Word => json!({"type": "string"}),
        Kind::Count => json!({"type": "integer", "minimum": 0}),
        Kind::Switch => json!({"type": "boolean"}),
    };
    if let Some(doc) = doc.filter(|doc| !doc.is_empty()) {
        property["description"] = json!(doc);
    }
    property
}

/// The kind of value the help says a flag takes.
fn kind_of(value: &Value) -> Option<Kind> {
    match value.as_str() {
        None if value.is_null() => Some(Kind::Switch),
        None => None,
        Some("N") => Some(Kind::Count),
        Some("FILE") => Some(Kind::Path),
        Some("DIR") => None,
        Some(_) => Some(Kind::Word),
    }
}

fn bad(message: String) -> Failure {
    Failure { kind: FailureKind::BadRequest, message, hint: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kinds_follow_the_help() {
        assert_eq!(kind_of(&Value::Null), Some(Kind::Switch));
        assert_eq!(kind_of(&json!("N")), Some(Kind::Count));
        assert_eq!(kind_of(&json!("FILE")), Some(Kind::Path));
        assert_eq!(kind_of(&json!("NAMES")), Some(Kind::Word));
        assert_eq!(kind_of(&json!("DIR")), None);
    }

    #[test]
    fn no_tool_passes_a_flag_that_writes_where_the_studio_did_not_choose() {
        for offered in &OFFERED {
            for (flag, _) in offered.flags {
                assert!(
                    !["--out", "--update-refs", "--compare", "--json", "--force"].contains(flag),
                    "{flag}"
                );
            }
        }
        assert!(OFFERED.len() <= 7, "the studio's own two tools make nine");
        // `test` writes the engine's pictures into the project, so the bridge runs it under the open
        // project's lock on the playtests, never beside a snapshot's run.
        let writes: Vec<&str> =
            OFFERED.iter().filter(|offered| !offered.read_only).map(|offered| offered.command).collect();
        assert_eq!(writes, ["test"]);
    }

    /// A made-up engine: `help` lists one command, `docs`, as `docs_help` says; `docs` prints the
    /// arguments it was given.
    #[cfg(unix)]
    fn made_up_engine(folder: &Path, docs_help: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let help = format!(r#"{{"format": 2, "command": "help", "ok": true, "commands": [{docs_help}]}}"#);
        let body = format!(
            "#!/bin/sh\nif [ \"$1\" = help ]; then printf '%s' '{help}'; else printf '{{\"format\": 2, \"command\": \"%s\", \"ok\": true, \"args\": \"%s\"}}' \"$1\" \"$*\"; fi\n"
        );
        let path = folder.join("engine.sh");
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn docs_offers_a_topic_only_when_the_engine_takes_one() {
        let folder = tempfile::tempdir().unwrap();
        let project = folder.path().join("game");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(super::super::PROJECT_FILE), "").unwrap();
        let agents = r#"{"name": "--agents", "value": null, "doc": "The AGENTS.md."}"#;

        // An engine whose `docs` takes no topic: the reference whole, said as the engine says it.
        let without = made_up_engine(
            folder.path(),
            &format!(
                r#"{{"name": "docs", "summary": "Print the reference", "args": [], "flags": [{agents}]}}"#
            ),
        );
        let listed = tools(&without).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].description, "Print the reference");
        let inputs: Vec<&String> = listed[0].input["properties"].as_object().unwrap().keys().collect();
        assert_eq!(inputs, ["agents"]);

        // An engine whose `docs` takes one: offered, and the agent is told to ask for one.
        let with = made_up_engine(
            folder.path(),
            &format!(
                r#"{{"name": "docs", "summary": "Print the reference", "args": [{{"name": "[TOPIC]", "doc": "One part of it."}}], "flags": [{agents}]}}"#
            ),
        );
        let listed = tools(&with).unwrap();
        assert_eq!(
            listed[0].description,
            "Print the reference. The whole reference is long: ask for a `topic`."
        );
        assert_eq!(
            listed[0].input["properties"]["topic"],
            json!({"type": "string", "description": "One part of it."})
        );
        let input = json!({"topic": "formats", "agents": true});
        let ran = run(&with, &project, "docs", input.as_object().unwrap(), folder.path()).unwrap();
        let printed: Value = serde_json::from_str(&ran.json).unwrap();
        assert_eq!(printed["args"], "docs formats --agents --json");
        let flag = json!({"topic": "-x"});
        let refused = run(&with, &project, "docs", flag.as_object().unwrap(), folder.path()).unwrap_err();
        assert!(refused.message.contains("starts with `-`"), "{}", refused.message);
    }

    #[test]
    fn a_note_follows_the_engines_words_as_a_sentence() {
        let mut plain = "Render a frame".to_owned();
        add_note(&mut plain, SHOT_NOTE);
        assert_eq!(plain, "Render a frame. The picture comes back with the answer.");
        let mut ended = "Render a frame.".to_owned();
        add_note(&mut ended, SHOT_NOTE);
        assert_eq!(ended, "Render a frame. The picture comes back with the answer.");
    }

    #[test]
    fn values_are_checked_before_the_engine_is_started() {
        let folder = tempfile::tempdir().unwrap();
        let project = folder.path().join("game");
        std::fs::create_dir_all(project.join("tests")).unwrap();
        std::fs::write(project.join("tests/a.toml"), "").unwrap();
        std::fs::write(project.join("-x.toml"), "").unwrap();
        let project = project.canonicalize().unwrap();
        let program = folder.path().join("no-engine");
        let refused = |tool: &str, input: Value| {
            run(&program, &project, tool, input.as_object().unwrap(), folder.path()).unwrap_err().message
        };
        assert_eq!(refused("run", json!({"input": "../a.toml"})), "`../a.toml` may not hold `..`.");
        assert_eq!(
            refused("run", json!({"path": "/etc/passwd"})),
            "`/etc/passwd` must be relative to its folder."
        );
        assert_eq!(
            refused("check", json!({"path": "-x.toml"})),
            "`-x.toml` cannot be given to the engine: it is empty or starts with `-`."
        );
        assert_eq!(
            refused("test", json!({"filter": "--update-refs"})),
            "`--update-refs` cannot be given to the engine: it is empty or starts with `-`."
        );
        assert_eq!(refused("test", json!({"update-refs": true})), "`update-refs` is not an input of `test`.");
        assert_eq!(refused("docs", json!({"out": "x"})), "`out` is not an input of `docs`.");
        assert_eq!(refused("shot", json!({"frame": -3})), "`frame` must be a whole number, 0 or more.");
        assert_eq!(refused("run", json!({"events": "yes"})), "`events` must be true or false.");
        assert_eq!(refused("serve", json!({})), "`serve` is not a tool of rwgpuengine.");
        // A good input reaches the point of starting the program, which is not there.
        let failure = run(
            &program,
            &project,
            "run",
            json!({"input": "tests/a.toml"}).as_object().unwrap(),
            folder.path(),
        )
        .unwrap_err();
        assert_eq!(failure.kind, FailureKind::NotAProject);
    }
}
