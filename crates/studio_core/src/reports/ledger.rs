//! What this installation did with each fault: the limits on the studio's own behaviour.
//!
//! `reports.toml` in the app's config folder, outside every project: one entry per fingerprint,
//! with what happened to it and the day. It is what keeps the rules: at most `PER_DAY` reports a
//! day from one installation, never the same fingerprint filed twice, and a fault the producer
//! declined is not asked about again.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Failure;
use crate::toml_file;

pub const FILE: &str = "reports.toml";

/// How many reports one installation sends in a day, at most.
pub const PER_DAY: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryState {
    /// The engine's new-issue page was opened with the text filled in. The studio cannot know
    /// whether the producer sent it there.
    Opened,
    /// The issue exists, and its address is known.
    Filed,
    /// The producer declined to send it. The studio does not ask again for this fault.
    Declined,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub fingerprint: String,
    pub title: String,
    pub state: EntryState,
    /// The day it happened, `2026-12-01`, in UTC.
    pub on: String,
    /// The issue's address, once known.
    #[serde(default)]
    pub issue: String,
    /// The project it came from, by the studio's opaque key. Never a path.
    #[serde(default)]
    pub project: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct LedgerFile {
    #[serde(default, rename = "report")]
    reports: Vec<Entry>,
}

/// The ledger in a config folder.
#[derive(Debug, Clone)]
pub struct Ledger {
    path: PathBuf,
}

impl Ledger {
    pub fn new(config: &Path) -> Ledger {
        Ledger { path: config.join(FILE) }
    }

    pub fn entries(&self) -> Result<Vec<Entry>, Failure> {
        Ok(toml_file::read::<LedgerFile>(&self.path)?.unwrap_or_default().reports)
    }

    pub fn find(&self, fingerprint: &str) -> Result<Option<Entry>, Failure> {
        Ok(self.entries()?.into_iter().find(|entry| entry.fingerprint == fingerprint))
    }

    /// How many reports were opened or filed on `day`.
    pub fn sent_on(&self, day: &str) -> Result<usize, Failure> {
        Ok(self
            .entries()?
            .iter()
            .filter(|entry| entry.on == day && entry.state != EntryState::Declined)
            .count())
    }

    /// Write down what happened to a fault. An entry of the same fingerprint is replaced; a known
    /// issue's address is kept.
    pub fn record(&self, mut entry: Entry) -> Result<(), Failure> {
        let mut file = toml_file::read::<LedgerFile>(&self.path)?.unwrap_or_default();
        if let Some(old) = file.reports.iter().position(|old| old.fingerprint == entry.fingerprint) {
            let old = file.reports.remove(old);
            if entry.issue.is_empty() {
                entry.issue = old.issue;
            }
        }
        file.reports.push(entry);
        toml_file::write(
            &self.path,
            &file,
            "# GameStudio16x: what this installation did with each report to an engine.\n",
        )
    }

    /// The issue's address of a fault that was opened: it is now filed.
    pub fn filed(&self, fingerprint: &str, issue: &str) -> Result<bool, Failure> {
        let Some(mut entry) = self.find(fingerprint)? else { return Ok(false) };
        entry.state = EntryState::Filed;
        entry.issue = issue.to_owned();
        self.record(entry)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(fingerprint: &str, state: EntryState, on: &str) -> Entry {
        Entry {
            fingerprint: fingerprint.into(),
            title: "t".into(),
            state,
            on: on.into(),
            issue: String::new(),
            project: "k".into(),
        }
    }

    #[test]
    fn entries_are_kept_one_per_fingerprint_and_counted_by_day() {
        let config = tempfile::tempdir().unwrap();
        let ledger = Ledger::new(config.path());
        assert!(ledger.entries().unwrap().is_empty());
        ledger.record(entry("sha256:a", EntryState::Opened, "2026-12-01")).unwrap();
        ledger.record(entry("sha256:b", EntryState::Declined, "2026-12-01")).unwrap();
        ledger.record(entry("sha256:c", EntryState::Opened, "2026-11-30")).unwrap();
        assert_eq!(ledger.sent_on("2026-12-01").unwrap(), 1);
        assert!(ledger.filed("sha256:a", "https://example.org/issues/4").unwrap());
        assert!(!ledger.filed("sha256:z", "https://example.org/issues/5").unwrap());
        ledger.record(entry("sha256:a", EntryState::Opened, "2026-12-02")).unwrap();
        let a = ledger.find("sha256:a").unwrap().unwrap();
        assert_eq!((a.state, a.issue.as_str()), (EntryState::Opened, "https://example.org/issues/4"));
        assert_eq!(ledger.entries().unwrap().len(), 3);
        let text = std::fs::read_to_string(config.path().join(FILE)).unwrap();
        assert!(text.contains("[[report]]") && !text.contains(&*config.path().to_string_lossy()), "{text}");
    }
}
