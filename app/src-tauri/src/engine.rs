//! The commands of the Engine screen and the report screen, and the studio's watch on releases.
//! Each has the name `app/ui/src/backend/tauri.ts` uses.
//!
//! The one thing here that leaves the machine is the engine's new-issue page, opened in the
//! producer's browser by `send_report`, after the producer pressed Send on the exact text. The watch
//! asks a source of releases that is not on this machine only once the person turned that on.

use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use studio_core::engine_page::{self, EnginePage};
use studio_core::model::{Answer, Failure, FailureKind};
use studio_core::newer::fetch::LocalHttp;
use studio_core::newer::moving::{self, MoveOutcome, MoveRequest};
use studio_core::newer::snapshot::StudioSnapshots;
use studio_core::newer::{Watch, When};
use studio_core::project::OpenProject;
use studio_core::reports::{Browser, ReportDraft, Sent};
use studio_core::way::Way;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::Shell;

fn asked<T>(shell: &Shell, ask: impl FnOnce(&OpenProject) -> Answer<T>) -> Answer<T> {
    match shell.project() {
        Some(project) => ask(&project),
        None => Answer::failed(FailureKind::BadRequest, "No project is open."),
    }
}

/// What the Engine screen shows for the open project.
#[tauri::command(async)]
pub fn engine_page(shell: State<'_, Shell>) -> Answer<EnginePage> {
    asked(&shell, |project| engine_page::page(project, &shell.reports, &shell.newer))
}

/// A report waiting for the producer, with the rules judged now.
#[tauri::command(async)]
pub fn report_draft(shell: State<'_, Shell>, id: String) -> Answer<ReportDraft> {
    shell.reports.get(&id)
}

/// Send a report on the producer's Send. `shown` is the text the screen showed.
#[tauri::command(async)]
pub fn send_report(shell: State<'_, Shell>, id: String, shown: String) -> Answer<Sent> {
    asked(&shell, |project| {
        let browser = Browser { open: open_in_browser };
        shell.reports.send(&id, &shown, project.way().as_ref(), &browser)
    })
}

/// The producer declined a report: its workaround stays, and the studio does not ask again.
#[tauri::command(async)]
pub fn decline_report(shell: State<'_, Shell>, id: String) -> Answer<()> {
    shell.reports.decline(&id)
}

/// Write the report of a limit an agent recorded through the bridge, once its small project is made.
#[tauri::command(async)]
pub fn draft_from_limit(shell: State<'_, Shell>, id: String) -> Answer<ReportDraft> {
    asked(&shell, |project| shell.reports.draft_from_limit(project, &id))
}

/// Close a workaround whose lines are gone, on the producer's click: the check and its proof first.
#[tauri::command(async)]
pub fn close_workaround(shell: State<'_, Shell>, id: String) -> Answer<String> {
    asked(&shell, |project| engine_page::close_workaround(project, &id))
}

/// Turn asking for the engines' releases over the network on or off, on the person's click. It is
/// kept in the settings; turned on, the studio asks at once, then once an hour.
#[tauri::command(async)]
pub fn set_releases_over_network(shell: State<'_, Shell>, on: bool) -> Answer<()> {
    let saved = shell.files.settings().and_then(|mut settings| {
        settings.releases_over_network = on;
        shell.files.save_settings(&settings)
    });
    if let Err(error) = saved {
        return Answer::Failed { error };
    }
    shell.newer.allow_network(on);
    if on {
        shell.newer.tick(When::Start, Instant::now(), SystemTime::now(), &shell.ways, &LocalHttp);
    }
    Answer::ok(())
}

/// The issue a report the producer opened became, by its address.
#[tauri::command(async)]
pub fn record_issue(shell: State<'_, Shell>, fingerprint: String, address: String) -> Answer<String> {
    asked(&shell, |project| {
        shell.reports.record_issue(project.root(), project.way().as_ref(), &fingerprint, &address)
    })
}

/// Move the open project to the newer engine the watch knows of, on the producer's yes: they choose
/// the new engine's program (an engine is a local build until it has releases), and the six steps
/// run. On success the studio runs the new program from then on. None when they cancel the dialog.
#[tauri::command(async)]
pub fn move_engine(app: AppHandle, shell: State<'_, Shell>) -> Option<Answer<MoveOutcome>> {
    let Some(project) = shell.project() else {
        return Some(Answer::failed(FailureKind::BadRequest, "No project is open."));
    };
    let way = project.way().clone();
    let Some(notes) = shell.newer.state(way.as_ref()).latest else {
        return Some(Answer::failed(FailureKind::BadRequest, "No newer release is known."));
    };
    let program = app
        .dialog()
        .file()
        .set_title(format!(
            "Choose the program of engine {}. The studio checks its version before it moves anything, and after \
             the move runs it for every project built with {}.",
            notes.version,
            way.info().name
        ))
        .blocking_pick_file()?;
    let program = program.into_path().ok()?;
    let Some(new) = way.pinned(&program) else {
        return Some(Answer::unanswered("This way to build cannot run two engines side by side."));
    };
    // The game of Live view runs on the old engine; it stops for the move.
    project.stop_live();
    // The studio's own snapshots save the state: the move is a request in Changes, named in words.
    let saves = StudioSnapshots::new(&project);
    // Nothing offers a replacement for a workaround yet: the agent will. Each one stays, and says so.
    let replace = |_: &studio_core::workarounds::Workaround, _: &studio_core::workarounds::Place| None;
    let outcome = moving::run(&MoveRequest {
        project: project.root(),
        old: way.as_ref(),
        new: new.as_ref(),
        notes: &notes,
        snapshots: &saves,
        replace: &replace,
        // No run of the playtests, a snapshot's or an agent's, overlaps the move.
        running: Some(project.playtests_lock()),
    });
    if outcome.ok
        && let Ok(mut settings) = shell.files.settings()
    {
        settings.engines.insert(way.info().id, program);
        if shell.files.save_settings(&settings).is_ok() {
            settings.apply(&shell.ways);
        }
    }
    // The move's request ends, so that Changes groups what it changed under it.
    let _ = saves.end();
    Some(Answer::ok(outcome))
}

/// Ask for the engines' releases at start and once an hour, on a thread of its own. A way that
/// names no source of releases is never asked, so today this asks nothing; a source that is not on
/// this machine is asked only once the person turned on asking over the network.
pub fn watch(ways: Vec<Arc<dyn Way>>, watch: Arc<Watch>) {
    std::thread::spawn(move || {
        let mut when = When::Start;
        loop {
            watch.tick(when, Instant::now(), SystemTime::now(), &ways, &LocalHttp);
            when = When::Tick;
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

/// Open an https address in the producer's browser, with the system's own program.
fn open_in_browser(address: &str) -> Result<(), Failure> {
    open_address(address, "Open the engine's issues page by hand; the text is on the screen to copy.")
}

/// Open an https address in the person's browser, with the system's own opener. `hint` says what
/// to do by hand when it cannot be opened.
pub(crate) fn open_address(address: &str, hint: &str) -> Result<(), Failure> {
    if !address.starts_with("https://") {
        return Err(Failure {
            kind: FailureKind::BadRequest,
            message: "Only an https address is opened in the browser.".into(),
            hint: None,
        });
    }
    let mut line = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut line = Command::new("rundll32");
        line.arg("url.dll,FileProtocolHandler");
        line
    } else {
        Command::new("xdg-open")
    };
    line.arg(address).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let failed = |error: String| Failure {
        kind: FailureKind::Io,
        message: format!("The browser could not be opened: {error}."),
        hint: Some(hint.into()),
    };
    let status = line.status().map_err(|error| failed(error.to_string()))?;
    if status.success() { Ok(()) } else { Err(failed(format!("the system's opener ended with {status}"))) }
}
