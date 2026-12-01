//! `cargo xtask accept`: the acceptance test of 0.1, run on the built app.
//!
//! The app is started with a copy of River Town to open and a file to write
//! its notes to (`app/src-tauri/src/accept.rs`, `app/ui/src/accept/`). This
//! task plays the producer's part from outside: it changes the project's files
//! and reads, from the notes, what the screens then showed. It checks what the
//! roadmap asks of 0.1:
//!
//! 1. River Town opens, the game is shown, and all seven playtests show as
//!    passed with the state hashes the engine's own test command prints.
//! 2. A mistake typed into a scene file appears in Problems within one second,
//!    with the engine's hint, and disappears when it is fixed.
//! 3. A playtest made to fail shows the old and the new picture and the
//!    difference between them.
//! 4. The studio writes nothing into the project's engine files, and no file of
//!    its own outside its folder.
//!
//!
//! And the chain of 0.2, as a second part that runs after those or alone
//! (`--part 0.2`), with the made-up agent of `crates/agents` given to the app
//! as Claude Code's program, through the environment, for this run only:
//!
//! 5. The Agent screen starts the agent and sends a request; the agent calls the
//!    real bridge of the running studio (`check`, `looking_at`), asks to change
//!    a file of the game, and changes it once the screen's Allow is clicked.
//! 6. Changes shows that change under the request, with the playtests before
//!    and after. Reject puts the project back byte for byte. A second request is
//!    accepted, and its change stays.
//! 7. At the end no agent and no engine process runs, the bridge no longer
//!    answers, and the studio's files hold neither the bridge's token nor a
//!    secret the agent printed.
//!
//! It needs the engine (`GS16X_RWGPU`) and the built app. It prints one line
//! per check and, with `--numbers FILE`, writes the times it measured.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// The engine's program, for the numbers the app must agree with.
const ENGINE: &str = "GS16X_RWGPU";
/// The limit of the acceptance test: a mistake appears in Problems within this.
const CHANGE_LIMIT_MS: u64 = 1000;
/// How long a step of the run may take before the run is given up.
const STEP_LIMIT: Duration = Duration::from_secs(90);

const SCENE: &str = "scenes/valley.toml";
const RIGHT: &str = "prefab = \"house\"";
const WRONG: &str = "prefab = \"hause\"";
const HINT: &str = "did you mean `house`?";
const PREFAB: &str = "prefabs/house.toml";
const COLOUR: &str = "color = \"#e8d8b0\"";
const REPAINTED: &str = "color = \"#ff00ff\"";

/// What the made-up agent appends to a file it is allowed to change (`play:studio-edit`).
const AGENT_NOTE: &str = "\n# A note the made-up agent added.\n";
/// The two requests of 0.2, as the screens send them: the first is rejected, the second accepted.
const REQUESTS: [(&str, &str); 2] = [("scenes/valley.toml", "reject"), ("prefabs/house.toml", "accept")];

/// Which parts of the run to walk.
#[derive(Clone, Copy)]
struct Parts {
    first: bool,
    agent: bool,
}

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let mut app: Option<PathBuf> = None;
    let mut numbers: Option<PathBuf> = None;
    let mut parts = Parts { first: true, agent: true };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--app" => app = rest.next().map(PathBuf::from),
            "--numbers" => numbers = rest.next().map(PathBuf::from),
            "--part" => {
                parts = match rest.next().map(String::as_str) {
                    Some("0.1") => Parts { first: true, agent: false },
                    Some("0.2") => Parts { first: false, agent: true },
                    other => return Err(format!("accept: --part is 0.1 or 0.2, not {other:?}")),
                }
            }
            other => return Err(format!("accept: unknown argument `{other}`")),
        }
    }
    let engine = std::env::var_os(ENGINE)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("accept: set {ENGINE} to the engine's program"))?;
    let app = match app {
        Some(app) => app,
        None => built_app(root)?,
    };

    let work = std::env::temp_dir().join(format!("gs16x-accept-{}-{}", std::process::id(), now_ms()));
    let outcome = accept(root, &engine, &app, &work, numbers.as_deref(), parts);
    // The run's folder is removed whether it passed or not; a failure has said what it saw.
    let _ = std::fs::remove_dir_all(&work);
    outcome
}

/// The app as `cargo build` leaves it: the release build if there is one, else the debug build.
/// It must have its screens inside it (Tauri's `custom-protocol`, which `tauri build` turns on);
/// a build without them refuses the run with one line that says how to build it.
fn built_app(root: &Path) -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "gamestudio16x.exe" } else { "gamestudio16x" };
    ["release", "debug"]
        .iter()
        .map(|profile| root.join("target").join(profile).join(name))
        .find(|path| path.is_file())
        .ok_or_else(|| {
            "accept: the app is not built; run `npm --prefix app/ui run build`, then \
             `cargo build --release -p gamestudio16x --features tauri/custom-protocol`"
                .to_string()
        })
}

fn accept(
    root: &Path,
    engine: &Path,
    app: &Path,
    work: &Path,
    numbers: Option<&Path>,
    parts: Parts,
) -> Result<(), String> {
    let source = root.join("fixtures/projects/river_town");
    let project = work.join("river_town");
    let pristine = work.join("pristine");
    copy_folder(&source, &project)?;
    copy_folder(&source, &pristine)?;
    let project = project.canonicalize().map_err(|error| format!("accept: {error}"))?;

    // What the engine itself says, on a copy the app never sees.
    let expected = engine_hashes(engine, &pristine)?;
    println!("accept: the engine reports {} playtests", expected.len());

    // 0.2's agent: the made-up agent, as a program called `claude`, with a decoy secret it prints.
    let agent = if parts.agent { Some(made_up_agent(root, work, engine)?) } else { None };

    let before = snapshot(&project)?;
    let home = work.join("home");
    let report = work.join("notes.jsonl");
    let started_ms = now_ms();
    let mut command = Command::new(app);
    bare(&mut command);
    command
        .env("GS16X_HOME", &home)
        .env("GS16X_ACCEPT_PROJECT", &project)
        .env("GS16X_ACCEPT_REPORT", &report);
    if let Some(agent) = &agent {
        command.env("GS16X_ACCEPT_AGENT", &agent.program);
    }
    let mut child = command
        .stdin(Stdio::null())
        // The app must not hold this task's output open after the task has ended.
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("accept: could not start {}: {error}", app.display()))?;

    // Every program the app starts but the engine and the agent, seen while it runs (a browser's opener).
    let watching = agent.as_ref().map(|agent| watch_children(child.id(), engine, &agent.folder));
    let mut notes = Notes { report: report.clone(), read: 0 };
    let mut bridge: Option<(String, String)> = None;
    let outcome = walk(&mut notes, &mut child, &project, &expected, started_ms, parts).and_then(|measured| {
        let Some(agent) = &agent else { return Ok(measured) };
        bridge = Some(bridge_of(&project)?);
        walk_agent(&mut notes, &mut child, &project, agent, &report)?;
        Ok(measured)
    });

    let others = watching.map(Watching::finish).unwrap_or_default();
    // The app's own processes of the engine and the agent, seen before it is asked to quit.
    let children = agent.as_ref().map(|agent| app_children(child.id(), engine, agent)).unwrap_or_default();

    // The app is asked to quit the way a person quits it, whatever happened.
    let mut stop = report.clone().into_os_string();
    stop.push(".stop");
    let _ = std::fs::write(PathBuf::from(stop), "");
    let quit = wait_for_exit(&mut child, Duration::from_secs(15));
    if !quit {
        // Never leave the app running behind a run that has ended.
        let _ = child.kill();
        let _ = child.wait();
    }
    let measured = outcome?;
    if !quit {
        return Err("accept: the app did not quit within 15 s of being asked".into());
    }
    println!("accept: ok  the app quit when asked");

    // The game of the live view must be gone with the app.
    if let Some(address) = measured.get("live_address").and_then(Value::as_str) {
        if answers(address) {
            return Err(format!(
                "accept: the game of the live view still answers at {address} after the app quit"
            ));
        }
        println!("accept: ok  the live view's game stopped with the app");
    }

    // 7. With 0.2: no agent and no engine left, the bridge gone, no token or secret kept.
    if let (Some(agent), Some((url, token))) = (&agent, &bridge) {
        after_agent(&project, &home, agent, &children, url, token)?;
        nothing_sent(&home, &others)?;
    }

    // 4. Nothing changed in the project outside the studio's folder and the engine's own output, but
    // the change the producer accepted in 0.2.
    let accepted: Vec<&str> = if agent.is_some() {
        REQUESTS.iter().filter(|(_, then)| *then == "accept").map(|(file, _)| *file).collect()
    } else {
        Vec::new()
    };
    let after = snapshot(&project)?;
    let changed = changes(&before, &after);
    let foreign: Vec<&String> = changed
        .iter()
        .filter(|path| {
            !path.starts_with(".gamestudio16x/")
                && !path.starts_with("out/")
                && !accepted.contains(&path.as_str())
        })
        .collect();
    if !foreign.is_empty() {
        return Err(format!("accept: the project's own files changed: {foreign:?}"));
    }
    println!(
        "accept: ok  the project's own files are as they were ({} files changed, all under .gamestudio16x/ or the engine's out/{})",
        changed.len(),
        if accepted.is_empty() {
            String::new()
        } else {
            format!(", or accepted in 0.2: {}", accepted.join(", "))
        }
    );
    let stray: Vec<String> = std::fs::read_dir(&home)
        .map(|entries| {
            entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()
        })
        .unwrap_or_default();
    if stray.iter().any(|name| name != "config" && name != "cache") {
        return Err(format!("accept: the studio wrote outside its config and cache folders: {stray:?}"));
    }
    println!("accept: ok  the studio's own files are in its config and cache folders only");

    if let Some(path) = numbers {
        let text = serde_json::to_string_pretty(&measured).map_err(|error| error.to_string())?;
        std::fs::write(path, text + "\n").map_err(|error| format!("accept: {}: {error}", path.display()))?;
    }
    if parts.first {
        println!("accept: 0.1 is accepted on this system");
    }
    if agent.is_some() {
        println!("accept: 0.2's chain passes on this system, with the made-up agent");
    }
    println!("accept: numbers {measured}");
    Ok(())
}

/// The run itself, up to the point where the app is asked to quit. Gives the numbers measured.
fn walk(
    notes: &mut Notes,
    child: &mut Child,
    project: &Path,
    expected: &BTreeMap<String, String>,
    started_ms: u64,
    parts: Parts,
) -> Result<Value, String> {
    // The window.
    let window = notes.next(child, "the window", |note| matches!(step(note), "window" | "refused"))?;
    if step(&window) == "refused" {
        return Err(format!(
            "accept: the app refused the run: {}",
            window["reason"].as_str().unwrap_or_default()
        ));
    }
    let first_window_ms = at(&window).saturating_sub(started_ms);
    println!("accept: ok  the window is up {first_window_ms} ms after the start");

    // 1. The project opens, the game is shown, the playtests pass with the engine's hashes.
    let opened =
        notes.next(child, "the project to open", |note| matches!(step(note), "opened" | "failed"))?;
    if step(&opened) == "failed" {
        return Err(format!("accept: the project did not open: {}", opened["answer"]));
    }
    let opened_ms = at(&opened).saturating_sub(started_ms);
    if !parts.first {
        // 0.2 alone: the screens are ready for it once they watch the files.
        notes.next(child, "the screens to settle", |note| step(note) == "watching")?;
        return Ok(json!({
            "system": format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            "first_window_ms": first_window_ms,
            "project_open_and_walked_ms": opened_ms,
        }));
    }
    if opened["problems"]["errors"] != json!(0) {
        return Err(format!("accept: a clean project shows problems: {}", opened["problems"]));
    }
    let shown = hashes(&opened["playtests"])?;
    if &shown != expected {
        return Err(format!(
            "accept: the playtests' state hashes differ.\n  engine: {expected:?}\n  studio: {shown:?}"
        ));
    }
    let screen = opened["screens"]["playtests"].as_str().unwrap_or_default();
    for (name, hash) in expected {
        if !screen.contains(name.as_str()) || !screen.contains(hash.as_str()) {
            return Err(format!(
                "accept: the Playtests screen does not show `{name}` with state {hash}:\n{screen}"
            ));
        }
    }
    let passed = screen.matches("passed").count();
    if passed < expected.len() || screen.contains("failed") {
        return Err(format!(
            "accept: the Playtests screen does not show every playtest as passed:\n{screen}"
        ));
    }
    println!("accept: ok  {} playtests show as passed with the engine's state hashes", expected.len());

    let live_address = opened["live"]["address"].as_str().unwrap_or_default().to_string();
    if opened["live"]["loaded"] != json!(true) || !live_address.starts_with("http://127.0.0.1:") {
        return Err(format!("accept: Live view did not show the game: {}", opened["live"]));
    }
    if !answers(&live_address) {
        return Err(format!("accept: nothing answers at the live view's address {live_address}"));
    }
    println!("accept: ok  Live view shows the game from the local machine");
    // What the page's policy refused is told, not judged: WebKit reports its own <select> as an
    // inline style, so a refusal is not by itself a fault of the studio.
    if let Some(refused) = opened["live"]["refused"].as_array().filter(|refused| !refused.is_empty()) {
        let refused: Vec<&str> = refused.iter().filter_map(Value::as_str).collect();
        println!("accept: note  the page's policy refused {} things: {}", refused.len(), refused.join("; "));
    }
    if opened["screens"]["world_pictures"].as_u64().unwrap_or(0) < 1 {
        return Err("accept: World showed no picture of the moment".into());
    }
    println!("accept: ok  World shows a picture of a moment and what is in it");

    // 2. A mistake appears in Problems within a second, with the engine's hint; the fix clears it.
    // The files are changed only once the screens say they write changes down, or a change that
    // lands before then would be missed by the run and not by the app.
    notes.next(child, "the screens to watch for changes", |note| step(note) == "watching")?;
    let scene = project.join(SCENE);
    let right = read(&scene)?;
    if !right.contains(RIGHT) {
        return Err(format!("accept: {SCENE} has no `{RIGHT}` to get wrong"));
    }
    write(&scene, &right.replace(RIGHT, WRONG))?;
    let wrote_ms = now_ms();
    let appeared = notes.next(child, "the mistake to appear in Problems", |note| {
        step(note) == "problems" && note["errors"].as_u64().unwrap_or(0) > 0
    })?;
    let mistake_ms = at(&appeared).saturating_sub(wrote_ms);
    let screen = appeared["screen"].as_str().unwrap_or_default();
    if !screen.contains(HINT) && !appeared["hints"].to_string().contains(HINT) {
        return Err(format!("accept: the mistake appeared without the engine's hint `{HINT}`:\n{screen}"));
    }
    if !screen.contains("hause") {
        return Err(format!("accept: the Problems screen does not show the mistake:\n{screen}"));
    }
    if mistake_ms > CHANGE_LIMIT_MS {
        return Err(format!(
            "accept: the mistake took {mistake_ms} ms to appear; the limit is {CHANGE_LIMIT_MS} ms"
        ));
    }
    println!("accept: ok  a mistake appears in Problems in {mistake_ms} ms, with the engine's hint");

    write(&scene, &right)?;
    let wrote_ms = now_ms();
    let cleared = notes.next(child, "the fix to clear Problems", |note| {
        step(note) == "problems" && note["errors"] == json!(0) && at(note) >= wrote_ms
    })?;
    let fix_ms = at(&cleared).saturating_sub(wrote_ms);
    if fix_ms > CHANGE_LIMIT_MS {
        return Err(format!(
            "accept: the fix took {fix_ms} ms to clear Problems; the limit is {CHANGE_LIMIT_MS} ms"
        ));
    }
    println!("accept: ok  the fix clears it in {fix_ms} ms");
    notes.next(child, "the playtests to pass again after the fix", |note| {
        step(note) == "playtests" && note["failed"] == json!(0) && arrived(note) >= wrote_ms
    })?;

    // 3. A playtest made to fail shows the old and the new picture and the difference.
    let prefab = project.join(PREFAB);
    let painted = read(&prefab)?;
    if !painted.contains(COLOUR) {
        return Err(format!("accept: {PREFAB} has no `{COLOUR}` to repaint"));
    }
    write(&prefab, &painted.replacen(COLOUR, REPAINTED, 1))?;
    let wrote_ms = now_ms();
    let failing = notes.next(child, "a playtest to fail after the repaint", |note| {
        step(note) == "playtests" && note["failed"].as_u64().unwrap_or(0) > 0 && arrived(note) >= wrote_ms
    })?;
    let all_three = failing["pictures"].as_array().is_some_and(|pictures| {
        pictures.iter().any(|picture| {
            ["differs", "reference", "now", "difference"].iter().all(|part| picture[*part] == json!(true))
        })
    });
    let screen = failing["screen"].as_str().unwrap_or_default();
    let labelled = ["Reference", "Now", "Difference"].iter().all(|label| screen.contains(label));
    let shown = failing["pictures_shown"].as_u64().unwrap_or(0);
    if !all_three || !labelled || shown < 3 {
        return Err(format!(
            "accept: the failed playtest `{}` does not show the old picture, the new one and the difference \
             (pictures {}, shown {shown}, labelled {labelled}):\n{screen}",
            failing["first_failed"], failing["pictures"]
        ));
    }
    println!(
        "accept: ok  {} playtests fail after a repaint, and `{}` shows the reference, the new picture and the difference",
        failing["failed"],
        failing["first_failed"].as_str().unwrap_or_default()
    );

    write(&prefab, &painted)?;
    let wrote_ms = now_ms();
    notes.next(child, "the playtests to pass again", |note| {
        step(note) == "playtests" && note["failed"] == json!(0) && arrived(note) >= wrote_ms
    })?;
    println!("accept: ok  with the colour back, every playtest passes again");

    Ok(json!({
        "system": format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        "first_window_ms": first_window_ms,
        "project_open_and_walked_ms": opened_ms,
        "mistake_to_problems_ms": mistake_ms,
        "fix_to_problems_ms": fix_ms,
        "live_address": live_address,
    }))
}

/// The `PATH` an app opened from the Finder, the Dock or a `.dmg` gets on macOS.
const BARE_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// Start the app with a bare environment, as the Finder or a desktop launcher starts it: the account's
/// few variables and the system's short `PATH`, not this shell's. The run's own variables are added
/// after. On Windows an app gets the person's environment, and nothing is taken away.
fn bare(command: &mut Command) {
    if cfg!(windows) {
        return;
    }
    command.env_clear().envs(bare_environment());
    // The engine is given to the run as it is to the tests; finding it on PATH is the studio's to prove.
    if let Some(engine) = std::env::var_os(ENGINE) {
        command.env(ENGINE, engine);
    }
}

/// The variables an app opened from the Finder or a launcher has: the account's few, and the short `PATH`.
fn bare_environment() -> Vec<(String, std::ffi::OsString)> {
    let mut kept = vec!["HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "__CF_USER_TEXT_ENCODING"];
    if cfg!(target_os = "linux") {
        kept.extend([
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "XDG_DATA_DIRS",
        ]);
    }
    let mut pairs: Vec<(String, std::ffi::OsString)> = kept
        .iter()
        .filter_map(|name| std::env::var_os(name).map(|value| (name.to_string(), value)))
        .collect();
    pairs.push(("PATH".into(), BARE_PATH.into()));
    pairs
}

/// The agent's process got the person's `PATH`, from their login shell, and not the bare one the app
/// was started with: what the made-up agent recorded at each start.
fn agent_got_login_path(agent: &Agent) -> Result<(), String> {
    // Asked from the same bare environment as the app: a login shell builds its PATH on the one it gets.
    let login = studio_core::login_path::ask_shell_in(
        &studio_core::login_path::shell(),
        studio_core::login_path::LIMIT,
        Some(&bare_environment()),
    )
    .map(|path| path.to_string_lossy().into_owned())
    .map_err(|why| format!("accept: the run could not ask the login shell for its PATH itself: {why}"))?;
    let mut seen = Vec::new();
    for entry in std::fs::read_dir(&agent.folder).map_err(|error| format!("accept: {error}"))?.flatten() {
        if entry.file_name().to_string_lossy().starts_with("started-") {
            let record: Value = serde_json::from_str(&read(&entry.path())?).unwrap_or(Value::Null);
            seen.push(record["path"].as_str().unwrap_or_default().to_owned());
        }
    }
    if seen.is_empty() || seen.iter().any(|path| *path != login) {
        return Err(format!(
            "accept: the agent was not started with the login shell's PATH.\n  login shell: {login}\n  agent got:   {seen:?}"
        ));
    }
    if login == BARE_PATH {
        println!(
            "accept: note  the login shell's PATH is the bare one on this machine: the check below proves little"
        );
    }
    println!(
        "accept: ok  the app was started with a bare environment (PATH {BARE_PATH}), as the Finder starts it, and the agent got the login shell's PATH ({} folders)",
        login.split(':').count()
    );
    Ok(())
}

/// The made-up agent of 0.2, as the app is given it.
struct Agent {
    /// The program, called `claude` so that it plays Claude Code.
    program: PathBuf,
    /// Its folder: its settings, and its records of how it was started and what the bridge answered.
    folder: PathBuf,
    /// A secret it prints when asked whether it is signed in. The studio must never keep it.
    secret: String,
}

/// Build the made-up agent and put it in a folder of the run's own, as `claude`.
fn made_up_agent(root: &Path, work: &Path, engine: &Path) -> Result<Agent, String> {
    let built = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--quiet", "--package", "agents", "--bin", "made-up-agent"])
        .current_dir(root)
        .status()
        .map_err(|error| format!("accept: could not build the made-up agent: {error}"))?;
    if !built.success() {
        return Err("accept: the made-up agent did not build".into());
    }
    let suffix = std::env::consts::EXE_SUFFIX;
    let source = root.join("target/debug").join(format!("made-up-agent{suffix}"));
    let folder = work.join("agent");
    std::fs::create_dir_all(&folder).map_err(|error| format!("accept: {error}"))?;
    let program = folder.join(format!("claude{suffix}"));
    std::fs::copy(&source, &program).map_err(|error| format!("accept: {}: {error}", source.display()))?;
    let secret = format!("made-up-secret-{}-{}", std::process::id(), now_ms());
    let small = small_project(engine, &folder)?;
    write(&folder.join("made-up.json"), &json!({ "secret": secret, "small_project": small }).to_string())?;
    Ok(Agent { program, folder, secret })
}

/// The small project the made-up agent copies when the studio asks it for one: a new project made by
/// the engine, nothing of the game in it, whose scene says a mood, which the engine refuses (`E0103`).
fn small_project(engine: &Path, folder: &Path) -> Result<PathBuf, String> {
    let small = folder.join("small-project");
    let made = Command::new(engine)
        .args(["new", &small.to_string_lossy(), "--name", "small-limit", "--json"])
        .output()
        .map_err(|error| format!("accept: could not start the engine: {error}"))?;
    if !made.status.success() {
        return Err(format!(
            "accept: the engine did not make the small project: {}",
            String::from_utf8_lossy(&made.stdout)
        ));
    }
    for extra in ["CLAUDE.md", "AGENTS.md", ".gitignore"] {
        let _ = std::fs::remove_file(small.join(extra));
    }
    let scene = small.join("scenes/main.toml");
    let text = read(&scene)?;
    if !text.contains("[scene]\n") {
        return Err("accept: the engine's new scene has no [scene] table to give a mood".into());
    }
    write(&scene, &text.replacen("[scene]\n", "[scene]\nmood = \"calm\"\n", 1))?;
    Ok(small)
}

/// Where the running studio's bridge is, and its token, from the file it writes into the project.
fn bridge_of(project: &Path) -> Result<(String, String), String> {
    let file = project.join(".gamestudio16x/bridge.json");
    let bridge: Value = serde_json::from_str(&read(&file)?)
        .map_err(|error| format!("accept: {} is not JSON: {error}", file.display()))?;
    match (bridge["url"].as_str(), bridge["token"].as_str()) {
        (Some(url), Some(token)) if answers(url) => Ok((url.to_owned(), token.to_owned())),
        _ => Err(format!("accept: the studio's bridge does not answer where its file says: {bridge}")),
    }
}

/// Every file of the game, with its bytes: the project but the studio's folder and the engine's output.
fn game_files(folder: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut files = BTreeMap::new();
    for name in snapshot(folder)?.into_keys() {
        if !name.starts_with(".gamestudio16x/") && !name.starts_with("out/") {
            let bytes =
                std::fs::read(folder.join(&name)).map_err(|error| format!("accept: {name}: {error}"))?;
            files.insert(name, bytes);
        }
    }
    Ok(files)
}

/// The run of 0.2, while the app runs: two requests through the Agent screen, a reject and an accept.
fn walk_agent(
    notes: &mut Notes,
    child: &mut Child,
    project: &Path,
    agent: &Agent,
    report: &Path,
) -> Result<(), String> {
    println!(
        "accept: note  0.2 runs with the made-up agent of crates/agents as Claude Code, not with Claude Code or \
         Codex: the proof with them waits for the owner (F5, docs/agents-checklist.md)"
    );
    let failed = |note: &Value| {
        format!(
            "accept: 0.2 stopped: {}\n  the screen showed:\n{}",
            note["why"].as_str().unwrap_or_default(),
            note["screen"].as_str().unwrap_or_default()
        )
    };
    let before = game_files(project)?;
    // The cue: the screens walk 0.2 from here.
    let mut cue = report.to_path_buf().into_os_string();
    cue.push(".cue");
    write(&PathBuf::from(cue), "agent")?;

    let started = notes
        .next(child, "the agent to start", |note| matches!(step(note), "agent-started" | "agent-failed"))?;
    if step(&started) == "agent-failed" {
        return Err(failed(&started));
    }
    let screen = started["screen"].as_str().unwrap_or_default();
    if !screen.contains("Claude Code") || !screen.contains("2.1.330") {
        return Err(format!("accept: the Agent screen does not show the agent it started:\n{screen}"));
    }
    println!("accept: ok  the Agent screen starts the agent (the made-up one, as Claude Code 2.1.330)");
    if !cfg!(windows) {
        agent_got_login_path(agent)?;
    }

    for (index, (file, then)) in REQUESTS.iter().enumerate() {
        let n = index as u64 + 1;
        let this = |note: &Value, wanted: &str| {
            step(note) == "agent-failed" || (step(note) == wanted && note["request"] == json!(n))
        };
        let asks =
            notes.next(child, &format!("request {n} to ask permission"), |note| this(note, "agent-asks"))?;
        if step(&asks) == "agent-failed" {
            return Err(failed(&asks));
        }
        let card = asks["card"].as_str().unwrap_or_default();
        let action = format!("Claude Code asks to change the file {file}.");
        if !card.contains(&action) || !card.contains("Allow") || !card.contains("Do not allow") {
            return Err(format!(
                "accept: request {n}'s permission is not a button with the exact action `{action}`:\n{card}"
            ));
        }
        let done = notes.next(child, &format!("request {n} to end"), |note| this(note, "agent-done"))?;
        if step(&done) == "agent-failed" {
            return Err(failed(&done));
        }
        let text = done["request_text"].as_str().unwrap_or_default();
        for words in [
            "Claude Code used the studio's tool check",
            "Claude Code used the studio's tool looking_at",
            &format!("Claude Code changed {file}."),
            "You allowed it.",
            "Claude Code finished this request.",
        ] {
            if !text.contains(words) {
                return Err(format!("accept: request {n} does not show `{words}`:\n{text}"));
            }
        }
        let calls = done["bridge"].as_str().unwrap_or_default();
        if !calls.contains("check") || !calls.contains("looking_at") || !calls.contains("made-up-agent") {
            return Err(format!("accept: the bridge's calls by the agent are not shown:\n{calls}"));
        }
        real_bridge_answered(&agent.folder, n)?;
        let now = read(&project.join(file))?;
        let was = String::from_utf8_lossy(&before[*file]).into_owned();
        if now != format!("{was}{AGENT_NOTE}") {
            return Err(format!("accept: request {n} did not change {file} as the agent was allowed to"));
        }
        println!(
            "accept: ok  request {n}: the agent called the real bridge (check, looking_at), asked to change {file} as a button with that action, and changed it once allowed"
        );

        let shown =
            notes.next(child, &format!("Changes to show request {n}"), |note| this(note, "changes-shown"))?;
        if step(&shown) == "agent-failed" {
            return Err(failed(&shown));
        }
        let group = shown["group"].as_str().unwrap_or_default();
        let words = done["words"].as_str().unwrap_or_default();
        for expected in ["You asked", words, file, "Before:", "After:"] {
            if !group.contains(expected) {
                return Err(format!(
                    "accept: Changes does not show `{expected}` in request {n}'s group:\n{group}"
                ));
            }
        }
        println!("accept: ok  Changes shows {file} under request {n}, with the playtests before and after");

        if *then == "reject" {
            let rejected = notes.next(child, "the reject", |note| this(note, "rejected"))?;
            if step(&rejected) == "agent-failed" {
                return Err(failed(&rejected));
            }
            let after = game_files(project)?;
            if after != before {
                let differ: Vec<&String> = after
                    .keys()
                    .chain(before.keys())
                    .filter(|name| after.get(*name) != before.get(*name))
                    .collect();
                return Err(format!("accept: Reject did not put the project back byte for byte: {differ:?}"));
            }
            println!(
                "accept: ok  Reject, through the screen's question, puts the project back byte for byte"
            );
        } else {
            let accepted = notes.next(child, "the accept", |note| this(note, "accepted"))?;
            if step(&accepted) == "agent-failed" {
                return Err(failed(&accepted));
            }
            if read(&project.join(file))? != format!("{was}{AGENT_NOTE}") {
                return Err(format!("accept: the accepted change to {file} did not stay"));
            }
            println!("accept: ok  Accept keeps request {n}'s change to {file}, and Changes is empty again");
        }
    }
    walk_reports(notes, child, project, &failed)?;
    let walked = notes
        .next(child, "the end of 0.2's walk", |note| matches!(step(note), "agent-walked" | "agent-failed"))?;
    if step(&walked) == "agent-failed" {
        return Err(failed(&walked));
    }
    Ok(())
}

/// F4's first join, walked twice for the same limit: the agent records it through the bridge, the Engine
/// screen shows who recorded it, the studio's prepared request has the agent make its small project, and
/// Write the report drafts it. The two drafts have one fingerprint, and one report waits.
fn walk_reports(
    notes: &mut Notes,
    child: &mut Child,
    project: &Path,
    failed: &dyn Fn(&Value) -> String,
) -> Result<(), String> {
    let mut fingerprints = Vec::new();
    for round in 1..=2 {
        let id = format!("l-000{round}");
        let this = |note: &Value, wanted: &str| {
            step(note) == "agent-failed" || (step(note) == wanted && note["id"] == id.as_str())
        };
        let recorded =
            notes.next(child, &format!("the agent to record {id}"), |note| this(note, "limit-recorded"))?;
        if step(&recorded) == "agent-failed" {
            return Err(failed(&recorded));
        }
        let text = recorded["request_text"].as_str().unwrap_or_default();
        for words in [
            "Claude Code used the studio's tool report_limit",
            "Recorded.",
            "Claude Code finished this request.",
        ] {
            if !text.contains(words) {
                return Err(format!(
                    "accept: the request that records {id} does not show `{words}`:\n{text}"
                ));
            }
        }
        let row = notes
            .next(child, &format!("the Engine screen to show {id}"), |note| this(note, "engine-limit"))?;
        if step(&row) == "agent-failed" {
            return Err(failed(&row));
        }
        let row = row["row"].as_str().unwrap_or_default();
        for words in ["Recorded by", "made-up-agent", "A scene cannot say its mood", "Not made yet"] {
            if !row.contains(words) {
                return Err(format!(
                    "accept: the Engine screen's row of {id} does not show `{words}`:\n{row}"
                ));
            }
        }
        let offer =
            notes.next(child, &format!("the request prepared for {id}"), |note| this(note, "offer-shown"))?;
        if step(&offer) == "agent-failed" {
            return Err(failed(&offer));
        }
        let offer = offer["offer"].as_str().unwrap_or_default();
        let folder = format!(".gamestudio16x/reports/{id}/");
        for words in [
            "Make the smallest project that shows a limit",
            folder.as_str(),
            "GameStudio16x",
            "made-up-agent",
        ] {
            if !offer.contains(words) {
                return Err(format!(
                    "accept: the request prepared for {id} does not show `{words}`:\n{offer}"
                ));
            }
        }
        let action = format!("Claude Code asks to write the file {folder}rwgpu.toml.");
        let asks = notes.next(child, &format!("the agent to ask to make {id}'s small project"), |note| {
            step(note) == "agent-failed"
                || (step(note) == "agent-asks"
                    && note["card"].as_str().is_some_and(|card| card.contains(&folder)))
        })?;
        if step(&asks) == "agent-failed" {
            return Err(failed(&asks));
        }
        if !asks["card"].as_str().unwrap_or_default().contains(&action) {
            return Err(format!(
                "accept: the permission for {id}'s small project is not `{action}`:\n{}",
                asks["card"]
            ));
        }
        let drafted =
            notes.next(child, &format!("the report of {id}"), |note| this(note, "report-drafted"))?;
        if step(&drafted) == "agent-failed" {
            return Err(failed(&drafted));
        }
        if !project.join(&folder).join("rwgpu.toml").is_file() {
            return Err(format!("accept: the small project of {id} is not in {folder}"));
        }
        let who = drafted["who"].as_str().unwrap_or_default();
        let body = drafted["text"].as_str().unwrap_or_default();
        if !who.contains("made-up-agent") || !who.contains("GameStudio16x") {
            return Err(format!("accept: the report of {id} does not name who wrote which part:\n{who}"));
        }
        for words in ["A scene cannot say its mood", "E0103", "Recorded by made-up-agent"] {
            if !body.contains(words) {
                return Err(format!("accept: the report of {id} does not hold `{words}`:\n{body}"));
            }
        }
        let fingerprint = body
            .split("Fingerprint ")
            .nth(1)
            .and_then(|rest| rest.split(|c: char| c.is_whitespace() || c == '.').next())
            .unwrap_or_default()
            .to_owned();
        if fingerprint.is_empty() {
            return Err(format!("accept: the report of {id} shows no fingerprint:\n{body}"));
        }
        println!(
            "accept: ok  {id}: recorded by the agent through the bridge, shown as Recorded by it, its small project made on the studio's request, and its report written naming who wrote which part"
        );
        fingerprints.push(fingerprint);
    }
    let walked = notes
        .next(child, "the reports waiting", |note| matches!(step(note), "reports-walked" | "agent-failed"))?;
    if step(&walked) == "agent-failed" {
        return Err(failed(&walked));
    }
    if fingerprints[0] != fingerprints[1] {
        return Err(format!("accept: the same limit recorded twice gave two fingerprints: {fingerprints:?}"));
    }
    if walked["count"] != json!(1) {
        return Err(format!(
            "accept: the same limit recorded twice left {} reports waiting:\n{}",
            walked["count"], walked["waiting"]
        ));
    }
    let limits =
        studio_core::workarounds::read(project).map_err(|error| format!("accept: {}", error.message))?;
    let both = ["l-0001", "l-0002"].iter().all(|id| {
        limits.iter().any(|limit| {
            limit.id == *id && limit.by.starts_with("made-up-agent") && limit.fingerprint == fingerprints[0]
        })
    });
    if !both {
        let held: Vec<(&str, &str, &str)> = limits
            .iter()
            .map(|limit| (limit.id.as_str(), limit.by.as_str(), limit.fingerprint.as_str()))
            .collect();
        return Err(format!(
            "accept: limits.toml does not hold both limits, by the agent, with the report's fingerprint: {held:?}"
        ));
    }
    println!(
        "accept: ok  the same limit recorded twice gives one fingerprint ({}) and one report waiting",
        fingerprints[0]
    );
    Ok(())
}

/// The made-up agent's own record of request `n`'s exchange with the bridge: the real one answered.
fn real_bridge_answered(folder: &Path, n: u64) -> Result<(), String> {
    let mut exchanges = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(|error| format!("accept: {error}"))?.flatten() {
        if entry.file_name().to_string_lossy().starts_with("bridge-") {
            let text = read(&entry.path())?;
            exchanges.extend(serde_json::from_str::<Vec<Value>>(&text).unwrap_or_default());
        }
    }
    let initialized = exchanges.iter().any(|exchange| {
        exchange["method"] == "initialize"
            && exchange["status"] == json!(200)
            && exchange["server"] == "GameStudio16x"
            && exchange["session"].as_str().is_some_and(|session| session.len() == 32)
    });
    let called = |tool: &str| {
        exchanges.iter().filter(|exchange| exchange["tool"] == tool && exchange["ok"] == json!(true)).count()
            as u64
    };
    if !initialized || called("check") < n || called("looking_at") < n {
        return Err(format!(
            "accept: the agent's exchange with the bridge is not what the studio's bridge answers: {}",
            Value::Array(exchanges)
        ));
    }
    Ok(())
}

/// Every process: its id, its parent's id, and its command line, as the system lists them.
fn processes() -> Vec<(u32, u32, String)> {
    let listed = if cfg!(windows) {
        Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Get-CimInstance Win32_Process | ForEach-Object { \"$($_.ProcessId) $($_.ParentProcessId) $($_.CommandLine)\" }",
            ])
            .output()
    } else {
        Command::new("ps").args(["-axo", "pid=,ppid=,command="]).output()
    };
    let text = listed.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let pid = words.next()?.parse().ok()?;
            let parent = words.next()?.parse().ok()?;
            Some((pid, parent, words.collect::<Vec<_>>().join(" ")))
        })
        .collect()
}

/// The app's own processes of the engine and of the agent, while it runs. Other programs on the machine
/// may run the same engine (another session's tests): only the app's children are this run's.
fn app_children(app: u32, engine: &Path, agent: &Agent) -> Vec<(u32, String)> {
    let (engine, folder) = (engine.to_string_lossy(), agent.folder.to_string_lossy());
    processes()
        .into_iter()
        .filter(|(_, parent, line)| {
            *parent == app && (line.contains(engine.as_ref()) || line.contains(folder.as_ref()))
        })
        .map(|(pid, _, line)| (pid, line))
        .collect()
}

/// The programs the app starts while it runs, but the engine and the agent.
struct Watching {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    seen: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    thread: std::thread::JoinHandle<()>,
}

impl Watching {
    fn finish(self) -> Vec<String> {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = self.thread.join();
        self.seen.lock().map(|seen| seen.clone()).unwrap_or_default()
    }
}

/// Look at the app's children every 50 ms, keeping each that is neither the engine nor the agent.
fn watch_children(app: u32, engine: &Path, agent: &Path) -> Watching {
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let engine_name = engine.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let (engine, agent) = (engine.to_string_lossy().into_owned(), agent.to_string_lossy().into_owned());
    // A process that is ending is listed by its bare name, `(rwgpu)`, or as `<defunct>` once it has
    // ended: the engine's and the agent's own short calls, not counted.
    // The app's question to the person's login shell for its PATH (`studio_core::login_path`), known by
    // its mark, is the one other program it starts; the shell's name as it ends too.
    let shell_name = studio_core::login_path::shell()
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ending = move |line: &str| {
        line == "<defunct>"
            || line == format!("({engine_name})")
            || line == "(claude)"
            || line == format!("({shell_name})")
            || line.contains("__GS16X_PATH_BEGIN__")
    };
    let (stopping, keeping) = (stop.clone(), seen.clone());
    let thread = std::thread::spawn(move || {
        while !stopping.load(std::sync::atomic::Ordering::SeqCst) {
            for (pid, parent, line) in processes() {
                if parent == app
                    && !line.contains(&engine)
                    && !line.contains(&agent)
                    && !ending(&line)
                    && let Ok(mut kept) = keeping.lock()
                    && !kept.iter().any(|old: &String| old.starts_with(&format!("{pid} ")))
                {
                    kept.push(format!("{pid} {line}"));
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    Watching { stop, seen, thread }
}

/// Nothing was sent: the app started no program but the engine and the agent (no browser's opener), and
/// the studio's ledger of reports holds none opened in a browser or filed.
fn nothing_sent(home: &Path, others: &[String]) -> Result<(), String> {
    if !others.is_empty() {
        return Err(format!(
            "accept: the app started other programs than the engine and the agent:\n  {}",
            others.join("\n  ")
        ));
    }
    let ledger = studio_core::reports::ledger::Ledger::new(&home.join("config"));
    let entries =
        ledger.entries().map_err(|error| format!("accept: the reports' ledger: {}", error.message))?;
    if !entries.is_empty() {
        let states: Vec<String> =
            entries.iter().map(|entry| format!("{} {:?}", entry.title, entry.state)).collect();
        return Err(format!("accept: the reports' ledger holds what was sent or declined: {states:?}"));
    }
    println!(
        "accept: ok  nothing was sent: no report in the ledger, and the app started no program but the engine, the agent and its one question to the login shell (looked at every 50 ms)"
    );
    Ok(())
}

/// The checks of 0.2 once the app has quit.
fn after_agent(
    project: &Path,
    home: &Path,
    agent: &Agent,
    children: &[(u32, String)],
    url: &str,
    token: &str,
) -> Result<(), String> {
    // None of the app's processes of the engine or the agent left, and nothing that holds the agent's
    // folder (it is this run's own), given a few seconds to end after the app.
    if children.is_empty() {
        return Err("accept: the app had no process of the agent or the engine before it quit: the check would prove nothing".into());
    }
    let folder = agent.folder.to_string_lossy().into_owned();
    let left = || -> Vec<String> {
        processes()
            .into_iter()
            .filter(|(pid, _, line)| children.iter().any(|(child, _)| child == pid) || line.contains(&folder))
            .map(|(pid, parent, line)| format!("{pid} (parent {parent}) {line}"))
            .collect()
    };
    let start = Instant::now();
    let mut still = left();
    while !still.is_empty() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
        still = left();
    }
    if !still.is_empty() {
        return Err(format!(
            "accept: the app's processes were left running after it quit:\n  {}",
            still.join("\n  ")
        ));
    }
    println!(
        "accept: ok  none of the app's {} processes of the agent and the engine is left running",
        children.len()
    );

    if answers(url) || project.join(".gamestudio16x/bridge.json").exists() {
        return Err(format!(
            "accept: the bridge still answers at {url}, or its file is still in the project"
        ));
    }
    println!("accept: ok  the bridge no longer answers, and its file is gone");

    // The studio's own files: its config and cache, and its folder in the project.
    let mut kept = Vec::new();
    for folder in [home.to_path_buf(), project.join(".gamestudio16x")] {
        if folder.exists() {
            for name in snapshot(&folder)?.into_keys() {
                let bytes = std::fs::read(folder.join(&name)).unwrap_or_default();
                let holds =
                    |needle: &str| bytes.windows(needle.len()).any(|window| window == needle.as_bytes());
                if holds(token) || holds(&agent.secret) {
                    kept.push(folder.join(&name).display().to_string());
                }
            }
        }
    }
    if !kept.is_empty() {
        return Err(format!(
            "accept: the studio's files hold the bridge's token or the agent's secret: {kept:?}"
        ));
    }
    println!(
        "accept: ok  the studio's files hold neither the bridge's token nor the secret the agent printed"
    );
    Ok(())
}

/// The notes the app has written, read as they come.
struct Notes {
    report: PathBuf,
    read: usize,
}

impl Notes {
    /// The next note that `wanted` picks. Fails when the app ends or the step's time is up.
    fn next(
        &mut self,
        child: &mut Child,
        what: &str,
        wanted: impl Fn(&Value) -> bool,
    ) -> Result<Value, String> {
        let start = Instant::now();
        loop {
            let text = std::fs::read_to_string(&self.report).unwrap_or_default();
            // Only whole lines: the last one may still be being written.
            let whole = text.rfind('\n').map_or("", |end| &text[..=end]);
            for line in whole.lines().skip(self.read) {
                self.read += 1;
                let note: Value = serde_json::from_str(line)
                    .map_err(|error| format!("accept: a note is not JSON ({error}): {line}"))?;
                if wanted(&note) {
                    return Ok(note);
                }
            }
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!("accept: the app ended ({status}) while waiting for {what}"));
            }
            if start.elapsed() > STEP_LIMIT {
                return Err(format!(
                    "accept: gave up after {} s waiting for {what}; the notes so far:\n{text}",
                    STEP_LIMIT.as_secs()
                ));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn step(note: &Value) -> &str {
    note["step"].as_str().unwrap_or_default()
}

fn at(note: &Value) -> u64 {
    note["at_ms"].as_u64().unwrap_or(0)
}

/// When the screens received the result a playtests note is about. The note itself may be written
/// seconds later, after looking at a failure; a result that arrived before a change is not its result.
fn arrived(note: &Value) -> u64 {
    note["arrived_ms"].as_u64().unwrap_or(0)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_millis() as u64).unwrap_or(0)
}

/// Each playtest's name with the state its run ended in, from a list of `{name, ok, state_hash}`.
fn hashes(playtests: &Value) -> Result<BTreeMap<String, String>, String> {
    let list = playtests.as_array().ok_or_else(|| format!("accept: no list of playtests: {playtests}"))?;
    let mut found = BTreeMap::new();
    for playtest in list {
        let name = playtest["name"].as_str().unwrap_or_default().to_string();
        if playtest["ok"] != json!(true) {
            return Err(format!("accept: the playtest `{name}` did not pass"));
        }
        found.insert(name, playtest["state_hash"].as_str().unwrap_or_default().to_string());
    }
    Ok(found)
}

/// What the engine's own test command prints for the project, run on a copy of its own.
fn engine_hashes(engine: &Path, project: &Path) -> Result<BTreeMap<String, String>, String> {
    let output = Command::new(engine)
        .args(["test", ".", "--json"])
        .current_dir(project)
        .output()
        .map_err(|error| format!("accept: could not start the engine: {error}"))?;
    let answer: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("accept: the engine's test command did not print JSON: {error}"))?;
    hashes(&answer["tests"])
}

fn wait_for_exit(child: &mut Child, limit: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if let Ok(Some(_)) = child.try_wait() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Does anything answer at this local address?
fn answers(address: &str) -> bool {
    let host = address.trim_start_matches("http://").split(['/', '?']).next().unwrap_or_default();
    host.parse()
        .is_ok_and(|socket| std::net::TcpStream::connect_timeout(&socket, Duration::from_millis(500)).is_ok())
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("accept: {}: {error}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("accept: {}: {error}", path.display()))
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|error| format!("accept: {}: {error}", to.display()))?;
    let entries = std::fs::read_dir(from).map_err(|error| format!("accept: {}: {error}", from.display()))?;
    for entry in entries.flatten() {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            copy_folder(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)
                .map_err(|error| format!("accept: {}: {error}", source.display()))?;
        }
    }
    Ok(())
}

/// Every file under a folder with a hash of what is in it.
fn snapshot(folder: &Path) -> Result<BTreeMap<String, u64>, String> {
    fn gather(root: &Path, folder: &Path, into: &mut BTreeMap<String, u64>) -> Result<(), String> {
        let entries =
            std::fs::read_dir(folder).map_err(|error| format!("accept: {}: {error}", folder.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                gather(root, &path, into)?;
            } else {
                let bytes =
                    std::fs::read(&path).map_err(|error| format!("accept: {}: {error}", path.display()))?;
                // FNV-1a, 64 bits: enough to see that a file changed.
                let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                    (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
                });
                let relative = path.strip_prefix(root).unwrap_or(&path);
                let name: Vec<String> = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();
                into.insert(name.join("/"), hash);
            }
        }
        Ok(())
    }
    let mut files = BTreeMap::new();
    gather(folder, folder, &mut files)?;
    Ok(files)
}

/// The files that were added, removed or changed between two snapshots.
fn changes(before: &BTreeMap<String, u64>, after: &BTreeMap<String, u64>) -> Vec<String> {
    let mut changed: Vec<String> = after
        .iter()
        .filter(|(path, hash)| before.get(*path) != Some(hash))
        .map(|(path, _)| path.clone())
        .collect();
    changed.extend(before.keys().filter(|path| !after.contains_key(*path)).cloned());
    changed.sort();
    changed.dedup();
    changed
}
