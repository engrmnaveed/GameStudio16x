//! GameStudio16x's own model and logic.
//!
//! The studio is where a person sees a game run, steers a coding agent and
//! reviews what changed. This crate holds what the studio knows and does that
//! does not depend on a window or on an engine: the answers the screens show
//! (`model`), the questions asked of a way to build (`way`), the areas of the
//! layout (`areas`), an open project and what the screens ask of it
//! (`project`, with `paths` checking every path a screen sends and `watch`
//! turning changed files into fresh problems), the studio's own files
//! (`files`) and what the studio is (`studio`).
//!
//! It has no window and no async runtime. The shell calls it from background
//! threads and passes in the ways to build it knows.
//!
//! It names no engine. Everything that knows one is in the `ways` crate.

pub mod areas;
pub mod channel;
pub mod engine_page;
pub mod files;
pub mod model;
pub mod newer;
pub mod paths;
pub mod project;
pub mod reports;
pub mod studio;
pub mod watch;
pub mod way;
pub mod workarounds;

mod toml_file;

#[cfg(test)]
mod test_channel;
#[cfg(test)]
mod testing;

/// The name people know the studio by.
pub const NAME: &str = "GameStudio16x";
/// The studio's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The one folder inside a project that is the studio's own.
pub const PROJECT_FOLDER: &str = ".gamestudio16x";
