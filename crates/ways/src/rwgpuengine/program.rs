//! Where the engine's program comes from. This is the one place that decides it.
//!
//! The order: the environment variable `GS16X_RWGPU`, then the program the
//! studio's settings name, then `rwgpu` on `PATH`. A place that is named and
//! holds no program is a failure, not a reason to try the next place: the
//! person chose it, so they are told it is wrong.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use studio_core::model::{Failure, FailureKind};

/// The environment variable that names the engine's program, for a local build.
pub const ENV: &str = "GS16X_RWGPU";

/// The program's file name, without the platform's suffix.
const NAME: &str = "rwgpu";

/// Where a program was found. Its words are for people and never hold a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Environment,
    Settings,
    SearchPath,
    /// Given for one task: the old or the new engine of a move.
    Pinned,
}

impl Source {
    pub fn words(self) -> &'static str {
        match self {
            Source::Environment => "a local build",
            Source::Settings => "chosen on Home",
            Source::SearchPath => "found on PATH",
            Source::Pinned => "chosen for this move",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    pub source: Source,
}

/// The engine's program on this machine, from the process's own environment.
pub fn find(settings: Option<&Path>) -> Result<Program, Failure> {
    // The person's `PATH` as their login shell gives it, not the short one of an app opened from the
    // Finder (`studio_core::login_path`); the studio's own when nothing was asked.
    find_in(std::env::var_os(ENV), settings, studio_core::login_path::path())
}

/// The same, with the environment given: the order, testable.
pub fn find_in(
    env: Option<OsString>,
    settings: Option<&Path>,
    search_path: Option<OsString>,
) -> Result<Program, Failure> {
    if let Some(value) = env.filter(|value| !value.is_empty()) {
        let path = PathBuf::from(value);
        return if path.is_file() {
            Ok(Program { path, source: Source::Environment })
        } else {
            Err(missing(
                format!("{ENV} names no program."),
                format!(
                    "Point {ENV} at the engine's program, or unset it to use the program chosen on Home or PATH."
                ),
            ))
        };
    }
    if let Some(path) = settings {
        return if path.is_file() {
            Ok(Program { path: path.to_path_buf(), source: Source::Settings })
        } else {
            Err(missing(
                "The engine's program chosen on Home is not there any more.".into(),
                "Choose the engine's program again on Home.".into(),
            ))
        };
    }
    if let Some(path) = search_path.as_deref().and_then(on_search_path) {
        return Ok(Program { path, source: Source::SearchPath });
    }
    Err(missing(
        "No engine is set up for rwgpuengine.".into(),
        "Choose the engine's program on Home, or put it on PATH.".into(),
    ))
}

/// A program given for one task. It must be there.
pub fn pinned(path: &Path) -> Result<Program, Failure> {
    if path.is_file() {
        Ok(Program { path: path.to_path_buf(), source: Source::Pinned })
    } else {
        Err(missing(
            "The engine's program given for this move is not there.".into(),
            "Choose the program of the new engine again.".into(),
        ))
    }
}

fn on_search_path(search_path: &OsStr) -> Option<PathBuf> {
    let file = format!("{NAME}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(search_path).map(|folder| folder.join(&file)).find(|path| runnable(path))
}

#[cfg(unix)]
fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata().map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

#[cfg(not(unix))]
fn runnable(path: &Path) -> bool {
    path.is_file()
}

fn missing(message: String, hint: String) -> Failure {
    Failure { kind: FailureKind::EngineMissing, message, hint: Some(hint) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_program(folder: &Path) -> PathBuf {
        let path = folder.join(format!("{NAME}{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&path, b"").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[test]
    fn the_environment_comes_first_then_settings_then_path() {
        let env_dir = tempfile::tempdir().unwrap();
        let settings_dir = tempfile::tempdir().unwrap();
        let path_dir = tempfile::tempdir().unwrap();
        let from_env = fake_program(env_dir.path());
        let from_settings = fake_program(settings_dir.path());
        let on_path = fake_program(path_dir.path());
        let search = std::env::join_paths([path_dir.path()]).unwrap();

        let found =
            find_in(Some(from_env.clone().into()), Some(&from_settings), Some(search.clone())).unwrap();
        assert_eq!(found, Program { path: from_env, source: Source::Environment });

        let found = find_in(None, Some(&from_settings), Some(search.clone())).unwrap();
        assert_eq!(found, Program { path: from_settings, source: Source::Settings });

        let found = find_in(Some(OsString::new()), None, Some(search)).unwrap();
        assert_eq!(found, Program { path: on_path, source: Source::SearchPath });
    }

    #[test]
    fn a_named_place_without_a_program_is_a_clear_failure() {
        let empty = tempfile::tempdir().unwrap();
        let nothing = empty.path().join("nothing");
        let failure = find_in(Some(nothing.clone().into()), None, None).unwrap_err();
        assert_eq!(failure.kind, FailureKind::EngineMissing);
        assert_eq!(failure.message, "GS16X_RWGPU names no program.");

        let failure = find_in(None, Some(&nothing), None).unwrap_err();
        assert_eq!(failure.message, "The engine's program chosen on Home is not there any more.");

        let search = std::env::join_paths([empty.path()]).unwrap();
        let failure = find_in(None, None, Some(search)).unwrap_err();
        assert_eq!(failure.message, "No engine is set up for rwgpuengine.");
        assert!(!failure.message.contains(&*empty.path().to_string_lossy()));
    }

    #[test]
    fn the_words_for_a_source_hold_no_path() {
        for source in [Source::Environment, Source::Settings, Source::SearchPath, Source::Pinned] {
            assert!(!source.words().contains('/') && !source.words().contains('\\'));
        }
    }
}
