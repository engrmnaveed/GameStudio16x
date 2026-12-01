//! Saving a project's state so that everything can be undone.
//!
//! The move to a newer engine needs only two things: save the state, and put it back. That is this
//! trait. The app saves with the studio's own snapshots (record 0008, `StudioSnapshots`): the move
//! is the studio's own change in Changes, named in words, so what it changed is shown there to
//! accept or reject,
//! and a failed step puts every file of the game back as the request's first snapshot holds it.

use std::path::Path;

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::model::{Answer, Failure, FailureKind, Request, SnapshotInfo};
use crate::project::OpenProject;
use crate::way::Way;

pub trait Snapshots {
    /// Save the project's state. The answer names it, for `restore`.
    fn save(&self, project: &Path, way: &dyn Way, why: &str) -> Result<String, Failure>;
    /// Put the project back as it was saved: the files that concern the game, and the studio's
    /// records. A file made since is removed.
    fn restore(&self, project: &Path, way: &dyn Way, saved: &str) -> Result<(), Failure>;
}

/// The studio's records inside a project that the move may change.
const RECORDS: [&str; 2] = [crate::bridge::LIMITS_FILE, "project.toml"];

/// The studio's own snapshots of the open project, as the move's save.
pub struct StudioSnapshots<'a> {
    project: &'a OpenProject,
    /// The studio's records as they were at the save, by file name; none for one that was not there.
    records: Mutex<BTreeMap<String, Option<Vec<u8>>>>,
    /// The move's request, once saved, by its id.
    request: Mutex<Option<String>>,
}

impl<'a> StudioSnapshots<'a> {
    pub fn new(project: &'a OpenProject) -> StudioSnapshots<'a> {
        StudioSnapshots { project, records: Mutex::new(BTreeMap::new()), request: Mutex::new(None) }
    }

    /// Close the move's request, after the move however it ended, so that Changes groups what it
    /// changed under it. It runs the playtests: call it once the move has let go of their lock.
    pub fn end(&self) -> Option<Answer<SnapshotInfo>> {
        let request = self.request.lock().ok()?.take()?;
        Some(self.project.request_ended(&request))
    }
}

fn failed(message: String) -> Failure {
    Failure { kind: FailureKind::Io, message, hint: None }
}

impl Snapshots for StudioSnapshots<'_> {
    fn save(&self, project: &Path, _way: &dyn Way, why: &str) -> Result<String, Failure> {
        let mut records = BTreeMap::new();
        for record in RECORDS {
            records.insert(
                record.to_owned(),
                std::fs::read(project.join(crate::PROJECT_FOLDER).join(record)).ok(),
            );
        }
        if let Ok(mut kept) = self.records.lock() {
            *kept = records;
        }
        let at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_millis() as u64)
            .unwrap_or(0);
        let request = Request { id: format!("move-{at_ms}"), words: why.to_owned(), at_ms, by_studio: true };
        let info = match self.project.request_started(&request) {
            Answer::Ok { value } => value,
            Answer::Unanswered { reason } => return Err(failed(reason)),
            Answer::Failed { error } => return Err(error),
        };
        if let Ok(mut running) = self.request.lock() {
            *running = Some(request.id);
        }
        Ok(info.id)
    }

    fn restore(&self, project: &Path, _way: &dyn Way, saved: &str) -> Result<(), Failure> {
        let id: u64 = saved.parse().map_err(|_| failed(format!("`{saved}` names no snapshot.")))?;
        match self.project.restore_snapshot(id) {
            Answer::Ok { value } if value.left.is_empty() => {}
            Answer::Ok { value } => {
                let left: Vec<String> =
                    value.left.iter().map(|note| format!("{} ({})", note.path, note.reason)).collect();
                return Err(failed(format!("These files could not be put back: {}.", left.join("; "))));
            }
            Answer::Unanswered { reason } => return Err(failed(reason)),
            Answer::Failed { error } => return Err(error),
        }
        let records = self.records.lock().map(|kept| kept.clone()).unwrap_or_default();
        for (record, bytes) in records {
            let file = project.join(crate::PROJECT_FOLDER).join(&record);
            let put = match bytes {
                Some(bytes) if std::fs::read(&file).ok().as_ref() != Some(&bytes) => {
                    std::fs::write(&file, bytes)
                }
                None if file.exists() => std::fs::remove_file(&file),
                _ => Ok(()),
            };
            put.map_err(|error| io("put back", &record, &error))?;
        }
        Ok(())
    }
}

fn io(what: &str, file: &str, error: &std::io::Error) -> Failure {
    Failure { kind: FailureKind::Io, message: format!("`{file}` could not be {what}: {error}."), hint: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_channel::{self, Scripted};

    /// Every file of a folder with its bytes, the studio's snapshots aside.
    fn every_file(root: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, folder: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                let relative = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                if relative.starts_with(".gamestudio16x/snapshots") {
                    continue;
                }
                if path.is_dir() {
                    walk(root, &path, into);
                } else {
                    into.insert(relative, std::fs::read(&path).unwrap());
                }
            }
        }
        let mut files = BTreeMap::new();
        walk(root, root, &mut files);
        files
    }

    #[test]
    fn the_studios_snapshots_put_every_file_back_byte_for_byte_and_show_a_move_on_changes() {
        use std::sync::Arc;
        let games = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let root = test_channel::project(games.path(), "moon");
        std::fs::create_dir_all(root.join(".gamestudio16x")).unwrap();
        std::fs::write(root.join(".gamestudio16x/limits.toml"), "# the limits\n").unwrap();
        std::fs::write(root.join("scenes/picture.bin"), [0u8, 159, 146, 150, 255]).unwrap();
        let way = Scripted::default();
        let ways: Vec<Arc<dyn Way>> = vec![Arc::new(way.clone())];
        let project = OpenProject::open(&root, &ways, cache.path()).unwrap();
        project.ensure_accepted().value().unwrap();
        let before = every_file(&root);

        // A move that fails: every file goes back, byte for byte, the studio's records too.
        let saves = StudioSnapshots::new(&project);
        let saved = saves.save(&root, &way, &crate::newer::moving::words("0.8.2")).unwrap();
        std::fs::write(root.join("game.toml"), "name = \"moon\"\nengine = \"0.9\"\n").unwrap();
        std::fs::write(root.join("scenes/new.toml"), "made by the move\n").unwrap();
        std::fs::write(root.join("scenes/picture.bin"), [1u8, 2, 3]).unwrap();
        std::fs::remove_file(root.join("tests/walk.toml")).unwrap();
        std::fs::write(root.join(".gamestudio16x/limits.toml"), "# changed\n").unwrap();
        saves.restore(&root, &way, &saved).unwrap();
        assert_eq!(every_file(&root), before);
        assert!(matches!(saves.end(), Some(Answer::Ok { .. })));

        // A move that worked: what it changed is in Changes, under the move's own words.
        saves.save(&root, &way, &crate::newer::moving::words("0.8.2")).unwrap();
        std::fs::write(root.join("game.toml"), "name = \"moon\"\nengine = \"0.9\"\n").unwrap();
        assert!(matches!(saves.end(), Some(Answer::Ok { .. })));
        let changes = project.changes().value().unwrap();
        let group = changes
            .groups
            .iter()
            .find(|group| {
                group.request.as_ref().is_some_and(|request| {
                    request.by_studio && request.words == "Moved this project to engine 0.8.2."
                })
            })
            .expect("the move's group");
        assert_eq!(group.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["game.toml"]);
        assert_eq!(saves.end(), None, "ended once");
    }
}
