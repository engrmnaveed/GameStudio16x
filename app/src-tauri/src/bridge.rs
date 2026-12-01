//! The bridge in the shell: the tool server an agent connects to.
//!
//! The open project owns its bridge (`studio_core::bridge`): it starts here when a project
//! opens, and stops with the project, however it closes. The screens tell the shell what the
//! producer is looking at, and hear of every tool call an agent makes. The same program,
//! started as `gamestudio16x --bridge PROJECT`, is the pass-through for an agent that speaks
//! only standard input and output, and opens no window.

use std::path::Path;
use std::sync::Mutex;

use studio_core::bridge::records::{BridgeCall, LookingAt};
use studio_core::bridge::relay;
use studio_core::model::{Answer, Failure, FailureKind};
use studio_core::project::OpenProject;
use tauri::{AppHandle, Emitter, State};

use crate::Shell;

/// The event that tells the screens an agent called a tool.
const BRIDGE_CALL: &str = "bridge-call";

/// Why the bridge of the open project did not start, if it did not.
static NOT_STARTED: Mutex<Option<Failure>> = Mutex::new(None);

/// Start the bridge of a project that has just opened. The project opens all the same if it
/// cannot start; the screens learn why from `bridge_calls`.
pub fn start(app: &AppHandle, project: &OpenProject) {
    let window = app.clone();
    let started = project.start_bridge(move |call| {
        let _ = window.emit(BRIDGE_CALL, call);
    });
    let why_not = match started {
        Answer::Ok { .. } => None,
        Answer::Unanswered { reason } => Some(Failure { kind: FailureKind::Io, message: reason, hint: None }),
        Answer::Failed { error } => Some(error),
    };
    if let Ok(mut kept) = NOT_STARTED.lock() {
        *kept = why_not;
    }
}

/// The screens say what the producer is looking at.
#[tauri::command(async)]
pub fn looking_at(shell: State<'_, Shell>, look: LookingAt) {
    if let Some(project) = shell.project() {
        project.look(look);
    }
}

/// The tool calls agents made since the open project's bridge started, oldest first.
#[tauri::command(async)]
pub fn bridge_calls(shell: State<'_, Shell>) -> Answer<Vec<BridgeCall>> {
    let Some(project) = shell.project() else {
        return Answer::failed(FailureKind::BadRequest, "No project is open.");
    };
    if project.bridge_file().is_some() {
        return Answer::ok(project.bridge_calls());
    }
    let why_not = NOT_STARTED.lock().ok().and_then(|kept| kept.clone());
    Answer::Failed {
        error: why_not.unwrap_or(Failure {
            kind: FailureKind::Io,
            message: "The bridge is not running for this project.".into(),
            hint: Some("Close the project and open it again.".into()),
        }),
    }
}

/// `gamestudio16x --bridge PROJECT`: pass messages between an agent and the studio that has
/// the project open, and return the exit code. None when the program was started otherwise.
pub fn pass_through() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "--bridge" {
        return None;
    }
    let Some(project) = args.next() else {
        eprintln!("Name the project's folder: gamestudio16x --bridge PROJECT");
        return Some(2);
    };
    let input = std::io::stdin().lock();
    Some(relay::relay(Path::new(&project), input, std::io::stdout().lock(), std::io::stderr().lock()))
}
