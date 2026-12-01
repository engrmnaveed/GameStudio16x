//! GameStudio16x's desktop shell: the window, and the commands its screens call.
//!
//! The shell owns nothing about a game. Each command asks the core
//! (`studio_core`) and hands its answer to the screens as JSON.

// On Windows, a release build opens no console window beside the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use studio_core::model::{Studio, WayStatus};

/// What the studio is, and the engine found for each way to build.
#[tauri::command]
fn studio() -> Studio {
    let ways = ways::all().iter().map(|way| WayStatus { way: way.info(), engine: way.engine() }).collect();
    Studio { name: studio_core::NAME.into(), version: studio_core::VERSION.into(), ways }
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![studio])
        .run(tauri::generate_context!())
        .expect("the window could not be opened");
}
