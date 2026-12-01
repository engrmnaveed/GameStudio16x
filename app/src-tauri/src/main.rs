//! GameStudio16x's desktop shell: the window, and the commands its screens call.
//!
//! The shell owns nothing about a game. Each command asks the core
//! (`studio_core`) and hands its answer to the screens as JSON. What the shell
//! adds is what only a desktop app has: the window, the dialogs that ask for a
//! folder or a program, where the studio's own files live on this system, and
//! the event that tells the screens a file changed.

// On Windows, a release build opens no console window beside the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod accept;
mod agent;
mod bridge;
mod commands;
mod engine;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use studio_core::files::StudioFiles;
use studio_core::newer::Watch;
use studio_core::project::OpenProject;
use studio_core::reports::Desk;
use studio_core::way::Way;
use tauri::Manager;

/// What the shell keeps while the app runs.
pub struct Shell {
    /// Every way to build the studio knows.
    pub ways: Vec<Arc<dyn Way>>,
    /// The studio's own files: its settings and the projects opened before.
    pub files: StudioFiles,
    /// Where the studio keeps pictures it draws for itself. Outside every project.
    pub cache: PathBuf,
    /// The open project. Closing it stops its live view and its watcher.
    pub open: Mutex<Option<Arc<OpenProject>>>,
    /// Folders the person chose in a dialog, by the key the screens were given for them.
    pub chosen: Mutex<BTreeMap<String, PathBuf>>,
    /// Reports to the engine waiting for the producer, and what this installation did with each.
    pub reports: Desk,
    /// What the studio knows of the engines' releases.
    pub newer: Arc<Watch>,
}

impl Shell {
    fn new(config: &Path, cache: &Path) -> Shell {
        let ways = ways::all();
        let files = StudioFiles::new(config);
        let newer = Arc::new(Watch::new(config));
        // The engine the person chose for each way to build, if they chose one, and whether the
        // studio may ask for releases over the network: off unless they turned it on.
        if let Ok(settings) = files.settings() {
            settings.apply(&ways);
            newer.allow_network(settings.releases_over_network);
        }
        Shell {
            ways,
            files,
            cache: cache.to_path_buf(),
            open: Mutex::new(None),
            chosen: Mutex::new(BTreeMap::new()),
            reports: Desk::new(config),
            newer,
        }
    }

    /// The open project, if there is one.
    pub fn project(&self) -> Option<Arc<OpenProject>> {
        self.open.lock().ok().and_then(|open| open.clone())
    }

    /// Close the open project: its live view and its watcher stop.
    pub fn close(&self) {
        let closing = self.open.lock().ok().and_then(|mut open| open.take());
        drop(closing);
    }
}

/// Where the studio's own files live: the system's folders for the app, or, for a run that
/// must leave those alone (the acceptance run, a test), the folder `GS16X_HOME` names.
fn folders(app: &tauri::App) -> Result<(PathBuf, PathBuf), tauri::Error> {
    if let Some(home) = std::env::var_os("GS16X_HOME").filter(|home| !home.is_empty()) {
        let home = PathBuf::from(home);
        return Ok((home.join("config"), home.join("cache")));
    }
    Ok((app.path().app_config_dir()?, app.path().app_cache_dir()?))
}

fn main() {
    // Started by an agent as its tool server: pass messages on, and open no window.
    if let Some(code) = bridge::pass_through() {
        std::process::exit(code);
    }
    // The person's PATH, from their login shell, once and in the background: an app opened from the
    // Finder or a launcher does not get it, and the agents and the engine are looked for on it.
    studio_core::login_path::start();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let acceptance = accept::Acceptance::from_environment();
            let address = app.config().build.dev_url.as_ref().map(|url| url.to_string());
            if let Some(reason) = acceptance.refuse_development_build(address.as_deref()) {
                return Err(reason.into());
            }
            let (config, cache) = folders(app)?;
            let shell = Shell::new(&config, &cache);
            engine::watch(shell.ways.clone(), shell.newer.clone());
            app.manage(shell);
            app.manage(acceptance);
            app.manage(agent::Agents::new(&studio_core::files::StudioFiles::new(&config)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            about::about,
            about::notices,
            about::open_page,
            commands::studio,
            commands::known_projects,
            commands::choose_folder,
            commands::choose_engine,
            commands::open_project,
            commands::new_project,
            commands::close_project,
            commands::problems,
            commands::explain,
            commands::playtests,
            commands::world,
            commands::picture,
            commands::image,
            commands::live,
            commands::read_file,
            engine::engine_page,
            engine::report_draft,
            engine::send_report,
            engine::decline_report,
            engine::record_issue,
            engine::move_engine,
            engine::draft_from_limit,
            engine::close_workaround,
            engine::set_releases_over_network,
            bridge::looking_at,
            bridge::bridge_calls,
            commands::changes,
            commands::file_sides,
            commands::accept,
            commands::reject,
            agent::agents,
            agent::choose_agent,
            agent::conversation,
            agent::start_agent,
            agent::send_request,
            agent::answer_permission,
            agent::stop_agent,
            agent::resume_agent,
            accept::acceptance,
            accept::acceptance_note,
            accept::acceptance_cue,
            accept::acceptance_pause,
            accept::acceptance_done,
        ])
        .build(tauri::generate_context!())
        .expect("the window could not be opened");

    app.run(|app, event| {
        // However the app ends, the game of the live view must not be left running.
        if let tauri::RunEvent::Exit = event {
            app.state::<Shell>().close();
        }
    });
}
