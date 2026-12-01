//! GameStudio16x's own model and logic.
//!
//! The studio is where a person sees a game run, steers a coding agent and
//! reviews what changed. This crate holds what the studio knows and does that
//! does not depend on a window or on an engine: the answers the screens show
//! (`model`), the questions asked of a way to build (`way`), the areas of the
//! layout (`areas`), an open project and what the screens ask of it
//! (`project`, with `paths` checking every path a screen sends and `watch`
//! turning changed files into fresh problems), the studio's own files
//! (`files`), its snapshots of a project and what changed since the producer
//! accepted it (`snapshots`, with `diff` marking the changed lines of a text),
//! what the studio is (`studio`), the bridge an agent connects to (`bridge`),
//! with the tools a way offers it (`tools`), and the conversation with an
//! agent the studio started in a project (`agent`, on the adapters of the
//! `agents` crate).
//!
//! It has no window and no async runtime. The shell calls it from background
//! threads and passes in the ways to build it knows.
//!
//! It names no engine. Everything that knows one is in the `ways` crate.

pub mod agent;
pub mod areas;
pub mod bridge;
pub mod channel;
pub mod diff;
pub mod engine_page;
pub mod files;
pub mod login_path;
pub mod model;
pub mod newer;
pub mod paths;
pub mod project;
pub mod reports;
pub mod snapshots;
pub mod studio;
pub mod tools;
pub mod watch;
pub mod way;
pub mod workarounds;

mod toml_file;

#[cfg(test)]
mod joins_tests;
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
