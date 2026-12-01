//! About the studio: the version and the commit it was built from, the third-party notices the
//! app carries, and the few pages of the studio's own that it opens in the person's browser.
//!
//! The screens never pass an address: they name a page, and only the pages named here are opened.

use serde::Serialize;
use studio_core::model::{Answer, FailureKind};
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};

/// Where the studio's own pages are. The studio's, not an engine's.
const REPOSITORY: &str = "https://github.com/engrmnaveed/GameStudio16x";

/// The notices of what the app ships, as the bundle carries them (`tauri.conf.json`).
const NOTICES: &str = "resources/THIRD-PARTY-NOTICES.txt";

#[derive(Debug, Serialize)]
pub struct About {
    /// The studio's version.
    pub version: String,
    /// The commit the app was built from, short, when the build knew it.
    pub commit: Option<String>,
}

#[tauri::command]
pub fn about() -> About {
    About { version: studio_core::VERSION.into(), commit: option_env!("GS16X_COMMIT").map(Into::into) }
}

/// The text of the third-party notices, or why it is not there.
#[tauri::command(async)]
pub fn notices(app: AppHandle) -> Answer<String> {
    let Ok(path) = app.path().resolve(NOTICES, BaseDirectory::Resource) else {
        return Answer::unanswered("This build does not say where its notices are.");
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => Answer::ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Answer::unanswered("The third-party notices are not in this build yet.")
        }
        Err(error) => Answer::failed(FailureKind::Io, format!("The notices could not be read: {error}.")),
    }
}

/// The address of a page of the studio's own, by its name.
fn page(name: &str) -> Option<String> {
    match name {
        "guide" => Some(format!("{REPOSITORY}/blob/main/docs/guide/README.md")),
        "quick_start" => Some(format!("{REPOSITORY}/blob/main/docs/guide/quick-start.md")),
        "releases" => Some(format!("{REPOSITORY}/releases")),
        _ => None,
    }
}

/// Open a page of the studio's own in the person's browser: the guide, its quick start, or the
/// page of releases, where each release's engine is a download of its own.
#[tauri::command(async)]
pub fn open_page(name: String) -> Answer<()> {
    let Some(address) = page(&name) else {
        return Answer::failed(FailureKind::BadRequest, format!("The studio has no page called {name}."));
    };
    match crate::engine::open_address(&address, &format!("Open {address} in your browser by hand.")) {
        Ok(()) => Answer::ok(()),
        Err(error) => Answer::Failed { error },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_studios_own_pages_are_opened() {
        for name in ["guide", "quick_start", "releases"] {
            assert!(page(name).is_some_and(|address| address.starts_with(REPOSITORY)), "{name}");
        }
        assert_eq!(page("https://example.com"), None);
        assert!(matches!(open_page("https://example.com".into()), Answer::Failed { .. }));
    }
}
