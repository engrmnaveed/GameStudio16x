//! Reports, workarounds and the move to a newer engine, against the real engine (`GS16X_RWGPU`)
//! on temporary copies of River Town. Without the engine each test says so in one line and passes.
//!
//! The newer engine is the real program behind a small shell script that says it is one patch
//! newer; the broken one also changes every state hash its playtests print. Both are POSIX shell,
//! so these two tests run on macOS and Linux and say so on Windows.

// The moves need a POSIX shell. Where there is none, what only they use is not used.
#![cfg_attr(not(unix), allow(unused_imports, dead_code))]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{engine_given, program, river_town, ways};
use studio_core::channel::{Kind, ReleaseNotes, Repro};
use studio_core::model::Answer;
use studio_core::newer::moving::{self, MoveRequest};
use studio_core::newer::snapshot::StudioSnapshots;
use studio_core::project::OpenProject;
use studio_core::reports::guard::Private;
use studio_core::reports::{ADDRESS_LIMIT, Desk, Installation, ReportForm, address_limit, private_of};
use studio_core::way::Way;
use studio_core::workarounds::{self, NewWorkaround, Place, Workaround};

fn way() -> Arc<dyn Way> {
    ways().into_iter().next().unwrap()
}

fn version_of(way: &dyn Way) -> String {
    way.engine().value().unwrap().version
}

/// One patch newer: `0.1.0` → `0.1.1`.
fn next_patch(version: &str) -> String {
    let mut parts: Vec<u64> = version.split('.').map(|part| part.parse().unwrap()).collect();
    parts.resize(3, 0);
    parts[2] += 1;
    format!("{}.{}.{}", parts[0], parts[1], parts[2])
}

/// A made-up engine: the real program, saying it is `version`; when `breaks`, every state hash its
/// playtests print starts with `ffff`.
#[cfg(unix)]
fn made_up(folder: &Path, real_version: &str, version: &str, breaks: bool) -> PathBuf {
    let real = program();
    let mut script = format!(
        "#!/bin/sh\nif [ \"$1\" = version ]; then '{}' \"$@\" | sed 's/\"{}\"/\"{}\"/g'; exit 0; fi\n",
        real.display(),
        real_version.replace('.', "\\."),
        version
    );
    if breaks {
        script.push_str(&format!(
            "if [ \"$1\" = test ]; then '{}' \"$@\" | sed 's/\"state_hash\": \"..../\"state_hash\": \"ffff/'; exit 0; fi\n",
            real.display()
        ));
    }
    script.push_str(&format!("exec '{}' \"$@\"\n", real.display()));
    let path = folder.join(format!("engine-{version}-{breaks}"));
    // Written by a shell: a file this process holds open for writing, Linux may refuse to run while
    // another test starts a program ("Text file busy").
    let written = std::process::Command::new("/bin/sh")
        .args(["-c", r#"printf '%s' "$1" > "$0" && chmod 755 "$0""#])
        .arg(&path)
        .arg(script)
        .status()
        .unwrap();
    assert!(written.success());
    path
}

/// River Town with a workaround of issue 12 around its rules scene's camera, proven by `needs`.
fn with_workaround(root: &Path, way: &dyn Way) -> Workaround {
    let channel = way.channel().unwrap();
    let marks = channel.marks("l-0001", Some(12));
    let scene = root.join("scenes/rules.toml");
    let text = std::fs::read_to_string(&scene).unwrap();
    let camera = "[camera]\nzoom = 0.85\n";
    assert!(text.contains(camera));
    std::fs::write(&scene, text.replacen(camera, &workarounds::marked(&marks, camera), 1)).unwrap();
    workarounds::add(
        root,
        NewWorkaround {
            need: "The producer's need, in words.".into(),
            limit: "What the engine cannot do, in words.".into(),
            engine: String::new(),
            by: String::new(),
            issue: channel.issue_address(12),
            fingerprint: "sha256:12".into(),
            what: "The camera is set by hand.".into(),
            files: vec!["scenes/rules.toml".into()],
            proof: "tests/needs.toml".into(),
        },
    )
    .unwrap()
}

fn notes(version: &str) -> ReleaseNotes {
    ReleaseNotes {
        version: version.into(),
        fixes: vec![12],
        adds: vec![],
        changes_state_hashes: false,
        migrations: vec![],
        page: None,
    }
}

#[test]
fn a_report_of_a_refused_key_carries_the_engines_code_and_a_small_project() {
    if !engine_given("a_report_of_a_refused_key_carries_the_engines_code_and_a_small_project") {
        return;
    }
    let copy = river_town();
    let way = way();
    let small = copy.root.join(".gamestudio16x/reports/mood");
    assert!(matches!(way.new_project(&small, Some("repro")), Answer::Ok { .. }));
    let scene = small.join("scenes/main.toml");
    let text = std::fs::read_to_string(&scene).unwrap();
    std::fs::write(&scene, text.replacen("[scene]\n", "[scene]\nmood = \"calm\"\n", 1)).unwrap();
    let form = ReportForm {
        kind: Kind::Limit,
        title: "A scene cannot say its mood".into(),
        need: "Each level sets a calm or a tense mood.".into(),
        repro: Repro::Check,
        expected: "`mood` in [scene] is accepted.".into(),
        actual: "`check` refuses it with E0103.".into(),
        workaround: None,
        notes: String::new(),
        template: None,
        limit: None,
    };
    let config = tempfile::tempdir().unwrap();
    let desk = Desk::with(config.path(), studio_core::reports::system_clock(), Installation::here());
    let private = private_of(&copy.root, way.as_ref(), &["river-town".into(), "river_town".into()], &form);
    let draft = desk.draft_from(&copy.root, way.as_ref(), &small, &form, &private).value().unwrap();
    assert_eq!(draft.codes, ["E0103"]);
    assert_eq!(draft.command, "rwgpu check . --json");
    assert!(draft.leaks.is_empty() && draft.stops.is_empty(), "{:?} {:?}", draft.leaks, draft.stops);
    assert!(draft.body.starts_with("```toml rwgpu-report\n[report]\nschema = 1\nkind = \"limit\"\n"));
    assert!(draft.body.contains("\n```toml file=rwgpu.toml\n"));
    assert!(draft.body.contains("mood = \"calm\""));
    assert!(!draft.body.contains("file=AGENTS.md"), "the guides the engine writes are not carried");
    // Opened whole on macOS and Linux; on Windows, an address this long goes by the clipboard.
    let page = way.channel().unwrap().new_issue_page(&draft.title, &draft.body, Kind::Limit);
    assert!(draft.characters < 60_000 && page.len() <= address_limit(false), "{} bytes", page.len());
    assert_eq!(draft.fits_in_address, page.len() <= ADDRESS_LIMIT, "{} bytes", page.len());
    // Of River Town, only what the small project needs: nothing of its own files.
    let leaky =
        Private::default().game_file(&std::fs::read_to_string(copy.root.join("scenes/valley.toml")).unwrap());
    assert!(studio_core::reports::guard::screen(&draft.body, &leaky).is_empty());
}

#[cfg(unix)]
#[test]
fn the_move_forwards_on_river_town_keeps_every_state_hash_and_removes_the_workaround() {
    if !engine_given("the_move_forwards_on_river_town_keeps_every_state_hash_and_removes_the_workaround") {
        return;
    }
    let copy = river_town();
    let way = way();
    let workaround = with_workaround(&copy.root, way.as_ref());
    let real = version_of(way.as_ref());
    let newer = next_patch(&real);
    let programs = tempfile::tempdir().unwrap();
    let old = way.pinned(&program()).unwrap();
    let new = way.pinned(&made_up(programs.path(), &real, &newer, false)).unwrap();
    assert_eq!(version_of(new.as_ref()), newer);
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    project.ensure_accepted().value().unwrap();
    let saves = StudioSnapshots::new(&project);
    let replace = |w: &Workaround, place: &Place| {
        assert_eq!(
            (w.id.as_str(), place.lines.as_str()),
            (workaround.id.as_str(), "[camera]\nzoom = 0.85\n")
        );
        Some(place.lines.clone())
    };
    let notes = notes(&newer);
    let outcome = moving::run(&MoveRequest {
        project: &copy.root,
        old: old.as_ref(),
        new: new.as_ref(),
        notes: &notes,
        snapshots: &saves,
        replace: &replace,
        running: Some(project.playtests_lock()),
    });
    assert!(saves.end().is_some_and(|ended| matches!(ended, studio_core::model::Answer::Ok { .. })));
    assert!(outcome.ok, "{outcome:#?}");
    assert_eq!(outcome.playtests.len(), 7);
    for row in &outcome.playtests {
        let (before, after) = (row.before.as_ref().unwrap(), row.after.as_ref().unwrap());
        assert!(before.ok && after.ok && before.state_hash == after.state_hash, "{row:?}");
    }
    let town = outcome.playtests.iter().find(|row| row.name == "town").unwrap();
    assert_eq!(town.after.as_ref().unwrap().state_hash.as_deref(), Some("7641be113609588e"));
    assert_eq!(outcome.removed, ["l-0001"]);
    let scene = std::fs::read_to_string(copy.root.join("scenes/rules.toml")).unwrap();
    assert!(!scene.contains("rwgpu-workaround") && scene.contains("[camera]\nzoom = 0.85\n"));
    assert!(workarounds::read(&copy.root).unwrap().is_empty());
    // What the move changed is in Changes, under the move's own words.
    let changes = project.changes().value().unwrap();
    let words = moving::words(&newer);
    let group = changes
        .groups
        .iter()
        .find(|group| group.request.as_ref().is_some_and(|request| request.words == words))
        .expect("the move's group in Changes");
    let files: Vec<&str> = group.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(files, ["scenes/rules.toml"]);
}

#[cfg(unix)]
#[test]
fn a_move_whose_playtests_fail_puts_river_town_back_with_its_workaround() {
    if !engine_given("a_move_whose_playtests_fail_puts_river_town_back_with_its_workaround") {
        return;
    }
    let copy = river_town();
    let way = way();
    with_workaround(&copy.root, way.as_ref());
    let project = OpenProject::open(&copy.root, &ways(), copy.cache.path()).unwrap();
    project.ensure_accepted().value().unwrap();
    let before = common::snapshot(&copy.root);
    let real = version_of(way.as_ref());
    let newer = next_patch(&real);
    let programs = tempfile::tempdir().unwrap();
    let old = way.pinned(&program()).unwrap();
    let broken = way.pinned(&made_up(programs.path(), &real, &newer, true)).unwrap();
    let saves = StudioSnapshots::new(&project);
    let replace = |_: &Workaround, place: &Place| Some(place.lines.clone());
    let notes = notes(&newer);
    let outcome = moving::run(&MoveRequest {
        project: &copy.root,
        old: old.as_ref(),
        new: broken.as_ref(),
        notes: &notes,
        snapshots: &saves,
        replace: &replace,
        running: Some(project.playtests_lock()),
    });
    saves.end();
    assert!(!outcome.ok);
    assert_eq!(
        (outcome.failed_at, outcome.restored, outcome.regression),
        (Some(4), true, true),
        "{outcome:#?}"
    );
    assert!(outcome.steps[3].said.contains("ends in another state"), "{}", outcome.steps[3].said);
    // Every file of the project byte for byte as it was, the workaround and its entry in place. Only
    // the engine's own output and the studio's snapshots, which recorded the move, differ.
    let after = common::snapshot(&copy.root);
    let game = |files: &std::collections::BTreeMap<String, Vec<u8>>| {
        files
            .iter()
            .filter(|(name, _)| !name.starts_with("out/") && !name.starts_with(".gamestudio16x/snapshots/"))
            .map(|(n, b)| (n.clone(), b.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(game(&after), game(&before));
    // Nothing of the failed move waits in Changes.
    let changes = project.changes().value().unwrap();
    assert!(changes.groups.iter().all(|group| group.files.is_empty()), "{:?}", changes.groups);
    assert_eq!(workarounds::read(&copy.root).unwrap().len(), 1);
}

#[cfg(not(unix))]
#[test]
fn the_moves_with_a_made_up_engine_need_a_posix_shell() {
    println!(
        "skipped the moves on River Town: their made-up engines are shell scripts, so they run on macOS and Linux"
    );
}

#[test]
fn next_patch_counts_up() {
    assert_eq!(next_patch("0.1.0"), "0.1.1");
    assert_eq!(next_patch("1.2"), "1.2.1");
}
