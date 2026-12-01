//! The acceptance run: the app opens a project by itself and writes down what it showed.
//!
//! `cargo xtask accept` starts the built app with two variables in its
//! environment: the project to open and the file to write. The screens then
//! walk through themselves and send a note for each thing they showed; each
//! note becomes one line of JSON in the file, stamped with the time it
//! arrived. The run ends when a file named like the report with `.stop` added
//! appears: the app then quits the way a person quits it.
//!
//! The run of 0.2 adds a third variable, the agent's program (the made-up agent
//! of `crates/agents`, copied as `claude`), given to the Claude Code adapter
//! for this run only; and a cue: when a file named like the report with `.cue`
//! added appears, the screens are told its one word and walk that part.
//!
//! Without the two variables none of this happens, and the commands answer
//! "no". The agent's variable counts only in such a run.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{Map, Value};
use studio_core::files::key_of;
use tauri::{AppHandle, State};

use crate::Shell;

/// The project the run opens.
const PROJECT: &str = "GS16X_ACCEPT_PROJECT";
/// The file the notes go to.
const REPORT: &str = "GS16X_ACCEPT_REPORT";
/// The agent's program for the run of 0.2, given to the Claude Code adapter.
const AGENT: &str = "GS16X_ACCEPT_AGENT";

pub struct Acceptance {
    run: Option<(PathBuf, PathBuf)>,
    /// The agent's program, in a run only.
    agent: Option<PathBuf>,
    /// One writer at a time, so that two notes never share a line.
    writing: Mutex<()>,
}

/// What the screens are told when this is an acceptance run.
#[derive(Serialize)]
pub struct Run {
    /// The key to open the project with, as `choose_folder` would give.
    key: String,
    /// The run gave an agent's program.
    agent: bool,
}

impl Acceptance {
    pub fn from_environment() -> Acceptance {
        let path = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        let run = path(PROJECT).zip(path(REPORT));
        let agent = run.as_ref().and(path(AGENT));
        Acceptance { run, agent, writing: Mutex::new(()) }
    }

    /// The run tests the app as it ships, with its screens inside the program. A development
    /// build shows them from the address of a development server instead, which the run does not
    /// start: its window would stay empty and say nothing. So such a run is refused, with the
    /// reason as the report's one line. Gives that reason, or nothing when the run may go on.
    pub fn refuse_development_build(&self, address: Option<&str>) -> Option<String> {
        let (_, report) = self.run.as_ref()?;
        if !tauri::is_dev() {
            return None;
        }
        let reason = format!(
            "this is a development build: it shows its screens from {} and not from inside the program. \
             Build the screens (`npm --prefix app/ui run build`), then the app with them inside \
             (`cargo build --release -p gamestudio16x --features tauri/custom-protocol`).",
            address.unwrap_or("a development server")
        );
        let line = serde_json::json!({ "at_ms": now_ms() as u64, "step": "refused", "reason": reason });
        let _ = std::fs::write(report, format!("{line}\n"));
        Some(reason)
    }
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_millis()).unwrap_or(0)
}

/// Is this an acceptance run? If so, the key of the project to open.
#[tauri::command(async)]
pub fn acceptance(
    app: AppHandle,
    shell: State<'_, Shell>,
    agents: State<'_, crate::agent::Agents>,
    acceptance: State<'_, Acceptance>,
) -> Option<Run> {
    let (project, report) = acceptance.run.clone()?;
    let key = key_of(&project);
    shell.chosen.lock().ok()?.insert(key.clone(), project);
    // The run's agent stands in for Claude Code, whose stream it speaks.
    if let Some(program) = &acceptance.agent {
        for adapter in agents.adapters.iter().filter(|adapter| adapter.id() == "claude-code") {
            adapter.use_program(Some(program));
        }
    }

    // The run ends when the stop file appears.
    let mut stop = report.into_os_string();
    stop.push(".stop");
    let stop = PathBuf::from(stop);
    std::thread::spawn(move || {
        while !stop.exists() {
            std::thread::sleep(Duration::from_millis(50));
        }
        app.exit(0);
    });
    Some(Run { key, agent: acceptance.agent.is_some() })
}

/// Wait on the shell's side, at most 5 s. The screens' own timers can be slowed or stopped while
/// the window cannot be seen (a locked screen, another window over it), and a run must not stall
/// on them: the walk's waits come here.
#[tauri::command(async)]
pub fn acceptance_pause(acceptance: State<'_, Acceptance>, ms: u64) {
    if acceptance.run.is_some() {
        std::thread::sleep(Duration::from_millis(ms.min(5000)));
    }
}

/// The part the run asks the screens to walk next, once its cue file has appeared: one word.
#[tauri::command(async)]
pub fn acceptance_cue(acceptance: State<'_, Acceptance>) -> Option<String> {
    let (_, report) = acceptance.run.as_ref()?;
    let mut cue = report.clone().into_os_string();
    cue.push(".cue");
    let word = std::fs::read_to_string(PathBuf::from(cue)).ok()?;
    Some(word.trim().to_owned()).filter(|word| !word.is_empty())
}

/// Write down one thing the screens showed.
#[tauri::command(async)]
pub fn acceptance_note(acceptance: State<'_, Acceptance>, note: Map<String, Value>) {
    let Some((_, report)) = &acceptance.run else { return };
    let mut line = Map::new();
    line.insert("at_ms".into(), Value::from(now_ms() as u64));
    line.extend(note);
    let Ok(_writing) = acceptance.writing.lock() else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(report) {
        let _ = writeln!(file, "{}", Value::Object(line));
    }
}

/// The screens have nothing more to show: quit.
#[tauri::command(async)]
pub fn acceptance_done(app: AppHandle, acceptance: State<'_, Acceptance>) {
    if acceptance.run.is_some() {
        app.exit(0);
    }
}
