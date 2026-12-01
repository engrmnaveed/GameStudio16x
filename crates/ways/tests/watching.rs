//! The watcher against the real engine: a mistake typed into a scene reaches the callback
//! within one second with the engine's hint, and the fix clears it. Measured 30 times.
//!
//! These tests sit in a test program of their own so that no other test runs the engine
//! beside them while they are timed.

mod common;

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use common::{VALLEY, engine_given, median_and_p95, mistake, river_town, ways};
use studio_core::model::{Answer, FailureKind, ProjectChanged};
use studio_core::project::OpenProject;

const TIMES: usize = 30;

/// The tests of this program run one at a time, so that one is not timed while the other works.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
const LIMIT: Duration = Duration::from_secs(1);

/// The first change told after `since` that `wanted` accepts, and when it came. A timeout names the
/// line that was waiting.
#[track_caller]
fn wait_for(
    receive: &Receiver<(Instant, ProjectChanged)>,
    wanted: impl Fn(&ProjectChanged) -> bool,
) -> (Instant, ProjectChanged) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let (at, changed) = receive.recv_timeout(left).expect("the change is told within 10 s");
        if wanted(&changed) {
            return (at, changed);
        }
    }
}

fn has_mistake(changed: &ProjectChanged) -> bool {
    match &changed.problems {
        Answer::Ok { value } => value.diagnostics.iter().any(|d| {
            d.code == "E0201"
                && d.hint.as_deref() == Some("did you mean `house`?")
                && d.file.as_deref() == Some(VALLEY)
        }),
        _ => false,
    }
}

fn is_clean(changed: &ProjectChanged) -> bool {
    matches!(&changed.problems, Answer::Ok { value } if value.ok && value.errors == 0)
}

#[test]
fn a_mistake_reaches_the_callback_within_a_second_and_the_fix_clears_it() {
    if !engine_given("a_mistake_reaches_the_callback…") {
        return;
    }
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let copy = river_town();
    let valley = copy.root.join(VALLEY);
    let good = std::fs::read_to_string(&valley).unwrap();
    let bad = mistake(&good);
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let (send, receive) = mpsc::channel();
    project.watch(move |changed| send.send((Instant::now(), changed)).unwrap()).value().unwrap();
    // The watcher is armed when `watch` returns; let the system's own start settle.
    std::thread::sleep(Duration::from_millis(200));

    let mut to_mistake = Vec::new();
    let mut to_fix = Vec::new();
    let mut checked = Vec::new();
    for _ in 0..TIMES {
        let wrote = Instant::now();
        std::fs::write(&valley, &bad).unwrap();
        let (at, changed) = wait_for(&receive, has_mistake);
        to_mistake.push(at.duration_since(wrote).as_secs_f64() * 1000.0);
        checked.push(changed.took_ms);
        assert_eq!(changed.files, [VALLEY]);

        let wrote = Instant::now();
        std::fs::write(&valley, &good).unwrap();
        let (at, _) = wait_for(&receive, is_clean);
        to_fix.push(at.duration_since(wrote).as_secs_f64() * 1000.0);
    }
    let worst = to_mistake.iter().copied().fold(0.0, f64::max);
    let (median, p95) = median_and_p95(&mut to_mistake);
    let (fix_median, fix_p95) = median_and_p95(&mut to_fix);
    let (noticed_median, noticed_p95) = median_and_p95(&mut checked);
    println!(
        "watcher, {TIMES} times: write to callback with the mistake median {median:.1} ms, p95 {p95:.1} ms, \
         worst {worst:.1} ms; the fix median {fix_median:.1} ms, p95 {fix_p95:.1} ms; \
         noticed to problems known (took_ms) median {noticed_median:.1} ms, p95 {noticed_p95:.1} ms"
    );
    assert!(p95 < LIMIT.as_secs_f64() * 1000.0, "p95 {p95:.1} ms is over the limit of one second");
    assert!(fix_p95 < LIMIT.as_secs_f64() * 1000.0, "the fix's p95 {fix_p95:.1} ms is over one second");
}

#[test]
fn saves_by_rename_deletions_and_a_folder_that_disappears_are_all_seen() {
    if !engine_given("saves_by_rename…") {
        return;
    }
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let copy = river_town();
    let valley = copy.root.join(VALLEY);
    let good = std::fs::read_to_string(&valley).unwrap();
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let (send, receive) = mpsc::channel();
    project.watch(move |changed| send.send((Instant::now(), changed)).unwrap()).value().unwrap();
    std::thread::sleep(Duration::from_millis(200));

    // An editor that writes a temporary file and renames it over the scene.
    let temporary = copy.root.join("scenes/.valley.toml.tmp");
    std::fs::write(&temporary, mistake(&good)).unwrap();
    std::fs::rename(&temporary, &valley).unwrap();
    let (_, changed) = wait_for(&receive, has_mistake);
    assert_eq!(changed.files, [VALLEY], "the temporary file is not listed");

    // A file deleted and created again.
    std::fs::remove_file(&valley).unwrap();
    std::fs::write(&valley, &good).unwrap();
    wait_for(&receive, is_clean);

    // A file deleted, and nothing in its place: the engine says what is missing.
    std::fs::remove_file(&valley).unwrap();
    let (_, changed) = wait_for(&receive, |changed| !is_clean(changed));
    assert!(changed.files.contains(&VALLEY.to_string()), "{:?}", changed.files);
    std::fs::write(&valley, &good).unwrap();
    wait_for(&receive, is_clean);

    // A folder of the project that disappears and comes back.
    let tests = copy.root.join("tests");
    let away = copy.folder.path().join("tests-away");
    std::fs::rename(&tests, &away).unwrap();
    let (_, changed) = wait_for(&receive, |changed| changed.files.iter().any(|f| f.starts_with("tests")));
    assert!(matches!(changed.problems, Answer::Ok { .. }));
    std::fs::rename(&away, &tests).unwrap();
    wait_for(&receive, |changed| changed.files.iter().any(|f| f.starts_with("tests")) && is_clean(changed));

    // The project's folder itself disappears: the callback hears it is no longer a project.
    let root_away = copy.folder.path().join("river_town-away");
    std::fs::rename(&copy.root, &root_away).unwrap();
    let (_, changed) = wait_for(&receive, |changed| matches!(changed.problems, Answer::Failed { .. }));
    let Answer::Failed { error } = &changed.problems else { unreachable!() };
    assert_eq!(error.kind, FailureKind::NotAProject);
    // It comes back, is watched again, and a change is seen as before.
    std::fs::rename(&root_away, &copy.root).unwrap();
    wait_for(&receive, is_clean);
    std::thread::sleep(Duration::from_millis(100));
    std::fs::write(&valley, mistake(&good)).unwrap();
    wait_for(&receive, has_mistake);
    project.close();
}
