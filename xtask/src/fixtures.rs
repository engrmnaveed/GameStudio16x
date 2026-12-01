//! `cargo xtask fixtures [--check]`: the recorded answers in `fixtures/ipc/`, made again.
//!
//! Every answer is produced from the real engine (`GS16X_RWGPU`) and a copy of River Town,
//! through the studio's own code (`studio_core` and `ways`), in the four situations that
//! `fixtures/README.md` describes. Without `--check` the files that differ are written; with
//! it, nothing is written and a file that differs fails, times (every `…_ms`) aside. The
//! made-up files (`known-projects.json`, `answer.*.json`) are not produced, only read into the
//! model.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use studio_core::model::{
    AgentInfo, Answer, Changes, Conversation, FileSides, ImageRef, ImageStore, KnownProject, Moment,
    Playtests, Project, ProjectChanged, Request, Sides,
};
use studio_core::project::OpenProject;

/// The made-up files: each must read into the model all the same.
const MADE_UP: [&str; 3] = ["known-projects.json", "answer.unanswered.json", "answer.failed.json"];

/// The answers of a move, which needs two engines: written by `cargo xtask dry-run --record`, and here
/// only read into the model.
const BY_THE_DRY_RUN: [&str; 2] = ["move.ok.json", "move.failed.json"];

/// The longest address a recorded report opens: the limit of macOS and Linux, where the records are
/// made. On Windows the studio's own limit is lower (`reports::address_limit`), so the reports would be
/// drafted and sent by the clipboard there; the records are made with this limit on every system, as
/// they are made with a fixed installation, and the core's tests hold the studio to each system's.
const RECORDED_ADDRESS_LIMIT: usize = studio_core::reports::address_limit(false);

/// The made-up answers of the Agent screen: no agent was installed where they were written.
const MADE_UP_AGENTS: [&str; 2] = ["agents.json", "agents.none.json"];
const MADE_UP_CONVERSATIONS: [&str; 2] = ["conversation.waiting.json", "conversation.failed.json"];

pub fn run(root: &Path, check: bool) -> Result<(), String> {
    let ipc = root.join("fixtures/ipc");
    read_made_up(&ipc)?;
    let made = make(root)?;
    let mut differ = Vec::new();
    for (name, (value, text)) in &made.json {
        let path = ipc.join(name);
        let old_text = std::fs::read_to_string(&path).ok();
        let old: Option<Value> = old_text.as_deref().and_then(|text| serde_json::from_str(text).ok());
        let now = as_recorded(value, std::path::MAIN_SEPARATOR);
        if old.map(|old| without_times(&old)) != Some(without_times(&now)) {
            differ.push(name.clone());
            if !check {
                // The screens' tests show the recorded times: a change elsewhere keeps them.
                // The answer is written as it was made, so record on a system whose separator is `/`:
                // elsewhere the engine's sentences would go into the records with `\`.
                let text = old_text.map(|old| keep_times(text, &old)).unwrap_or_else(|| text.clone());
                write(&path, text.as_bytes())?;
            }
        }
    }
    for (name, bytes) in &made.images {
        let path = ipc.join(name);
        if std::fs::read(&path).ok().as_ref() != Some(bytes) {
            differ.push(name.clone());
            if !check {
                write(&path, bytes)?;
            }
        }
    }
    for extra in files_under(&ipc.join("images"), &ipc)? {
        if !made.images.contains_key(&extra) {
            differ.push(format!("{extra} (made no more)"));
            if !check {
                std::fs::remove_file(ipc.join(&extra)).map_err(|error| format!("{extra}: {error}"))?;
            }
        }
    }
    if differ.is_empty() {
        println!("xtask: fixtures are current ({} answers, {} pictures)", made.json.len(), made.images.len());
        Ok(())
    } else if check {
        Err(format!(
            "these recorded answers differ from what the studio answers now (run `cargo xtask fixtures`):\n  {}",
            differ.join("\n  ")
        ))
    } else {
        println!("xtask: fixtures written:\n  {}", differ.join("\n  "));
        Ok(())
    }
}

/// What the studio answers now, by file name under `fixtures/ipc/`.
pub struct Made {
    /// Each answer as a value to compare, and as the text to write, in the model's field order.
    pub json: BTreeMap<String, (Value, String)>,
    pub images: BTreeMap<String, Vec<u8>>,
}

fn make(root: &Path) -> Result<Made, String> {
    if std::env::var_os("GS16X_RWGPU").is_none_or(|value| value.is_empty()) {
        return Err("set GS16X_RWGPU to the engine's program: the answers are made by the real engine".into());
    }
    let work = Work::new()?;
    let project_folder = work.0.join("river_town");
    copy_folder(&root.join("fixtures/projects/river_town"), &project_folder)?;
    let cache = work.0.join("cache");
    let ways = ways::all();
    let mut made = Made { json: BTreeMap::new(), images: BTreeMap::new() };

    // Clean: the example as it is.
    put(&mut made, "studio.json", &studio_core::studio::describe(&ways))?;
    let project = OpenProject::open(&project_folder, &ways, &cache).map_err(|error| error.message)?;
    put(&mut made, "project.json", &project.project())?;
    put(&mut made, "problems.clean.json", &project.problems())?;
    put(&mut made, "playtests.pass.json", &project.playtests(None))?;
    let hamlet = Moment { playtest: Some("tests/hamlet.toml".into()), scene: None, frame: None };
    put(&mut made, "world.hamlet.json", &project.world(&hamlet))?;
    let picture = project.picture(&hamlet);
    if let Answer::Ok { value } = &picture {
        made.images.insert(format!("images/cache/{}", value.image.path), bytes(&project, &value.image)?);
    }
    put(&mut made, "picture.hamlet.json", &picture)?;
    put(&mut made, "explain.E0201.json", &project.explain("E0201"))?;
    // The first time the project is opened, its accepted state is the folder as it is: snapshot 1.
    if let Answer::Failed { error } = project.ensure_accepted() {
        return Err(error.message);
    }
    put(&mut made, "changes.clean.json", &project.changes())?;

    // Mistake: every `prefab = "house"` of the valley becomes `prefab = "hause"`, told by the watcher.
    let valley = project_folder.join("scenes/valley.toml");
    let good = read(&valley)?;
    let (send, receive) = mpsc::channel::<ProjectChanged>();
    if let Answer::Failed { error } = project.watch(move |changed| {
        let _ = send.send(changed);
    }) {
        return Err(error.message);
    }
    std::thread::sleep(Duration::from_millis(200));
    write(&valley, good.replace("prefab = \"house\"", "prefab = \"hause\"").as_bytes())?;
    let changed = loop {
        let changed = receive
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| "the watcher told no change within 10 s".to_string())?;
        if matches!(&changed.problems, Answer::Ok { value } if value.errors > 0) {
            break changed;
        }
    };
    put(&mut made, "project-changed.mistake.json", &changed)?;
    put(&mut made, "problems.mistake.json", &project.problems())?;
    put(&mut made, "playtests.mistake.json", &project.playtests(None))?;
    put(&mut made, "file.scenes-valley.json", &project.file("scenes/valley.toml"))?;
    put(&mut made, "changes.mistake.json", &project.changes())?;
    put(&mut made, "sides.scenes-valley.json", &project.file_sides("scenes/valley.toml"))?;
    project.close();
    write(&valley, good.as_bytes())?;

    // Repaint: the house's first colour becomes magenta.
    let house = project_folder.join("prefabs/house.toml");
    let text = read(&house)?;
    write(&house, text.replacen("color = \"#e8d8b0\"", "color = \"#ff00ff\"", 1).as_bytes())?;
    let project = OpenProject::open(&project_folder, &ways, &cache).map_err(|error| error.message)?;
    let fail = project.playtests(None);
    if let Answer::Ok { value } = &fail {
        for image in pictures_of(value) {
            made.images.insert(format!("images/project/{}", image.path), bytes(&project, image)?);
        }
    }
    put(&mut made, "playtests.fail.json", &fail)?;
    let changes = project.changes();
    keep_pictures(&mut made, &project, &changes_pictures(&changes), None)?;
    put(&mut made, "changes.repaint.json", &changes)?;
    put(&mut made, "sides.prefabs-house.json", &project.file_sides("prefabs/house.toml"))?;
    project.close();
    write(&house, text.as_bytes())?;

    // Review: a request to an agent repaints the house, puts the picture the engine drew of the
    // hamlet in place of its reference and removes the catalog's playtest; then a note is
    // added by hand.
    let project = OpenProject::open(&project_folder, &ways, &cache).map_err(|error| error.message)?;
    let asked = Request {
        id: "r1".into(),
        words: "Paint the houses magenta, and make the playtests pass again.".into(),
        at_ms: now_ms(),
        by_studio: false,
    };
    if let Answer::Failed { error } = project.request_started(&asked) {
        return Err(error.message);
    }
    write(&house, text.replacen("color = \"#e8d8b0\"", "color = \"#ff00ff\"", 1).as_bytes())?;
    project.playtests(None);
    let drawn = std::fs::read(project_folder.join("out/tests/hamlet_f71.png"))
        .map_err(|error| format!("out/tests/hamlet_f71.png: {error}"))?;
    write(&project_folder.join("tests/refs/hamlet.png"), &drawn)?;
    std::fs::remove_file(project_folder.join("tests/catalog.toml")).map_err(|error| error.to_string())?;
    if let Answer::Failed { error } = project.request_ended("r1") {
        return Err(error.message);
    }
    write(&project_folder.join("notes.md"), b"# Ideas\n\n- A bridge over the river, lit at night.\n")?;
    let changes = project.changes();
    let mut pictures = changes_pictures(&changes);
    if let Answer::Ok { value } = &changes {
        for file in value.groups.iter().flat_map(|group| &group.files) {
            let sides = project.file_sides(&file.path);
            if let Answer::Ok { value: FileSides { sides: Sides::Picture { before, after }, .. } } = &sides {
                pictures.extend(before.iter().chain(after).cloned());
            }
            put(&mut made, &format!("sides.{}.json", stem(&file.path)), &sides)?;
        }
    }
    let review = project.playtests(None);
    if let Answer::Ok { value } = &review {
        pictures.extend(pictures_of(value).into_iter().cloned());
    }
    keep_pictures(&mut made, &project, &pictures, Some("review"))?;
    put(&mut made, "changes.review.json", &changes)?;
    put(&mut made, "playtests.review.json", &review)?;
    project.close();

    engine(root, &work.0, &mut made)?;
    Ok(made)
}

/// Engine: River Town with a workaround of issue 12 around the camera of its rules scene, whose report
/// was filed; a newer release, 0.1.1, that fixes issue 12, told by a local stand-in; and a report
/// waiting for the producer: a small project whose scene holds a key the engine refuses. The clock
/// and the system are fixed, so the answers are the same on every machine.
fn engine(root: &Path, work: &Path, made: &mut Made) -> Result<(), String> {
    use std::sync::Arc;
    use std::time::{Duration, UNIX_EPOCH};
    use studio_core::channel::{Kind, Repro};
    use studio_core::reports::ledger::{Entry, EntryState};
    use studio_core::reports::{Browser, Desk, Installation};
    use studio_core::workarounds::{self, NewWorkaround};

    let at = UNIX_EPOCH + Duration::from_secs(1_796_119_200); // 2026-12-01 10:00 UTC
    let repository = "engrmnaveed/rwgpuengine";
    let stand_in = crate::stand_in::StandIn::start(repository)?;
    stand_in.publish(
        repository,
        "0.1.1",
        &[12],
        &["A scene can frame itself: `[camera] fit = true`."],
        false,
    );
    let way = ways::with_test_sources(None, Some(&stand_in.releases)).ok_or("the way with a test source")?;
    let ways = vec![way.clone()];
    let channel = way.channel().ok_or("the way has no channel")?;
    let folder = work.join("engine").join("river_town");
    copy_folder(&root.join("fixtures/projects/river_town"), &folder)?;

    let marks = channel.marks("l-0001", Some(12));
    let rules = folder.join("scenes/rules.toml");
    let camera = "[camera]\nzoom = 0.85\n";
    write(&rules, read(&rules)?.replacen(camera, &workarounds::marked(&marks, camera), 1).as_bytes())?;
    let engine = way.engine().value().ok_or("no engine")?.version;
    let fingerprint = studio_core::reports::fingerprint::fingerprint(
        Kind::Limit,
        &engine,
        &[],
        &channel.command(Repro::Check),
    );
    workarounds::add(
        &folder,
        NewWorkaround {
            need: "The rules scene shows the whole small valley.".into(),
            limit: "A scene cannot frame itself: its camera's zoom is set by hand.".into(),
            engine: engine.clone(),
            by: String::new(),
            issue: channel.issue_address(12),
            fingerprint: fingerprint.clone(),
            what: "The rules scene sets its camera by hand: a scene cannot frame itself.".into(),
            files: vec!["scenes/rules.toml".into()],
            proof: "tests/needs.toml".into(),
        },
    )
    .map_err(|error| error.message)?;

    let config = work.join("engine").join("config");
    let installation = Installation { studio: studio_core::VERSION.into(), system: "macos-aarch64".into() };
    let desk =
        Desk::with(&config, Arc::new(move || at), installation).with_address_limit(RECORDED_ADDRESS_LIMIT);
    desk.ledger()
        .record(Entry {
            fingerprint,
            title: "A scene cannot frame itself".into(),
            state: EntryState::Filed,
            on: "2026-11-30".into(),
            issue: channel.issue_address(12),
            project: String::new(),
        })
        .map_err(|error| error.message)?;

    let project = OpenProject::open(&folder, &ways, &work.join("engine").join("cache"))
        .map_err(|error| error.message)?;
    // Two limits an agent recorded through the real bridge: the first has its small project made
    // and its report waiting; the second has none yet, so the studio offers the agent a request.
    let bridge = match project.start_bridge(|_| {}) {
        Answer::Ok { value } => value,
        Answer::Unanswered { reason } => return Err(reason),
        Answer::Failed { error } => return Err(error.message),
    };
    report_limit(
        &bridge,
        serde_json::json!({
            "need": "Each level of the game is calm or tense, and the scene should say which.",
            "limit": "A scene cannot say its mood: `mood = \"calm\"` in [scene] is refused (E0103).",
            "workaround": "The mood is written in the scene's `doc`.",
        }),
    )?;
    report_limit(
        &bridge,
        serde_json::json!({
            "need": "A playtest taps the cell it means, whatever the camera.",
            "limit": "A playtest can tap only a pixel of the picture, not a cell of the world.",
        }),
    )?;
    let small = folder.join(".gamestudio16x/reports/l-0002");
    if let Answer::Failed { error } = way.new_project(&small, Some("repro")) {
        return Err(error.message);
    }
    let scene = small.join("scenes/main.toml");
    write(&scene, read(&scene)?.replacen("[scene]\n", "[scene]\nmood = \"calm\"\n", 1).as_bytes())?;
    let draft = desk.draft_from_limit(&project, "l-0002");
    let watch = studio_core::newer::Watch::new(&config);
    watch.check(way.as_ref(), &studio_core::newer::fetch::LocalHttp, at);
    put(made, "engine.json", &studio_core::engine_page::page(&project, &desk, &watch))?;
    put(made, "report-draft.json", &draft)?;
    let Answer::Ok { value: draft } = draft else { return Err("the report was not drafted".into()) };
    let browser = Browser { open: |_: &str| Ok(()) };
    put(made, "report-sent.json", &desk.send(&draft.id, &draft.body, way.as_ref(), &browser))?;
    project.close();
    Ok(())
}

/// Call the bridge's `report_limit` as Claude Code does: `initialize` with its name, then the tool.
fn report_limit(bridge: &studio_core::bridge::records::BridgeFile, arguments: Value) -> Result<(), String> {
    use studio_core::bridge::http;
    let port: u16 = bridge
        .url
        .trim_start_matches("http://127.0.0.1:")
        .trim_end_matches("/mcp")
        .parse()
        .map_err(|_| format!("the bridge's address: {}", bridge.url))?;
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut headers = vec![
        ("Content-Type".to_owned(), "application/json".to_owned()),
        ("Authorization".to_owned(), format!("Bearer {}", bridge.token)),
    ];
    let init = serde_json::json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "Claude Code", "version": "2.1.330"}}});
    let wait = Duration::from_secs(10);
    let begun = http::post(address, "/mcp", &headers, &serde_json::to_vec(&init).unwrap_or_default(), wait)
        .map_err(|error| format!("the bridge: {error:?}"))?;
    let session = begun.header("mcp-session-id").ok_or("the bridge gave no session")?.to_owned();
    headers.push(("Mcp-Session-Id".into(), session));
    let call = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "report_limit", "arguments": arguments}});
    let answer = http::post(address, "/mcp", &headers, &serde_json::to_vec(&call).unwrap_or_default(), wait)
        .map_err(|error| format!("the bridge: {error:?}"))?;
    if answer.status != 200 {
        return Err(format!("report_limit answered {}", answer.status));
    }
    Ok(())
}

/// Every picture the playtests on both sides of each group name.
fn changes_pictures(changes: &Answer<Changes>) -> Vec<ImageRef> {
    let Answer::Ok { value } = changes else { return Vec::new() };
    value
        .groups
        .iter()
        .flat_map(|group| [&group.before, &group.after])
        .flatten()
        .filter_map(|answer| match answer {
            Answer::Ok { value } => Some(pictures_of(value).into_iter().cloned().collect::<Vec<_>>()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Record the pictures an answer names, each where the screens' recorded answers look for it:
/// `images/<store>/<path>`, or for a situation's own picture of the project,
/// `images/<situation>/project/<path>`. A picture whose bytes are already recorded where the
/// screens look next (a snapshot's picture in `images/project/`, a situation's in
/// `images/project/`) is not recorded twice.
fn keep_pictures(
    made: &mut Made,
    project: &OpenProject,
    images: &[ImageRef],
    situation: Option<&str>,
) -> Result<(), String> {
    for image in images {
        let bytes = bytes(project, image)?;
        let (name, fallback) = match (image.store, situation) {
            (ImageStore::Snapshot, _) => {
                let inside = image.path.split_once('/').map_or(image.path.as_str(), |(_, rest)| rest);
                (format!("images/snapshot/{}", image.path), Some(format!("images/project/{inside}")))
            }
            (ImageStore::Project, Some(situation)) => (
                format!("images/{situation}/project/{}", image.path),
                Some(format!("images/project/{}", image.path)),
            ),
            (ImageStore::Project, None) => (format!("images/project/{}", image.path), None),
            (ImageStore::Cache, _) => (format!("images/cache/{}", image.path), None),
        };
        if fallback.is_some_and(|fallback| made.images.get(&fallback) == Some(&bytes)) {
            continue;
        }
        made.images.insert(name, bytes);
    }
    Ok(())
}

/// A file's recorded name: `scenes/valley.toml` is `scenes-valley`.
fn stem(path: &str) -> String {
    let without = path.rsplit_once('.').map_or(path, |(stem, _)| stem);
    without.replace('/', "-")
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_millis() as u64)
        .unwrap_or(0)
}

fn pictures_of(playtests: &Playtests) -> Vec<&ImageRef> {
    playtests
        .playtests
        .iter()
        .flat_map(|playtest| &playtest.pictures)
        .flat_map(|check| [Some(&check.reference), check.actual.as_ref(), check.difference.as_ref()])
        .flatten()
        .collect()
}

fn bytes(project: &OpenProject, image: &ImageRef) -> Result<Vec<u8>, String> {
    match project.image(image) {
        Answer::Ok { value } => Ok(value),
        Answer::Unanswered { reason } => Err(reason),
        Answer::Failed { error } => Err(format!("{}: {}", image.path, error.message)),
    }
}

/// The made-up files read into the model, so the screens' contract holds for them too.
pub fn read_made_up(ipc: &Path) -> Result<(), String> {
    let text = |name: &str| read(&ipc.join(name));
    serde_json::from_str::<Vec<KnownProject>>(&text(MADE_UP[0])?)
        .map_err(|error| format!("{}: {error}", MADE_UP[0]))?;
    for name in &MADE_UP[1..] {
        serde_json::from_str::<Answer<Project>>(&text(name)?).map_err(|error| format!("{name}: {error}"))?;
    }
    for name in BY_THE_DRY_RUN {
        serde_json::from_str::<Answer<studio_core::newer::moving::MoveOutcome>>(&text(name)?)
            .map_err(|error| format!("{name}: {error}"))?;
    }
    for name in MADE_UP_AGENTS {
        serde_json::from_str::<Vec<AgentInfo>>(&text(name)?).map_err(|error| format!("{name}: {error}"))?;
    }
    for name in MADE_UP_CONVERSATIONS {
        serde_json::from_str::<Conversation>(&text(name)?).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

/// An answer made now, as it compares with the record. The engine writes the paths inside its sentences
/// (a message, a hint, notes) with the system's separator, and the records were made where that is `/`.
/// So where it is `\`, those sentences are compared with `/`. A path in a field of its own is compared as
/// it is: turning that one is the studio's work, and the check holds it to that.
fn as_recorded(value: &Value, separator: char) -> Value {
    fn walk(value: &Value, sentence: bool) -> Value {
        match value {
            Value::Object(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(key, value)| {
                        (key.clone(), walk(value, ["message", "hint", "notes"].contains(&key.as_str())))
                    })
                    .collect(),
            ),
            Value::Array(items) => Value::Array(items.iter().map(|item| walk(item, sentence)).collect()),
            Value::String(text) if sentence => Value::String(text.replace('\\', "/")),
            other => other.clone(),
        }
    }
    if separator == '\\' { walk(value, false) } else { value.clone() }
}

/// The same value with every time (`took_ms`, `at_ms`, `from_ms`, `to_ms`: every key that ends
/// in `_ms`) taken out, at any depth.
fn without_times(value: &Value) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| !key.ends_with("_ms"))
                .map(|(key, value)| (key.clone(), without_times(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_times).collect()),
        other => other.clone(),
    }
}

/// `text` with the values of its time lines (every key that ends in `_ms`) taken from `old`,
/// when both have as many of them: the same answer, in the same field order, with other fields
/// changed.
fn keep_times(text: &str, old: &str) -> String {
    let is_time = |line: &str| {
        let line = line.trim_start();
        line.starts_with('"') && line.split_once("\": ").is_some_and(|(key, _)| key.ends_with("_ms"))
    };
    let old_times: Vec<&str> = old.lines().filter(|line| is_time(line)).collect();
    if old_times.len() != text.lines().filter(|line| is_time(line)).count() {
        return text.to_owned();
    }
    let mut old_times = old_times.into_iter();
    let mut kept: String = text
        .lines()
        .map(|line| if is_time(line) { old_times.next().unwrap_or(line) } else { line })
        .collect::<Vec<_>>()
        .join("\n");
    kept.push('\n');
    kept
}

/// Every file under `folder`, relative to `base`, with `/` between parts.
fn files_under(folder: &Path, base: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(folder) else { return Ok(found) };
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            found.extend(files_under(&path, base)?);
        } else if let Ok(relative) = path.strip_prefix(base) {
            found.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(found)
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|error| format!("{}: {error}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|error| format!("{}: {error}", from.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|error| format!("{}: {error}", target.display()))?;
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// A temporary folder of this run, removed when the run ends, whatever happened.
struct Work(PathBuf);

impl Work {
    fn new() -> Result<Work, String> {
        let stamp =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let folder = std::env::temp_dir().join(format!("gs16x-fixtures-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
        // Canonical, as the studio sees a project: on macOS the temporary folder is a symlink.
        folder.canonicalize().map(Work).map_err(|error| error.to_string())
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn put(made: &mut Made, name: &str, answer: &impl Serialize) -> Result<(), String> {
    let value = serde_json::to_value(answer).map_err(|error| error.to_string())?;
    let text = serde_json::to_string_pretty(answer).map_err(|error| error.to_string())?;
    made.json.insert(name.into(), (value, format!("{text}\n")));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
    }

    #[test]
    fn the_made_up_answers_read_into_the_model() {
        read_made_up(&root().join("fixtures/ipc")).unwrap();
    }

    #[test]
    fn every_recorded_answer_reads_into_its_type_in_the_model() {
        use studio_core::model::{Explanation, FileText, Picture, Problems, Studio, World};
        let ipc = root().join("fixtures/ipc");
        fn reads<T: serde::de::DeserializeOwned>(ipc: &Path, name: &str) {
            let text = std::fs::read_to_string(ipc.join(name)).unwrap();
            serde_json::from_str::<T>(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        reads::<Studio>(&ipc, "studio.json");
        reads::<Answer<Project>>(&ipc, "project.json");
        reads::<Answer<Problems>>(&ipc, "problems.clean.json");
        reads::<Answer<Problems>>(&ipc, "problems.mistake.json");
        reads::<ProjectChanged>(&ipc, "project-changed.mistake.json");
        reads::<Answer<Playtests>>(&ipc, "playtests.pass.json");
        reads::<Answer<Playtests>>(&ipc, "playtests.fail.json");
        reads::<Answer<World>>(&ipc, "world.hamlet.json");
        reads::<Answer<Picture>>(&ipc, "picture.hamlet.json");
        reads::<Answer<Explanation>>(&ipc, "explain.E0201.json");
        reads::<Answer<FileText>>(&ipc, "file.scenes-valley.json");
        reads::<Answer<studio_core::engine_page::EnginePage>>(&ipc, "engine.json");
        reads::<Answer<studio_core::reports::ReportDraft>>(&ipc, "report-draft.json");
        reads::<Answer<studio_core::reports::Sent>>(&ipc, "report-sent.json");
        reads::<Answer<Playtests>>(&ipc, "playtests.review.json");
        for situation in ["clean", "mistake", "repaint", "review"] {
            reads::<Answer<Changes>>(&ipc, &format!("changes.{situation}.json"));
        }
        for file in ["scenes-valley", "prefabs-house", "tests-refs-hamlet", "tests-catalog", "notes"] {
            reads::<Answer<FileSides>>(&ipc, &format!("sides.{file}.json"));
        }
        // Every picture an answer names is recorded beside it.
        let picture: Answer<Picture> =
            serde_json::from_str(&std::fs::read_to_string(ipc.join("picture.hamlet.json")).unwrap()).unwrap();
        let path = picture.value().unwrap().image.path;
        assert!(ipc.join("images/cache").join(&path).is_file(), "{path}");
        let fail: Answer<Playtests> =
            serde_json::from_str(&std::fs::read_to_string(ipc.join("playtests.fail.json")).unwrap()).unwrap();
        for image in pictures_of(&fail.value().unwrap()) {
            assert!(ipc.join("images/project").join(&image.path).is_file(), "{}", image.path);
        }
        // A picture of a snapshot, or of the review, is recorded where the screens look first or next.
        let found = |image: &ImageRef, situation: &str| {
            let inside = image.path.split_once('/').map_or(image.path.as_str(), |(_, rest)| rest);
            let places = match image.store {
                ImageStore::Snapshot => {
                    [format!("images/snapshot/{}", image.path), format!("images/project/{inside}")]
                }
                _ => [
                    format!("images/{situation}/project/{}", image.path),
                    format!("images/project/{}", image.path),
                ],
            };
            places.iter().any(|place| ipc.join(place).is_file())
        };
        for situation in ["mistake", "repaint", "review"] {
            let changes: Answer<Changes> = serde_json::from_str(
                &std::fs::read_to_string(ipc.join(format!("changes.{situation}.json"))).unwrap(),
            )
            .unwrap();
            for image in changes_pictures(&changes) {
                assert!(found(&image, situation), "{situation}: {}", image.path);
            }
        }
        let sides: Answer<FileSides> =
            serde_json::from_str(&std::fs::read_to_string(ipc.join("sides.tests-refs-hamlet.json")).unwrap())
                .unwrap();
        let Some(FileSides { sides: Sides::Picture { before: Some(before), after: Some(after) }, .. }) =
            sides.value()
        else {
            panic!("the hamlet's reference is a picture on both sides")
        };
        assert!(found(&before, "review") && found(&after, "review"));
    }

    #[test]
    fn the_recorded_answers_are_what_the_studio_answers_now() {
        if std::env::var_os("GS16X_RWGPU").is_none_or(|value| value.is_empty()) {
            println!(
                "skipped: GS16X_RWGPU is not set, so the recorded answers are not made again (CI sets it)"
            );
            return;
        }
        run(&root(), true).unwrap();
    }

    #[test]
    fn the_recorded_reports_fit_by_the_limit_of_macos_and_linux_whatever_the_system() {
        use studio_core::reports::{ReportDraft, Sent, address_limit};
        let ipc = root().join("fixtures/ipc");
        let read = |name: &str| std::fs::read_to_string(ipc.join(name)).unwrap();
        let Answer::Ok { value: draft } =
            serde_json::from_str::<Answer<ReportDraft>>(&read("report-draft.json")).unwrap()
        else {
            panic!("the recorded draft is not ok")
        };
        let Answer::Ok { value: sent } =
            serde_json::from_str::<Answer<Sent>>(&read("report-sent.json")).unwrap()
        else {
            panic!("the recorded send is not ok")
        };
        let way = ways::with_test_sources(None, None).unwrap();
        let page = way.channel().unwrap().new_issue_page(&draft.title, &draft.body, draft.kind);
        assert_eq!(RECORDED_ADDRESS_LIMIT, address_limit(false));
        // Between the two limits: made with the system's own, the records would differ on Windows.
        assert!((address_limit(true)..=address_limit(false)).contains(&page.len()), "{} bytes", page.len());
        assert!(draft.fits_in_address && !sent.paste);
    }

    #[test]
    fn where_the_separator_is_a_backslash_only_the_sentences_are_turned() {
        let windows: Value = serde_json::json!({"path": r"tests\a.toml", "hint": null, "diagnostics": [
            {"message": r"differs from `tests\refs\a.png`", "notes": [r"see out\tests\a.png"]}]});
        let compared = as_recorded(&windows, '\\');
        assert_eq!(compared["diagnostics"][0]["message"], "differs from `tests/refs/a.png`");
        assert_eq!(compared["diagnostics"][0]["notes"][0], "see out/tests/a.png");
        assert_eq!(compared["path"], r"tests\a.toml", "a path of its own is the studio's to turn");
        assert_eq!(as_recorded(&windows, '/'), windows);
    }

    #[test]
    fn a_rewritten_file_keeps_its_recorded_times() {
        let old = "{\n  \"a\": 1,\n  \"took_ms\": 96.4\n}\n";
        let new = "{\n  \"a\": 2,\n  \"took_ms\": 101.2\n}\n";
        assert_eq!(keep_times(new, old), "{\n  \"a\": 2,\n  \"took_ms\": 96.4\n}\n");
        let other = "{\n  \"took_ms\": 1.0,\n  \"b\": {\n    \"took_ms\": 2.0\n  }\n}\n";
        assert_eq!(keep_times(other, old), other, "a different shape keeps its own times");
        let old = "{\n  \"at_ms\": 17,\n  \"to_ms\": null\n}\n";
        let new = "{\n  \"at_ms\": 99,\n  \"to_ms\": 100\n}\n";
        assert_eq!(keep_times(new, old), old, "every time is kept");
    }

    #[test]
    fn times_are_left_out_of_the_comparison() {
        let one: Value = serde_json::json!({"took_ms": 1.0, "value": {"took_ms": 2.0, "ok": true}, "list": [{"took_ms": 3}]});
        let two: Value = serde_json::json!({"took_ms": 9.0, "value": {"took_ms": 8.0, "ok": true}, "list": [{"took_ms": 7}]});
        assert_eq!(without_times(&one), without_times(&two));
        let three: Value = serde_json::json!({"took_ms": 9.0, "value": {"ok": false}});
        assert_ne!(without_times(&one), without_times(&three));
        let four: Value = serde_json::json!({"at_ms": 1, "from_ms": null, "to_ms": 3, "id": "2"});
        assert_eq!(without_times(&four), serde_json::json!({"id": "2"}));
    }
}
