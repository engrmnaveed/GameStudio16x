//! Snapshots, changes, accept and reject against the real engine, and the numbers of record 0008.
//! Each test is skipped, with one line saying so, when `GS16X_RWGPU` is not set.

mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use common::{HOUSE, engine_given, median_and_p95, repaint, river_town, snapshot, ways};
use studio_core::model::{Answer, ChangeKind, LineChange, Pick, Request, Sides, SnapshotKind};
use studio_core::project::OpenProject;

fn value<T: std::fmt::Debug>(answer: Answer<T>) -> T {
    match answer {
        Answer::Ok { value } => value,
        other => panic!("expected an answer, got {other:?}"),
    }
}

fn request(id: &str) -> Request {
    Request {
        id: id.into(),
        words: "Paint the houses magenta.".into(),
        at_ms: 1_764_590_000_000,
        by_studio: false,
    }
}

/// The files outside the studio's folder and the engine's output.
fn game_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    snapshot(root)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".gamestudio16x/") && !path.starts_with("out/"))
        .collect()
}

/// The bytes of the studio's snapshots of a project, on disk.
fn kept_bytes(root: &Path) -> u64 {
    snapshot(&root.join(".gamestudio16x/snapshots")).values().map(|bytes| bytes.len() as u64).sum()
}

#[test]
fn a_request_that_repaints_the_house_is_shown_with_both_sides_and_put_back() {
    if !engine_given("a_request_that_repaints_the_house…") {
        return;
    }
    let copy = river_town();
    let accepted = game_files(&copy.root);
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let first = value(project.ensure_accepted());
    assert_eq!((first.kind, first.files), (SnapshotKind::FirstOpen, 27));

    value(project.request_started(&request("r1")));
    let house = copy.root.join(HOUSE);
    std::fs::write(&house, repaint(&std::fs::read_to_string(&house).unwrap())).unwrap();
    value(project.request_ended("r1"));

    let changes = value(project.changes());
    assert_eq!(changes.groups.len(), 1);
    let group = &changes.groups[0];
    assert_eq!(group.request.as_ref().map(|request| request.id.as_str()), Some("r1"));
    assert_eq!(group.files.len(), 1);
    assert_eq!((group.files[0].path.as_str(), group.files[0].change), (HOUSE, ChangeKind::Changed));
    let Some(Answer::Ok { value: before }) = &group.before else { panic!("before") };
    let Some(Answer::Ok { value: after }) = &group.after else { panic!("after") };
    assert_eq!((before.passed, before.failed), (7, 0));
    assert_eq!((after.passed, after.failed), (3, 4));
    let town = |playtests: &studio_core::model::Playtests| {
        playtests.playtests.iter().find(|p| p.name == "town").and_then(|p| p.state_hash.clone())
    };
    assert_eq!(town(before).as_deref(), Some("7641be113609588e"), "the engine's own hash, as it was");
    // Every picture the playtests named is kept, so "before" and "after" show without running anything.
    for check in after.playtests.iter().flat_map(|playtest| &playtest.pictures) {
        for image in
            [Some(&check.reference), check.actual.as_ref(), check.difference.as_ref()].into_iter().flatten()
        {
            assert!(!value(project.image(image)).is_empty(), "{}", image.path);
        }
    }

    let sides = value(project.file_sides(HOUSE));
    let Sides::Text { lines } = sides.sides else { panic!("text") };
    let marked: Vec<_> =
        lines.iter().filter(|line| line.change != LineChange::Same).map(|line| line.text.as_str()).collect();
    assert_eq!(marked, ["color = \"#e8d8b0\"", "color = \"#ff00ff\""]);

    let picks: Vec<Pick> = group
        .files
        .iter()
        .map(|file| Pick { path: file.path.clone(), version: file.version.clone() })
        .collect();
    let outcome = value(project.reject(&picks));
    assert_eq!(outcome.done, [HOUSE]);
    assert_eq!(game_files(&copy.root), accepted, "put back, and nothing else changed");
    assert!(value(project.playtests(None)).ok, "the playtests pass again");
    assert!(value(project.changes()).groups.is_empty());
}

/// The numbers of record 0008. Run with
/// `cargo test -p ways --release --test changes -- --ignored --nocapture`.
#[test]
#[ignore = "measures; run by hand for the record"]
fn measure_snapshots_of_river_town() {
    if !engine_given("measure_snapshots_of_river_town") {
        return;
    }
    const RUNS: usize = 20;
    let mut first = Vec::new();
    let mut first_copy = Vec::new();
    let mut one_file = Vec::new();
    let mut one_file_copy = Vec::new();
    let mut list_none = Vec::new();
    let mut list_one = Vec::new();
    let mut sides = Vec::new();
    let mut reject = Vec::new();
    let mut numbers = (0, 0, 0, 0);
    for _ in 0..RUNS {
        let copy = river_town();
        let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
        let taken = value(project.ensure_accepted());
        let engine_ms = |kind: &str| -> f64 {
            let text =
                std::fs::read_to_string(copy.root.join(format!(".gamestudio16x/snapshots/{kind}.json")))
                    .unwrap();
            let record: serde_json::Value = serde_json::from_str(&text).unwrap();
            record["playtests"]["value"]["took_ms"].as_f64().unwrap()
        };
        first.push(taken.took_ms);
        first_copy.push(taken.took_ms - engine_ms("1"));
        numbers.0 = taken.added_bytes;
        numbers.1 = kept_bytes(&copy.root);

        let started = Instant::now();
        value(project.changes());
        list_none.push(started.elapsed().as_secs_f64() * 1000.0);

        let house = copy.root.join(HOUSE);
        std::fs::write(&house, repaint(&std::fs::read_to_string(&house).unwrap())).unwrap();
        let again = value(project.request_started(&request("r1")));
        one_file.push(again.took_ms);
        one_file_copy.push(again.took_ms - engine_ms("2"));
        numbers.2 = again.added_bytes;
        numbers.3 = kept_bytes(&copy.root);

        let started = Instant::now();
        let changes = value(project.changes());
        list_one.push(started.elapsed().as_secs_f64() * 1000.0);
        let started = Instant::now();
        value(project.file_sides(HOUSE));
        sides.push(started.elapsed().as_secs_f64() * 1000.0);
        let picks: Vec<Pick> = changes.groups[0]
            .files
            .iter()
            .map(|file| Pick { path: file.path.clone(), version: file.version.clone() })
            .collect();
        let started = Instant::now();
        value(project.reject(&picks));
        reject.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    println!("River Town, {RUNS} runs, median and p95 in ms:");
    for (name, times) in [
        ("first snapshot, with the playtests", &mut first),
        ("first snapshot, without the engine's test time", &mut first_copy),
        ("snapshot after one changed file, with the playtests", &mut one_file),
        ("snapshot after one changed file, without the engine's test time", &mut one_file_copy),
        ("list changes, nothing changed", &mut list_none),
        ("list changes, one file changed", &mut list_one),
        ("both sides of the changed file", &mut sides),
        ("reject the changed file", &mut reject),
    ] {
        let (median, p95) = median_and_p95(times);
        println!("  {name}: {median:.1} / {p95:.1}");
    }
    println!(
        "bytes: first snapshot added {}, the store holds {}; the next added {}, the store holds {}",
        numbers.0, numbers.1, numbers.2, numbers.3
    );
}

/// A larger project for the record: River Town and 5,000 text files of 8 KiB beside it.
#[test]
#[ignore = "measures; run by hand for the record"]
fn measure_snapshots_of_a_larger_project() {
    if !engine_given("measure_snapshots_of_a_larger_project") {
        return;
    }
    let copy = river_town();
    let notes = copy.root.join("notes");
    std::fs::create_dir(&notes).unwrap();
    for index in 0..5_000 {
        let line = format!("note {index}: a line of text that fills the file\n");
        std::fs::write(notes.join(format!("{index:04}.txt")), line.repeat(8 * 1024 / line.len())).unwrap();
    }
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let taken = value(project.ensure_accepted());
    let mut list = Vec::new();
    for _ in 0..10 {
        let started = Instant::now();
        value(project.changes());
        list.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let (median, p95) = median_and_p95(&mut list);
    println!(
        "5,027 files, {} bytes: first snapshot {:.1} ms, added {} bytes; list changes {median:.1} / {p95:.1} ms",
        snapshot(&copy.root)
            .iter()
            .filter(|(path, _)| !path.starts_with(".gamestudio16x/"))
            .map(|(_, b)| b.len())
            .sum::<usize>(),
        taken.took_ms,
        taken.added_bytes
    );
}
