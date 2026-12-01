//! The watcher: a changed file becomes fresh problems.
//!
//! The project folder is watched with the system's own notifications (through
//! `notify`). Only changes the way to build says concern the game are kept. A
//! burst of changes is gathered into one: the problems are asked again once no
//! change came for `QUIET`, or `LONGEST` after the first change of a burst
//! however busy it is. Then a `ProjectChanged` goes to the callback.
//!
//! It survives an editor that saves by writing a temporary file and renaming
//! it, a file deleted and created again, and a folder that disappears: when the
//! project folder itself goes, the callback hears that it is no longer a
//! project, and the folder is watched again when it comes back.
//!
//! A file that is gone at the end of a burst is listed only when it was there
//! before the burst, so an editor's temporary file is not listed. The watcher
//! keeps the names of the project's files for that: the system's own word for
//! a change cannot tell, because macOS adds up a file's changes and calls a
//! recently made file "created" in every later change, its deletion included.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::model::{Failure, FailureKind, ProjectChanged};
use crate::way::Way;

/// A burst ends when no change came for this long. See decision record 0002.
pub const QUIET: Duration = Duration::from_millis(50);
/// A burst that keeps going is checked this long after its first change all the same.
pub const LONGEST: Duration = Duration::from_millis(300);
/// How often a project folder that disappeared is looked for again.
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// The most names of files the watcher keeps. A larger project lists every gone file.
const KNOWN_AT_MOST: usize = 200_000;

/// What the screens are told when the project's files changed.
pub type OnChange = Box<dyn Fn(ProjectChanged) + Send + 'static>;

enum Message {
    Change(notify::Result<Event>),
    Stop,
}

/// A running watcher. Dropping it stops it.
pub struct Watching {
    send: Sender<Message>,
    thread: Option<JoinHandle<()>>,
}

impl Watching {
    /// Watch `root` (canonical) for changes that concern `way`'s game.
    pub fn start(root: PathBuf, way: Arc<dyn Way>, on_change: OnChange) -> Result<Watching, Failure> {
        let (send, receive) = mpsc::channel();
        let watcher = arm(&root, &send).map_err(|error| Failure {
            kind: FailureKind::Io,
            message: format!("The project's folder cannot be watched: {error}."),
            hint: Some("Problems will not update by themselves; check again by hand.".into()),
        })?;
        let again = send.clone();
        let thread = thread::Builder::new()
            .name("gs16x-watch".into())
            .spawn(move || run(root, way, on_change, watcher, again, receive))
            .map_err(|error| Failure {
                kind: FailureKind::Io,
                message: format!("The watcher could not be started: {error}."),
                hint: None,
            })?;
        Ok(Watching { send, thread: Some(thread) })
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        let _ = self.send.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn arm(root: &Path, send: &Sender<Message>) -> notify::Result<RecommendedWatcher> {
    let send = send.clone();
    let mut watcher = notify::recommended_watcher(move |event| {
        let _ = send.send(Message::Change(event));
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    Ok(watcher)
}

fn run(
    root: PathBuf,
    way: Arc<dyn Way>,
    on_change: OnChange,
    watcher: RecommendedWatcher,
    send: Sender<Message>,
    receive: mpsc::Receiver<Message>,
) {
    let mut watcher = Some(watcher);
    let mut burst = Burst::default();
    let mut known = known_files(&root, way.as_ref());
    loop {
        let wait = burst.due().map(|due| due.saturating_duration_since(Instant::now())).unwrap_or(LOOK_AGAIN);
        match receive.recv_timeout(wait) {
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Message::Change(Ok(event))) => burst.add(&root, way.as_ref(), &event),
            // The system lost track (too many changes at once, a watch removed): look again.
            Ok(Message::Change(Err(_))) => burst.whole_project(),
            Err(RecvTimeoutError::Timeout) => {}
        }
        // Windows says nothing when the watched folder itself is renamed or deleted, so it is looked
        // for. Without the folder the watcher is dropped, and armed again below when it is back.
        if cfg!(windows) && watcher.is_some() && !root.is_dir() {
            watcher = None;
            burst.whole_project();
        }
        if burst.due().is_some_and(|due| Instant::now() >= due) {
            let changed = burst.finish(&root, way.as_ref(), &mut known);
            if !root.is_dir() {
                // The folder went. Stop watching what is not there; it is looked for below.
                watcher = None;
            }
            if let Some(changed) = changed {
                // A screen's mistake must not stop the watching.
                let _ = catch_unwind(AssertUnwindSafe(|| on_change(changed)));
            }
        }
        if watcher.is_none()
            && root.is_dir()
            && let Ok(again) = arm(&root, &send)
        {
            watcher = Some(again);
            burst.whole_project();
        }
    }
}

/// The changes gathered since the last check.
#[derive(Default)]
struct Burst {
    first: Option<Instant>,
    last: Option<Instant>,
    /// Each changed file or folder, relative.
    files: BTreeSet<String>,
    /// The project folder itself changed, or the system lost track.
    whole: bool,
}

impl Burst {
    fn due(&self) -> Option<Instant> {
        Some((self.last? + QUIET).min(self.first? + LONGEST))
    }

    fn mark(&mut self) {
        let now = Instant::now();
        self.first.get_or_insert(now);
        self.last = Some(now);
    }

    fn whole_project(&mut self) {
        self.whole = true;
        self.mark();
    }

    fn add(&mut self, root: &Path, way: &dyn Way, event: &Event) {
        // Reading a file changes nothing, and the engine reads every file when it checks.
        if matches!(event.kind, EventKind::Access(_)) {
            return;
        }
        for path in &event.paths {
            let Ok(relative) = path.strip_prefix(root) else { continue };
            if relative.as_os_str().is_empty() {
                self.whole_project();
                continue;
            }
            if says_only_that_a_folder_was_written_in(&event.kind, path, cfg!(windows)) {
                continue;
            }
            if !way.concerns(relative) {
                continue;
            }
            let Some(name) = words(relative) else { continue };
            self.files.insert(name);
            self.mark();
        }
    }

    /// Ask the problems again for what was gathered, and start a new burst. A file that is gone
    /// now and was not `known` before is a temporary one and is not listed; nothing is told when
    /// there were only such files.
    fn finish(&mut self, root: &Path, way: &dyn Way, known: &mut BTreeSet<String>) -> Option<ProjectChanged> {
        let burst = std::mem::take(self);
        let first = burst.first?;
        let mut files = Vec::new();
        for name in burst.files {
            if root.join(&name).exists() {
                known.insert(name.clone());
                files.push(name);
            } else if known.remove(&name) {
                let inside = format!("{name}/");
                known.retain(|other| !other.starts_with(&inside));
                files.push(name);
            }
        }
        if burst.whole {
            *known = known_files(root, way);
        }
        if files.is_empty() && !burst.whole {
            return None;
        }
        let problems = way.problems(root);
        let took = first.elapsed();
        Some(ProjectChanged { files, problems, took_ms: (took.as_secs_f64() * 10_000.0).round() / 10.0 })
    }
}

/// The project's files and folders that concern the game, relative. Folders the way does not
/// care about (the engine's output, `.git`) are not entered.
fn known_files(root: &Path, way: &dyn Way) -> BTreeSet<String> {
    fn walk(root: &Path, folder: &Path, way: &dyn Way, into: &mut BTreeSet<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            if into.len() >= KNOWN_AT_MOST {
                return;
            }
            let path = entry.path();
            let Ok(relative) = path.strip_prefix(root) else { continue };
            if !way.concerns(relative) {
                continue;
            }
            let Some(name) = words(relative) else { continue };
            into.insert(name);
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                walk(root, &path, way, into);
            }
        }
    }
    let mut known = BTreeSet::new();
    walk(root, root, way, &mut known);
    known
}

/// Windows also says that a folder was modified when something inside it was written. What is inside is
/// reported on its own, and a folder that is made, renamed or removed is reported as just that, so this
/// word about the folder would only list it beside the file that changed.
fn says_only_that_a_folder_was_written_in(kind: &EventKind, path: &Path, windows: bool) -> bool {
    windows && matches!(kind, EventKind::Modify(ModifyKind::Any)) && path.is_dir()
}

/// A relative path in the studio's words: parts joined with `/`.
fn words(relative: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = relative
        .components()
        .map(|part| match part {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();
    parts.map(|parts| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plain;
    use notify::event::{CreateKind, ModifyKind, RemoveKind, RenameMode};

    fn event(kind: EventKind, paths: &[&Path]) -> Event {
        Event {
            kind,
            paths: paths.iter().map(|path| path.to_path_buf()).collect(),
            attrs: Default::default(),
        }
    }

    #[test]
    fn a_save_through_a_temporary_file_lists_only_the_file() {
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("scenes")).unwrap();
        std::fs::write(root.join("scenes/valley.toml"), "saved").unwrap();
        let way = Plain::default();
        let mut burst = Burst::default();
        let temporary = root.join("scenes/.valley.toml.tmp");
        burst.add(&root, &way, &event(EventKind::Create(CreateKind::File), &[&temporary]));
        burst.add(
            &root,
            &way,
            &event(EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Content)), &[&temporary]),
        );
        burst.add(
            &root,
            &way,
            &event(
                EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
                &[&temporary, &root.join("scenes/valley.toml")],
            ),
        );
        burst.add(
            &root,
            &way,
            &event(EventKind::Access(notify::event::AccessKind::Any), &[&root.join("game.txt")]),
        );
        burst.add(
            &root,
            &way,
            &event(EventKind::Create(CreateKind::File), &[Path::new("/elsewhere/x.toml")]),
        );
        let mut known = known_files(&root, &way);
        assert!(known.contains("scenes/valley.toml"));
        let changed = burst.finish(&root, &way, &mut known).unwrap();
        assert_eq!(changed.files, ["scenes/valley.toml"]);
        assert!(burst.due().is_none(), "a new burst starts empty");
    }

    #[test]
    fn a_deleted_file_is_a_change_and_temporary_files_alone_are_not() {
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        let way = Plain::default();
        let mut burst = Burst::default();
        let mut known: BTreeSet<String> = ["scenes", "scenes/gone.toml"].map(String::from).into();
        // macOS calls the deletion of a recently made file "created": it is listed all the same.
        let gone = root.join("scenes/gone.toml");
        burst.add(&root, &way, &event(EventKind::Create(CreateKind::File), &[&gone]));
        burst.add(&root, &way, &event(EventKind::Remove(RemoveKind::File), &[&gone]));
        assert_eq!(burst.finish(&root, &way, &mut known).unwrap().files, ["scenes/gone.toml"]);
        assert!(!known.contains("scenes/gone.toml"));

        burst.add(&root, &way, &event(EventKind::Create(CreateKind::File), &[&root.join("4913")]));
        burst.add(&root, &way, &event(EventKind::Remove(RemoveKind::File), &[&root.join("4913")]));
        assert!(burst.finish(&root, &way, &mut known).is_none());

        // A folder that goes takes its files out of what is known.
        burst.add(&root, &way, &event(EventKind::Remove(RemoveKind::Folder), &[&root.join("scenes")]));
        assert_eq!(burst.finish(&root, &way, &mut known).unwrap().files, ["scenes"]);
        assert!(known.is_empty());
    }

    #[test]
    fn on_windows_a_folder_written_in_is_not_listed_beside_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("valley.toml");
        std::fs::write(&file, "saved").unwrap();
        let modified = EventKind::Modify(ModifyKind::Any);
        let dropped = says_only_that_a_folder_was_written_in;
        assert!(dropped(&modified, folder.path(), true));
        assert!(!dropped(&modified, folder.path(), false), "elsewhere nothing is dropped");
        assert!(!dropped(&modified, &file, true), "a file's change is kept");
        assert!(!dropped(&EventKind::Create(CreateKind::Any), folder.path(), true), "a new folder is kept");
        let renamed = EventKind::Modify(ModifyKind::Name(RenameMode::From));
        assert!(!dropped(&renamed, folder.path(), true), "a renamed folder is kept");
    }

    #[test]
    fn what_the_way_does_not_care_about_starts_no_burst() {
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        let way = Plain::default();
        let mut burst = Burst::default();
        burst.add(&root, &way, &event(EventKind::Create(CreateKind::File), &[&root.join("ignored/x.png")]));
        assert!(burst.due().is_none());
        burst.add(&root, &way, &event(EventKind::Remove(RemoveKind::Folder), &[&root]));
        let changed = burst.finish(&root, &way, &mut BTreeSet::new()).unwrap();
        assert!(changed.files.is_empty(), "the folder itself is not a file");
    }

    #[test]
    fn the_known_files_skip_what_the_way_does_not_care_about() {
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("scenes")).unwrap();
        std::fs::create_dir_all(root.join("ignored/deep")).unwrap();
        std::fs::write(root.join("scenes/a.toml"), "").unwrap();
        std::fs::write(root.join("ignored/deep/b.png"), "").unwrap();
        let known = known_files(&root, &Plain::default());
        assert_eq!(known, ["scenes", "scenes/a.toml"].map(String::from).into());
    }

    #[test]
    fn a_burst_is_due_after_a_quiet_spell_or_at_the_longest() {
        let mut burst = Burst::default();
        let start = Instant::now();
        burst.first = Some(start);
        burst.last = Some(start);
        assert_eq!(burst.due(), Some(start + QUIET));
        burst.last = Some(start + LONGEST);
        assert_eq!(burst.due(), Some(start + LONGEST));
    }
}
