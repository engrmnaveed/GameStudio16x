//! Saving a project's state so that everything can be undone.
//!
//! The move to a newer engine needs only two things: save the state, and put it back. That is this
//! trait. The studio's own snapshots (the changes package, record 0008) are built at the same time;
//! when they land, they implement this trait and `CopyAside` goes. Until then `CopyAside` copies
//! the files that concern the game, and the studio's records in `.gamestudio16x/`, to a folder in
//! the studio's cache, outside the project.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::model::{Failure, FailureKind};
use crate::way::Way;

pub trait Snapshots: Send + Sync {
    /// Save the project's state. The answer names it, for `restore`.
    fn save(&self, project: &Path, way: &dyn Way, why: &str) -> Result<String, Failure>;
    /// Put the project back as it was saved: the files that concern the game, and the studio's
    /// records. A file made since is removed.
    fn restore(&self, project: &Path, way: &dyn Way, saved: &str) -> Result<(), Failure>;
}

/// The studio's records inside a project that the move may change.
const RECORDS: [&str; 2] = ["workarounds.toml", "project.toml"];

/// A plain copy aside, in a folder of the studio's cache.
pub struct CopyAside {
    folder: PathBuf,
}

impl CopyAside {
    /// `folder` is in the studio's cache, outside every project.
    pub fn new(folder: &Path) -> CopyAside {
        CopyAside { folder: folder.to_path_buf() }
    }
}

impl Snapshots for CopyAside {
    fn save(&self, project: &Path, way: &dyn Way, why: &str) -> Result<String, Failure> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let name = format!("{stamp}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let aside = self.folder.join(&name);
        let files = files_of(project, way);
        for relative in &files {
            let to = aside.join("files").join(relative);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(|error| io("saved", relative, &error))?;
            }
            std::fs::copy(project.join(relative), &to).map_err(|error| io("saved", relative, &error))?;
        }
        let list = format!("# {why}\n{}", files.iter().map(|file| format!("{file}\n")).collect::<String>());
        std::fs::write(aside.join("list.txt"), list).map_err(|error| io("saved", "list.txt", &error))?;
        Ok(name)
    }

    fn restore(&self, project: &Path, way: &dyn Way, saved: &str) -> Result<(), Failure> {
        let aside = self.folder.join(saved);
        let list = std::fs::read_to_string(aside.join("list.txt"))
            .map_err(|error| io("read", "the saved state", &error))?;
        let kept: Vec<&str> =
            list.lines().filter(|line| !line.starts_with('#') && !line.is_empty()).collect();
        for now in files_of(project, way) {
            if !kept.contains(&now.as_str()) {
                std::fs::remove_file(project.join(&now)).map_err(|error| io("removed", &now, &error))?;
            }
        }
        for relative in kept {
            let from = aside.join("files").join(relative);
            let to = project.join(relative);
            if std::fs::read(&from).ok() != std::fs::read(&to).ok() {
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent).map_err(|error| io("put back", relative, &error))?;
                }
                std::fs::copy(&from, &to).map_err(|error| io("put back", relative, &error))?;
            }
        }
        Ok(())
    }
}

/// The files that concern the game, and the studio's records, relative to the project.
fn files_of(project: &Path, way: &dyn Way) -> Vec<String> {
    fn walk(root: &Path, folder: &Path, way: &dyn Way, into: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(relative) = path.strip_prefix(root) else { continue };
            if !way.concerns(relative) {
                continue;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => walk(root, &path, way, into),
                Ok(kind) if kind.is_file() => into.push(relative.to_string_lossy().replace('\\', "/")),
                _ => {}
            }
        }
    }
    let mut files = Vec::new();
    walk(project, project, way, &mut files);
    for record in RECORDS {
        let relative = format!("{}/{record}", crate::PROJECT_FOLDER);
        if project.join(&relative).is_file() {
            files.push(relative);
        }
    }
    files.sort();
    files
}

fn io(what: &str, file: &str, error: &std::io::Error) -> Failure {
    Failure { kind: FailureKind::Io, message: format!("`{file}` could not be {what}: {error}."), hint: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_channel::{self, Scripted};

    #[test]
    fn a_saved_state_is_put_back_exactly_and_the_engines_output_is_left_alone() {
        let games = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let root = test_channel::project(games.path(), "moon");
        std::fs::create_dir_all(root.join(".gamestudio16x")).unwrap();
        std::fs::write(root.join(".gamestudio16x/workarounds.toml"), "# w\n").unwrap();
        std::fs::create_dir_all(root.join("out")).unwrap();
        std::fs::write(root.join("out/picture.png"), "old").unwrap();
        let way = Scripted::default();
        let aside = CopyAside::new(cache.path());
        let saved = aside.save(&root, &way, "a test").unwrap();

        std::fs::write(root.join("game.toml"), "changed").unwrap();
        std::fs::write(root.join("scenes/new.toml"), "made since").unwrap();
        std::fs::remove_file(root.join("tests/walk.toml")).unwrap();
        std::fs::write(root.join(".gamestudio16x/workarounds.toml"), "# changed\n").unwrap();
        std::fs::write(root.join("out/picture.png"), "new").unwrap();
        aside.restore(&root, &way, &saved).unwrap();

        assert_eq!(
            std::fs::read_to_string(root.join("game.toml")).unwrap(),
            "name = \"moon\"\nengine = \"0.8\"\n"
        );
        assert!(!root.join("scenes/new.toml").exists());
        assert!(root.join("tests/walk.toml").is_file());
        assert_eq!(std::fs::read_to_string(root.join(".gamestudio16x/workarounds.toml")).unwrap(), "# w\n");
        assert_eq!(
            std::fs::read_to_string(root.join("out/picture.png")).unwrap(),
            "new",
            "the engine's output is its own"
        );
        assert!(!cache.path().join(&saved).starts_with(&root));
    }
}
