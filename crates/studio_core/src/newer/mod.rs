//! Noticing a newer engine, and moving a project to it.
//!
//! When: at start, when a project is created, and once an hour while the studio runs (`Watch`).
//! How: one request for the engine's latest release, sent with the tag of the answer the studio
//! already has, so that "nothing new" costs almost nothing (`fetch`). The address is the way's
//! (`Channel::releases`); until the way says a source exists, nothing is asked. A source that is not
//! on this machine is asked only once the person turned on asking over the network, a setting that
//! is off until they do (the audit of 0.2, R2; record 0009). The release's
//! notes a program reads say what it fixes, whether state hashes may change and whether files are
//! migrated. Moving a project, on the producer's yes, is `moving`.

pub mod fetch;
pub mod moving;
pub mod snapshot;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::channel::ReleaseNotes;
use crate::model::Failure;
use crate::toml_file;
use crate::way::Way;

use fetch::{Fetch, Fetched};

pub const FILE: &str = "releases.toml";

/// How often the studio asks while it runs.
pub const EVERY: Duration = Duration::from_secs(60 * 60);

/// Why the studio asks now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Start,
    NewProject,
    /// A tick of the studio's clock. It asks when an hour has passed since it last asked.
    Tick,
}

/// What the studio knows of a way's releases, as the Engine screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseCheck {
    pub state: CheckState,
    /// What the state means here, in words.
    pub words: String,
    /// When it last asked, in seconds since 1970, UTC.
    pub checked_at: Option<u64>,
    /// The latest release, when one is known.
    pub latest: Option<ReleaseNotes>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    /// Nothing is asked: the way names no source of releases, or its source is not on this machine
    /// and asking over the network is off.
    Off,
    /// A source exists and has not been asked yet.
    NotChecked,
    Checked,
    /// The last request failed. What was known before is kept.
    Failed,
}

/// What is kept of a way's releases between runs, in `releases.toml` of the config folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Known {
    #[serde(default)]
    etag: Option<String>,
    #[serde(default)]
    notes: Option<ReleaseNotes>,
    #[serde(default)]
    checked_at: Option<u64>,
    #[serde(default)]
    failed: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct KnownFile {
    #[serde(default)]
    ways: BTreeMap<String, Known>,
}

/// The studio's watch on the engines' releases. The shell keeps one.
pub struct Watch {
    path: PathBuf,
    known: Mutex<BTreeMap<String, Known>>,
    last: Mutex<Option<Instant>>,
    /// Whether the person allows asking a source that is not on this machine. Off until they turn it
    /// on; the shell sets it from the settings.
    network: AtomicBool,
}

impl Watch {
    pub fn new(config: &Path) -> Watch {
        let path = config.join(FILE);
        let known = toml_file::read::<KnownFile>(&path).ok().flatten().unwrap_or_default().ways;
        Watch { path, known: Mutex::new(known), last: Mutex::new(None), network: AtomicBool::new(false) }
    }

    /// Allow, or stop, asking a source of releases that is not on this machine.
    pub fn allow_network(&self, yes: bool) {
        self.network.store(yes, Ordering::SeqCst);
    }

    /// Whether asking a source that is not on this machine is allowed.
    pub fn network_allowed(&self) -> bool {
        self.network.load(Ordering::SeqCst)
    }

    /// Whether the studio may ask this address now.
    fn may_ask(&self, address: &str) -> bool {
        fetch::on_this_machine(address) || self.network_allowed()
    }

    /// Should the studio ask now?
    pub fn due(&self, when: When, now: Instant) -> bool {
        match when {
            When::Start | When::NewProject => true,
            When::Tick => self
                .last
                .lock()
                .map(|last| last.is_none_or(|last| now.saturating_duration_since(last) >= EVERY))
                .unwrap_or(true),
        }
    }

    /// Ask every way that names a source the studio may ask, when it is due. True when it asked.
    pub fn tick(
        &self,
        when: When,
        now: Instant,
        wall: SystemTime,
        ways: &[Arc<dyn Way>],
        fetch: &dyn Fetch,
    ) -> bool {
        if !self.due(when, now) {
            return false;
        }
        if let Ok(mut last) = self.last.lock() {
            *last = Some(now);
        }
        let mut asked = false;
        for way in ways {
            if way
                .channel()
                .is_some_and(|channel| channel.releases().is_ok_and(|address| self.may_ask(&address)))
            {
                self.check(way.as_ref(), fetch, wall);
                asked = true;
            }
        }
        asked
    }

    /// Ask a way's source now, whatever the schedule says, if the studio may ask it.
    pub fn check(&self, way: &dyn Way, fetch: &dyn Fetch, wall: SystemTime) -> ReleaseCheck {
        let Some(channel) = way.channel() else { return self.state(way) };
        let Ok(address) = channel.releases() else { return self.state(way) };
        if !self.may_ask(&address) {
            return self.state(way);
        }
        let id = way.info().id;
        let mut known =
            self.known.lock().map(|known| known.get(&id).cloned().unwrap_or_default()).unwrap_or_default();
        known.checked_at = Some(seconds(wall));
        let result: Result<(), Failure> = (|| {
            match fetch.get(&address, known.etag.as_deref().filter(|_| known.notes.is_some()))? {
                Fetched::Same => {}
                Fetched::New { etag, text } => {
                    known.notes = Some(channel.release(&text)?);
                    known.etag = etag;
                }
            }
            Ok(())
        })();
        known.failed = result.err().map(|error| error.message);
        if let Ok(mut all) = self.known.lock() {
            all.insert(id, known);
            let _ = toml_file::write(
                &self.path,
                &KnownFile { ways: all.clone() },
                "# GameStudio16x: the latest release of each way's engine, as last asked.\n",
            );
        }
        self.state(way)
    }

    /// What is known of a way's releases, without asking.
    pub fn state(&self, way: &dyn Way) -> ReleaseCheck {
        let off =
            |words: String| ReleaseCheck { state: CheckState::Off, words, checked_at: None, latest: None };
        let Some(channel) = way.channel() else {
            return off("This way to build tells of no releases.".into());
        };
        let address = match channel.releases() {
            Ok(address) => address,
            Err(reason) => return off(reason),
        };
        let known =
            self.known.lock().ok().and_then(|known| known.get(&way.info().id).cloned()).unwrap_or_default();
        if !self.may_ask(&address) {
            // What was asked before, while it was on, is still shown.
            return ReleaseCheck {
                state: CheckState::Off,
                words:
                    "Not asked: the engine's source of releases is not on this machine, and asking over the \
                        network is off."
                        .into(),
                checked_at: known.checked_at,
                latest: known.notes,
            };
        }
        let (state, words) = match (&known.failed, &known.notes, known.checked_at) {
            (Some(failed), _, _) => (CheckState::Failed, format!("The last check failed: {failed}")),
            (None, Some(notes), Some(_)) => {
                (CheckState::Checked, format!("The latest release is {}.", notes.version))
            }
            (None, None, Some(_)) => (CheckState::Checked, "No release is known.".into()),
            (None, _, None) => (CheckState::NotChecked, "Not checked yet.".into()),
        };
        ReleaseCheck { state, words, checked_at: known.checked_at, latest: known.notes }
    }
}

fn seconds(at: SystemTime) -> u64 {
    at.duration_since(SystemTime::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_channel::Scripted;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A source that answers from a list and counts what it was asked.
    struct Source {
        notes: Mutex<String>,
        asked: AtomicUsize,
        tags: Mutex<Vec<Option<String>>>,
    }

    impl Fetch for Source {
        fn get(&self, _: &str, etag: Option<&str>) -> Result<Fetched, Failure> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.tags.lock().unwrap().push(etag.map(str::to_owned));
            let notes = self.notes.lock().unwrap().clone();
            let tag = format!("\"{}\"", notes.len());
            if etag == Some(tag.as_str()) {
                return Ok(Fetched::Same);
            }
            if notes.is_empty() {
                return Err(Failure {
                    kind: crate::model::FailureKind::Io,
                    message: "down".into(),
                    hint: None,
                });
            }
            Ok(Fetched::New { etag: Some(tag), text: notes })
        }
    }

    fn ways(releases: Option<&str>) -> Vec<Arc<dyn Way>> {
        vec![Arc::new(Scripted { releases: releases.map(str::to_owned), ..Scripted::default() })]
    }

    #[test]
    fn nothing_is_asked_while_the_way_names_no_source() {
        let config = tempfile::tempdir().unwrap();
        let watch = Watch::new(config.path());
        let source =
            Source { notes: Mutex::new(String::new()), asked: AtomicUsize::new(0), tags: Mutex::new(vec![]) };
        let ways = ways(None);
        assert!(!watch.tick(When::Start, Instant::now(), SystemTime::now(), &ways, &source));
        assert_eq!(source.asked.load(Ordering::SeqCst), 0);
        let state = watch.state(ways[0].as_ref());
        assert_eq!(
            (state.state, state.words.as_str()),
            (CheckState::Off, "The test engine has no releases.")
        );
    }

    #[test]
    fn at_start_on_a_new_project_and_once_an_hour_with_the_known_tag() {
        let config = tempfile::tempdir().unwrap();
        let watch = Watch::new(config.path());
        let source = Source {
            notes: Mutex::new("version = \"0.8.1\"\n".into()),
            asked: AtomicUsize::new(0),
            tags: Mutex::new(vec![]),
        };
        let ways = ways(Some("http://127.0.0.1:9/latest"));
        let start = Instant::now();
        let wall = SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_083_200);
        assert!(watch.tick(When::Start, start, wall, &ways, &source));
        assert_eq!(watch.state(ways[0].as_ref()).latest.unwrap().version, "0.8.1");
        // Within the hour nothing is asked; a new project asks at once.
        assert!(!watch.tick(When::Tick, start + Duration::from_secs(59 * 60), wall, &ways, &source));
        assert!(watch.tick(When::NewProject, start + Duration::from_secs(59 * 60), wall, &ways, &source));
        assert_eq!(source.asked.load(Ordering::SeqCst), 2);
        // A release is published; the next hour notices it.
        *source.notes.lock().unwrap() = "version = \"0.8.2\"\nfixes = [7]\n".into();
        assert!(!watch.tick(When::Tick, start + Duration::from_secs(60 * 60), wall, &ways, &source));
        assert!(watch.tick(When::Tick, start + Duration::from_secs(119 * 60), wall, &ways, &source));
        let state = watch.state(ways[0].as_ref());
        assert_eq!(
            (state.state, state.latest.as_ref().unwrap().fixes.clone()),
            (CheckState::Checked, vec![7])
        );
        assert_eq!(state.checked_at, Some(1_796_083_200));
        let tags = source.tags.lock().unwrap().clone();
        assert_eq!(tags, [None, Some("\"18\"".into()), Some("\"18\"".into())]);
        // What is known is kept for the next run.
        let again = Watch::new(config.path());
        assert_eq!(again.state(ways[0].as_ref()).latest.unwrap().version, "0.8.2");
    }

    #[test]
    fn a_source_not_on_this_machine_is_asked_only_once_the_person_allows_it() {
        let config = tempfile::tempdir().unwrap();
        let watch = Watch::new(config.path());
        let source = Source {
            notes: Mutex::new("version = \"0.8.1\"\n".into()),
            asked: AtomicUsize::new(0),
            tags: Mutex::new(vec![]),
        };
        let ways = ways(Some("https://example.org/engine/releases/latest"));
        assert!(!watch.network_allowed(), "off until the person turns it on");
        let start = Instant::now();
        assert!(!watch.tick(When::Start, start, SystemTime::now(), &ways, &source));
        assert!(!watch.tick(When::NewProject, start, SystemTime::now(), &ways, &source));
        let state = watch.check(ways[0].as_ref(), &source, SystemTime::now());
        assert_eq!(source.asked.load(Ordering::SeqCst), 0, "nothing left the machine");
        assert_eq!(
            (state.state, state.words.as_str(), state.checked_at),
            (
                CheckState::Off,
                "Not asked: the engine's source of releases is not on this machine, and asking over the network \
                 is off.",
                None
            )
        );
        // Turned on, it is asked at once and then by the hour; turned off, it is not asked again.
        watch.allow_network(true);
        assert!(watch.tick(When::NewProject, start, SystemTime::now(), &ways, &source));
        assert_eq!(watch.state(ways[0].as_ref()).latest.unwrap().version, "0.8.1");
        watch.allow_network(false);
        assert!(!watch.tick(When::Tick, start + EVERY, SystemTime::now(), &ways, &source));
        assert_eq!(source.asked.load(Ordering::SeqCst), 1);
        let state = watch.state(ways[0].as_ref());
        assert_eq!((state.state, state.latest.unwrap().version.as_str()), (CheckState::Off, "0.8.1"));
        // A source on this machine is asked with the setting off: nothing leaves it.
        let local = self::ways(Some("http://127.0.0.1:9/latest"));
        assert!(watch.tick(When::Start, start, SystemTime::now(), &local, &source));
        assert_eq!(source.asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_failed_check_says_why_and_keeps_what_was_known() {
        let config = tempfile::tempdir().unwrap();
        let watch = Watch::new(config.path());
        let source = Source {
            notes: Mutex::new("version = \"0.8.1\"\n".into()),
            asked: AtomicUsize::new(0),
            tags: Mutex::new(vec![]),
        };
        let ways = ways(Some("http://127.0.0.1:9/latest"));
        watch.check(ways[0].as_ref(), &source, SystemTime::now());
        *source.notes.lock().unwrap() = String::new();
        let state = watch.check(ways[0].as_ref(), &source, SystemTime::now());
        assert_eq!((state.state, state.words.as_str()), (CheckState::Failed, "The last check failed: down"));
        assert_eq!(state.latest.unwrap().version, "0.8.1");
    }
}
