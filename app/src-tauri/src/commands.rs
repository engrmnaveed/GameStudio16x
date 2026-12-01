//! The commands the screens call. Each has the name `app/ui/src/backend/tauri.ts` uses.
//!
//! Every command that may start a program or read a file is `async`, so it
//! runs off the window's thread and the window never waits for it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_core::files::key_of;
use studio_core::model::{
    Answer, Changes, EngineInfo, Explanation, Failure, FailureKind, FileSides, FileText, ImageRef,
    ImageStore, KnownProject, LiveRequest, LiveView, Moment, Outcome, Pick, Picture, Playtests, Problems,
    Project, Studio, World,
};
use studio_core::project::OpenProject;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

use crate::Shell;

/// The event that tells the screens the project's files changed and were checked again.
const PROJECT_CHANGED: &str = "project-changed";

fn no_project<T>() -> Answer<T> {
    Answer::failed(FailureKind::BadRequest, "No project is open.")
}

fn failed<T>(error: Failure) -> Answer<T> {
    Answer::Failed { error }
}

/// Ask the open project, or say that none is open.
fn asked<T>(shell: &Shell, ask: impl FnOnce(&OpenProject) -> Answer<T>) -> Answer<T> {
    match shell.project() {
        Some(project) => ask(&project),
        None => no_project(),
    }
}

/// What the studio is, and the engine found for each way to build.
#[tauri::command(async)]
pub fn studio(shell: State<'_, Shell>) -> Studio {
    studio_core::studio::describe(&shell.ways)
}

/// The projects opened before, newest first.
#[tauri::command(async)]
pub fn known_projects(shell: State<'_, Shell>) -> Vec<KnownProject> {
    shell.files.known_projects(&shell.ways).unwrap_or_default()
}

/// Ask the person for a folder. The screens get a key for it, never the path.
#[tauri::command(async)]
pub fn choose_folder(app: AppHandle, shell: State<'_, Shell>) -> Option<String> {
    let folder = app.dialog().file().blocking_pick_folder()?.into_path().ok()?;
    let key = key_of(&folder);
    shell.chosen.lock().ok()?.insert(key.clone(), folder);
    Some(key)
}

/// Ask the person for the engine's program of a way to build, keep it, and say what it is.
#[tauri::command(async)]
pub fn choose_engine(app: AppHandle, shell: State<'_, Shell>, way: String) -> Option<Answer<EngineInfo>> {
    let program = app.dialog().file().blocking_pick_file()?.into_path().ok()?;
    let found = shell.ways.iter().find(|candidate| candidate.info().id == way)?;
    let mut settings = match shell.files.settings() {
        Ok(settings) => settings,
        Err(error) => return Some(failed(error)),
    };
    settings.engines.insert(way, program);
    if let Err(error) = shell.files.save_settings(&settings) {
        return Some(failed(error));
    }
    settings.apply(&shell.ways);
    Some(found.engine())
}

/// The folder a key stands for: one the person just chose, or one opened before.
fn folder_of(shell: &Shell, key: &str) -> Result<PathBuf, Failure> {
    if let Some(folder) = shell.chosen.lock().ok().and_then(|chosen| chosen.get(key).cloned()) {
        return Ok(folder);
    }
    shell.files.folder_of(key)?.ok_or_else(|| Failure {
        kind: FailureKind::BadRequest,
        message: "The studio does not know this project any more.".into(),
        hint: Some("Open its folder again.".into()),
    })
}

/// Open the project in a folder: remember it, watch it, and make it the open one.
fn open(app: &AppHandle, shell: &Shell, folder: &Path) -> Answer<Project> {
    // The project before is closed first, so that two games never run at once.
    shell.close();
    let project = match OpenProject::open(folder, &shell.ways, &shell.cache) {
        Ok(project) => Arc::new(project),
        Err(error) => return failed(error),
    };
    // Home's list is a convenience: a project opens even if the list cannot be written.
    let _ = shell.files.remember(project.root());
    let window = app.clone();
    let watching = project.watch(move |change| {
        let _ = window.emit(PROJECT_CHANGED, change);
    });
    crate::bridge::start(app, &project);
    let summary = project.project();
    // The first time a project is opened, its accepted state is taken from the folder as it is.
    // It runs the playtests, so it runs beside the window, not before the project shows.
    let first = project.clone();
    let _ = std::thread::Builder::new().name("gs16x-accepted".into()).spawn(move || {
        let _ = first.ensure_accepted();
    });
    if let Ok(mut open) = shell.open.lock() {
        *open = Some(project);
    }
    match (summary, watching) {
        // A project that cannot be watched is open all the same; the screens must know why
        // nothing will update by itself.
        (Answer::Ok { .. }, Answer::Failed { error }) => failed(error),
        (summary, _) => summary,
    }
}

#[tauri::command(async)]
pub fn open_project(app: AppHandle, shell: State<'_, Shell>, key: String) -> Answer<Project> {
    match folder_of(&shell, &key) {
        Ok(folder) => open(&app, &shell, &folder),
        Err(error) => failed(error),
    }
}

/// Start a new project in a new folder `name` inside the chosen folder, and open it.
#[tauri::command(async)]
pub fn new_project(app: AppHandle, shell: State<'_, Shell>, parent: String, name: String) -> Answer<Project> {
    let parent = match folder_of(&shell, &parent) {
        Ok(parent) => parent,
        Err(error) => return failed(error),
    };
    let name = name.trim();
    let plain = !name.is_empty()
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    if !plain {
        return Answer::failed(
            FailureKind::BadRequest,
            "A project's name is letters, digits, spaces, hyphens and underscores.",
        );
    }
    // One way to build exists, so a new project is one of its. A choice arrives with templates.
    let Some(way) = shell.ways.first() else {
        return Answer::unanswered("The studio knows no way to build a game.");
    };
    let folder = parent.join(name);
    match way.new_project(&folder, Some(name)) {
        Answer::Ok { .. } => {
            // A new project is one of the times the studio asks for a newer engine.
            let now = (std::time::Instant::now(), std::time::SystemTime::now());
            shell.newer.tick(
                studio_core::newer::When::NewProject,
                now.0,
                now.1,
                &shell.ways,
                &studio_core::newer::fetch::LocalHttp,
            );
            open(&app, &shell, &folder)
        }
        Answer::Unanswered { reason } => Answer::Unanswered { reason },
        Answer::Failed { error } => failed(error),
    }
}

#[tauri::command(async)]
pub fn close_project(shell: State<'_, Shell>) {
    shell.close();
}

#[tauri::command(async)]
pub fn problems(shell: State<'_, Shell>) -> Answer<Problems> {
    asked(&shell, |project| project.problems())
}

#[tauri::command(async)]
pub fn explain(shell: State<'_, Shell>, topic: String) -> Answer<Explanation> {
    asked(&shell, |project| project.explain(&topic))
}

#[tauri::command(async)]
pub fn playtests(shell: State<'_, Shell>, only: Option<String>) -> Answer<Playtests> {
    asked(&shell, |project| project.playtests(only.as_deref()))
}

#[tauri::command(async)]
pub fn world(shell: State<'_, Shell>, moment: Moment) -> Answer<World> {
    asked(&shell, |project| project.world(&moment))
}

#[tauri::command(async)]
pub fn picture(shell: State<'_, Shell>, moment: Moment) -> Answer<Picture> {
    asked(&shell, |project| project.picture(&moment))
}

#[tauri::command(async)]
pub fn live(shell: State<'_, Shell>, ask: LiveRequest) -> Answer<LiveView> {
    asked(&shell, |project| project.live(&ask))
}

#[tauri::command(async)]
pub fn read_file(shell: State<'_, Shell>, path: String) -> Answer<FileText> {
    asked(&shell, |project| project.file(&path))
}

/// What changed since the producer last accepted, grouped by request.
#[tauri::command(async)]
pub fn changes(shell: State<'_, Shell>) -> Answer<Changes> {
    asked(&shell, |project| project.changes())
}

/// One changed file, as accepted and now.
#[tauri::command(async)]
pub fn file_sides(shell: State<'_, Shell>, path: String) -> Answer<FileSides> {
    asked(&shell, |project| project.file_sides(&path))
}

/// Accept these files as they are now.
#[tauri::command(async)]
pub fn accept(shell: State<'_, Shell>, picks: Vec<Pick>) -> Answer<Outcome> {
    asked(&shell, |project| project.accept(&picks))
}

/// Put these files back as they were accepted. Only ever called from the producer's click.
#[tauri::command(async)]
pub fn reject(shell: State<'_, Shell>, picks: Vec<Pick>) -> Answer<Outcome> {
    asked(&shell, |project| project.reject(&picks))
}

/// The bytes of a picture, as they are. The core checks that the path stays where it belongs.
#[tauri::command(async)]
pub fn image(
    shell: State<'_, Shell>,
    store: ImageStore,
    path: String,
) -> Result<tauri::ipc::Response, String> {
    match asked(&shell, |project| project.image(&ImageRef { store, path })) {
        Answer::Ok { value } => Ok(tauri::ipc::Response::new(value)),
        Answer::Unanswered { reason } => Err(reason),
        Answer::Failed { error } => Err(error.message),
    }
}
