//! The boundary of "ways to build".
//!
//! The rest of the studio asks this crate which ways to build a game exist and
//! which one a folder belongs to, and then talks to a `studio_core::way::Way`.
//! Everything that knows a particular engine is in a module of its own here,
//! and nothing outside that module names the engine.

use std::path::Path;
use std::sync::Arc;

use studio_core::way::Way;

mod rwgpuengine;

/// Every way to build this studio knows.
pub fn all() -> Vec<Arc<dyn Way>> {
    vec![rwgpuengine::way()]
}

/// rwgpuengine with a test repository and a source of releases, for the dry run of the channel for
/// reports and for the recorded answers. The app never uses it: the engine has no releases yet.
pub fn with_test_sources(repository: Option<&str>, releases: Option<&str>) -> Option<Arc<dyn Way>> {
    rwgpuengine::with_test_sources(repository, releases)
}

/// The way to build that this folder is a project of, if any.
pub fn of(folder: &Path) -> Option<Arc<dyn Way>> {
    all().into_iter().find(|way| way.is_project(folder))
}
