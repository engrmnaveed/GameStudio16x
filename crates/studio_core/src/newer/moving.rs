//! Moving a project to a newer engine, on the producer's yes: the handover's six steps, exactly.
//!
//! 1. Save the project's state so that everything below can be undone.
//! 2. With the old engine: check, run the playtests. Record every state hash.
//! 3. Set the project's engine to the new version (the new engine's program is given beside the
//!    old one, and must be the version the release names). Apply migrations if the notes list any.
//! 4. With the new engine: check, run the playtests. Every playtest passes. Every state hash is the
//!    same, unless the notes say that a fix changes them.
//! 5. For each workaround the release fixes: replace the lines between its two comments with what
//!    the engine now offers, run the check and the workaround's proof, and remove its entry.
//! 6. Tell the producer what was done, with the playtests before and after.
//!
//! If any step fails, the saved state is put back, the old engine is kept, and the outcome says
//! which step failed. A project that passed on the old version and fails on the new one, with no
//! workaround touched, is a regression: a report of its own, of kind bug.
//!
//! The studio writes a project's own files at two times only, each on the producer's click: when
//! the producer rejects a change (`snapshots`, record 0008), and here, in the move and in putting
//! the saved state back when a step fails. The move sets the engine version through the way (a key
//! the engine's schema declares) and replaces only lines between a workaround's marks.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::channel::ReleaseNotes;
use crate::files::{ProjectRecord, record_project};
use crate::model::{Answer, Failure, Playtests};
use crate::way::Way;
use crate::workarounds::{self, Place, Workaround};

use super::snapshot::Snapshots;

/// What the move is asked to do.
pub struct MoveRequest<'a> {
    pub project: &'a Path,
    /// The way, pinned to the old engine's program.
    pub old: &'a dyn Way,
    /// The way, pinned to the new engine's program.
    pub new: &'a dyn Way,
    pub notes: &'a ReleaseNotes,
    pub snapshots: &'a dyn Snapshots,
    /// What the engine now offers in place of a workaround's lines, when someone (the agent, or the
    /// script of the dry run) says. A workaround with nothing given stays, and the outcome says so.
    pub replace: &'a dyn Fn(&Workaround, &Place) -> Option<String>,
    /// The open project's lock on runs of the playtests, held from step 2 to the end, so that no
    /// other run (a snapshot's, an agent's) overlaps the move. Not held while the state is saved:
    /// saving runs the playtests itself.
    pub running: Option<&'a std::sync::Mutex<()>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveOutcome {
    pub ok: bool,
    pub from: String,
    pub to: String,
    pub steps: Vec<MoveStep>,
    /// The step that failed, from 1.
    pub failed_at: Option<u8>,
    /// True when the saved state was put back.
    pub restored: bool,
    /// Every playtest, before and after.
    pub playtests: Vec<PlaytestBeforeAfter>,
    /// The workarounds removed.
    pub removed: Vec<String>,
    /// The workarounds the release fixes that stay, each with the reason.
    pub kept: Vec<KeptWorkaround>,
    /// True when the project passed on the old engine and failed on the new one with no workaround
    /// touched: a report of its own, of kind bug.
    pub regression: bool,
    /// What was done, in words.
    pub said: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveStep {
    pub number: u8,
    pub title: String,
    pub state: StepState,
    pub said: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Done,
    Failed,
    NotReached,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaytestBeforeAfter {
    pub name: String,
    pub path: String,
    pub before: Option<Run>,
    pub after: Option<Run>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub ok: bool,
    pub state_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptWorkaround {
    pub id: String,
    pub why: String,
}

const TITLES: [&str; 6] = [
    "Save the project's state so that everything can be undone",
    "Check and run the playtests with the old engine, and record every state hash",
    "Set the project's engine to the new version, and apply the migrations the release lists",
    "Check and run the playtests with the new engine: every one passes, every state hash is the same",
    "Replace each workaround the release fixes, then run the check and its proof",
    "Tell the producer what was done",
];

struct Steps {
    steps: Vec<MoveStep>,
}

impl Steps {
    fn new() -> Steps {
        Steps {
            steps: TITLES
                .iter()
                .enumerate()
                .map(|(index, title)| MoveStep {
                    number: index as u8 + 1,
                    title: (*title).into(),
                    state: StepState::NotReached,
                    said: String::new(),
                })
                .collect(),
        }
    }
    fn done(&mut self, number: u8, said: impl Into<String>) {
        let step = &mut self.steps[number as usize - 1];
        step.state = StepState::Done;
        step.said = said.into();
    }
    fn failed(&mut self, number: u8, said: impl Into<String>) {
        let step = &mut self.steps[number as usize - 1];
        step.state = StepState::Failed;
        step.said = said.into();
    }
}

/// Run the move. It never panics; every failure is told as the step that failed.
pub fn run(ask: &MoveRequest) -> MoveOutcome {
    let version = |way: &dyn Way| way.engine().value().map(|engine| engine.version).unwrap_or_default();
    let mut outcome = MoveOutcome {
        ok: false,
        from: version(ask.old),
        to: ask.notes.version.clone(),
        steps: Vec::new(),
        failed_at: None,
        restored: false,
        playtests: Vec::new(),
        removed: Vec::new(),
        kept: Vec::new(),
        regression: false,
        said: String::new(),
    };
    let mut steps = Steps::new();

    // 1. Save.
    let saved = match ask.snapshots.save(ask.project, ask.old, &words(&ask.notes.version)) {
        Ok(saved) => saved,
        Err(error) => {
            steps.failed(1, error.message);
            return finish(outcome, steps, 1, None, ask);
        }
    };
    steps.done(1, "Saved.");
    let _running = ask.running.map(|lock| lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner));

    let failed = |outcome: MoveOutcome, mut steps: Steps, number: u8, said: String| {
        steps.failed(number, said);
        finish(outcome, steps, number, Some(&saved), ask)
    };

    // 2. The old engine.
    let before = match passing(ask.old, ask.project, "old") {
        Ok(before) => before,
        Err(said) => return failed(outcome, steps, 2, said),
    };
    outcome.playtests = before
        .playtests
        .iter()
        .map(|p| PlaytestBeforeAfter {
            name: p.name.clone(),
            path: p.path.clone(),
            before: Some(Run { ok: p.ok, state_hash: p.state_hash.clone() }),
            after: None,
        })
        .collect();
    steps.done(2, format!("{} on {}; every state hash recorded.", pass(before.passed), outcome.from));

    // 3. The engine version, and migrations.
    let Some(channel) = ask.new.channel() else {
        return failed(
            outcome,
            steps,
            3,
            "This way to build has no channel to set its engine version.".into(),
        );
    };
    let new_version = version(ask.new);
    if new_version != ask.notes.version {
        return failed(
            outcome,
            steps,
            3,
            format!(
                "The new engine's program is version {new_version}, and the release is {}.",
                ask.notes.version
            ),
        );
    }
    let changed = match channel.set_engine(ask.project, &ask.notes.version) {
        Ok(changed) => changed,
        Err(error) => return failed(outcome, steps, 3, error.message),
    };
    for migration in &ask.notes.migrations {
        if let Err(error) = channel.migrate(ask.project, migration) {
            return failed(outcome, steps, 3, error.message);
        }
    }
    steps.done(
        3,
        match (changed, ask.notes.migrations.len()) {
            (true, 0) => "The project's files now ask for the new version. No migration.".to_owned(),
            (false, 0) => "The project's files already ask for this version. No migration.".to_owned(),
            (_, n) => format!("The project's files ask for the new version; {n} migrations applied."),
        },
    );

    // 4. The new engine.
    let after = match passing(ask.new, ask.project, "new") {
        Ok(after) => after,
        Err(said) => {
            outcome.regression = true;
            return failed(outcome, steps, 4, said);
        }
    };
    let mut differ = Vec::new();
    for row in &mut outcome.playtests {
        let now = after.playtests.iter().find(|p| p.path == row.path);
        row.after = now.map(|p| Run { ok: p.ok, state_hash: p.state_hash.clone() });
        match now {
            None => differ.push(format!("{} no longer runs", row.name)),
            Some(now)
                if row.before.as_ref().and_then(|b| b.state_hash.as_ref()) != now.state_hash.as_ref() =>
            {
                differ.push(format!("{} ends in another state", row.name));
            }
            Some(_) => {}
        }
    }
    let extras: Vec<_> =
        after.playtests.iter().filter(|p| !outcome.playtests.iter().any(|row| row.path == p.path)).collect();
    for extra in extras {
        outcome.playtests.push(PlaytestBeforeAfter {
            name: extra.name.clone(),
            path: extra.path.clone(),
            before: None,
            after: Some(Run { ok: extra.ok, state_hash: extra.state_hash.clone() }),
        });
    }
    if !differ.is_empty() && !ask.notes.changes_state_hashes {
        outcome.regression = true;
        return failed(
            outcome,
            steps,
            4,
            format!("{}, and the release says state hashes stay the same.", differ.join("; ")),
        );
    }
    steps.done(
        4,
        if differ.is_empty() {
            format!("{} on {}, every state hash the same.", pass(after.passed), ask.notes.version)
        } else {
            format!("{}; {}, as the release says it may.", pass(after.passed), differ.join("; "))
        },
    );

    // 5. The workarounds the release fixes.
    let all = match workarounds::read(ask.project) {
        Ok(all) => all,
        Err(error) => return failed(outcome, steps, 5, error.message),
    };
    for workaround in all {
        let Some(number) = channel.issue_number(&workaround.issue) else { continue };
        if !ask.notes.fixes.contains(&number) {
            continue;
        }
        if workaround.proof.is_empty() {
            if let Err(error) = workarounds::set_fixed_in(ask.project, &workaround.id, &ask.notes.version) {
                return failed(outcome, steps, 5, error.message);
            }
            outcome.kept.push(KeptWorkaround {
                id: workaround.id.clone(),
                why: "It has no proof, so it cannot be removed safely.".into(),
            });
            continue;
        }
        let marks = channel.marks(&workaround.id, Some(number));
        let places = match workarounds::find(ask.project, &workaround, &marks) {
            Ok(places) => places,
            Err(error) => return failed(outcome, steps, 5, error.message),
        };
        let replacements: Vec<Option<String>> =
            places.iter().map(|place| (ask.replace)(&workaround, place)).collect();
        if replacements.iter().any(Option::is_none) {
            if let Err(error) = workarounds::set_fixed_in(ask.project, &workaround.id, &ask.notes.version) {
                return failed(outcome, steps, 5, error.message);
            }
            outcome.kept.push(KeptWorkaround {
                id: workaround.id.clone(),
                why: "Nothing was given to put in its place yet. The Engine screen offers your agent a request to replace it."
                    .into(),
            });
            continue;
        }
        // From the last place up, so that the lines of the places above stay where they were.
        for (place, with) in places.iter().zip(&replacements).rev() {
            if let Err(error) =
                workarounds::replace(ask.project, place, &marks, with.as_deref().unwrap_or(""))
            {
                return failed(outcome, steps, 5, error.message);
            }
        }
        if let Err(said) = proven(ask.new, ask.project, &workaround) {
            return failed(outcome, steps, 5, said);
        }
        if let Err(error) = workarounds::remove(ask.project, &workaround.id) {
            return failed(outcome, steps, 5, error.message);
        }
        outcome.removed.push(workaround.id);
    }
    steps.done(
        5,
        match (outcome.removed.len(), outcome.kept.len()) {
            (0, 0) => "The release fixes no workaround of this project.".to_owned(),
            (1, 0) => "1 workaround replaced and removed; its proof passes.".to_owned(),
            (removed, 0) => format!("{removed} workarounds replaced and removed; each proof passes."),
            (removed, kept) => format!("{removed} workarounds removed, {kept} kept."),
        },
    );

    // 6. Tell.
    let _ = record_project(
        ask.project,
        &ProjectRecord { way: ask.new.info().id, engine: ask.notes.version.clone() },
    );
    outcome.ok = true;
    outcome.said = format!(
        "The project moved from {} to {}. {} before and after{}.{}",
        outcome.from,
        outcome.to,
        pass(after.passed),
        if differ.is_empty() { ", with the same state hashes" } else { "" },
        match outcome.removed.len() {
            0 => String::new(),
            1 => format!(" Workaround {} is gone.", outcome.removed.join(", ")),
            n => format!(" {n} workarounds are gone: {}.", outcome.removed.join(", ")),
        }
    );
    steps.done(6, outcome.said.clone());
    outcome.steps = steps.steps;
    outcome
}

/// What the move is called where the studio lists what changed: the studio's own change, made on
/// the producer's click.
pub fn words(version: &str) -> String {
    format!("Moved this project to engine {version}.")
}

/// "1 playtest passes", "7 playtests pass".
fn pass(n: u32) -> String {
    if n == 1 { "1 playtest passes".into() } else { format!("{n} playtests pass") }
}

/// The check has no errors and every playtest passes, or the reason in words.
fn passing(way: &dyn Way, project: &Path, which: &str) -> Result<Playtests, String> {
    match way.problems(project) {
        Answer::Ok { value } if value.errors == 0 => {}
        Answer::Ok { value } => {
            let first =
                value.diagnostics.first().map(|d| format!(": {} {}", d.code, d.message)).unwrap_or_default();
            return Err(format!("The check with the {which} engine finds {} errors{first}.", value.errors));
        }
        Answer::Unanswered { reason } => return Err(reason),
        Answer::Failed { error } => return Err(error.message),
    }
    match way.playtests(project, None) {
        Answer::Ok { value } if value.failed == 0 => Ok(value),
        Answer::Ok { value } => {
            let names: Vec<&str> =
                value.playtests.iter().filter(|p| !p.ok).map(|p| p.name.as_str()).collect();
            Err(format!(
                "With the {which} engine, {} of {} playtests fail: {}.",
                value.failed,
                value.playtests.len(),
                names.join(", ")
            ))
        }
        Answer::Unanswered { reason } => Err(reason),
        Answer::Failed { error } => Err(error.message),
    }
}

/// After a workaround is replaced: the check has no errors and its proof passes.
fn proven(way: &dyn Way, project: &Path, workaround: &Workaround) -> Result<(), String> {
    match way.problems(project) {
        Answer::Ok { value } if value.errors == 0 => {}
        Answer::Ok { value } => {
            return Err(format!("With {} replaced, the check finds {} errors.", workaround.id, value.errors));
        }
        Answer::Unanswered { reason } => return Err(reason),
        Answer::Failed { error } => return Err(error.message),
    }
    let stem = workaround.proof.rsplit('/').next().unwrap_or(&workaround.proof);
    let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
    match way.playtests(project, Some(stem)) {
        Answer::Ok { value } => match value.playtests.iter().find(|p| p.path == workaround.proof) {
            Some(proof) if proof.ok => Ok(()),
            Some(_) => Err(format!("With {} replaced, its proof {} fails.", workaround.id, workaround.proof)),
            None => Err(format!("The proof of {}, {}, did not run.", workaround.id, workaround.proof)),
        },
        Answer::Unanswered { reason } => Err(reason),
        Answer::Failed { error } => Err(error.message),
    }
}

/// End a move that failed at `number`: put the saved state back when there is one.
fn finish(
    mut outcome: MoveOutcome,
    mut steps: Steps,
    number: u8,
    saved: Option<&String>,
    ask: &MoveRequest,
) -> MoveOutcome {
    outcome.failed_at = Some(number);
    let put_back = saved.map(|saved| ask.snapshots.restore(ask.project, ask.old, saved));
    outcome.restored = matches!(put_back, Some(Ok(())));
    let failed_words = steps.steps[number as usize - 1].said.clone();
    outcome.removed.clear();
    outcome.said = match put_back {
        Some(Ok(())) => format!(
            "Step {number} failed: {failed_words} Everything was put back; the project stays on {}{}.",
            outcome.from,
            if outcome.regression {
                ". It passed on the old engine and fails on the new one: that is a report of its own, a regression"
            } else {
                ""
            }
        ),
        Some(Err(Failure { message, .. })) => {
            format!("Step {number} failed: {failed_words} Putting the project back failed too: {message}")
        }
        None => format!("Step {number} failed: {failed_words} Nothing was changed."),
    };
    steps.steps[5].said = outcome.said.clone();
    outcome.steps = steps.steps;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::newer::snapshot::StudioSnapshots;
    use crate::project::OpenProject;
    use crate::test_channel::{self, Scripted};
    use crate::workarounds::NewWorkaround;
    use std::sync::Arc;

    struct Setup {
        /// Saved with the studio's own snapshots, as in the app. Dropped before the folders.
        project: OpenProject,
        _folders: (tempfile::TempDir, tempfile::TempDir),
        root: std::path::PathBuf,
        programs: std::path::PathBuf,
        way: Scripted,
    }

    /// A project that needs `mood` in its scene; 0.8.1 refuses it, so a workaround of issue 12
    /// writes it as a comment of its own, marked.
    fn setup() -> Setup {
        let games = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let root = test_channel::project(games.path(), "moon");
        let way = Scripted::default();
        let marks = way.channel().unwrap().marks("l-0001", Some(12));
        let scene = format!("[scene]\nsize = 4\n{}", workarounds::marked(&marks, "notes = \"mood: calm\""));
        std::fs::write(root.join("scenes/main.toml"), scene).unwrap();
        workarounds::add(
            &root,
            NewWorkaround {
                need: "The producer's need, in words.".into(),
                limit: "What the engine cannot do, in words.".into(),
                engine: String::new(),
                by: String::new(),
                issue: "https://example.org/engine/issues/12".into(),
                fingerprint: "sha256:12".into(),
                what: "The mood is written in the notes.".into(),
                files: vec!["scenes/main.toml".into()],
                proof: "tests/walk.toml".into(),
            },
        )
        .unwrap();
        let programs = cache.path().join("programs");
        std::fs::create_dir_all(&programs).unwrap();
        let ways: Vec<Arc<dyn Way>> = vec![Arc::new(way.clone())];
        let project = OpenProject::open(&root, &ways, &cache.path().join("cache")).unwrap();
        project.ensure_accepted().value().unwrap();
        Setup { project, _folders: (games, cache), root, programs, way }
    }

    fn notes(version: &str, fixes: &[u64]) -> ReleaseNotes {
        ReleaseNotes {
            version: version.into(),
            fixes: fixes.to_vec(),
            adds: vec!["`mood` in a scene".into()],
            changes_state_hashes: false,
            migrations: vec![],
            page: None,
        }
    }

    fn pinned(s: &Setup, version: &str, breaks: bool, changes: bool) -> Arc<dyn Way> {
        s.way.pinned(&test_channel::program(&s.programs, version, breaks, changes)).unwrap()
    }

    fn files(root: &Path) -> std::collections::BTreeMap<String, String> {
        let mut found = std::collections::BTreeMap::new();
        for entry in ["game.toml", "scenes/main.toml", "tests/walk.toml", ".gamestudio16x/limits.toml"] {
            found.insert(entry.to_owned(), std::fs::read_to_string(root.join(entry)).unwrap_or_default());
        }
        found
    }

    #[test]
    fn the_move_forwards_replaces_the_workaround_and_proves_it() {
        let s = setup();
        let (old, new) = (pinned(&s, "0.8.1", false, false), pinned(&s, "0.8.2", false, false));
        let replace = |w: &Workaround, place: &Place| {
            assert_eq!((w.id.as_str(), place.lines.as_str()), ("l-0001", "notes = \"mood: calm\"\n"));
            Some("notes = \"\"\n".to_owned())
        };
        let notes = notes("0.8.2", &[12]);
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: new.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &replace,
            running: None,
        });
        assert!(outcome.ok, "{outcome:#?}");
        assert_eq!((outcome.from.as_str(), outcome.to.as_str()), ("0.8.1", "0.8.2"));
        assert!(outcome.steps.iter().all(|step| step.state == StepState::Done), "{:#?}", outcome.steps);
        assert_eq!(outcome.steps.len(), 6);
        assert_eq!(outcome.removed, ["l-0001"]);
        let row = &outcome.playtests[0];
        assert_eq!(row.before.as_ref().unwrap().state_hash, row.after.as_ref().unwrap().state_hash);
        let scene = std::fs::read_to_string(s.root.join("scenes/main.toml")).unwrap();
        assert_eq!(scene, "[scene]\nsize = 4\nnotes = \"\"\n");
        assert!(workarounds::read(&s.root).unwrap().is_empty());
        assert_eq!(crate::files::project_record(&s.root).unwrap().engine, "0.8.2");
        assert!(
            outcome
                .said
                .starts_with("The project moved from 0.8.1 to 0.8.2. 1 playtest passes before and after"),
            "{}",
            outcome.said
        );
    }

    #[test]
    fn a_release_whose_playtests_fail_puts_everything_back_and_is_a_regression() {
        let s = setup();
        let before = files(&s.root);
        let (old, broken) = (pinned(&s, "0.8.1", false, false), pinned(&s, "0.8.2", true, false));
        let notes = notes("0.8.2", &[12]);
        let replace = |_: &Workaround, _: &Place| Some(String::new());
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: broken.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &replace,
            running: None,
        });
        assert!(!outcome.ok);
        assert_eq!((outcome.failed_at, outcome.restored, outcome.regression), (Some(4), true, true));
        assert_eq!(outcome.steps[3].state, StepState::Failed);
        assert_eq!(outcome.steps[4].state, StepState::NotReached);
        assert!(
            outcome.steps[3].said.starts_with("With the new engine, 1 of 1 playtests fail: walk."),
            "{}",
            outcome.steps[3].said
        );
        assert!(
            outcome.said.contains("Everything was put back; the project stays on 0.8.1"),
            "{}",
            outcome.said
        );
        assert_eq!(files(&s.root), before, "every file as it was, the workaround in place");
        assert!(outcome.removed.is_empty());
    }

    #[test]
    fn state_hashes_that_change_fail_the_move_unless_the_release_says_so() {
        let s = setup();
        let (old, changes) = (pinned(&s, "0.8.1", false, false), pinned(&s, "0.8.2", false, true));
        let keep = |_: &Workaround, _: &Place| None;
        let mut notes = notes("0.8.2", &[]);
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: changes.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &keep,
            running: None,
        });
        assert_eq!(outcome.failed_at, Some(4));
        assert!(outcome.steps[3].said.contains("walk ends in another state"), "{}", outcome.steps[3].said);
        notes.changes_state_hashes = true;
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: changes.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &keep,
            running: None,
        });
        assert!(outcome.ok, "{outcome:#?}");
        assert!(outcome.steps[3].said.contains("as the release says it may"));
    }

    #[test]
    fn a_workaround_with_nothing_to_put_in_its_place_stays() {
        let s = setup();
        let (old, new) = (pinned(&s, "0.8.1", false, false), pinned(&s, "0.8.2", false, false));
        let notes = notes("0.8.2", &[12]);
        let keep = |_: &Workaround, _: &Place| None;
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: new.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &keep,
            running: None,
        });
        assert!(outcome.ok);
        assert_eq!(
            outcome.kept,
            [KeptWorkaround {
                id: "l-0001".into(),
                why: "Nothing was given to put in its place yet. The Engine screen offers your agent a request to replace it.".into()
            }]
        );
        assert_eq!(workarounds::read(&s.root).unwrap().len(), 1);
    }

    #[test]
    fn a_replacement_that_breaks_the_proof_puts_everything_back() {
        let s = setup();
        let before = files(&s.root);
        let (old, new) = (pinned(&s, "0.8.1", false, false), pinned(&s, "0.8.2", false, false));
        let notes = notes("0.8.2", &[12]);
        let bad = |_: &Workaround, _: &Place| Some("mood = \"calm\" # refused\n".to_owned());
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: new.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &bad,
            running: None,
        });
        assert_eq!((outcome.failed_at, outcome.restored, outcome.regression), (Some(5), true, false));
        assert_eq!(outcome.steps[4].said, "With l-0001 replaced, the check finds 1 errors.");
        assert_eq!(files(&s.root), before);
    }

    #[test]
    fn the_wrong_program_or_a_failing_old_engine_stops_the_move_early() {
        let s = setup();
        let (old, other) = (pinned(&s, "0.8.1", false, false), pinned(&s, "0.9.0", false, false));
        let keep = |_: &Workaround, _: &Place| None;
        let notes = notes("0.8.2", &[]);
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: other.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &keep,
            running: None,
        });
        assert_eq!(outcome.failed_at, Some(3));
        assert_eq!(
            outcome.steps[2].said,
            "The new engine's program is version 0.9.0, and the release is 0.8.2."
        );
        std::fs::write(s.root.join("tests/walk.toml"), "fail\n").unwrap();
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: old.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &keep,
            running: None,
        });
        assert_eq!((outcome.failed_at, outcome.regression), (Some(2), false));
    }

    /// Every file of a folder with its bytes, the studio's snapshots aside.
    fn every_file(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, folder: &Path, into: &mut std::collections::BTreeMap<String, Vec<u8>>) {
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
        let mut files = std::collections::BTreeMap::new();
        walk(root, root, &mut files);
        files
    }

    #[test]
    fn a_move_changes_only_the_marked_lines_and_the_studios_records_and_no_other_project() {
        let s = setup();
        let other = test_channel::project(s.root.parent().unwrap(), "other");
        std::fs::create_dir_all(other.join(".gamestudio16x")).unwrap();
        std::fs::write(other.join(".gamestudio16x/limits.toml"), "# another project's limits\n").unwrap();
        let (others_before, before) = (every_file(&other), every_file(&s.root));
        let (old, new) = (pinned(&s, "0.8.1", false, false), pinned(&s, "0.8.2", false, false));
        let notes = notes("0.8.2", &[12]);
        let replace = |_: &Workaround, _: &Place| Some("notes = \"\"\n".to_owned());
        let outcome = run(&MoveRequest {
            project: &s.root,
            old: old.as_ref(),
            new: new.as_ref(),
            notes: &notes,
            snapshots: &StudioSnapshots::new(&s.project),
            replace: &replace,
            running: Some(s.project.playtests_lock()),
        });
        assert!(outcome.ok, "{outcome:#?}");
        assert_eq!(every_file(&other), others_before, "no file of another project is touched");
        let after = every_file(&s.root);
        let changed: Vec<&str> = after
            .iter()
            .filter(|(name, bytes)| before.get(*name) != Some(bytes))
            .map(|(name, _)| name.as_str())
            .chain(before.keys().filter(|name| !after.contains_key(*name)).map(String::as_str))
            .collect();
        // The scene's marked lines, the limits file's entry and the studio's record; the engine key
        // stays, since 0.8.1 and 0.8.2 share their minor version.
        assert_eq!(
            changed,
            [".gamestudio16x/limits.toml", ".gamestudio16x/project.toml", "scenes/main.toml"]
        );
    }
}
