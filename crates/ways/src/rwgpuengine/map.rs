//! The engine's JSON, read into the studio's model.
//!
//! What each command's answer becomes is recorded in `fixtures/ipc/` and told in
//! `fixtures/README.md`. Fields this code does not know are ignored and optional
//! fields may be absent: the layout number, checked in `call`, is the guard, not
//! the exact set of keys. Nothing is reworded; every label is the engine's.

use std::collections::BTreeMap;
use std::path::MAIN_SEPARATOR;

use serde_json::{Map, Value};
use studio_core::model::{
    Diagnostic, Entity, Event, Explanation, Failure, FailureKind, Group, ImageRef, ImageStore, Picture,
    PictureCheck, PictureStatus, Playtest, Playtests, Problems, Region, Severity, World,
};

use super::call::{Reply, first_diagnostic};

/// The fields every answer has. They are not part of what an answer says.
const ENVELOPE: [&str; 7] = ["rwgpu", "format", "command", "ok", "errors", "warnings", "diagnostics"];

/// The lists of what a project holds that `check` names, in the order they are shown.
const CONTENTS: [&str; 3] = ["scenes", "prefabs", "playtests"];

/// `check` → what is wrong with the project.
pub fn problems(reply: &Reply) -> Problems {
    let json = &reply.json;
    let contents = CONTENTS
        .iter()
        .filter_map(|label| {
            let items = json.get(*label)?.as_array()?;
            // Scenes and playtests are listed by their paths, prefabs by their names.
            let item = |item: &str| match *label {
                "prefabs" => item.to_owned(),
                _ => project_path(item, MAIN_SEPARATOR),
            };
            Some(Group {
                label: (*label).to_owned(),
                items: items.iter().filter_map(Value::as_str).map(item).collect(),
            })
        })
        .collect();
    Problems {
        ok: reply.ok,
        errors: count(json, "errors"),
        warnings: count(json, "warnings"),
        diagnostics: diagnostics(json.get("diagnostics"), MAIN_SEPARATOR),
        contents,
        took_ms: reply.took_ms,
    }
}

/// `test` → does it still work? A top-level diagnostic whose file is a playtest's
/// belongs to that playtest; the others stay with the answer.
pub fn playtests(reply: &Reply) -> Result<Playtests, Failure> {
    playtests_from(reply, MAIN_SEPARATOR)
}

/// The same, from a system whose separator is `separator`.
fn playtests_from(reply: &Reply, separator: char) -> Result<Playtests, Failure> {
    let json = &reply.json;
    let Some(tests) = json.get("tests").and_then(Value::as_array) else {
        return Err(missing(reply, "test", "tests"));
    };
    let mut playtests: Vec<Playtest> =
        tests.iter().filter_map(Value::as_object).map(|test| playtest(test, separator)).collect();
    let mut rest = Vec::new();
    for diagnostic in diagnostics(json.get("diagnostics"), separator) {
        let owner = diagnostic
            .file
            .as_deref()
            .and_then(|file| playtests.iter_mut().find(|playtest| playtest.path == file));
        match owner {
            Some(playtest) => playtest.diagnostics.push(diagnostic),
            None => rest.push(diagnostic),
        }
    }
    Ok(Playtests {
        ok: reply.ok,
        passed: count(json, "passed"),
        failed: count(json, "failed"),
        playtests,
        diagnostics: rest,
        took_ms: reply.took_ms,
    })
}

fn playtest(test: &Map<String, Value>, separator: char) -> Playtest {
    let path = path_field(test, "path", separator).unwrap_or_default();
    // A playtest that could not be loaded has only its path. Its name is its file's stem,
    // which is how the engine names every playtest it loads.
    let name = text(test, "name").unwrap_or_else(|| stem(&path));
    let pictures = test
        .get("shots")
        .and_then(Value::as_array)
        .map(|shots| {
            shots.iter().filter_map(Value::as_object).map(|shot| picture_check(shot, separator)).collect()
        })
        .unwrap_or_default();
    Playtest {
        name,
        ok: flag(test, "ok", false),
        loaded: flag(test, "loaded", true),
        scene: path_field(test, "scene", separator),
        frames: number(test, "frames").unwrap_or(0),
        seed: number(test, "seed"),
        state_hash: text(test, "state_hash"),
        expects: number(test, "expects").and_then(|n| u32::try_from(n).ok()).unwrap_or(0),
        pictures,
        diagnostics: Vec::new(),
        path,
    }
}

fn picture_check(shot: &Map<String, Value>, separator: char) -> PictureCheck {
    let status_word = text(shot, "status").unwrap_or_default();
    let status = match status_word.as_str() {
        "match" => PictureStatus::Match,
        "mismatch" => PictureStatus::Mismatch,
        "missing" => PictureStatus::Missing,
        _ => PictureStatus::Other,
    };
    let in_project = |key: &str| {
        path_field(shot, key, separator).map(|path| ImageRef { store: ImageStore::Project, path })
    };
    PictureCheck {
        frame: number(shot, "frame").unwrap_or(0),
        status,
        status_word,
        reference: in_project("reference")
            .unwrap_or(ImageRef { store: ImageStore::Project, path: String::new() }),
        actual: in_project("actual_image"),
        difference: in_project("diff_image"),
        diff_pixels: number(shot, "diff_pixels").unwrap_or(0),
        total_pixels: number(shot, "total_pixels").unwrap_or(0),
        allowed_diff_pixels: number(shot, "max_diff_pixels").unwrap_or(0),
        image_hash: text(shot, "image_hash"),
    }
}

/// `inspect --events` → what is in the world at this moment, and why.
pub fn world(reply: &Reply) -> Result<World, Failure> {
    let json = &reply.json;
    let (Some(frame), Some(state_hash), Some(listed)) =
        (number(json, "frame"), text(json, "state_hash"), json.get("entities").and_then(Value::as_array))
    else {
        return Err(missing(reply, "inspect", "frame, state_hash and entities"));
    };
    let entities: Vec<Entity> = listed.iter().filter_map(Value::as_object).map(entity).collect();
    let events = json
        .get("events")
        .and_then(Value::as_array)
        .map(|events| {
            events.iter().filter_map(Value::as_object).map(|event| self::event(event, &entities)).collect()
        })
        .unwrap_or_default();
    let event_counts = json
        .get("event_counts")
        .and_then(Value::as_object)
        .map(|counts| counts.iter().filter_map(|(kind, n)| Some((kind.clone(), n.as_u64()?))).collect())
        .unwrap_or_default();
    // `root` is the project folder, which the studio knows; `input` is the playtest.
    let mapped = ["root", "frame", "state_hash", "scene", "input", "entities", "events", "event_counts"];
    let more = json
        .iter()
        .filter(|(key, _)| !ENVELOPE.contains(&key.as_str()) && !mapped.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    Ok(World {
        frame,
        state_hash,
        scene: path_field(json, "scene", MAIN_SEPARATOR),
        playtest: path_field(json, "input", MAIN_SEPARATOR),
        entities,
        events,
        event_counts,
        more,
        took_ms: reply.took_ms,
    })
}

/// An entity's own fields become its id, name, kind and enabled; every other field is a property.
fn entity(fields: &Map<String, Value>) -> Entity {
    let own = ["id", "name", "prefab", "enabled"];
    let properties: BTreeMap<String, Value> = fields
        .iter()
        .filter(|(key, _)| !own.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    Entity {
        id: fields.get("id").map(id_text).unwrap_or_default(),
        name: text(fields, "name"),
        kind: text(fields, "prefab"),
        enabled: flag(fields, "enabled", true),
        place: place(&properties),
        properties,
    }
}

/// One line that says where an entity is, in the engine's own field names: where it is drawn
/// on the screen when it is pinned there, else its cell, else its position.
fn place(properties: &BTreeMap<String, Value>) -> Option<String> {
    ["screen_pos", "cell", "pos"].iter().find_map(|key| {
        let parts = properties.get(*key)?.as_array()?;
        if parts.is_empty() || !parts.iter().all(Value::is_number) {
            return None;
        }
        let numbers: Vec<String> = parts.iter().map(Value::to_string).collect();
        let word = key.strip_suffix("_pos").unwrap_or(key);
        Some(format!("{word} ({})", numbers.join(", ")))
    })
}

fn event(fields: &Map<String, Value>, entities: &[Entity]) -> Event {
    let own = ["frame", "kind", "entity", "message"];
    let entity_label = text(fields, "entity");
    let entity = entity_label.as_deref().and_then(|label| resolve(label, entities));
    Event {
        frame: number(fields, "frame").unwrap_or(0),
        kind: text(fields, "kind").unwrap_or_default(),
        entity,
        entity_label,
        message: text(fields, "message").unwrap_or_default(),
        details: fields
            .iter()
            .filter(|(key, _)| !own.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    }
}

/// The id of the entity an event's label names: its name, or `#<id>` at its start.
fn resolve(label: &str, entities: &[Entity]) -> Option<String> {
    if let Some(found) = entities.iter().find(|entity| entity.name.as_deref() == Some(label)) {
        return Some(found.id.clone());
    }
    let id = label_id(label)?;
    entities.iter().find(|entity| entity.id == id).map(|entity| entity.id.clone())
}

/// `#19 (road)` → `19`.
fn label_id(label: &str) -> Option<String> {
    let digits: String = label.strip_prefix('#')?.chars().take_while(char::is_ascii_digit).collect();
    (!digits.is_empty()).then_some(digits)
}

/// `shot --out` → a picture of a moment, with what is drawn where. The picture is in the
/// studio's cache under `out_name`.
pub fn picture(reply: &Reply, out_name: &str) -> Result<Picture, Failure> {
    let json = &reply.json;
    let report = json.get("report").and_then(Value::as_object);
    let width = number(json, "width").and_then(|n| u32::try_from(n).ok());
    let height = number(json, "height").and_then(|n| u32::try_from(n).ok());
    let (Some(frame), Some(width), Some(height)) = (number(json, "frame"), width, height) else {
        return Err(missing(reply, "shot", "frame, width and height"));
    };
    let regions = report
        .and_then(|report| report.get("entities"))
        .and_then(Value::as_array)
        .map(|drawn| drawn.iter().filter_map(Value::as_object).filter_map(region).collect())
        .unwrap_or_default();
    let issues = match report.and_then(|report| report.get("issues")) {
        Some(issues) => diagnostics(Some(issues), MAIN_SEPARATOR),
        None => diagnostics(json.get("diagnostics"), MAIN_SEPARATOR),
    };
    Ok(Picture {
        image: ImageRef { store: ImageStore::Cache, path: out_name.to_owned() },
        width,
        height,
        frame,
        state_hash: text(json, "state_hash"),
        image_hash: text(json, "image_hash"),
        regions,
        issues,
        took_ms: reply.took_ms,
    })
}

fn region(drawn: &Map<String, Value>) -> Option<Region> {
    let label = text(drawn, "entity");
    let entity = drawn.get("id").map(id_text).or_else(|| label.as_deref().and_then(label_id))?;
    let rect = drawn.get("rect")?.as_array()?;
    let side = |at: usize| rect.get(at).and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok());
    let rect = [side(0)?, side(1)?, side(2)?, side(3)?];
    let covered_by = drawn
        .get("covered_by")
        .and_then(Value::as_array)
        .map(|over| {
            over.iter()
                .filter_map(|cover| cover.get("entity").unwrap_or(cover).as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    Some(Region {
        entity,
        label,
        rect,
        visible: drawn.get("visible").and_then(Value::as_f64),
        offscreen: flag(drawn, "offscreen", false),
        clipped: flag(drawn, "clipped", false),
        covered_by,
    })
}

/// `explain` → what a code, a file format or a command means.
pub fn explanation(reply: &Reply, topic: &str) -> Result<Explanation, Failure> {
    let json = &reply.json;
    let Some(body) = text(json, "text") else {
        return Err(missing(reply, "explain", "text"));
    };
    Ok(Explanation {
        topic: text(json, "topic").unwrap_or_else(|| topic.to_owned()),
        title: text(json, "title"),
        text: body,
    })
}

/// `version` → the engine's version.
pub fn version(reply: &Reply) -> Result<String, Failure> {
    text(&reply.json, "version")
        .or_else(|| text(&reply.json, "rwgpu"))
        .ok_or_else(|| missing(reply, "version", "version"))
}

/// A diagnostic as the engine wrote it. A field that is absent or of another type is empty.
fn diagnostic(fields: &Map<String, Value>, separator: char) -> Diagnostic {
    let severity = match fields.get("severity").and_then(Value::as_str) {
        Some("error") => Severity::Error,
        Some("warning") => Severity::Warning,
        _ => Severity::Note,
    };
    let position = |key: &str| number(fields, key).and_then(|n| u32::try_from(n).ok());
    Diagnostic {
        code: text(fields, "code").unwrap_or_default(),
        severity,
        message: text(fields, "message").unwrap_or_default(),
        file: path_field(fields, "file", separator),
        line: position("line"),
        column: position("column"),
        hint: text(fields, "hint"),
        notes: fields
            .get("notes")
            .and_then(Value::as_array)
            .map(|notes| notes.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default(),
    }
}

fn diagnostics(list: Option<&Value>, separator: char) -> Vec<Diagnostic> {
    list.and_then(Value::as_array)
        .map(|list| {
            list.iter().filter_map(Value::as_object).map(|fields| diagnostic(fields, separator)).collect()
        })
        .unwrap_or_default()
}

/// An answer without what the question needs. When the engine said it is not ok, it refused
/// because of the project's problems, and the first of them says why. Otherwise the answer is
/// not what this command should print.
fn missing(reply: &Reply, command: &str, fields: &str) -> Failure {
    if !reply.ok
        && let Some((message, hint)) = first_diagnostic(&reply.json)
    {
        return Failure { kind: FailureKind::Refused, message, hint };
    }
    Failure {
        kind: FailureKind::BadAnswer,
        message: format!("The engine's answer to `{command}` has no {fields}."),
        hint: Some("Run the same command in a terminal to see what the engine printed.".into()),
    }
}

/// A path inside the project, as the engine reported it, written the studio's way: with `/` between
/// its parts. The engine writes some paths with the system's separator. Only where that is `\` is it
/// changed: elsewhere `\` is a character a file's name may hold, and files are the truth. An absolute
/// path stays absolute, and the studio refuses to open it.
///
/// A workaround: the same project gives different JSON on different systems. It goes when the engine
/// writes `/` in its JSON everywhere (the roadmap's reports for the engine, item 10).
// rwgpu-workaround s-0001 begin
fn project_path(reported: &str, separator: char) -> String {
    if separator == '\\' { reported.replace('\\', "/") } else { reported.to_owned() }
}
// rwgpu-workaround s-0001 end

/// The field `key`, which holds a path inside the project.
fn path_field(fields: &Map<String, Value>, key: &str, separator: char) -> Option<String> {
    fields.get(key).and_then(Value::as_str).map(|reported| project_path(reported, separator))
}

fn text(fields: &Map<String, Value>, key: &str) -> Option<String> {
    fields.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn number(fields: &Map<String, Value>, key: &str) -> Option<u64> {
    fields.get(key).and_then(Value::as_u64)
}

fn count(fields: &Map<String, Value>, key: &str) -> u32 {
    number(fields, key).and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

fn flag(fields: &Map<String, Value>, key: &str, absent: bool) -> bool {
    fields.get(key).and_then(Value::as_bool).unwrap_or(absent)
}

fn id_text(id: &Value) -> String {
    match id {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// `tests/hamlet.toml` → `hamlet`.
fn stem(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_owned()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::rwgpuengine::call::{Output, read};

    /// A recorded answer, read through the same envelope check as a live one.
    fn reply(command: &str, name: &str, code: i32) -> Reply {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
        let stdout = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        read(command, &Output { code: Some(code), stdout, stderr: Vec::new(), took_ms: 1.5 }).unwrap()
    }

    #[test]
    fn check_becomes_problems() {
        let clean = problems(&reply("check", "check.clean.json", 0));
        assert!(clean.ok);
        assert_eq!((clean.errors, clean.warnings, clean.diagnostics.len()), (0, 0, 0));
        let labels: Vec<&str> = clean.contents.iter().map(|group| group.label.as_str()).collect();
        assert_eq!(labels, ["scenes", "prefabs", "playtests"]);
        assert_eq!(clean.contents[2].items.len(), 7);
        assert_eq!(clean.took_ms, 1.5);

        let mistake = problems(&reply("check", "check.mistake.json", 1));
        assert!(!mistake.ok);
        assert_eq!(mistake.errors, 3);
        let first = &mistake.diagnostics[0];
        assert_eq!(first.code, "E0201");
        assert_eq!(first.severity, Severity::Error);
        assert_eq!(first.file.as_deref(), Some("scenes/valley.toml"));
        assert_eq!((first.line, first.column), (Some(313), Some(10)));
        assert_eq!(first.hint.as_deref(), Some("did you mean `house`?"));
    }

    #[test]
    fn a_check_that_could_not_get_far_has_no_contents_and_says_why() {
        let none = problems(&reply("check", "check.not-a-project.json", 1));
        assert!(!none.ok);
        assert!(none.contents.is_empty());
        assert_eq!(none.diagnostics[0].code, "E0002");
    }

    #[test]
    fn test_becomes_playtests_with_state_hashes_and_pictures() {
        let pass = playtests(&reply("test", "test.pass.json", 0)).unwrap();
        assert!(pass.ok);
        assert_eq!((pass.passed, pass.failed, pass.playtests.len()), (7, 0, 7));
        let town = pass.playtests.iter().find(|playtest| playtest.name == "town").unwrap();
        assert_eq!(town.state_hash.as_deref(), Some("7641be113609588e"));
        assert!(town.loaded);
        assert_eq!(town.frames, 349);
        assert_eq!(town.pictures[0].reference.path, "tests/refs/town_iso.png");
        assert_eq!(town.pictures[0].status, PictureStatus::Match);
        assert_eq!(town.pictures[0].actual, None);
    }

    #[test]
    fn a_failed_picture_gives_reference_actual_and_difference_and_its_diagnostics() {
        let fail = playtests(&reply("test", "test.fail.json", 1)).unwrap();
        assert_eq!((fail.passed, fail.failed), (3, 4));
        assert!(fail.diagnostics.is_empty(), "every diagnostic belongs to a playtest");
        let hamlet = fail.playtests.iter().find(|playtest| playtest.name == "hamlet").unwrap();
        let picture = &hamlet.pictures[0];
        assert_eq!(picture.status, PictureStatus::Mismatch);
        assert_eq!(
            picture.reference,
            ImageRef { store: ImageStore::Project, path: "tests/refs/hamlet.png".into() }
        );
        assert_eq!(picture.actual.as_ref().unwrap().path, "out/tests/hamlet_f71.png");
        assert_eq!(picture.difference.as_ref().unwrap().path, "out/tests/hamlet_f71.diff.png");
        assert_eq!(
            (picture.diff_pixels, picture.total_pixels, picture.allowed_diff_pixels),
            (10777, 518400, 0)
        );
        assert_eq!(hamlet.diagnostics.len(), 1);
        assert_eq!(hamlet.diagnostics[0].code, "E0402");
    }

    #[test]
    fn a_backslash_separates_a_path_only_where_the_system_says_so() {
        assert_eq!(project_path(r"tests\refs\hamlet.png", '\\'), "tests/refs/hamlet.png");
        // On macOS and Linux a file's name may hold a `\`: it is passed on as it is.
        assert_eq!(project_path(r"scenes/a\b.toml", '/'), r"scenes/a\b.toml");
    }

    /// The engine on Windows writes the pictures of a playtest with `\`. The other path fields are
    /// given that form here too, and the notes, which are text for people, keep what was printed.
    #[test]
    fn a_windows_playtest_answer_reads_the_same_as_one_with_slashes() {
        fn backslashed(value: &mut Value) {
            match value {
                Value::Array(items) => items.iter_mut().for_each(backslashed),
                Value::Object(fields) => fields.iter_mut().for_each(|(key, value)| match value {
                    Value::String(path)
                        if ["path", "scene", "file", "reference", "actual_image", "diff_image"]
                            .contains(&key.as_str()) =>
                    {
                        *path = path.replace('/', "\\")
                    }
                    other => backslashed(other),
                }),
                _ => {}
            }
        }
        let recorded = reply("test", "test.fail.json", 1);
        let mut windows = Value::Object(recorded.json.clone());
        backslashed(&mut windows);
        assert!(windows.to_string().contains(r"tests\\refs\\hamlet.png"));
        let stdout = windows.to_string().into_bytes();
        let output = Output { code: Some(1), stdout, stderr: Vec::new(), took_ms: 1.5 };
        let from_windows = playtests_from(&read("test", &output).unwrap(), '\\').unwrap();
        assert_eq!(from_windows, playtests_from(&recorded, '/').unwrap());
        let hamlet = from_windows.playtests.iter().find(|playtest| playtest.name == "hamlet").unwrap();
        assert_eq!(hamlet.pictures[0].reference.path, "tests/refs/hamlet.png");
        assert_eq!(hamlet.diagnostics.len(), 1, "its diagnostic still belongs to it");
    }

    #[test]
    fn a_missing_reference_is_missing() {
        let missing = playtests(&reply("test", "test.missing.json", 1)).unwrap();
        let picture = &missing.playtests[0].pictures[0];
        assert_eq!(picture.status, PictureStatus::Missing);
        assert_eq!(picture.status_word, "missing");
        assert_eq!(picture.actual.as_ref().unwrap().path, "out/tests/hamlet_f71.png");
        assert_eq!(picture.difference, None);
        assert_eq!(missing.playtests[0].diagnostics[0].code, "E0403");
    }

    #[test]
    fn a_playtest_that_did_not_load_says_so_and_has_no_state() {
        let mistake = playtests(&reply("test", "test.mistake.json", 1)).unwrap();
        assert_eq!((mistake.passed, mistake.failed), (2, 5));
        let hamlet = mistake.playtests.iter().find(|playtest| playtest.path == "tests/hamlet.toml").unwrap();
        assert_eq!(hamlet.name, "hamlet");
        assert!(!hamlet.loaded && !hamlet.ok);
        assert_eq!((hamlet.state_hash.as_deref(), hamlet.frames, hamlet.expects), (None, 0, 0));
        // The engine's reasons name the scene, not a playtest, so they stay with the answer.
        assert!(!mistake.diagnostics.is_empty());
        assert!(mistake.diagnostics.iter().all(|d| d.file.as_deref() == Some("scenes/valley.toml")));
    }

    #[test]
    fn inspect_becomes_the_world() {
        let world = world(&reply("inspect", "inspect.hamlet.json", 0)).unwrap();
        assert_eq!((world.frame, world.state_hash.as_str()), (71, "182c90eca3fc7328"));
        assert_eq!(world.scene.as_deref(), Some("scenes/valley.toml"));
        assert_eq!(world.playtest.as_deref(), Some("tests/hamlet.toml"));
        assert_eq!(world.entities.len(), 33);
        let town = &world.entities[0];
        assert_eq!((town.id.as_str(), town.name.as_deref(), town.kind.as_deref()), ("0", Some("town"), None));
        assert_eq!(town.place.as_deref(), Some("screen (10, 10)"));
        for own in ["id", "name", "prefab", "enabled"] {
            assert!(!town.properties.contains_key(own), "{own} is not a property");
        }
        assert!(town.properties.contains_key("props"));
        let road = &world.entities[19];
        assert_eq!((road.kind.as_deref(), road.place.as_deref()), (Some("road"), Some("cell (14, 12)")));
        assert!(!world.entities[2].enabled);
        let more: Vec<&str> = world.more.keys().map(String::as_str).collect();
        assert_eq!(more, ["camera", "enabled", "ground", "seed"]);
        assert_eq!(world.event_counts["skipped"], 204);
    }

    #[test]
    fn an_events_entity_is_resolved_by_name_or_by_its_id() {
        let world = world(&reply("inspect", "inspect.hamlet.json", 0)).unwrap();
        let by_name = world.events.iter().find(|e| e.entity_label.as_deref() == Some("hint")).unwrap();
        assert_eq!(by_name.entity.as_deref(), Some("1"));
        let by_id = world.events.iter().find(|e| e.entity_label.as_deref() == Some("#19 (road)")).unwrap();
        assert_eq!(by_id.entity.as_deref(), Some("19"));
        assert_eq!(by_id.kind, "spawned");
        assert!(by_id.details.contains_key("paid"));
        assert!(!by_id.details.contains_key("message"));
        let entities = &world.entities;
        assert_eq!(resolve("#999 (road)", entities), None, "an id not in the answer is not resolved");
        assert_eq!(resolve("#1x", entities), Some("1".into()));
        assert_eq!(resolve("nobody", entities), None);
        assert_eq!(resolve("#", entities), None);
    }

    #[test]
    fn a_refusal_is_refused_with_the_first_problem() {
        let failure = world(&reply("inspect", "inspect.refused.json", 1)).unwrap_err();
        assert_eq!(failure.kind, FailureKind::Refused);
        assert_eq!(failure.message, "unknown prefab `hause`");
        assert_eq!(failure.hint.as_deref(), Some("did you mean `house`?"));
        let failure = picture(&reply("shot", "shot.refused.json", 1), "x.png").unwrap_err();
        assert_eq!(failure.kind, FailureKind::Refused);
    }

    #[test]
    fn an_ok_answer_without_its_fields_is_a_bad_answer() {
        let failure = world(&reply("check", "check.clean.json", 0)).unwrap_err();
        assert_eq!(failure.kind, FailureKind::BadAnswer);
        assert_eq!(
            failure.message,
            "The engine's answer to `inspect` has no frame, state_hash and entities."
        );
        assert_eq!(
            playtests(&reply("check", "check.clean.json", 0)).unwrap_err().kind,
            FailureKind::BadAnswer
        );
    }

    #[test]
    fn shot_becomes_a_picture_with_its_regions() {
        let picture = picture(&reply("shot", "shot.hamlet.json", 0), "hamlet-f71.png").unwrap();
        assert_eq!(picture.image, ImageRef { store: ImageStore::Cache, path: "hamlet-f71.png".into() });
        assert_eq!((picture.width, picture.height, picture.frame), (960, 540, 71));
        assert_eq!(picture.state_hash.as_deref(), Some("182c90eca3fc7328"));
        assert_eq!(picture.regions.len(), 28);
        let road = &picture.regions[0];
        assert_eq!((road.entity.as_str(), road.label.as_deref()), ("19", Some("#19 (road)")));
        assert_eq!(road.rect, [288, 204, 64, 34]);
        assert_eq!(road.covered_by, ["#30 (house)", "#20 (road)", "#31 (well)"]);
        assert_eq!(road.visible, Some(0.032));
        assert!(picture.issues.is_empty());
    }

    #[test]
    fn a_pictures_issues_are_the_engines() {
        let picture = picture(&reply("shot", "shot.charter.json", 0), "charter.png").unwrap();
        assert!(picture.issues.iter().any(|issue| issue.code == "W0301"));
        assert!(picture.regions.iter().any(|region| region.offscreen));
        assert!(picture.regions.iter().any(|region| region.clipped));
    }

    #[test]
    fn explain_and_version() {
        let explained = explanation(&reply("explain", "explain.E0201.json", 0), "E0201").unwrap();
        assert_eq!((explained.topic.as_str(), explained.title.as_deref()), ("E0201", Some("Unknown prefab")));
        assert!(explained.text.starts_with("An entity names a prefab"));
        assert_eq!(version(&reply("version", "version.json", 0)).unwrap(), "0.1.0");
    }

    #[test]
    fn values_of_another_type_never_panic() {
        let odd: Map<String, Value> = serde_json::from_str(
            r#"{"code": 7, "severity": "fatal", "line": -1, "column": 1e99, "notes": [1, "a"], "file": null}"#,
        )
        .unwrap();
        let diagnostic = diagnostic(&odd, '/');
        assert_eq!(diagnostic.code, "");
        assert_eq!(diagnostic.severity, Severity::Note);
        assert_eq!((diagnostic.line, diagnostic.column, diagnostic.file), (None, None, None));
        assert_eq!(diagnostic.notes, ["a"]);
        let entity = entity(&serde_json::from_str(r#"{"id": "x", "pos": ["a"], "cell": []}"#).unwrap());
        assert_eq!((entity.id.as_str(), entity.place), ("x", None));
    }

    #[test]
    fn a_stem_is_the_file_name_without_its_suffix() {
        assert_eq!(stem("tests/hamlet.toml"), "hamlet");
        assert_eq!(stem("hamlet"), "hamlet");
        assert_eq!(stem("a/b.c.toml"), "b.c");
    }
}
