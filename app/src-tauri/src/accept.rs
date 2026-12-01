//! The acceptance run: the app opens a project by itself and writes down what it showed.
//!
//! `cargo xtask accept` starts the built app with two variables in its
//! environment: the project to open and the file to write. The screens then
//! walk through themselves and send a note for each thing they showed; each
//! note becomes one line of JSON in the file, stamped with the time it
//! arrived. The run ends when a file named like the report with `.stop` added
//! appears: the app then quits the way a person quits it.
//!
//! Without the two variables none of this happens, and the three commands
//! answer "no".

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

pub struct Acceptance {
    run: Option<(PathBuf, PathBuf)>,
    /// One writer at a time, so that two notes never share a line.
    writing: Mutex<()>,
}

/// What the screens are told when this is an acceptance run.
#[derive(Serialize)]
pub struct Run {
    /// The key to open the project with, as `choose_folder` would give.
    key: String,
}

impl Acceptance {
    pub fn from_environment() -> Acceptance {
        let path = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        Acceptance { run: path(PROJECT).zip(path(REPORT)), writing: Mutex::new(()) }
    }
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_millis()).unwrap_or(0)
}

/// Is this an acceptance run? If so, the key of the project to open.
#[tauri::command(async)]
pub fn acceptance(app: AppHandle, shell: State<'_, Shell>, acceptance: State<'_, Acceptance>) -> Option<Run> {
    let (project, report) = acceptance.run.clone()?;
    let key = key_of(&project);
    shell.chosen.lock().ok()?.insert(key.clone(), project);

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
    Some(Run { key })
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
