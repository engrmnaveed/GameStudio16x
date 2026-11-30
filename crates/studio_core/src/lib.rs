//! GameStudio16x's own model and logic.
//!
//! The studio is where a person sees a game run, steers a coding agent and
//! reviews what changed. This crate holds what the studio knows and does that
//! does not depend on a window or on an engine: the answers the screens show
//! (`model`), the questions asked of a way to build (`way`), and the areas of
//! the layout (`areas`).
//!
//! It names no engine. Everything that knows one is in the `ways` crate.

pub mod areas;
pub mod model;
pub mod way;

/// The name people know the studio by.
pub const NAME: &str = "GameStudio16x";
/// The studio's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The one folder inside a project that is the studio's own.
pub const PROJECT_FOLDER: &str = ".gamestudio16x";
