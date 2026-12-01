//! A way to build's channel to its engine.
//!
//! Real work in the studio improves the engine: when the engine cannot do something, the studio
//! writes a report with a small project that shows it, works around it on its own side with the
//! lines marked, notices a newer engine, and moves a project to it. A way to build brings its own
//! channel, because everything the engine's side reads is in the engine's words: the block of a
//! report, the marks in a file, the address of an issue, the notes of a release, the key of a
//! project file that names the engine's version. This trait is those words.
//!
//! The studio's own part of the loop (the fingerprint, the limits, the check of what must never be
//! in a report, the workarounds file, the move) is in `reports`, `workarounds` and `newer`, and
//! names no engine.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::{Failure, FailureKind};

/// What kind of work a report asks of the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The engine does something its own reference says it does not.
    Bug,
    /// The engine cannot express what the producer needs.
    Limit,
    /// The producer needs something no part of the engine is near.
    Feature,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Bug => "bug",
            Kind::Limit => "limit",
            Kind::Feature => "feature",
        }
    }
}

/// The one command that shows a fault, named in the way's own words by `Channel::command`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repro {
    /// The check of the project's files.
    Check,
    /// The playtests.
    Test,
    /// The game running for Live view.
    Live,
}

/// A report as the studio made it, for the way to write in its channel's words.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub kind: Kind,
    pub title: String,
    /// What the producer needs, in their words.
    pub need: String,
    /// The engine version the small project was run on.
    pub engine: String,
    pub studio: String,
    /// The system, as `macos-aarch64`.
    pub system: String,
    pub template: Option<String>,
    /// The codes the engine printed for the small project, sorted, each once.
    pub codes: Vec<String>,
    pub fingerprint: String,
    /// The command that shows the fault, in the way's words.
    pub command: String,
    pub expected: String,
    pub actual: String,
    /// What the studio does instead, when it does something.
    pub workaround: Option<String>,
    /// The small project's files, by their path in it.
    pub files: Vec<ReportFile>,
    /// Free text for people. Never read by a program.
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportFile {
    pub path: String,
    pub text: String,
}

/// The two comment lines around a workaround's lines in a project file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    /// The first line, as it is written.
    pub begin: String,
    /// What every first line of this workaround starts with, whatever issue it names.
    pub begin_prefix: String,
    /// The last line, as it is written.
    pub end: String,
}

/// What a release of the engine says about itself, in the part a program reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseNotes {
    pub version: String,
    /// The issues it fixes, by number.
    pub fixes: Vec<u64>,
    /// What it adds, in the engine's words.
    pub adds: Vec<String>,
    /// True when a fix changes what an existing game does, so state hashes may differ.
    pub changes_state_hashes: bool,
    /// Steps for files of an older version, when a format changed.
    pub migrations: Vec<String>,
    /// The release's page, for people.
    pub page: Option<String>,
}

pub trait Channel: Send + Sync {
    /// Where reports go, in words for people.
    fn name(&self) -> String;

    /// The command that shows a fault, as a report names it.
    fn command(&self, repro: Repro) -> String;

    /// The files of a small project that a report carries, relative to its folder, sorted.
    fn report_files(&self, folder: &Path) -> Result<Vec<String>, Failure>;

    /// The body of the report: one block a program reads, the small project's files, then free
    /// text for people.
    fn body(&self, report: &Report) -> String;

    /// The page that opens a new issue with this title and body filled in.
    fn new_issue_page(&self, title: &str, body: &str, kind: Kind) -> String;

    /// An issue's address from its number.
    fn issue_address(&self, number: u64) -> String;

    /// An issue's number from its address, when the address is one of this channel's issues.
    fn issue_number(&self, address: &str) -> Option<u64>;

    /// The comments around workaround `id` in a project file.
    fn marks(&self, id: &str, issue: Option<u64>) -> Marks;

    /// Where the latest release is asked for, or why there is no such place.
    fn releases(&self) -> Result<String, String>;

    /// The release, from what that place answered.
    fn release(&self, answer: &str) -> Result<ReleaseNotes, Failure>;

    /// Make the project's files ask for this engine version. True when a file changed. Only the
    /// move to a newer engine calls it, on the producer's yes.
    fn set_engine(&self, project: &Path, version: &str) -> Result<bool, Failure>;

    /// The workarounds in the studio's own code for this engine, each with its place in the studio's
    /// source and the test that proves it. They are recorded like a project's, marked the same way.
    fn in_the_studio(&self) -> Vec<crate::workarounds::Workaround> {
        Vec::new()
    }

    /// Apply one migration a release names. A way that cannot says so, and the move stops.
    fn migrate(&self, _project: &Path, migration: &str) -> Result<(), Failure> {
        Err(Failure {
            kind: FailureKind::BadRequest,
            message: format!("The release names a migration this studio cannot apply: {migration}."),
            hint: Some("Move the project by hand, or wait for a studio that knows this migration.".into()),
        })
    }
}

/// Versions compared by their numbers: `0.10.0` is newer than `0.9.3`. Words after a `-` are
/// ignored. False when either cannot be read.
pub fn newer(candidate: &str, than: &str) -> bool {
    match (numbers(candidate), numbers(than)) {
        (Some(candidate), Some(than)) => candidate > than,
        _ => false,
    }
}

fn numbers(version: &str) -> Option<Vec<u64>> {
    let version = version.trim().trim_start_matches('v');
    let core = version.split(['-', '+']).next()?;
    let mut parts: Vec<u64> = core.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    while parts.len() < 3 {
        parts.push(0);
    }
    Some(parts)
}

/// Does the installed engine's version give what a project's files ask for? The wanted version is
/// matched on as many parts as it names: `0.8` by any `0.8.x`, `0.8.2` by `0.8.2` only.
pub fn satisfies(installed: &str, wanted: &str) -> bool {
    let parts = |version: &str| -> Option<Vec<u64>> {
        let core = version.trim().trim_start_matches('v').split(['-', '+']).next()?.to_owned();
        core.split('.').map(|part| part.parse().ok()).collect()
    };
    match (parts(installed), parts(wanted)) {
        (Some(installed), Some(wanted)) if !wanted.is_empty() && installed.len() >= wanted.len() => {
            installed[..wanted.len()] == wanted[..]
        }
        _ => false,
    }
}

/// Words for a project whose files ask for another engine version than the one installed, or none
/// when they agree or either is not known.
pub fn mismatch(wanted: Option<&str>, installed: Option<&str>) -> Option<String> {
    let (wanted, installed) = (wanted?.trim(), installed?.trim());
    (!wanted.is_empty() && !satisfies(installed, wanted))
        .then(|| format!("The project's files ask for engine {wanted}, and the engine here is {installed}."))
}

/// `0.8.1` → `0.8`. A version with one part is kept as it is.
pub fn minor(version: &str) -> String {
    let version = version.trim().trim_start_matches('v');
    let core = version.split(['-', '+']).next().unwrap_or(version);
    core.split('.').take(2).collect::<Vec<_>>().join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(newer("0.8.2", "0.8.1"));
        assert!(newer("0.10.0", "0.9.3"));
        assert!(newer("v1.0", "0.99.99"));
        assert!(!newer("0.8.1", "0.8.1"));
        assert!(!newer("0.8", "0.8.0"));
        assert!(!newer("0.8.0", "0.8.1-rc1"));
        assert!(!newer("soon", "0.8.1"));
        assert_eq!(minor("0.8.1"), "0.8");
        assert_eq!(minor("v0.8.1-rc2"), "0.8");
        assert_eq!(minor("1"), "1");
    }

    #[test]
    fn a_wanted_version_is_matched_on_the_parts_it_names() {
        assert!(satisfies("0.8.1", "0.8") && satisfies("0.8.1", "0.8.1") && satisfies("v0.8.1", "0"));
        assert!(!satisfies("0.8.1", "0.8.2") && !satisfies("0.1.0", "0.8") && !satisfies("0.8", "0.8.0"));
        assert!(!satisfies("soon", "0.8") && !satisfies("0.8.1", "later"));
        assert_eq!(mismatch(Some("0.1"), Some("0.1.0")), None);
        assert_eq!(mismatch(None, Some("0.1.0")), None);
        assert_eq!(mismatch(Some("0.8"), None), None);
        assert_eq!(
            mismatch(Some("0.8"), Some("0.1.0")).as_deref(),
            Some("The project's files ask for engine 0.8, and the engine here is 0.1.0.")
        );
    }
}
