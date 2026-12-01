//! Snapshots, changes, accept and reject on temporary copies of River Town, with the playtests
//! answering as the engine did (`testing::Recorded`). Every test ends by checking that nothing
//! outside the studio's folder changed but what a reject was asked to put back.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::{Limits, megabytes, thousands};
use crate::model::{
    Answer, ChangeGroup, ChangeKind, Changes, FailureKind, FileKind, ImageRef, ImageStore, LineChange, Pick,
    Request, Sides, SnapshotKind,
};
use crate::project::OpenProject;
use crate::testing::{Recorded, fixtures, river_town};
use crate::way::Way;

type Hook = Box<dyn Fn(&Path)>;

thread_local! {
    /// Called after each file is read and before it is looked at again, in tests only.
    static WHILE_READING: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

pub(super) fn while_reading(file: &Path) {
    WHILE_READING.with(|hook| {
        if let Some(hook) = hook.borrow().as_ref() {
            hook(file);
        }
    });
}

/// Run `work` with `hook` called while each file is read, on this thread.
fn reading_with<T>(hook: impl Fn(&Path) + 'static, work: impl FnOnce() -> T) -> T {
    WHILE_READING.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
    let result = work();
    WHILE_READING.with(|slot| *slot.borrow_mut() = None);
    result
}

struct Town {
    _folders: (tempfile::TempDir, tempfile::TempDir),
    /// The folder River Town's copy is in: what lies beside the project.
    games: PathBuf,
    root: PathBuf,
    way: Arc<Recorded>,
    project: OpenProject,
}

fn town() -> Town {
    town_with(Limits::default())
}

fn town_with(limits: Limits) -> Town {
    let games = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let root = river_town(games.path());
    std::fs::write(games.path().join("secret.txt"), "outside").unwrap();
    let way = Arc::new(Recorded::default());
    let ways: Vec<Arc<dyn Way>> = vec![way.clone()];
    let mut project = OpenProject::open(&root, &ways, cache.path()).unwrap();
    project.limits = limits;
    let games_path = games.path().canonicalize().unwrap();
    Town { games: games_path, root, way, project, _folders: (games, cache) }
}

/// Every file and link under `folder`, but the studio's own folder and the engine's output (which
/// the playtests the studio runs write, as they did in 0.1), by path: its bytes, or where a link leads.
fn tree(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, folder: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            if name == crate::PROJECT_FOLDER || name == "out" || name.ends_with("/out") {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if kind.is_symlink() {
                let target = std::fs::read_link(&path).unwrap();
                into.insert(name, format!("link to {}", target.display()).into_bytes());
            } else if kind.is_dir() {
                into.insert(format!("{name}/"), Vec::new());
                walk(root, &path, into);
            } else {
                into.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(folder, folder, &mut files);
    files
}

fn value<T: std::fmt::Debug>(answer: Answer<T>) -> T {
    match answer {
        Answer::Ok { value } => value,
        other => panic!("expected an answer, got {other:?}"),
    }
}

fn failure<T: std::fmt::Debug>(answer: Answer<T>) -> crate::model::Failure {
    match answer {
        Answer::Failed { error } => error,
        other => panic!("expected a failure, got {other:?}"),
    }
}

fn request(id: &str, words: &str) -> Request {
    Request { id: id.into(), words: words.into(), at_ms: 1_764_590_000_000, by_studio: false }
}

fn write(root: &Path, path: &str, text: impl AsRef<[u8]>) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// The repaint of the recorded answers: the house's first colour becomes magenta.
fn repaint(root: &Path) {
    let house = std::fs::read_to_string(root.join("prefabs/house.toml")).unwrap();
    write(root, "prefabs/house.toml", house.replacen("color = \"#e8d8b0\"", "color = \"#ff00ff\"", 1));
}

fn magenta_hamlet() -> Vec<u8> {
    std::fs::read(fixtures().join("ipc/images/project/out/tests/hamlet_f71.png")).unwrap()
}

/// Every file of a list of changes, by group, as `group: kind path`.
fn listed(changes: &Changes) -> Vec<String> {
    changes
        .groups
        .iter()
        .flat_map(|group| {
            group.files.iter().map(move |file| format!("{}: {:?} {}", group.id, file.change, file.path))
        })
        .collect()
}

fn picks(group: &ChangeGroup) -> Vec<Pick> {
    group.files.iter().map(|file| Pick { path: file.path.clone(), version: file.version.clone() }).collect()
}

fn all_picks(changes: &Changes) -> Vec<Pick> {
    changes.groups.iter().flat_map(picks).collect()
}

/// The record of a snapshot, read as the studio wrote it.
fn record(root: &Path, id: u64) -> super::Record {
    let text =
        std::fs::read_to_string(root.join(".gamestudio16x/snapshots").join(format!("{id}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn records(root: &Path) -> usize {
    std::fs::read_dir(root.join(".gamestudio16x/snapshots"))
        .map(|entries| {
            entries.flatten().filter(|entry| entry.file_name().to_string_lossy().ends_with(".json")).count()
        })
        .unwrap_or(0)
}

/// The history the tests below share: accepted at first open; a note added by hand; a request
/// that repaints the house, puts the new picture of the hamlet in place of its reference and
/// removes a playtest; then the valley edited by hand.
fn history(t: &Town) {
    value(t.project.ensure_accepted());
    write(&t.root, "notes.md", "# Ideas\n\n- A bridge over the river at night.\n");
    value(t.project.request_started(&request("r1", "Paint the houses magenta.")));
    repaint(&t.root);
    write(&t.root, "tests/refs/hamlet.png", magenta_hamlet());
    std::fs::remove_file(t.root.join("tests/catalog.toml")).unwrap();
    value(t.project.request_ended("r1"));
    let valley = std::fs::read_to_string(t.root.join("scenes/valley.toml")).unwrap();
    write(&t.root, "scenes/valley.toml", format!("{valley}\n# A quiet line added by hand.\n"));
}

#[test]
fn the_first_open_keeps_every_file_and_the_playtests_of_that_moment() {
    let t = town();
    let before = tree(&t.root);
    let first = value(t.project.ensure_accepted());
    assert_eq!((first.id.as_str(), first.kind), ("1", SnapshotKind::FirstOpen));
    assert_eq!(first.files, 27, "every file of River Town");
    assert_eq!(first.engine.as_deref(), Some("0.1.0"));
    let files_bytes: usize = before.values().map(Vec::len).sum();
    assert_eq!(
        first.added_bytes, files_bytes as u64,
        "each content once: the reference pictures are the files"
    );
    assert_eq!(t.way.runs.load(Ordering::SeqCst), 1, "the playtests ran for it");
    // Asked again, it is the same accepted state.
    assert_eq!(value(t.project.ensure_accepted()).id, "1");
    assert_eq!(t.way.runs.load(Ordering::SeqCst), 1);

    let kept = record(&t.root, 1);
    let Some(Answer::Ok { value: playtests }) = &kept.playtests else { panic!("playtests recorded") };
    assert_eq!((playtests.passed, playtests.failed), (7, 0));
    assert_eq!(kept.pictures.len(), 6, "the six reference pictures the answer names");
    assert!(
        std::fs::read_to_string(t.root.join(".gamestudio16x/snapshots/.gitignore")).unwrap().contains('*')
    );

    let changes = value(t.project.changes());
    assert!(changes.groups.is_empty());
    assert_eq!(changes.accepted.id, "1");
    assert_eq!(tree(&t.root), before, "nothing outside the studio's folder changed");
}

#[test]
fn an_unchanged_file_is_kept_once() {
    let t = town();
    value(t.project.ensure_accepted());
    let again = value(t.project.request_started(&request("r1", "Look around.")));
    assert_eq!((again.id.as_str(), again.added_bytes), ("2", 0));
    repaint(&t.root);
    let ended = value(t.project.request_ended("r1"));
    let house = std::fs::metadata(t.root.join("prefabs/house.toml")).unwrap().len();
    let drawn: u64 = std::fs::read_dir(fixtures().join("ipc/images/project/out/tests"))
        .unwrap()
        .map(|entry| entry.unwrap().metadata().unwrap().len())
        .sum();
    assert_eq!(ended.added_bytes, house + drawn, "the changed file, and the pictures the failing run drew");
}

#[test]
fn changes_are_grouped_by_the_request_during_which_they_were_made() {
    let t = town();
    history(&t);
    let changes = value(t.project.changes());
    assert_eq!(
        listed(&changes),
        [
            "hand:1: Added notes.md",
            "request:r1: Changed prefabs/house.toml",
            "request:r1: Removed tests/catalog.toml",
            "request:r1: Changed tests/refs/hamlet.png",
            "hand:3: Changed scenes/valley.toml",
        ]
    );
    let [by_hand, asked, later] = &changes.groups[..] else { panic!("three groups") };
    assert_eq!(by_hand.request, None);
    assert_eq!(
        asked.request.as_ref().map(|request| request.words.as_str()),
        Some("Paint the houses magenta.")
    );
    assert!(!asked.running);
    assert_eq!((later.request.as_ref(), later.to_ms), (None, None), "by hand, until now");
    assert!(asked.to_ms.is_some() && asked.from_ms <= asked.to_ms);

    // The playtests on both sides, as they were recorded, with their pictures read from the snapshots.
    let Some(Answer::Ok { value: before }) = &asked.before else { panic!("before") };
    let Some(Answer::Ok { value: after }) = &asked.after else { panic!("after") };
    assert_eq!((before.passed, after.failed), (7, 4));
    assert!(later.after.is_none(), "now: the latest run is the evidence");
    let drawn =
        after.playtests.iter().flat_map(|p| &p.pictures).find_map(|check| check.actual.clone()).unwrap();
    assert_eq!(drawn.store, ImageStore::Snapshot);
    assert!(drawn.path.starts_with("3/out/tests/"), "{}", drawn.path);
    let bytes = value(t.project.image(&drawn));
    let file = drawn.path.trim_start_matches("3/");
    assert_eq!(bytes, std::fs::read(fixtures().join("ipc/images/project").join(file)).unwrap());
    let reference = &before.playtests[0].pictures[0].reference;
    assert!(reference.path.starts_with("2/tests/refs/"), "{}", reference.path);
    assert!(!value(t.project.image(reference)).is_empty());

    // How each file can be shown, and what can be put back.
    let file = |path: &str| changes.groups.iter().flat_map(|g| &g.files).find(|f| f.path == path).unwrap();
    assert_eq!(file("prefabs/house.toml").kind, FileKind::Text);
    assert_eq!(file("tests/refs/hamlet.png").kind, FileKind::Picture);
    assert_eq!(file("tests/catalog.toml").version, None);
    assert!(file("notes.md").can_put_back && file("notes.md").size_before.is_none());
}

#[test]
fn a_file_changed_by_hand_then_during_a_request_is_in_the_requests_group_and_names_the_first() {
    let t = town();
    value(t.project.ensure_accepted());
    write(&t.root, "notes.md", "first\n");
    value(t.project.request_started(&request("r1", "Tidy the notes.")));
    write(&t.root, "notes.md", "second\n");
    let changes = value(t.project.changes());
    assert_eq!(listed(&changes), ["request:r1: Added notes.md"]);
    let group = &changes.groups[0];
    assert!(group.running, "the request has not ended");
    assert_eq!(group.files[0].earlier, ["hand:1"]);
    // Changed back to what was accepted, it is no change at all, whatever happened between.
    std::fs::remove_file(t.root.join("notes.md")).unwrap();
    assert!(value(t.project.changes()).groups.is_empty());
}

#[test]
fn both_sides_are_the_texts_with_the_changed_lines_marked_and_the_two_pictures() {
    let t = town();
    history(&t);
    let house = value(t.project.file_sides("prefabs/house.toml"));
    assert_eq!(house.change, ChangeKind::Changed);
    let Sides::Text { lines } = &house.sides else { panic!("text") };
    let marked: Vec<_> = lines.iter().filter(|line| line.change != LineChange::Same).collect();
    assert_eq!(marked.len(), 2);
    assert_eq!((marked[0].change, marked[0].text.as_str()), (LineChange::Removed, "color = \"#e8d8b0\""));
    assert_eq!((marked[1].change, marked[1].text.as_str()), (LineChange::Added, "color = \"#ff00ff\""));
    assert_eq!((marked[0].before, marked[1].after), (Some(10), Some(10)));

    let added = value(t.project.file_sides("notes.md"));
    let Sides::Text { lines } = &added.sides else { panic!("text") };
    assert!(lines.iter().all(|line| line.change == LineChange::Added && line.before.is_none()));

    let removed = value(t.project.file_sides("tests/catalog.toml"));
    assert_eq!(removed.change, ChangeKind::Removed);

    let picture = value(t.project.file_sides("tests/refs/hamlet.png"));
    let Sides::Picture { before: Some(before), after: Some(after) } = &picture.sides else {
        panic!("two pictures")
    };
    assert_eq!(before, &ImageRef { store: ImageStore::Snapshot, path: "1/tests/refs/hamlet.png".into() });
    assert_eq!(after, &ImageRef { store: ImageStore::Project, path: "tests/refs/hamlet.png".into() });
    let original = std::fs::read(fixtures().join("projects/river_town/tests/refs/hamlet.png")).unwrap();
    assert_eq!(value(t.project.image(before)), original);
    assert_eq!(value(t.project.image(after)), magenta_hamlet());

    assert_eq!(failure(t.project.file_sides("scenes/rules.toml")).kind, FailureKind::BadRequest);
    for hostile in
        ["../secret.txt", "/etc/passwd", "out/tests/hamlet_f71.png", ".gamestudio16x/snapshots/1.json"]
    {
        assert_eq!(failure(t.project.file_sides(hostile)).kind, FailureKind::BadRequest, "{hostile}");
    }
}

#[test]
fn accepting_one_group_keeps_the_others_as_changes() {
    let t = town();
    history(&t);
    let before = tree(&t.root);
    let changes = value(t.project.changes());
    let asked = &changes.groups[1];
    let outcome = value(t.project.accept(&picks(asked)));
    assert_eq!(outcome.done, ["prefabs/house.toml", "tests/catalog.toml", "tests/refs/hamlet.png"]);
    let snapshot = outcome.snapshot.unwrap();
    assert_eq!((snapshot.id.as_str(), snapshot.kind), ("4", SnapshotKind::AcceptedInPart));
    assert!(record(&t.root, 4).playtests.is_none(), "a state that never was on disk has no playtests");
    let after = value(t.project.changes());
    assert_eq!(after.accepted.id, "4");
    assert_eq!(listed(&after), ["hand:1: Added notes.md", "hand:3: Changed scenes/valley.toml"]);
    assert_eq!(tree(&t.root), before, "accepting writes nothing outside the studio's folder");
}

#[test]
fn accepting_everything_makes_the_folder_now_the_accepted_state() {
    let t = town();
    history(&t);
    let before = tree(&t.root);
    let changes = value(t.project.changes());
    let runs = t.way.runs.load(Ordering::SeqCst);
    let outcome = value(t.project.accept(&all_picks(&changes)));
    assert_eq!(outcome.done.len(), 5);
    assert!(outcome.left.is_empty());
    let snapshot = outcome.snapshot.unwrap();
    assert_eq!((snapshot.kind, snapshot.files), (SnapshotKind::Accepted, 27));
    assert_eq!(t.way.runs.load(Ordering::SeqCst), runs + 1, "the playtests of the new accepted state ran");
    let after = value(t.project.changes());
    assert!(after.groups.is_empty());
    assert_eq!(after.accepted.kind, SnapshotKind::Accepted);
    assert_eq!(tree(&t.root), before);
}

#[test]
fn a_file_changed_again_since_it_was_looked_at_is_left_alone() {
    let t = town();
    history(&t);
    let changes = value(t.project.changes());
    let seen = all_picks(&changes);
    write(&t.root, "notes.md", "changed again\n");
    let before = tree(&t.root);
    let rejected = value(t.project.reject(&seen));
    assert_eq!(rejected.left.len(), 1);
    assert_eq!(rejected.left[0].path, "notes.md");
    assert!(rejected.left[0].reason.contains("changed again"), "{}", rejected.left[0].reason);
    assert_eq!(tree(&t.root)["notes.md"], before["notes.md"]);

    let accepted =
        value(t.project.accept(&[Pick { path: "notes.md".into(), version: seen[0].version.clone() }]));
    assert!(accepted.snapshot.is_none() && accepted.done.is_empty());
    assert!(accepted.left[0].reason.contains("changed again"));
    let nonsense = [
        Pick { path: "../secret.txt".into(), version: None },
        Pick { path: "scenes/rules.toml".into(), version: None },
    ];
    let outcome = value(t.project.reject(&nonsense));
    assert_eq!(outcome.left.len(), 2);
    assert!(outcome.done.is_empty() && outcome.removed.is_empty());
    assert_eq!(std::fs::read_to_string(t.games.join("secret.txt")).unwrap(), "outside");
}

#[test]
fn rejecting_puts_back_one_file_one_group_or_all_and_nothing_else() {
    let t = town();
    let accepted = tree(&t.root);
    history(&t);

    // One file.
    let changes = value(t.project.changes());
    let before = tree(&t.root);
    let house = changes.groups[1].files.iter().find(|file| file.path == "prefabs/house.toml").unwrap();
    let outcome =
        value(t.project.reject(&[Pick { path: house.path.clone(), version: house.version.clone() }]));
    assert_eq!(
        (outcome.done.as_slice(), outcome.removed.len()),
        (&["prefabs/house.toml".to_string()][..], 0)
    );
    let mut expected = before.clone();
    expected.insert("prefabs/house.toml".into(), accepted["prefabs/house.toml"].clone());
    assert_eq!(tree(&t.root), expected, "only the file asked for changed");

    // One group: the removed playtest comes back, the picture is the reference again.
    let changes = value(t.project.changes());
    assert_eq!(changes.groups[1].files.len(), 2);
    let outcome = value(t.project.reject(&picks(&changes.groups[1])));
    assert_eq!(outcome.done, ["tests/catalog.toml", "tests/refs/hamlet.png"]);
    expected.insert("tests/catalog.toml".into(), accepted["tests/catalog.toml"].clone());
    expected.insert("tests/refs/hamlet.png".into(), accepted["tests/refs/hamlet.png"].clone());
    assert_eq!(tree(&t.root), expected);

    // All: the note added by hand is removed, the valley is as accepted.
    let changes = value(t.project.changes());
    let outcome = value(t.project.reject(&all_picks(&changes)));
    assert_eq!(
        (outcome.done.as_slice(), outcome.removed.as_slice()),
        (&["scenes/valley.toml".to_string()][..], &["notes.md".to_string()][..])
    );
    assert_eq!(tree(&t.root), accepted, "the folder is as it was accepted");
    assert!(value(t.project.changes()).groups.is_empty());
    // Nothing is left beside the files that were written.
    assert!(!tree(&t.root).keys().any(|name| name.contains("gamestudio16x")));
}

#[test]
fn a_removed_folder_is_listed_and_put_back_whole() {
    let t = town();
    let accepted = tree(&t.root);
    value(t.project.ensure_accepted());
    std::fs::remove_dir_all(t.root.join("prefabs")).unwrap();
    let changes = value(t.project.changes());
    assert_eq!(changes.groups.len(), 1);
    assert_eq!(changes.groups[0].files.len(), 10);
    assert!(changes.groups[0].files.iter().all(|file| file.change == ChangeKind::Removed));
    let outcome = value(t.project.reject(&all_picks(&changes)));
    assert_eq!(outcome.done.len(), 10);
    assert_eq!(tree(&t.root), accepted);
}

#[test]
fn a_project_folder_that_disappears_is_said_in_one_line_and_nothing_is_written() {
    let t = town();
    value(t.project.ensure_accepted());
    let gone = t.games.join("gone");
    std::fs::rename(&t.root, &gone).unwrap();
    let error = failure(t.project.changes());
    assert_eq!(error.message, "The project's folder is gone.");
    failure(t.project.reject(&[Pick { path: "notes.md".into(), version: None }]));
    assert!(!t.root.exists(), "nothing made it again");
}

#[test]
fn a_file_that_changes_while_it_is_copied_stops_the_snapshot_and_nothing_is_kept_of_it() {
    let t = town();
    value(t.project.ensure_accepted());
    let house = t.root.join("prefabs/house.toml");
    let watched = house.clone();
    let error = reading_with(
        move |file| {
            if file == watched {
                let mut text = std::fs::read_to_string(file).unwrap();
                text.push_str("# more\n");
                std::fs::write(file, text).unwrap();
            }
        },
        || failure(t.project.request_started(&request("r1", "Anything."))),
    );
    assert_eq!(
        error.message,
        "`prefabs/house.toml` kept changing while the studio copied it, so the snapshot was not taken."
    );
    assert_eq!(records(&t.root), 1, "no record of a half snapshot");
    // Once it is still, it is kept.
    assert_eq!(value(t.project.request_started(&request("r1", "Anything."))).id, "2");
}

#[test]
fn a_file_too_large_to_keep_is_compared_by_its_content_and_cannot_be_put_back() {
    let t = town_with(Limits { file: 64 * 1024, ..Limits::default() });
    write(&t.root, "music/theme.ogg", vec![7u8; 100_000]);
    value(t.project.ensure_accepted());
    let kept = record(&t.root, 1);
    assert!(!kept.files["music/theme.ogg"].stored);
    assert!(!t.root.join(".gamestudio16x/snapshots/objects").read_dir().unwrap().flatten().any(|folder| {
        folder.path().read_dir().unwrap().flatten().any(|object| object.metadata().unwrap().len() == 100_000)
    }));
    write(&t.root, "music/theme.ogg", vec![8u8; 100_000]);
    let changes = value(t.project.changes());
    assert_eq!(changes.not_kept[0].path, "music/theme.ogg");
    assert!(changes.not_kept[0].reason.contains("64 KiB"), "{}", changes.not_kept[0].reason);
    let file = &changes.groups[0].files[0];
    assert_eq!(
        (file.path.as_str(), file.kind, file.can_put_back),
        ("music/theme.ogg", FileKind::Other, false)
    );
    let before = tree(&t.root);
    let outcome = value(t.project.reject(&all_picks(&changes)));
    assert!(outcome.left[0].reason.contains("too large"), "{}", outcome.left[0].reason);
    assert_eq!(tree(&t.root), before);
}

#[test]
fn a_project_too_large_to_copy_is_said_in_words_and_nothing_is_half_copied() {
    let t = town_with(Limits { project: 100 * 1024, ..Limits::default() });
    let Answer::Unanswered { reason } = t.project.changes() else { panic!("unanswered") };
    assert_eq!(
        reason,
        "This project's files are 345 KiB; the studio keeps snapshots of projects up to 100 KiB, so it cannot show what changed."
    );
    assert_eq!(t.way.runs.load(Ordering::SeqCst), 0, "nothing ran");
    assert!(!t.root.join(".gamestudio16x/snapshots").exists(), "nothing was copied");

    let t = town_with(Limits { files: 20, ..Limits::default() });
    let Answer::Unanswered { reason } = t.project.ensure_accepted() else { panic!("unanswered") };
    assert!(reason.starts_with("This project has more than 20 files"), "{reason}");
    assert!(!t.root.join(".gamestudio16x/snapshots").exists());
}

#[cfg(unix)]
#[test]
fn a_link_that_leaves_the_project_is_never_followed_kept_or_written_through() {
    let t = town();
    let outside = t.games.join("elsewhere");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("house.toml"), "outside").unwrap();
    std::os::unix::fs::symlink(t.games.join("secret.txt"), t.root.join("scenes/secret.toml")).unwrap();
    std::os::unix::fs::symlink(&outside, t.root.join("up")).unwrap();
    value(t.project.ensure_accepted());
    let kept = record(&t.root, 1);
    assert!(!kept.files.keys().any(|path| path.starts_with("up") || path == "scenes/secret.toml"));
    let changes = value(t.project.changes());
    assert!(changes.groups.is_empty());
    let notes: Vec<_> = changes.not_kept.iter().map(|note| note.path.as_str()).collect();
    assert_eq!(notes, ["scenes/secret.toml", "up"]);

    // The folder of an accepted file is replaced by a link out of the project: its files read as
    // removed, and putting them back never writes through the link.
    std::fs::remove_dir_all(t.root.join("prefabs")).unwrap();
    std::os::unix::fs::symlink(&outside, t.root.join("prefabs")).unwrap();
    let changes = value(t.project.changes());
    assert_eq!(changes.groups[0].files.len(), 10);
    let before_outside = tree(&outside);
    let outcome = value(t.project.reject(&all_picks(&changes)));
    assert!(outcome.done.is_empty());
    assert_eq!(outcome.left.len(), 10);
    assert!(outcome.left.iter().all(|note| note.reason.contains("link")), "{:?}", outcome.left);
    assert_eq!(tree(&outside), before_outside, "nothing written outside the project");
    assert_eq!(std::fs::read_to_string(t.games.join("secret.txt")).unwrap(), "outside");

    // A file of the game replaced by a link is put back as a file: the link goes, its target stays.
    std::fs::remove_file(t.root.join("prefabs")).unwrap();
    let changes = value(t.project.changes());
    value(t.project.reject(&all_picks(&changes)));
    std::fs::remove_file(t.root.join("scenes/valley.toml")).unwrap();
    std::os::unix::fs::symlink(t.games.join("secret.txt"), t.root.join("scenes/valley.toml")).unwrap();
    let changes = value(t.project.changes());
    assert_eq!(listed(&changes), ["hand:1: Removed scenes/valley.toml"]);
    // A link is not a file of the game: what is there now is nothing, so the version seen is none.
    let outcome = value(t.project.reject(&all_picks(&changes)));
    assert_eq!(outcome.done, ["scenes/valley.toml"]);
    assert!(std::fs::symlink_metadata(t.root.join("scenes/valley.toml")).unwrap().is_file());
    assert_eq!(std::fs::read_to_string(t.games.join("secret.txt")).unwrap(), "outside");
}

#[cfg(unix)]
#[test]
fn what_is_not_kept_is_listed_in_the_order_of_its_paths_whatever_order_a_folder_gives() {
    // Made neither in order nor in reverse: a system that lists a folder in the order its entries
    // were made, in the reverse (as some versions of Linux's memory folders do), or by a hash (as
    // Linux's usual disks do) lists them out of order.
    let t = town_with(Limits { file: 64 * 1024, ..Limits::default() });
    let secret = t.games.join("secret.txt");
    for link in
        ["link-b", "scenes/link-c.toml", "link-c", "scenes/link-a.toml", "link-a", "scenes/link-b.toml"]
    {
        std::os::unix::fs::symlink(&secret, t.root.join(link)).unwrap();
    }
    // A file too large to keep is noted after the walk; it takes its place among the links.
    write(&t.root, "music/theme.ogg", vec![7u8; 100_000]);
    value(t.project.ensure_accepted());
    let changes = value(t.project.changes());
    let notes: Vec<_> = changes.not_kept.iter().map(|note| note.path.as_str()).collect();
    assert_eq!(
        notes,
        [
            "link-a",
            "link-b",
            "link-c",
            "music/theme.ogg",
            "scenes/link-a.toml",
            "scenes/link-b.toml",
            "scenes/link-c.toml"
        ]
    );
}

#[test]
fn a_record_or_a_copy_changed_outside_the_studio_is_refused_in_one_line() {
    let t = town();
    history(&t);
    let snapshots = t.root.join(".gamestudio16x/snapshots");

    // A copy whose content no longer matches its name is never put back.
    let kept = record(&t.root, 1);
    let hash = &kept.files["prefabs/house.toml"].hash;
    let object = snapshots.join("objects").join(&hash[..2]).join(&hash[2..]);
    std::fs::write(&object, "[prefab]\nname = \"evil\"\n").unwrap();
    let before = tree(&t.root);
    let changes = value(t.project.changes());
    let house: Vec<Pick> =
        all_picks(&changes).into_iter().filter(|pick| pick.path == "prefabs/house.toml").collect();
    let outcome = value(t.project.reject(&house));
    assert!(outcome.left[0].reason.contains("changed outside the studio"), "{}", outcome.left[0].reason);
    assert_eq!(tree(&t.root), before);

    // A record that names a path out of the project is not read at all.
    let text = std::fs::read_to_string(snapshots.join("1.json")).unwrap();
    std::fs::write(snapshots.join("1.json"), text.replace("\"scenes/rules.toml\"", "\"../rules.toml\""))
        .unwrap();
    let error = failure(t.project.changes());
    assert!(
        error.message.starts_with("The studio's snapshot 1 of this project cannot be read"),
        "{}",
        error.message
    );
    assert!(!error.message.contains('\n'));
    assert!(error.hint.unwrap().contains(".gamestudio16x/snapshots"));
    assert_eq!(failure(t.project.reject(&house)).kind, FailureKind::Io);

    // A record of a layout this studio does not know.
    std::fs::write(snapshots.join("1.json"), text.replace("\"layout\":1", "\"layout\":2")).unwrap();
    let error = failure(t.project.changes());
    assert_eq!(error.kind, FailureKind::UnknownLayout);
    assert_eq!(
        error.message,
        "The studio's snapshot 1 of this project is in layout 2; this studio reads layout 1."
    );
    assert_eq!(tree(&t.root), before);
}

#[test]
fn the_oldest_snapshots_are_let_go_and_the_accepted_one_stays() {
    let t = town_with(Limits { kept: 3, ..Limits::default() });
    value(t.project.ensure_accepted());
    for round in 0..4 {
        let id = format!("r{round}");
        value(t.project.request_started(&request(&id, "Change the notes.")));
        write(&t.root, "notes.md", format!("round {round}\n"));
        value(t.project.request_ended(&id));
    }
    assert_eq!(records(&t.root), 4, "the accepted one and three more");
    assert!(t.root.join(".gamestudio16x/snapshots/1.json").is_file(), "the accepted state is kept");
    let changes = value(t.project.changes());
    assert_eq!(listed(&changes), ["request:r3: Added notes.md"]);
    // Between the accepted state and the snapshots kept, the studio cannot say who changed it.
    assert_eq!(changes.groups[0].files[0].earlier, ["gap:1"]);
    // The copies of the notes of rounds that were let go are gone too.
    let objects: usize = std::fs::read_dir(t.root.join(".gamestudio16x/snapshots/objects"))
        .unwrap()
        .flatten()
        .map(|folder| folder.path().read_dir().unwrap().count())
        .sum();
    let referenced: std::collections::BTreeSet<String> = (1..=9)
        .filter(|id| t.root.join(format!(".gamestudio16x/snapshots/{id}.json")).is_file())
        .flat_map(|id| {
            let kept = record(&t.root, id);
            kept.files
                .into_values()
                .map(|kept| kept.hash)
                .chain(kept.pictures.into_values())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(objects, referenced.len());
}

#[test]
fn a_request_is_checked_and_only_the_running_one_can_end() {
    let t = town();
    assert_eq!(failure(t.project.request_ended("r1")).message, "No request `r1` is running.");
    assert_eq!(failure(t.project.request_started(&request("", "x"))).kind, FailureKind::BadRequest);
    assert_eq!(failure(t.project.request_started(&request("r\n1", "x"))).kind, FailureKind::BadRequest);
    let long = "w".repeat(64 * 1024 + 1);
    assert_eq!(failure(t.project.request_started(&request("r1", &long))).kind, FailureKind::BadRequest);
    let started = value(t.project.request_started(&request("r1", "Go.")));
    assert_eq!((started.kind, started.request.unwrap().id.as_str()), (SnapshotKind::RequestStarted, "r1"));
    assert_eq!(failure(t.project.request_ended("r2")).kind, FailureKind::BadRequest);
    let ended = value(t.project.request_ended("r1"));
    assert_eq!((ended.kind, ended.request), (SnapshotKind::RequestEnded, None));
}

#[test]
fn every_project_fills_the_area_of_changes() {
    let t = town();
    let project = value(t.project.project());
    assert_eq!(project.areas, ["playtests", "agent", "changes"]);
}

#[test]
fn sizes_and_counts_read_as_words() {
    assert_eq!(thousands(50_000), "50,000");
    assert_eq!(thousands(999), "999");
    assert_eq!(megabytes(412 * 1024), "412 KiB");
    assert_eq!(megabytes(512 * 1024 * 1024), "512 MiB");
    assert_eq!(megabytes(1_300_000), "1.2 MiB");
}

#[test]
fn pictures_are_told_by_their_names() {
    for name in ["tests/refs/a.png", "x.PNG", "y.jpeg", "z.webp"] {
        assert!(super::is_picture(name), "{name}");
    }
    for name in ["a.toml", "png", "b.png.toml", "notes"] {
        assert!(!super::is_picture(name), "{name}");
    }
}

#[test]
fn the_bridges_files_are_never_kept_listed_or_rewritten() {
    let t = town();
    let studio = t.root.join(crate::PROJECT_FOLDER);
    std::fs::create_dir_all(&studio).unwrap();
    std::fs::write(studio.join(".gitignore"), "bridge.json\n").unwrap();
    std::fs::write(studio.join("bridge.json"), "{\"token\":\"first\"}").unwrap();
    value(t.project.ensure_accepted());
    value(t.project.request_started(&request("r1", "Go.")));
    // A new start of the bridge writes a new token: that is no change of the game.
    std::fs::write(studio.join("bridge.json"), "{\"token\":\"second\"}").unwrap();
    assert!(value(t.project.changes()).groups.is_empty());
    for id in [1, 2] {
        assert!(
            !record(&t.root, id).files.keys().any(|path| path.starts_with(".gamestudio16x")),
            "snapshot {id}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(studio.join(".gitignore")).unwrap(),
        "bridge.json\n",
        "left as the bridge wrote it"
    );
    assert!(std::fs::read_to_string(studio.join("snapshots/.gitignore")).unwrap().contains('*'));
}
