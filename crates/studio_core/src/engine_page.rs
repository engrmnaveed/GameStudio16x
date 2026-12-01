//! What the Engine screen shows for the open project: the engine it runs on, a newer version and
//! what it fixes here, the workarounds in the project with the reports behind them, and the
//! reports waiting for the producer.
//!
//! The state of a report on the engine's side (reproduced, accepted, fixed in a version) is set by
//! the engine's intake, which does not exist yet; the page says so in words and shows what the
//! studio itself knows: drafted, opened in the browser, filed, declined.

use serde::{Deserialize, Serialize};

use crate::channel::{ReleaseNotes, newer};
use crate::files::key_of;
use crate::model::{Answer, EngineInfo};
use crate::newer::{ReleaseCheck, Watch};
use crate::project::OpenProject;
use crate::reports::ledger::Entry;
use crate::reports::{Desk, ReportDraft};
use crate::workarounds::{self, Place, Workaround};

/// What the screen says about the engine's own states of a report, until they can be read.
pub const ENGINE_STATES: &str = "The engine's side has no intake yet, so whether a report was reproduced, \
     accepted or fixed is not known here. Look at the issue itself.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnginePage {
    /// The engine that answers for the project now.
    pub engine: Answer<EngineInfo>,
    /// The engine version the project's files ask for.
    pub engine_wanted: Option<String>,
    /// In words, when the project's files ask for another version than the engine here.
    pub mismatch: Option<String>,
    /// Where reports go, in words. None when the way has no channel.
    pub channel: Option<String>,
    pub releases: ReleaseCheck,
    /// A release newer than the engine of the project, when one is known.
    pub newer: Option<Newer>,
    pub workarounds: Vec<WorkaroundRow>,
    /// The workarounds in the studio's own code for this engine.
    pub in_studio: Vec<Workaround>,
    /// Reports waiting for the producer's Send or Cancel.
    pub waiting: Vec<ReportDraft>,
    /// Reports of this project the studio opened, filed or the producer declined.
    pub reports: Vec<Entry>,
    /// What is known of the engine's states of a report, in words.
    pub engine_states: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Newer {
    pub notes: ReleaseNotes,
    /// The workarounds of this project whose issue the release fixes, by id.
    pub fixes_here: Vec<String>,
    /// The question to the producer, in words: what it fixes here, whether state hashes may change,
    /// whether files will be migrated.
    pub prompt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkaroundRow {
    pub workaround: Workaround,
    pub issue_number: Option<u64>,
    /// Where its marked lines are now.
    pub places: Vec<Place>,
    /// Why its lines cannot be found, when they cannot.
    pub problem: Option<String>,
    /// What this installation did with the report of its fault.
    pub report: Option<Entry>,
    /// The known release that fixes its issue, if one does.
    pub fixed_by: Option<String>,
}

/// The Engine screen's answer for the open project.
pub fn page(project: &OpenProject, desk: &Desk, watch: &Watch) -> Answer<EnginePage> {
    let way = project.way();
    let root = project.root();
    let facts = way.facts(root).value();
    let engine = way.engine();
    let releases = watch.state(way.as_ref());
    let channel = way.channel();
    let all = match workarounds::read(root) {
        Ok(all) => all,
        Err(error) => return Answer::Failed { error },
    };
    let ledger = match desk.ledger().entries() {
        Ok(ledger) => ledger,
        Err(error) => return Answer::Failed { error },
    };
    let latest = releases.latest.clone();
    let mut rows = Vec::new();
    for workaround in all {
        let issue_number = channel.and_then(|channel| channel.issue_number(&workaround.issue));
        let (places, problem) = match channel {
            Some(channel) => {
                match workarounds::find(root, &workaround, &channel.marks(&workaround.id, issue_number)) {
                    Ok(places) => (places, None),
                    Err(error) => (Vec::new(), Some(error.message)),
                }
            }
            None => (Vec::new(), Some("This way to build has no marks for workarounds.".into())),
        };
        let report = ledger
            .iter()
            .find(|entry| !workaround.fingerprint.is_empty() && entry.fingerprint == workaround.fingerprint)
            .cloned();
        let fixed_by = match (&latest, issue_number) {
            (Some(notes), Some(number)) if notes.fixes.contains(&number) => Some(notes.version.clone()),
            _ if !workaround.fixed_in.is_empty() => Some(workaround.fixed_in.clone()),
            _ => None,
        };
        rows.push(WorkaroundRow { workaround, issue_number, places, problem, report, fixed_by });
    }
    let running = engine.clone().value().map(|engine| engine.version);
    let wanted = facts.and_then(|facts| facts.engine_wanted);
    let newer = match (latest, running.clone()) {
        (Some(notes), Some(running)) if newer(&notes.version, &running) => {
            let fixes_here: Vec<String> = rows
                .iter()
                .filter(|row| row.issue_number.is_some_and(|number| notes.fixes.contains(&number)))
                .map(|row| row.workaround.id.clone())
                .collect();
            let prompt = prompt(&notes, &running, &rows, &fixes_here, &way.info().name);
            Some(Newer { notes, fixes_here, prompt })
        }
        _ => None,
    };
    let key = key_of(root);
    let fingerprints: Vec<&str> = rows.iter().map(|row| row.workaround.fingerprint.as_str()).collect();
    let reports = ledger
        .iter()
        .filter(|entry| entry.project == key || fingerprints.contains(&entry.fingerprint.as_str()))
        .cloned()
        .collect();
    Answer::ok(EnginePage {
        mismatch: channel
            .and_then(|channel| crate::channel::mismatch(channel, wanted.as_deref(), running.as_deref())),
        engine,
        engine_wanted: wanted,
        channel: channel.map(|channel| channel.name()),
        releases,
        newer,
        workarounds: rows,
        in_studio: channel.map(|channel| channel.in_the_studio()).unwrap_or_default(),
        waiting: desk.drafts(root),
        reports,
        engine_states: ENGINE_STATES.into(),
    })
}

fn prompt(
    notes: &ReleaseNotes,
    running: &str,
    rows: &[WorkaroundRow],
    fixes_here: &[String],
    way: &str,
) -> String {
    let fixes = if fixes_here.is_empty() {
        "It fixes nothing this project works around.".to_owned()
    } else {
        let named: Vec<String> = rows
            .iter()
            .filter(|row| fixes_here.contains(&row.workaround.id))
            .map(|row| format!("{} (issue {})", row.workaround.id, row.issue_number.unwrap_or_default()))
            .collect();
        format!("It fixes what this project works around: {}.", named.join(", "))
    };
    let hashes = if notes.changes_state_hashes {
        "State hashes may change: the release says a fix changes what an existing game does."
    } else {
        "State hashes stay the same."
    };
    let migrations = match notes.migrations.len() {
        0 => "No files will be migrated.".to_owned(),
        n => format!("{n} migrations will change the project's files."),
    };
    format!(
        "Move this project from {running} to {}? {fixes} {hashes} {migrations} After the move, the studio runs the \
         program you choose for every project built with {way}.",
        notes.version
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel::Channel;
    use crate::newer::fetch::{Fetch, Fetched};
    use crate::test_channel::{self, Scripted};
    use crate::way::Way;
    use crate::workarounds::NewWorkaround;
    use std::sync::Arc;

    struct Notes;
    impl Fetch for Notes {
        fn get(&self, _: &str, _: Option<&str>) -> Result<Fetched, crate::model::Failure> {
            Ok(Fetched::New { etag: None, text: "version = \"0.8.2\"\nfixes = [12]\n".into() })
        }
    }

    #[test]
    fn the_page_tells_the_newer_version_what_it_fixes_here_and_each_workaround_with_its_report() {
        let games = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let root = test_channel::project(games.path(), "moon");
        let way = Scripted { releases: Some("http://127.0.0.1:9/latest".into()), ..Scripted::default() };
        let marks = way.marks("l-0001", Some(12));
        std::fs::write(
            root.join("scenes/main.toml"),
            format!("[scene]\n{}", workarounds::marked(&marks, "notes = 1")),
        )
        .unwrap();
        workarounds::add(
            &root,
            NewWorkaround {
                need: "The producer's need, in words.".into(),
                limit: "What the engine cannot do, in words.".into(),
                engine: String::new(),
                issue: "https://example.org/engine/issues/12".into(),
                fingerprint: "sha256:12".into(),
                what: "notes".into(),
                files: vec!["scenes/main.toml".into()],
                proof: "tests/walk.toml".into(),
            },
        )
        .unwrap();
        let ways: Vec<Arc<dyn Way>> = vec![Arc::new(way)];
        let project = OpenProject::open(&root, &ways, cache.path()).unwrap();
        let desk = Desk::new(config.path());
        let watch = Watch::new(config.path());

        let before = page(&project, &desk, &watch).value().unwrap();
        assert_eq!(
            (before.newer.as_ref(), before.releases.state),
            (None, crate::newer::CheckState::NotChecked)
        );
        assert_eq!(before.workarounds[0].places[0].begin, 2);

        watch.check(ways[0].as_ref(), &Notes, std::time::SystemTime::now());
        let after = page(&project, &desk, &watch).value().unwrap();
        let newer = after.newer.clone().unwrap();
        assert_eq!(newer.fixes_here, ["l-0001"]);
        assert_eq!(
            newer.prompt,
            "Move this project from 0.8.1 to 0.8.2? It fixes what this project works around: l-0001 (issue 12). \
             State hashes stay the same. No files will be migrated. After the move, the studio runs the program you \
             choose for every project built with Scripted."
        );
        assert_eq!(after.workarounds[0].fixed_by.as_deref(), Some("0.8.2"));
        assert_eq!(after.engine_wanted.as_deref(), Some("0.8"));
        assert_eq!(after.mismatch, None);
        std::fs::write(root.join("game.toml"), "name = \"moon\"\nengine = \"0.9\"\n").unwrap();
        let asks_another = page(&project, &desk, &watch).value().unwrap();
        assert_eq!(
            asks_another.mismatch.as_deref(),
            Some("This project asks for 0.9; the installed engine is 0.8.1.")
        );
        assert_eq!(after.channel.as_deref(), Some("the test engine's issues"));
        // It reads into the model the screens are given.
        let json = serde_json::to_string(&Answer::ok(after.clone())).unwrap();
        assert!(!json.contains(&*games.path().to_string_lossy()));
    }
}
