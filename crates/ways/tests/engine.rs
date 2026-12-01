//! The acceptance checks of 0.1 that belong to the core, against the real engine.
//! Each is skipped, with one line saying so, when `GS16X_RWGPU` is not set.

mod common;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc;
use std::time::Duration;

use common::{HOUSE, VALLEY, engine_given, mistake, repaint, river_town, snapshot, ways};
use studio_core::model::{
    Answer, FailureKind, ImageRef, ImageStore, LiveRequest, Moment, PictureStatus, ProjectChanged,
};
use studio_core::project::OpenProject;

fn value<T: std::fmt::Debug>(answer: Answer<T>) -> T {
    match answer {
        Answer::Ok { value } => value,
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[test]
fn river_town_opens_and_its_seven_playtests_pass_with_the_engines_own_state_hashes() {
    if !engine_given("river_town_opens…") {
        return;
    }
    let copy = river_town();
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let summary = value(project.project());
    assert_eq!((summary.name.as_str(), summary.folder.as_str()), ("river-town", "river_town"));
    assert_eq!(summary.engine_wanted.as_deref(), Some("0.1"));
    let engine = value(summary.engine);
    assert_eq!(engine.source, "a local build");
    // The way fills five areas; the studio fills Agent and Changes itself.
    assert_eq!(summary.areas, ["live", "problems", "playtests", "world", "engine", "agent", "changes"]);

    let playtests = value(project.playtests(None));
    assert!(playtests.ok);
    assert_eq!((playtests.passed, playtests.failed, playtests.playtests.len()), (7, 0, 7));

    // What the engine's own test command prints, in the same run, on a second copy.
    let other = river_town();
    let printed = std::process::Command::new(common::program())
        .args(["test", "--json"])
        .current_dir(&other.root)
        .output()
        .unwrap();
    assert!(printed.status.success());
    let printed: serde_json::Value = serde_json::from_slice(&printed.stdout).unwrap();
    let engine_hashes: BTreeMap<String, String> = printed["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| {
            (test["path"].as_str().unwrap().to_owned(), test["state_hash"].as_str().unwrap().to_owned())
        })
        .collect();
    let studio_hashes: BTreeMap<String, String> = playtests
        .playtests
        .iter()
        .map(|playtest| (playtest.path.clone(), playtest.state_hash.clone().unwrap()))
        .collect();
    assert_eq!(studio_hashes, engine_hashes);
    assert_eq!(studio_hashes["tests/town.toml"], "7641be113609588e");
    assert!(playtests.playtests.iter().all(|playtest| playtest.ok && playtest.loaded));

    // A narrowed run is the engine's filter.
    let one = value(project.playtests(Some("hamlet")));
    assert_eq!(one.playtests.len(), 1);
    assert_eq!(one.playtests[0].name, "hamlet");

    // The studio wrote down the engine this project ran on, in its own folder.
    let record = std::fs::read_to_string(copy.root.join(".gamestudio16x/project.toml")).unwrap();
    assert!(record.contains(&format!("engine = \"{}\"", engine.version)), "{record}");
}

#[test]
fn a_failing_playtest_gives_the_reference_the_new_picture_and_the_difference_as_bytes() {
    if !engine_given("a_failing_playtest…") {
        return;
    }
    let copy = river_town();
    let house = copy.root.join(HOUSE);
    std::fs::write(&house, repaint(&std::fs::read_to_string(&house).unwrap())).unwrap();
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let playtests = value(project.playtests(None));
    assert!(!playtests.ok);
    assert_eq!((playtests.passed, playtests.failed), (3, 4));
    let hamlet = playtests.playtests.iter().find(|playtest| playtest.name == "hamlet").unwrap();
    assert!(!hamlet.ok);
    let picture = &hamlet.pictures[0];
    assert_eq!(picture.status, PictureStatus::Mismatch);
    assert!(picture.diff_pixels > 0);
    let png = |image: &ImageRef| {
        let bytes = value(project.image(image));
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{} is a PNG", image.path);
        bytes
    };
    let reference = png(&picture.reference);
    let actual = png(picture.actual.as_ref().unwrap());
    let difference = png(picture.difference.as_ref().unwrap());
    assert_ne!(reference, actual);
    assert_ne!(actual, difference);
    assert_eq!(hamlet.diagnostics[0].code, "E0402");
}

#[test]
fn the_world_a_picture_and_an_explanation_of_a_moment() {
    if !engine_given("the_world…") {
        return;
    }
    let copy = river_town();
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let at = Moment { playtest: Some("tests/hamlet.toml".into()), scene: None, frame: None };
    let world = value(project.world(&at));
    assert_eq!((world.frame, world.state_hash.as_str()), (71, "182c90eca3fc7328"));
    assert_eq!(world.entities.len(), 33);
    assert!(world.events.iter().any(|event| event.entity.as_deref() == Some("19")));

    let picture = value(project.picture(&at));
    assert_eq!((picture.width, picture.height, picture.frame), (960, 540, 71));
    assert_eq!(picture.image.store, ImageStore::Cache);
    assert!(picture.image.path.starts_with("hamlet-f71-"), "{}", picture.image.path);
    assert!(value(project.image(&picture.image)).starts_with(b"\x89PNG"));
    // The picture of the playtest's last frame is its reference picture, pixel for pixel.
    let reference = ImageRef { store: ImageStore::Project, path: "tests/refs/hamlet.png".into() };
    assert_eq!(value(project.image(&picture.image)), value(project.image(&reference)));

    let explained = value(project.explain("E0201"));
    assert_eq!(explained.title.as_deref(), Some("Unknown prefab"));
    let Answer::Failed { error } = project.explain("nonsense_xyz") else { panic!("an unknown topic fails") };
    assert_eq!(error.kind, FailureKind::BadRequest);
    assert_eq!(error.message, "nothing to explain for `nonsense_xyz`");

    let refused = Moment { playtest: Some("tests/hamlet.toml".into()), scene: None, frame: None };
    let valley = copy.root.join(VALLEY);
    std::fs::write(&valley, mistake(&std::fs::read_to_string(&valley).unwrap())).unwrap();
    let Answer::Failed { error } = project.world(&refused) else { panic!("the engine refuses") };
    assert_eq!(error.kind, FailureKind::Refused);
    assert_eq!(error.message, "unknown prefab `hause`");
}

#[test]
fn a_whole_session_changes_nothing_outside_the_studios_folder_and_the_engines_output() {
    if !engine_given("a_whole_session…") {
        return;
    }
    let copy = river_town();
    let before = snapshot(&copy.root);
    let (send, receive) = mpsc::channel::<ProjectChanged>();
    let url;
    {
        let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
        project.watch(move |changed| send.send(changed).unwrap()).value().unwrap();
        value(project.project());
        assert!(value(project.problems()).ok);
        assert!(value(project.playtests(None)).ok);
        let at = Moment { playtest: Some("tests/hamlet.toml".into()), scene: None, frame: Some(40) };
        value(project.world(&at));
        let picture = value(project.picture(&at));
        value(project.image(&picture.image));
        value(project.file(VALLEY));
        value(project.explain("E0201"));
        assert!(value(project.changes()).groups.is_empty(), "taking the first snapshot changes nothing");
        let live = value(project.live(&LiveRequest::default()));
        url = live.url.clone();
        assert!(page(&url).contains(" 200 "), "{}", page(&url));
        let replay = value(
            project.live(&LiveRequest { playtest: Some("tests/hamlet.toml".into()), pause_at: Some(71) }),
        );
        assert_eq!(replay.url, format!("{url}?input=tests/hamlet.toml&frames=71"));
        assert!(page(&replay.url).contains(" 200 "));
        project.close();
    }
    // The game of Live view stopped with the project.
    let port = url.trim_start_matches("http://127.0.0.1:").trim_end_matches('/');
    assert!(TcpStream::connect(format!("127.0.0.1:{port}")).is_err(), "nothing answers on {url} any more");
    // The session's own writes concern nothing the watcher tells.
    while let Ok(changed) = receive.try_recv() {
        assert!(
            changed.files.is_empty() || changed.files.iter().all(|f| !f.starts_with("out/")),
            "{changed:?}"
        );
    }

    let after = snapshot(&copy.root);
    let ours = |path: &str| path.starts_with(".gamestudio16x/") || path.starts_with("out/");
    let before: BTreeMap<_, _> = before.into_iter().filter(|(path, _)| !ours(path)).collect();
    let changed: Vec<&String> = after
        .iter()
        .filter(|(path, _)| !ours(path))
        .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
        .map(|(path, _)| path)
        .collect();
    assert!(changed.is_empty(), "files changed outside the studio's folder and out/: {changed:?}");
    assert_eq!(after.keys().filter(|path| !ours(path)).count(), before.len(), "no file removed or added");
    let studio_files: Vec<&String> = after
        .keys()
        .filter(|path| path.starts_with(".gamestudio16x/") && !path.starts_with(".gamestudio16x/snapshots/"))
        .collect();
    assert_eq!(studio_files, [".gamestudio16x/project.toml"], "and the snapshots, in their own folder");
}

#[test]
fn the_live_view_serves_on_this_machine_only_and_stops_when_dropped() {
    if !engine_given("the_live_view…") {
        return;
    }
    let copy = river_town();
    let way = ways::of(&copy.root).unwrap();
    let Answer::Ok { value: live } = way.live(&copy.root) else { panic!("the live view starts") };
    let url = live.url().to_owned();
    assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    assert!(page(&url).contains(" 200 "));
    drop(live);
    let port = url.trim_start_matches("http://127.0.0.1:").trim_end_matches('/');
    assert!(TcpStream::connect(format!("127.0.0.1:{port}")).is_err());
}

#[test]
fn the_engine_its_version_and_a_new_project() {
    if !engine_given("the_engine…") {
        return;
    }
    let way = ways::all().remove(0);
    let engine = value(way.engine());
    assert_eq!(engine.source, "a local build");
    assert!(!engine.version.is_empty());
    let studio = studio_core::studio::describe(&ways());
    assert_eq!(studio.ways[0].engine, Answer::ok(engine));

    let folder = tempfile::tempdir().unwrap();
    let new = folder.path().join("maze");
    let facts = value(way.new_project(&new, Some("Maze")));
    assert_eq!(facts.name, "Maze");
    assert!(way.is_project(&new));
    let Answer::Failed { error } = way.new_project(&new, None) else { panic!("the folder is not empty now") };
    assert_eq!(error.kind, FailureKind::BadRequest);
    assert!(error.message.contains("already exists"), "{}", error.message);
}

#[test]
fn a_playtest_that_cannot_load_says_so() {
    if !engine_given("a_playtest_that_cannot_load…") {
        return;
    }
    let copy = river_town();
    let valley = copy.root.join(VALLEY);
    std::fs::write(&valley, mistake(&std::fs::read_to_string(&valley).unwrap())).unwrap();
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    let playtests = value(project.playtests(None));
    let hamlet = playtests.playtests.iter().find(|playtest| playtest.name == "hamlet").unwrap();
    assert!(!hamlet.loaded && hamlet.state_hash.is_none());
    assert!(playtests.diagnostics.iter().any(|d| d.code == "E0201"));
}

/// The first bytes the address answers with.
fn page(url: &str) -> String {
    let rest = url.trim_start_matches("http://");
    let (host, path) = rest.split_once('/').unwrap();
    let mut stream = TcpStream::connect(host).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(stream, "GET /{path} HTTP/1.0\r\nHost: {host}\r\n\r\n").unwrap();
    // The status line may come in pieces: read until it is whole or the server stops.
    let mut head = Vec::new();
    let mut piece = [0u8; 64];
    while !head.windows(2).any(|pair| pair == b"\r\n") && head.len() < 4096 {
        match stream.read(&mut piece) {
            Ok(0) | Err(_) => break,
            Ok(n) => head.extend_from_slice(&piece[..n]),
        }
    }
    String::from_utf8_lossy(&head).into_owned()
}
