//! The studio's own snapshots of a project, and what changed since the producer accepted it.
//!
//! A snapshot is a copy of every file the way to build says concerns the game,
//! taken at a moment, with the playtests' results of that moment and the
//! pictures they name. It lives in the project's own studio folder:
//!
//! ```text
//! .gamestudio16x/snapshots/
//!   .gitignore          "*": the snapshots are this machine's, never the project's history
//!   1.json, 2.json …    one record per snapshot: when, why, which request, the engine
//!                       version, each file's content name and size, the playtests
//!   objects/ab/cdef…    each content once, named by its SHA-256
//! ```
//!
//! Snapshots are taken the first time a project is opened (so there is always an
//! accepted state), when the producer accepts, and when a request to an agent
//! starts and ends. The changes are the files that differ between the last
//! accepted snapshot and the folder now, each put in the group of the request
//! during which it last changed. Rejecting puts files back as they were accepted:
//! the one time the studio writes a project's own files, and only on the
//! producer's click.
//!
//! Nothing here is git, and nothing a producer reads says "commit" or "branch".
//! The records are the studio's, yet they sit in a folder an agent can write, so
//! every path and name read from them is checked again before it is used, and a
//! kept copy is checked against its name before it is put back.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::model::{
    Answer, ChangeGroup, ChangeKind, Changes, Failure, FailureKind, FileChange, FileKind, FileNote,
    FileSides, ImageRef, ImageStore, Outcome, Pick, Playtests, Request, Sides, SnapshotInfo, SnapshotKind,
};
use crate::paths;
use crate::way::Way;

/// The snapshots' folder inside the studio's folder of a project.
pub const FOLDER: &str = "snapshots";
/// The layout of a snapshot's record. A record of another layout is refused with one line.
pub const LAYOUT: u64 = 1;
/// The largest file kept: 64 MiB. A larger file is compared by its content's name and cannot be
/// put back.
pub const FILE_KEPT_AT_MOST: u64 = 64 * 1024 * 1024;
/// The most bytes of files a project may hold for the studio to keep snapshots of it: 512 MiB.
/// A larger project has its changes unanswered, in words; nothing is half copied.
pub const PROJECT_KEPT_AT_MOST: u64 = 512 * 1024 * 1024;
/// The most files a project may hold for the studio to keep snapshots of it.
pub const FILES_AT_MOST: usize = 50_000;
/// How many snapshots are kept beside the accepted one. Past it, the oldest that are not
/// accepted are let go first, then the oldest accepted ones.
pub const KEPT: usize = 100;
/// The longest request words kept: 64 KiB.
const WORDS_AT_MOST: usize = 64 * 1024;
/// How many times a file that changes while it is read is read again.
const TRIES: usize = 3;

/// The limits a store keeps to. Tests make them small.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub file: u64,
    pub project: u64,
    pub files: usize,
    pub kept: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { file: FILE_KEPT_AT_MOST, project: PROJECT_KEPT_AT_MOST, files: FILES_AT_MOST, kept: KEPT }
    }
}

/// Why an answer about snapshots could not be had: a question the studio cannot answer for this
/// project (said in words), or a failure.
#[derive(Debug)]
pub(crate) enum Halt {
    Unanswered(String),
    Failed(Failure),
}

impl From<Failure> for Halt {
    fn from(failure: Failure) -> Self {
        Halt::Failed(failure)
    }
}

pub(crate) fn answer<T>(result: Result<T, Halt>) -> Answer<T> {
    match result {
        Ok(value) => Answer::Ok { value },
        Err(Halt::Unanswered(reason)) => Answer::Unanswered { reason },
        Err(Halt::Failed(error)) => Answer::Failed { error },
    }
}

/// One snapshot, as it is written in its record.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    layout: u64,
    id: u64,
    kind: SnapshotKind,
    at_ms: u64,
    /// The request running once this snapshot was taken.
    request: Option<Request>,
    engine: Option<String>,
    /// True when it is a copy of the folder at `at_ms`; false when it was made by accepting
    /// some changes and not others.
    whole: bool,
    added_bytes: u64,
    took_ms: f64,
    files: BTreeMap<String, Kept>,
    playtests: Option<Answer<Playtests>>,
    /// The pictures the playtests name, as they were then, by their path in the project.
    pictures: BTreeMap<String, String>,
}

/// One file of a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    /// The SHA-256 of its content, in hexadecimal: the name of its copy.
    hash: String,
    size: u64,
    /// False when it was larger than `FILE_KEPT_AT_MOST`: compared by its hash, not kept.
    stored: bool,
    /// UTF-8 with no NUL, and no larger than the studio shows as text.
    text: bool,
}

/// What a file holds, read whole when it is kept, or only named when it is too large.
enum Content {
    Bytes(Vec<u8>),
    Large { hash: String, size: u64 },
}

/// The playtests of a moment, the pictures they name (by path, their content's name), and the
/// bytes those pictures added to the store.
type Recorded = (Answer<Playtests>, BTreeMap<String, String>, u64);

/// The files of the game found in the folder, by path: where, and their size from the folder.
type Found = BTreeMap<String, (PathBuf, u64)>;

/// The files of the folder now.
#[derive(Default)]
struct Copy {
    files: BTreeMap<String, Kept>,
    notes: Vec<FileNote>,
    /// The contents this copy stored that no snapshot held before, with their sizes.
    new: BTreeMap<String, u64>,
}

/// The snapshots of one open project.
pub(crate) struct Store<'a> {
    /// The project's folder, canonical.
    pub root: &'a Path,
    pub way: &'a dyn Way,
    /// Held while the playtests run, so that the pictures a run names are copied before another
    /// run writes over them.
    pub testing: &'a Mutex<()>,
    pub limits: Limits,
}

impl Store<'_> {
    fn folder(&self) -> PathBuf {
        self.root.join(crate::PROJECT_FOLDER).join(FOLDER)
    }

    fn object(&self, hash: &str) -> PathBuf {
        self.folder().join("objects").join(&hash[..2]).join(&hash[2..])
    }

    // The questions the open project asks.

    /// The accepted state, made from the folder now when there is none yet.
    pub fn ensure_accepted(&self) -> Result<SnapshotInfo, Halt> {
        let records = self.ensured()?;
        let accepted = accepted(&records)?;
        Ok(info(accepted))
    }

    /// A request to an agent begins: the folder now, before the agent gets the request.
    pub fn request_started(&self, request: &Request) -> Result<SnapshotInfo, Halt> {
        check_request(request)?;
        let records = self.ensured()?;
        let record = self.take(SnapshotKind::RequestStarted, Some(request.clone()), &records)?;
        Ok(info(&record))
    }

    /// A request to an agent has ended, however it ended.
    pub fn request_ended(&self, id: &str) -> Result<SnapshotInfo, Halt> {
        let records = self.ensured()?;
        let running = records.last().and_then(|record| record.request.as_ref());
        if running.is_none_or(|request| request.id != id) {
            return Err(bad(format!("No request `{id}` is running.")));
        }
        let record = self.take(SnapshotKind::RequestEnded, None, &records)?;
        Ok(info(&record))
    }

    /// What changed since the producer last accepted, by the request during which it changed.
    pub fn changes(&self) -> Result<Changes, Halt> {
        let started = Instant::now();
        let records = self.ensured()?;
        let accepted = accepted(&records)?;
        let now = self.copy_now(false)?;
        let timeline: Vec<&Record> = records.iter().filter(|record| record.whole).collect();
        let last = timeline.len();
        // The content of a file at each point: each snapshot of the timeline, then now.
        let at = |point: usize, path: &str| -> Option<&str> {
            let files = if point < last { &timeline[point].files } else { &now.files };
            files.get(path).map(|kept| kept.hash.as_str())
        };
        let present: BTreeSet<u64> = records.iter().map(|record| record.id).collect();
        let keys = interval_keys(&timeline, &present);
        let accepted_hash = |path: &str| accepted.files.get(path).map(|kept| kept.hash.as_str());

        let mut by_key: BTreeMap<String, Vec<FileChange>> = BTreeMap::new();
        let paths: BTreeSet<&String> = accepted.files.keys().chain(now.files.keys()).collect();
        for path in paths {
            if accepted_hash(path) == at(last, path) {
                continue;
            }
            // The newest interval in which it changed is its group; older ones since it was last
            // as accepted are named beside it.
            let mut group = None;
            let mut earlier = Vec::new();
            for point in (1..=last).rev() {
                if at(point - 1, path) != at(point, path) {
                    if group.is_none() {
                        group = Some(keys[point - 1].clone());
                    } else if !earlier.contains(&keys[point - 1]) {
                        earlier.push(keys[point - 1].clone());
                    }
                }
                if group.is_some() && at(point - 1, path) == accepted_hash(path) {
                    break;
                }
            }
            let group = group.unwrap_or_else(|| EARLIER.into());
            earlier.retain(|key| *key != group);
            earlier.reverse();
            let before = accepted.files.get(path);
            let after = now.files.get(path);
            by_key.entry(group).or_default().push(FileChange {
                path: path.clone(),
                change: match (before, after) {
                    (None, _) => ChangeKind::Added,
                    (_, None) => ChangeKind::Removed,
                    _ => ChangeKind::Changed,
                },
                kind: file_kind(path, before, after),
                size_before: before.map(|kept| kept.size),
                size_after: after.map(|kept| kept.size),
                version: after.map(|kept| kept.hash.clone()),
                earlier,
                can_put_back: before.is_none_or(|kept| kept.stored),
            });
        }

        let running = records.last().and_then(|record| record.request.as_ref());
        let mut groups = Vec::new();
        if let Some(files) = by_key.remove(EARLIER) {
            groups.push(ChangeGroup {
                id: EARLIER.into(),
                request: None,
                known: false,
                running: false,
                from_ms: None,
                to_ms: timeline.first().map(|record| record.at_ms),
                before: None,
                after: timeline.first().and_then(|record| seen(record)),
                files,
            });
        }
        // The intervals of one key are next to each other: a group runs from the first to the last.
        let mut point = 0;
        while point < last {
            let key = &keys[point];
            let mut end = point;
            while end + 1 < last && keys[end + 1] == *key {
                end += 1;
            }
            if let Some(files) = by_key.remove(key) {
                let start = timeline[point];
                let until = timeline.get(end + 1);
                groups.push(ChangeGroup {
                    id: key.clone(),
                    request: start.request.clone(),
                    known: !key.starts_with("gap:"),
                    running: until.is_none()
                        && start
                            .request
                            .as_ref()
                            .is_some_and(|request| running.is_some_and(|r| r.id == request.id)),
                    from_ms: Some(start.at_ms),
                    to_ms: until.map(|record| record.at_ms),
                    before: seen(start),
                    after: until.and_then(|record| seen(record)),
                    files,
                });
            }
            point = end + 1;
        }
        Ok(Changes { accepted: info(accepted), groups, not_kept: now.notes, took_ms: since(started) })
    }

    /// Both sides of one changed file: as accepted, and now.
    pub fn sides(&self, path: &str) -> Result<FileSides, Halt> {
        let name = paths::tidy(path)?;
        if !self.way.concerns(Path::new(&name)) {
            return Err(bad(format!("`{name}` is not a file of the game.")));
        }
        let records = self.records()?;
        let accepted = accepted(&records)?;
        let before = accepted.files.get(&name);
        let now = match self.here(&name)? {
            Some(file) => read_stable(&file, &name, self.limits.file)?,
            None => None,
        };
        let now_hash = now.as_ref().map(|content| content.hash());
        if before.map(|kept| kept.hash.as_str()) == now_hash.as_deref() {
            return Err(bad(format!("`{name}` has not changed since you accepted.")));
        }
        let change = match (before, &now) {
            (None, _) => ChangeKind::Added,
            (_, None) => ChangeKind::Removed,
            _ => ChangeKind::Changed,
        };
        let sides = if is_picture(&name) {
            Sides::Picture {
                before: before.filter(|kept| kept.stored).map(|_| ImageRef {
                    store: ImageStore::Snapshot,
                    path: format!("{}/{name}", accepted.id),
                }),
                after: now.as_ref().map(|_| ImageRef { store: ImageStore::Project, path: name.clone() }),
            }
        } else {
            let before_text = match before {
                None => Ok(String::new()),
                Some(kept) if !kept.stored => {
                    Err("The accepted version was too large for the studio to keep.")
                }
                Some(kept) => {
                    let bytes = self.get(&kept.hash, &name, self.limits.file)?;
                    text_of(bytes)
                }
            };
            let now_text = match now {
                None => Ok(String::new()),
                Some(Content::Large { .. }) => Err(TOO_LONG),
                Some(Content::Bytes(bytes)) => text_of(bytes),
            };
            match (before_text, now_text) {
                (Ok(before), Ok(after)) => Sides::Text { lines: crate::diff::lines(&before, &after) },
                (Err(reason), _) | (_, Err(reason)) => Sides::Other { reason: reason.into() },
            }
        };
        Ok(FileSides { path: name, change, sides })
    }

    /// Accept the files picked: the accepted state takes them as they are now. When that leaves
    /// nothing changed, the new accepted state is the folder now, with its playtests.
    pub fn accept(&self, picks: &[Pick]) -> Result<Outcome, Halt> {
        let started = Instant::now();
        let records = self.ensured()?;
        let accepted = accepted(&records)?;
        let now = self.copy_now(true)?;
        let mut files = accepted.files.clone();
        let (mut done, mut left) = (Vec::new(), Vec::new());
        for pick in picks {
            let name = match paths::tidy(&pick.path) {
                Ok(name) => name,
                Err(failure) => {
                    left.push(note(&pick.path, failure.message));
                    continue;
                }
            };
            let before = accepted.files.get(&name).map(|kept| &kept.hash);
            let after = now.files.get(&name);
            if before == after.map(|kept| &kept.hash) {
                left.push(note(&name, "It has not changed since you accepted."));
            } else if after.map(|kept| &kept.hash) != pick.version.as_ref() {
                left.push(note(&name, CHANGED_AGAIN));
            } else if !done.contains(&name) {
                match after {
                    Some(kept) => files.insert(name.clone(), kept.clone()),
                    None => files.remove(&name),
                };
                done.push(name);
            }
        }
        if done.is_empty() {
            return Ok(Outcome { snapshot: None, done, removed: vec![], left, took_ms: since(started) });
        }
        let request = records.last().and_then(|record| record.request.clone());
        let id = next_id(&records);
        let record = if files == now.files {
            let (playtests, pictures, pictures_added) = self.record_playtests()?;
            Record {
                layout: LAYOUT,
                id,
                kind: SnapshotKind::Accepted,
                at_ms: now_ms(),
                request,
                engine: self.engine(),
                whole: true,
                added_bytes: now.new.values().sum::<u64>() + pictures_added,
                took_ms: since(started),
                files,
                playtests: Some(playtests),
                pictures,
            }
        } else {
            let added_bytes = files.values().filter_map(|kept| now.new.get(&kept.hash)).sum();
            Record {
                layout: LAYOUT,
                id,
                kind: SnapshotKind::AcceptedInPart,
                at_ms: now_ms(),
                request,
                engine: self.engine(),
                whole: false,
                added_bytes,
                took_ms: since(started),
                files,
                playtests: None,
                pictures: BTreeMap::new(),
            }
        };
        self.write_record(&record)?;
        self.let_go(!record.whole)?;
        Ok(Outcome { snapshot: Some(info(&record)), done, removed: vec![], left, took_ms: since(started) })
    }

    /// Put the files picked back as they were accepted, and remove those added since. Only files
    /// of the game are touched, each through a file beside it renamed over it.
    pub fn reject(&self, picks: &[Pick]) -> Result<Outcome, Halt> {
        let started = Instant::now();
        let records = self.records()?;
        let accepted = accepted(&records)?;
        let (mut done, mut removed, mut left) = (Vec::new(), Vec::new(), Vec::new());
        for pick in picks {
            let name = match paths::tidy(&pick.path) {
                Ok(name) => name,
                Err(failure) => {
                    left.push(note(&pick.path, failure.message));
                    continue;
                }
            };
            if done.contains(&name) || removed.contains(&name) {
                continue;
            }
            match self.put_back(accepted, &name, pick.version.as_deref()) {
                Ok(true) => done.push(name),
                Ok(false) => removed.push(name),
                Err(reason) => left.push(note(&name, reason)),
            }
        }
        Ok(Outcome { snapshot: None, done, removed, left, took_ms: since(started) })
    }

    /// Put every file of the game back as snapshot `id` holds it, and remove those added since. The
    /// move to a newer engine undoes itself with this when one of its steps fails (record 0009): like
    /// Reject, only after the producer's click, and only files of the game are touched, each through
    /// a file beside it renamed over it.
    pub fn restore(&self, id: u64) -> Result<Outcome, Halt> {
        let started = Instant::now();
        let record = self.read_record(&self.folder().join(format!("{id}.json")), id)?;
        if !record.whole {
            return Err(bad(format!(
                "Snapshot {id} does not hold the whole project, so it cannot be put back."
            )));
        }
        let now = self.copy_now(false)?;
        let (mut done, mut removed, mut left) = (Vec::new(), Vec::new(), Vec::new());
        for (name, kept) in &record.files {
            if now.files.get(name).map(|here| &here.hash) == Some(&kept.hash) {
                continue;
            }
            if !kept.stored {
                left.push(note(name, "It was too large for the studio to keep, so it cannot be put back."));
                continue;
            }
            let written = self
                .get(&kept.hash, name, self.limits.file)
                .and_then(|bytes| write_back(self.root, name, &bytes).map_err(Halt::from));
            match written {
                Ok(()) => done.push(name.clone()),
                Err(halt) => left.push(note(name, message(halt))),
            }
        }
        for name in now.files.keys().filter(|name| !record.files.contains_key(*name)) {
            if let Ok(Some(file)) = self.here(name) {
                match fs::remove_file(&file) {
                    Ok(()) => removed.push(name.clone()),
                    Err(error) => left.push(note(name, format!("It could not be removed: {error}."))),
                }
            }
        }
        Ok(Outcome { snapshot: None, done, removed, left, took_ms: since(started) })
    }

    /// The bytes of a picture as a snapshot keeps it: `<id>/<path in the project>`.
    pub fn image(&self, path: &str) -> Result<Vec<u8>, Failure> {
        let tidy = paths::tidy(path)?;
        let missing = || Failure {
            kind: FailureKind::BadRequest,
            message: format!("There is no picture `{tidy}` among the studio's snapshots."),
            hint: None,
        };
        let (id, name) = tidy.split_once('/').ok_or_else(missing)?;
        let id: u64 = id.parse().map_err(|_| missing())?;
        let record = match self.read_record(&self.folder().join(format!("{id}.json")), id) {
            Ok(record) => record,
            Err(Halt::Failed(failure)) if failure.kind == FailureKind::BadRequest => return Err(missing()),
            Err(Halt::Failed(failure)) => return Err(failure),
            Err(Halt::Unanswered(reason)) => {
                return Err(Failure { kind: FailureKind::Io, message: reason, hint: None });
            }
        };
        let hash = record
            .pictures
            .get(name)
            .or_else(|| record.files.get(name).filter(|kept| kept.stored).map(|kept| &kept.hash))
            .ok_or_else(missing)?;
        match self.get(hash, name, crate::project::IMAGE_LIMIT) {
            Ok(bytes) => Ok(bytes),
            Err(Halt::Failed(failure)) => Err(failure),
            Err(Halt::Unanswered(reason)) => {
                Err(Failure { kind: FailureKind::Io, message: reason, hint: None })
            }
        }
    }

    // Taking a snapshot.

    /// The records, with an accepted state made from the folder now when there is none yet.
    fn ensured(&self) -> Result<Vec<Record>, Halt> {
        let records = self.records()?;
        if records.iter().any(|record| is_accepted(record.kind)) {
            return Ok(records);
        }
        let request = records.last().and_then(|record| record.request.clone());
        self.take(SnapshotKind::FirstOpen, request, &records)?;
        self.records()
    }

    /// A copy of the folder now, with the playtests run just before it, written as a record.
    fn take(&self, kind: SnapshotKind, request: Option<Request>, records: &[Record]) -> Result<Record, Halt> {
        let started = Instant::now();
        // The size is checked before anything is run or copied: a project too large is never half copied.
        self.walk()?;
        let (playtests, pictures, pictures_added) = self.record_playtests()?;
        let copy = self.copy_now(true)?;
        let record = Record {
            layout: LAYOUT,
            id: next_id(records),
            kind,
            at_ms: now_ms(),
            request,
            engine: self.engine(),
            whole: true,
            added_bytes: copy.new.values().sum::<u64>() + pictures_added,
            took_ms: since(started),
            files: copy.files,
            playtests: Some(playtests),
            pictures,
        };
        self.write_record(&record)?;
        self.let_go(false)?;
        Ok(record)
    }

    fn engine(&self) -> Option<String> {
        self.way.engine().value().map(|engine| engine.version)
    }

    /// Run the playtests and keep the pictures their answer names, as they are right after the run.
    fn record_playtests(&self) -> Result<Recorded, Halt> {
        let _running = self.testing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let answer = self.way.playtests(self.root, None);
        let mut pictures = BTreeMap::new();
        let mut added = 0;
        if let Answer::Ok { value } = &answer {
            let named = value.playtests.iter().flat_map(|playtest| &playtest.pictures).flat_map(|check| {
                [Some(&check.reference), check.actual.as_ref(), check.difference.as_ref()]
                    .into_iter()
                    .flatten()
            });
            for image in named.filter(|image| image.store == ImageStore::Project) {
                // A picture that is not there, leads out or is too large is simply not kept.
                let Ok(checked) = paths::inside(self.root, &image.path) else { continue };
                let size = fs::metadata(&checked.file).map(|meta| meta.len()).unwrap_or(u64::MAX);
                if size > crate::project::IMAGE_LIMIT || pictures.contains_key(&checked.relative) {
                    continue;
                }
                if let Some(Content::Bytes(bytes)) =
                    read_stable(&checked.file, &checked.relative, self.limits.file)?
                {
                    let hash = hash_of(&bytes);
                    if self.put(&hash, &bytes)? {
                        added += bytes.len() as u64;
                    }
                    pictures.insert(checked.relative, hash);
                }
            }
        }
        Ok((answer, pictures, added))
    }

    /// Every file of the game now, by its path: its size from the folder, not yet read.
    fn walk(&self) -> Result<(Found, Vec<FileNote>), Halt> {
        fn visit(
            store: &Store<'_>,
            folder: &Path,
            files: &mut Found,
            notes: &mut Vec<FileNote>,
        ) -> Result<(), Halt> {
            let entries = match fs::read_dir(folder) {
                Ok(entries) => entries,
                // A folder that went while it was looked at is simply not there.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound && folder != store.root => {
                    return Ok(());
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Err(Halt::Failed(Failure {
                        kind: FailureKind::Io,
                        message: "The project's folder is gone.".into(),
                        hint: None,
                    }));
                }
                Err(error) => return Err(io(&words_lossy(store.root, folder), &error).into()),
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let Ok(relative) = path.strip_prefix(store.root) else { continue };
                if !store.way.concerns(relative) {
                    continue;
                }
                let Some(name) = words(relative) else {
                    notes.push(note(
                        &relative.to_string_lossy().replace('\\', "/"),
                        "Its name is not text the studio can keep.",
                    ));
                    continue;
                };
                let Ok(kind) = entry.file_type() else { continue };
                if kind.is_symlink() {
                    notes.push(note(&name, "It is a link; the studio does not follow or keep links."));
                } else if kind.is_dir() {
                    visit(store, &path, files, notes)?;
                } else if kind.is_file() {
                    let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
                    files.insert(name, (path, size));
                    if files.len() > store.limits.files {
                        return Err(Halt::Unanswered(format!(
                            "This project has more than {} files; the studio keeps snapshots of projects up to that many, so it cannot show what changed.",
                            thousands(store.limits.files as u64)
                        )));
                    }
                }
            }
            Ok(())
        }
        let mut files = BTreeMap::new();
        let mut notes = Vec::new();
        visit(self, self.root, &mut files, &mut notes)?;
        // A folder is read in the order its system gives, which Linux does not sort: the notes are
        // put in the order of their paths, the same on every system.
        in_path_order(&mut notes);
        let total: u64 = files.values().map(|(_, size)| *size).filter(|size| *size <= self.limits.file).sum();
        if total > self.limits.project {
            return Err(Halt::Unanswered(format!(
                "This project's files are {}; the studio keeps snapshots of projects up to {}, so it cannot show what changed.",
                megabytes(total),
                megabytes(self.limits.project)
            )));
        }
        Ok((files, notes))
    }

    /// The folder now: every file of the game read and named by its content, and kept in the
    /// store when `store` is true.
    fn copy_now(&self, store: bool) -> Result<Copy, Halt> {
        let (found, notes) = self.walk()?;
        let mut copy = Copy { notes, ..Copy::default() };
        for (name, (file, _)) in found {
            let kept = match read_stable(&file, &name, self.limits.file)? {
                // Gone since it was found: it is not there now.
                None => continue,
                Some(Content::Bytes(bytes)) => {
                    let hash = hash_of(&bytes);
                    if store && self.put(&hash, &bytes)? {
                        copy.new.insert(hash.clone(), bytes.len() as u64);
                    }
                    Kept { text: is_text(&bytes), hash, size: bytes.len() as u64, stored: true }
                }
                Some(Content::Large { hash, size }) => {
                    copy.notes.push(note(
                        &name,
                        format!(
                            "It is {}; the studio keeps files up to {}, so it can tell that it changed but cannot put it back.",
                            megabytes(size),
                            megabytes(self.limits.file)
                        ),
                    ));
                    Kept { hash, size, stored: false, text: false }
                }
            };
            copy.files.insert(name, kept);
        }
        // The notes of files too large to keep join the walk's: the whole list stays in path order.
        in_path_order(&mut copy.notes);
        Ok(copy)
    }

    /// Let the oldest snapshots go past `KEPT`, and the copies no record names any more. Copies
    /// are also collected when `collect` is true.
    fn let_go(&self, collect: bool) -> Result<(), Halt> {
        let records = self.records()?;
        let current = accepted(&records).map(|record| record.id).ok();
        let mut order: Vec<&Record> = records.iter().filter(|record| Some(record.id) != current).collect();
        // Not accepted first, then accepted; the oldest first within each.
        order.sort_by_key(|record| (is_accepted(record.kind), record.id));
        let excess = records.len().saturating_sub(self.limits.kept + 1);
        for record in order.iter().take(excess) {
            let _ = fs::remove_file(self.folder().join(format!("{}.json", record.id)));
        }
        if excess > 0 || collect { self.collect() } else { Ok(()) }
    }

    /// Remove every copy no record names, and anything left half written.
    fn collect(&self) -> Result<(), Halt> {
        let records = self.records()?;
        let used: BTreeSet<&str> = records
            .iter()
            .flat_map(|record| {
                record
                    .files
                    .values()
                    .filter(|kept| kept.stored)
                    .map(|kept| kept.hash.as_str())
                    .chain(record.pictures.values().map(String::as_str))
            })
            .collect();
        let Ok(folders) = fs::read_dir(self.folder().join("objects")) else { return Ok(()) };
        for folder in folders.flatten() {
            let start = folder.file_name().to_string_lossy().into_owned();
            let Ok(objects) = fs::read_dir(folder.path()) else { continue };
            for object in objects.flatten() {
                let hash = format!("{start}{}", object.file_name().to_string_lossy());
                if !used.contains(hash.as_str()) {
                    let _ = fs::remove_file(object.path());
                }
            }
        }
        Ok(())
    }

    // Putting a file back.

    /// Put one file back as accepted: true when it was written, false when it was added since
    /// and was removed. The reason, in words, when it was left as it is.
    fn put_back(&self, accepted: &Record, name: &str, seen: Option<&str>) -> Result<bool, String> {
        if !self.way.concerns(Path::new(name)) {
            return Err("It is not a file of the game, so the studio does not touch it.".into());
        }
        let here = self.here(name).map_err(message)?;
        let now = match &here {
            Some(file) => {
                read_stable(file, name, self.limits.file).map_err(message)?.map(|content| content.hash())
            }
            None => None,
        };
        let before = accepted.files.get(name);
        if now.as_deref() == before.map(|kept| kept.hash.as_str()) {
            return Err("It is already as you accepted it.".into());
        }
        if now.as_deref() != seen {
            return Err(CHANGED_AGAIN.into());
        }
        match (before, here) {
            (Some(kept), _) if !kept.stored => {
                Err("It was too large for the studio to keep, so it cannot be put back.".into())
            }
            (Some(kept), _) => {
                let bytes = self.get(&kept.hash, name, self.limits.file).map_err(message)?;
                write_back(self.root, name, &bytes).map_err(|failure| failure.message)?;
                Ok(true)
            }
            (None, Some(file)) => {
                fs::remove_file(&file).map_err(|error| format!("It could not be removed: {error}."))?;
                Ok(false)
            }
            (None, None) => Err("It is not there.".into()),
        }
    }

    /// The file at `name` now, when it is a file (not a link, not a folder) reached through real
    /// folders inside the project.
    fn here(&self, name: &str) -> Result<Option<PathBuf>, Halt> {
        let mut at = self.root.to_path_buf();
        let parts: Vec<&str> = name.split('/').collect();
        for (index, part) in parts.iter().enumerate() {
            at.push(part);
            let last = index + 1 == parts.len();
            match fs::symlink_metadata(&at) {
                Ok(meta) if last && meta.is_file() => return Ok(Some(at)),
                Ok(meta) if !last && meta.is_dir() => {}
                Ok(_) => return Ok(None),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(io(name, &error).into()),
            }
        }
        Ok(None)
    }

    // The store of copies.

    /// Keep a content under its name. True when it was not kept before.
    fn put(&self, hash: &str, bytes: &[u8]) -> Result<bool, Halt> {
        let object = self.object(hash);
        if object.is_file() {
            return Ok(false);
        }
        let folder = object.parent().unwrap_or(self.root);
        fs::create_dir_all(folder).map_err(|error| io("the studio's snapshots", &error))?;
        let beside = folder.join(format!(".{}.{}", &hash[2..], unique()));
        fs::write(&beside, bytes).and_then(|()| fs::rename(&beside, &object)).map_err(|error| {
            let _ = fs::remove_file(&beside);
            io("the studio's snapshots", &error)
        })?;
        Ok(true)
    }

    /// A kept content, checked against its name.
    fn get(&self, hash: &str, name: &str, limit: u64) -> Result<Vec<u8>, Halt> {
        let object = self.object(hash);
        let size = fs::metadata(&object).map_err(|_| tampered(name))?.len();
        if size > limit {
            return Err(tampered(name));
        }
        let bytes = fs::read(&object).map_err(|error| io(name, &error))?;
        if hash_of(&bytes) != hash {
            return Err(tampered(name));
        }
        Ok(bytes)
    }

    // The records.

    /// Every record, oldest first, each checked.
    fn records(&self) -> Result<Vec<Record>, Halt> {
        let entries = match fs::read_dir(self.folder()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io("the studio's snapshots", &error).into()),
        };
        let mut records = Vec::new();
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(id) = file_name.to_str().and_then(|name| name.strip_suffix(".json")) else { continue };
            let Ok(id) = id.parse::<u64>() else { continue };
            records.push(self.read_record(&entry.path(), id)?);
        }
        records.sort_by_key(|record| record.id);
        Ok(records)
    }

    fn read_record(&self, file: &Path, id: u64) -> Result<Record, Halt> {
        let unreadable = |why: String| {
            Halt::Failed(Failure {
                kind: FailureKind::Io,
                message: format!("The studio's snapshot {id} of this project cannot be read: {why}"),
                hint: Some(RESTART.into()),
            })
        };
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(bad(format!("The studio no longer keeps snapshot {id}.")));
            }
            Err(error) => return Err(unreadable(format!("{error}."))),
        };
        let value: Value = serde_json::from_str(&text).map_err(|error| unreadable(format!("{error}.")))?;
        let layout = value.get("layout").and_then(Value::as_u64);
        if layout != Some(LAYOUT) {
            return Err(Halt::Failed(Failure {
                kind: FailureKind::UnknownLayout,
                message: format!(
                    "The studio's snapshot {id} of this project is in layout {}; this studio reads layout {LAYOUT}.",
                    layout.map_or_else(|| "none".into(), |layout| layout.to_string())
                ),
                hint: Some(RESTART.into()),
            }));
        }
        let record: Record =
            serde_json::from_value(value).map_err(|error| unreadable(format!("{error}.")))?;
        // Written by the studio, yet in a folder anything can write: every name is checked again.
        let names_ok = record
            .files
            .keys()
            .chain(record.pictures.keys())
            .all(|path| paths::tidy(path).as_deref() == Ok(path));
        let hashes_ok =
            record.files.values().map(|kept| &kept.hash).chain(record.pictures.values()).all(|hash| {
                hash.len() == 64
                    && hash.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
            });
        if record.id != id || !names_ok || !hashes_ok {
            return Err(unreadable("it names a file or a copy in a way the studio never writes.".into()));
        }
        Ok(record)
    }

    fn write_record(&self, record: &Record) -> Result<(), Halt> {
        let folder = self.folder();
        fs::create_dir_all(&folder).map_err(|error| io("the studio's snapshots", &error))?;
        let ignore = folder.join(".gitignore");
        if !ignore.is_file() {
            let _ = fs::write(
                &ignore,
                "# GameStudio16x's snapshots of this project belong to this machine.\n*\n",
            );
        }
        let text =
            serde_json::to_string(record).map_err(|error| io("the studio's snapshots", &error.into()))?;
        let file = folder.join(format!("{}.json", record.id));
        let beside = folder.join(format!(".{}.json.{}", record.id, unique()));
        fs::write(&beside, text).and_then(|()| fs::rename(&beside, &file)).map_err(|error| {
            let _ = fs::remove_file(&beside);
            Halt::Failed(io("the studio's snapshots", &error))
        })
    }
}

/// The key of a group with no interval in the snapshots kept.
const EARLIER: &str = "earlier";
const CHANGED_AGAIN: &str = "It changed again since you looked; look at it again first.";
const TOO_LONG: &str = "It is larger than the 1 MiB the studio shows as text.";
const RESTART: &str =
    "Remove the folder .gamestudio16x/snapshots to start again from the files as they are now.";

/// The key of each interval of the timeline, from one snapshot to the next (or to now): the
/// request that ran during it; for a run of intervals when none ran, `hand:` and its first
/// snapshot; for an interval over snapshots that were let go, `gap:` and its first snapshot, as
/// the studio cannot say what ran then.
fn interval_keys(timeline: &[&Record], present: &BTreeSet<u64>) -> Vec<String> {
    let newest = present.last().copied().unwrap_or(0);
    let mut keys: Vec<String> = Vec::with_capacity(timeline.len());
    for (index, record) in timeline.iter().enumerate() {
        let until = timeline.get(index + 1).map_or(newest, |next| next.id.saturating_sub(1));
        let gap = (record.id + 1..=until).any(|id| !present.contains(&id));
        let run = |kind: &str| match keys.last() {
            Some(previous) if previous.starts_with(kind) => previous.clone(),
            _ => format!("{kind}{}", record.id),
        };
        let key = match &record.request {
            _ if gap => run("gap:"),
            Some(request) => format!("request:{}", request.id),
            None => run("hand:"),
        };
        keys.push(key);
    }
    keys
}

/// The last accepted snapshot.
fn accepted(records: &[Record]) -> Result<&Record, Halt> {
    records.iter().rev().find(|record| is_accepted(record.kind)).ok_or_else(|| {
        Halt::Failed(Failure {
            kind: FailureKind::Io,
            message: "The studio has no accepted state of this project.".into(),
            hint: None,
        })
    })
}

fn is_accepted(kind: SnapshotKind) -> bool {
    matches!(kind, SnapshotKind::FirstOpen | SnapshotKind::Accepted | SnapshotKind::AcceptedInPart)
}

fn info(record: &Record) -> SnapshotInfo {
    SnapshotInfo {
        id: record.id.to_string(),
        kind: record.kind,
        at_ms: record.at_ms,
        request: record.request.clone(),
        engine: record.engine.clone(),
        files: record.files.len() as u64,
        added_bytes: record.added_bytes,
        took_ms: record.took_ms,
    }
}

/// The playtests a snapshot recorded, with each picture of the project read from the snapshot.
fn seen(record: &Record) -> Option<Answer<Playtests>> {
    record.playtests.clone().map(|answer| {
        answer.map(|mut playtests| {
            let refs = playtests.playtests.iter_mut().flat_map(|playtest| &mut playtest.pictures).flat_map(
                |check| {
                    [Some(&mut check.reference), check.actual.as_mut(), check.difference.as_mut()]
                        .into_iter()
                        .flatten()
                },
            );
            for image in refs.filter(|image| image.store == ImageStore::Project) {
                *image =
                    ImageRef { store: ImageStore::Snapshot, path: format!("{}/{}", record.id, image.path) };
            }
            playtests
        })
    })
}

fn next_id(records: &[Record]) -> u64 {
    records.last().map_or(1, |record| record.id + 1)
}

fn check_request(request: &Request) -> Result<(), Halt> {
    let id_ok =
        !request.id.is_empty() && request.id.len() <= 128 && !request.id.chars().any(char::is_control);
    if !id_ok {
        return Err(bad("A request's id is 1 to 128 characters, none of them a control character.".into()));
    }
    if request.words.len() > WORDS_AT_MOST {
        return Err(bad(format!("A request's words are kept up to {} KiB.", WORDS_AT_MOST / 1024)));
    }
    Ok(())
}

fn file_kind(path: &str, before: Option<&Kept>, after: Option<&Kept>) -> FileKind {
    if is_picture(path) {
        FileKind::Picture
    } else if before.is_none_or(|kept| kept.text) && after.is_none_or(|kept| kept.text) {
        FileKind::Text
    } else {
        FileKind::Other
    }
}

/// A picture the screens can show, by its name.
fn is_picture(path: &str) -> bool {
    let extension = path.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase());
    matches!(extension.as_deref(), Some("png" | "jpg" | "jpeg" | "gif" | "webp"))
}

fn is_text(bytes: &[u8]) -> bool {
    bytes.len() as u64 <= crate::project::FILE_LIMIT
        && !bytes.contains(&0)
        && std::str::from_utf8(bytes).is_ok()
}

fn text_of(bytes: Vec<u8>) -> Result<String, &'static str> {
    if bytes.len() as u64 > crate::project::FILE_LIMIT {
        return Err(TOO_LONG);
    }
    match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => Ok(text),
        _ => Err("It is not text."),
    }
}

impl Content {
    fn hash(&self) -> String {
        match self {
            Content::Bytes(bytes) => hash_of(bytes),
            Content::Large { hash, .. } => hash.clone(),
        }
    }
}

/// A file read whole (or, past `limit`, only named), and read again when it changed while it was
/// read. None when it is not a file there any more.
fn read_stable(file: &Path, name: &str, limit: u64) -> Result<Option<Content>, Halt> {
    for _ in 0..TRIES {
        let before = match fs::symlink_metadata(file) {
            Ok(meta) if meta.is_file() => meta,
            Ok(_) => return Ok(None),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io(name, &error).into()),
        };
        let read = if before.len() > limit {
            hash_stream(file).map(|(hash, size)| Content::Large { hash, size })
        } else {
            fs::read(file).map(Content::Bytes)
        };
        let content = match read {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io(name, &error).into()),
        };
        #[cfg(test)]
        tests::while_reading(file);
        let after = match fs::symlink_metadata(file) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io(name, &error).into()),
        };
        let size = match &content {
            Content::Bytes(bytes) => bytes.len() as u64,
            Content::Large { size, .. } => *size,
        };
        if same_file(&before, &after) && size == after.len() {
            return Ok(Some(content));
        }
    }
    Err(Halt::Failed(Failure {
        kind: FailureKind::Io,
        message: format!("`{name}` kept changing while the studio copied it, so the snapshot was not taken."),
        hint: Some("Wait until nothing is writing to the project, then try again.".into()),
    }))
}

fn same_file(before: &fs::Metadata, after: &fs::Metadata) -> bool {
    #[cfg(unix)]
    let same_inode = {
        use std::os::unix::fs::MetadataExt;
        before.ino() == after.ino() && before.dev() == after.dev()
    };
    #[cfg(not(unix))]
    let same_inode = true;
    after.is_file()
        && same_inode
        && before.len() == after.len()
        && before.modified().ok() == after.modified().ok()
}

/// Write a file of the project whole: into a file beside it, then renamed over it.
fn write_back(root: &Path, name: &str, bytes: &[u8]) -> Result<(), Failure> {
    let target = paths::writable(root, name, true)?;
    let folder = target.parent().unwrap_or(root);
    let file_name = target.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let beside = folder.join(format!(".{file_name}.gamestudio16x-{}", unique()));
    let failed = |error: std::io::Error| {
        let _ = fs::remove_file(&beside);
        io(name, &error)
    };
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&beside).map_err(failed)?;
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(failed)?;
    drop(file);
    fs::rename(&beside, &target).map_err(failed)
}

fn hash_of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hash_stream(file: &Path) -> std::io::Result<(String, u64)> {
    let mut reader = fs::File::open(file)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    let mut size = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size += read as u64;
    }
    Ok((hex(&hasher.finalize()), size))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A name no other file of this process takes: for files written beside their place.
fn unique() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("{}-{}.writing", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_millis() as u64).unwrap_or(0)
}

fn since(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 10_000.0).round() / 10.0
}

/// A relative path in the studio's words: parts joined with `/`. None when a part is not text.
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

/// Notes in the order of their paths, as the studio writes them: the same on every system.
fn in_path_order(notes: &mut [FileNote]) {
    notes.sort_by(|a, b| a.path.cmp(&b.path));
}

fn words_lossy(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).map(|relative| relative.to_string_lossy().replace('\\', "/")).unwrap_or_default()
}

/// Bytes for people, in the units the studio's other limits use: "412 KiB", "1.2 MiB", "512 MiB".
fn megabytes(bytes: u64) -> String {
    const MIB: u64 = 1024 * 1024;
    if bytes < MIB {
        format!("{} KiB", bytes.div_ceil(1024))
    } else if bytes < 10 * MIB {
        format!("{:.1} MiB", bytes as f64 / MIB as f64)
    } else {
        format!("{} MiB", bytes.div_ceil(MIB))
    }
}

fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn note(path: &str, reason: impl Into<String>) -> FileNote {
    FileNote { path: path.into(), reason: reason.into() }
}

fn message(halt: Halt) -> String {
    match halt {
        Halt::Unanswered(reason) => reason,
        Halt::Failed(failure) => failure.message,
    }
}

fn bad(message: String) -> Halt {
    Halt::Failed(Failure { kind: FailureKind::BadRequest, message, hint: None })
}

fn tampered(name: &str) -> Halt {
    Halt::Failed(Failure {
        kind: FailureKind::Io,
        message: format!(
            "The studio's copy of `{name}` was changed outside the studio, so it cannot be trusted."
        ),
        hint: Some(RESTART.into()),
    })
}

fn io(what: &str, error: &std::io::Error) -> Failure {
    let what = if what.is_empty() { "the project's folder" } else { what };
    Failure {
        kind: FailureKind::Io,
        message: format!("`{what}` could not be read or written: {error}."),
        hint: None,
    }
}

#[cfg(test)]
mod tests;
