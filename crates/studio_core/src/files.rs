//! The studio's own files.
//!
//! In the app's config folder, which the shell passes in: `settings.toml` (the
//! engine's program per way to build, an agent's program the person chose, and whether the studio
//! may ask for releases over the network) and `projects.toml` (the folders opened
//! before, newest first). Inside a project, `.gamestudio16x/project.toml`: the
//! way it is built and the exact engine version it last ran on, written only
//! when that changes. The snapshots beside it are `snapshots`'s; a reject there
//! is the only other write into a project, and only on the producer's click.
//!
//! What a project is called and which engine it asks for are read from its own
//! files each time; the list keeps only where it is.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::model::{Answer, Failure, FailureKind, KnownProject};
use crate::way::Way;

const SETTINGS: &str = "settings.toml";
const PROJECTS: &str = "projects.toml";
const PROJECT_FILE: &str = "project.toml";

/// How many projects Home remembers.
const REMEMBERED: usize = 50;

/// What the person chose in Settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The engine's program for each way to build, by the way's id.
    #[serde(default)]
    pub engines: BTreeMap<String, PathBuf>,
    /// An agent's program the person chose, by the agent's id, for one the studio does not find.
    #[serde(default)]
    pub agents: BTreeMap<String, PathBuf>,
    /// Whether the studio may ask a source of the engines' releases that is not on this machine, at
    /// start and once an hour. Off until the person turns it on (record 0009).
    #[serde(default)]
    pub releases_over_network: bool,
}

impl Settings {
    /// Give each agent the program these settings name for it, or none.
    pub fn apply_agents(&self, adapters: &[Arc<dyn agents::Adapter>]) {
        for adapter in adapters {
            adapter.use_program(self.agents.get(adapter.id()).map(PathBuf::as_path));
        }
    }

    /// Give each way the program these settings name for it, or none.
    pub fn apply(&self, ways: &[Arc<dyn Way>]) {
        for way in ways {
            way.use_program(self.engines.get(&way.info().id).map(PathBuf::as_path));
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ProjectList {
    #[serde(default)]
    projects: Vec<Remembered>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Remembered {
    folder: PathBuf,
}

/// The studio's files in the app's config folder.
#[derive(Debug, Clone)]
pub struct StudioFiles {
    folder: PathBuf,
}

impl StudioFiles {
    pub fn new(config_folder: &Path) -> Self {
        StudioFiles { folder: config_folder.to_path_buf() }
    }

    /// The settings, or the defaults when none were saved yet.
    pub fn settings(&self) -> Result<Settings, Failure> {
        read_toml(&self.folder.join(SETTINGS)).map(Option::unwrap_or_default)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), Failure> {
        write_toml(&self.folder.join(SETTINGS), settings, "# GameStudio16x's settings.\n")
    }

    /// The projects opened before, newest first, as Home shows them. A folder that is gone
    /// or no longer a project stays in the list with `present: false`.
    pub fn known_projects(&self, ways: &[Arc<dyn Way>]) -> Result<Vec<KnownProject>, Failure> {
        let list: ProjectList = read_toml(&self.folder.join(PROJECTS))?.unwrap_or_default();
        // Each way's engine is asked once, for every project of the way.
        let engines: BTreeMap<String, Option<String>> = if list.projects.is_empty() {
            BTreeMap::new()
        } else {
            ways.iter()
                .map(|way| (way.info().id, way.engine().value().map(|engine| engine.version)))
                .collect()
        };
        Ok(list.projects.iter().map(|remembered| known(&remembered.folder, ways, &engines)).collect())
    }

    /// Put a folder at the top of the list.
    pub fn remember(&self, folder: &Path) -> Result<(), Failure> {
        let path = self.folder.join(PROJECTS);
        let mut list: ProjectList = read_toml(&path)?.unwrap_or_default();
        list.projects.retain(|remembered| remembered.folder != folder);
        list.projects.insert(0, Remembered { folder: folder.to_path_buf() });
        list.projects.truncate(REMEMBERED);
        write_toml(&path, &list, "# The projects GameStudio16x opened, newest first.\n")
    }

    /// The folder a row of Home stands for.
    pub fn folder_of(&self, key: &str) -> Result<Option<PathBuf>, Failure> {
        let list: ProjectList = read_toml(&self.folder.join(PROJECTS))?.unwrap_or_default();
        Ok(list.projects.into_iter().map(|remembered| remembered.folder).find(|folder| key_of(folder) == key))
    }
}

fn known(folder: &Path, ways: &[Arc<dyn Way>], engines: &BTreeMap<String, Option<String>>) -> KnownProject {
    let folder_name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let way = folder.is_dir().then(|| ways.iter().find(|way| way.is_project(folder))).flatten();
    let facts = way.map(|way| (way.info(), way.facts(folder)));
    let (name, engine_wanted) = match facts.as_ref().map(|(_, facts)| facts) {
        Some(Answer::Ok { value }) => (value.name.clone(), value.engine_wanted.clone()),
        _ => (folder_name, None),
    };
    let installed = facts.as_ref().and_then(|(info, _)| engines.get(&info.id).cloned().flatten());
    KnownProject {
        name,
        place: shorten_home(folder, home().as_deref()),
        key: key_of(folder),
        present: way.is_some(),
        engine_mismatch: way.and_then(|way| way.channel()).and_then(|channel| {
            crate::channel::mismatch(channel, engine_wanted.as_deref(), installed.as_deref())
        }),
        way: facts.map(|(info, _)| info),
        engine_wanted,
    }
}

/// The folder for people: the home folder shown as `~`.
pub fn shorten_home(folder: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => folder.display().to_string(),
    }
}

fn home() -> Option<PathBuf> {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(variable).filter(|home| !home.is_empty()).map(PathBuf::from)
}

/// An opaque, stable key for a folder.
pub fn key_of(folder: &Path) -> String {
    format!("{:016x}", fnv1a(folder.to_string_lossy().as_bytes()))
}

/// FNV-1a, 64 bits: a short stable name for a path. Not for security.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

/// What `.gamestudio16x/project.toml` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRecord {
    /// The id of the way the project is built.
    pub way: String,
    /// The exact version of the engine the project last ran on.
    pub engine: String,
}

/// The studio's record inside a project, if it has one that can be read.
pub fn project_record(project: &Path) -> Option<ProjectRecord> {
    read_toml(&project.join(crate::PROJECT_FOLDER).join(PROJECT_FILE)).ok().flatten()
}

/// Write the studio's record inside a project when it changed. True when it was written.
pub fn record_project(project: &Path, record: &ProjectRecord) -> Result<bool, Failure> {
    if project_record(project).as_ref() == Some(record) {
        return Ok(false);
    }
    let path = project.join(crate::PROJECT_FOLDER).join(PROJECT_FILE);
    write_toml(
        &path,
        record,
        "# GameStudio16x's own record: the way this project is built and the engine it last ran on.\n",
    )?;
    Ok(true)
}

pub(crate) fn read_toml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, Failure> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io(path, &error.to_string())),
    };
    toml::from_str(&text).map(Some).map_err(|error| Failure {
        kind: FailureKind::Io,
        message: format!("{} could not be read: {}", name_of(path), error.message()),
        hint: Some("Fix or delete the file; the studio writes it again.".into()),
    })
}

/// Write a file whole: into a file beside it, then renamed over it, so a reader never sees half.
pub(crate) fn write_toml(path: &Path, value: &impl Serialize, heading: &str) -> Result<(), Failure> {
    let body = toml::to_string(value).map_err(|error| io(path, &error.to_string()))?;
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(|error| io(path, &error.to_string()))?;
    let beside = path.with_extension("toml.writing");
    std::fs::write(&beside, format!("{heading}{body}")).map_err(|error| io(path, &error.to_string()))?;
    std::fs::rename(&beside, path).map_err(|error| {
        let _ = std::fs::remove_file(&beside);
        io(path, &error.to_string())
    })
}

fn io(path: &Path, error: &str) -> Failure {
    Failure {
        kind: FailureKind::Io,
        message: format!("{} could not be written: {error}.", name_of(path)),
        hint: None,
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plain;

    #[test]
    fn settings_are_saved_read_and_given_to_the_ways() {
        let config = tempfile::tempdir().unwrap();
        let files = StudioFiles::new(&config.path().join("app"));
        assert_eq!(files.settings().unwrap(), Settings::default());
        let mut settings = Settings::default();
        settings.engines.insert("plain".into(), PathBuf::from("engines").join("plain"));
        files.save_settings(&settings).unwrap();
        assert_eq!(files.settings().unwrap(), settings);

        let plain = Arc::new(Plain::default());
        let ways: Vec<Arc<dyn Way>> = vec![plain.clone()];
        settings.apply(&ways);
        assert_eq!(
            plain.program.lock().unwrap().as_deref(),
            Some(PathBuf::from("engines").join("plain").as_path())
        );
        Settings::default().apply(&ways);
        assert_eq!(*plain.program.lock().unwrap(), None);
    }

    #[test]
    fn asking_for_releases_over_the_network_is_off_until_the_person_turns_it_on() {
        let config = tempfile::tempdir().unwrap();
        let files = StudioFiles::new(config.path());
        assert!(!files.settings().unwrap().releases_over_network);
        // Settings saved before the setting existed read as off.
        std::fs::write(config.path().join(SETTINGS), "[engines]\n").unwrap();
        assert!(!files.settings().unwrap().releases_over_network);
        let settings = Settings { releases_over_network: true, ..Settings::default() };
        files.save_settings(&settings).unwrap();
        assert!(files.settings().unwrap().releases_over_network);
    }

    #[test]
    fn a_broken_settings_file_is_one_clear_line() {
        let config = tempfile::tempdir().unwrap();
        std::fs::write(config.path().join(SETTINGS), "engines = [").unwrap();
        let failure = StudioFiles::new(config.path()).settings().unwrap_err();
        assert_eq!(failure.kind, FailureKind::Io);
        assert!(failure.message.starts_with("settings.toml could not be read"), "{}", failure.message);
        assert!(!failure.message.contains('\n'), "{}", failure.message);
    }

    #[test]
    fn known_projects_read_their_names_from_their_files_and_keep_the_gone_ones() {
        let config = tempfile::tempdir().unwrap();
        let games = tempfile::tempdir().unwrap();
        let ways: Vec<Arc<dyn Way>> = vec![Arc::new(Plain::default())];
        let town = games.path().join("river_town");
        let maze = games.path().join("old_maze");
        for (folder, name) in [(&town, "River Town"), (&maze, "Old Maze")] {
            std::fs::create_dir(folder).unwrap();
            std::fs::write(folder.join("game.txt"), name).unwrap();
        }
        let files = StudioFiles::new(config.path());
        files.remember(&maze).unwrap();
        files.remember(&town).unwrap();
        files.remember(&maze).unwrap();
        std::fs::remove_dir_all(&maze).unwrap();

        let rows = files.known_projects(&ways).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].name.as_str(), rows[0].present, rows[0].way.as_ref()), ("old_maze", false, None));
        assert_eq!(rows[0].engine_wanted, None);
        assert_eq!((rows[1].name.as_str(), rows[1].present), ("River Town", true));
        assert_eq!(rows[1].way.as_ref().map(|way| way.id.as_str()), Some("plain"));
        assert_eq!(rows[1].engine_wanted.as_deref(), Some("1"));
        assert_eq!(files.folder_of(&rows[1].key).unwrap(), Some(town.clone()));
        assert_eq!(files.folder_of("nothing").unwrap(), None);
        assert!(!rows[1].key.contains(std::path::MAIN_SEPARATOR));

        // The rows serialise into the model the screens read.
        let json = serde_json::to_value(&rows).unwrap();
        assert_eq!(json[0]["present"], false);
    }

    #[test]
    fn the_home_folder_is_shown_as_a_tilde() {
        let home = Path::new("home").join("pat");
        let folder = home.join("games").join("river_town");
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(shorten_home(&folder, Some(&home)), format!("~{sep}games{sep}river_town"));
        assert_eq!(shorten_home(&home, Some(&home)), "~");
        assert_eq!(shorten_home(&folder, Some(Path::new("elsewhere"))), folder.display().to_string());
        assert_eq!(shorten_home(&folder, None), folder.display().to_string());
    }

    #[test]
    fn the_project_record_is_written_only_when_it_changes() {
        let project = tempfile::tempdir().unwrap();
        let record = ProjectRecord { way: "plain".into(), engine: "0.1.0".into() };
        assert_eq!(project_record(project.path()), None);
        assert!(record_project(project.path(), &record).unwrap());
        let file = project.path().join(".gamestudio16x/project.toml");
        let written = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert!(!record_project(project.path(), &record).unwrap());
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), written);
        let newer = ProjectRecord { engine: "0.2.0".into(), ..record };
        assert!(record_project(project.path(), &newer).unwrap());
        assert_eq!(project_record(project.path()), Some(newer));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("way = \"plain\"") && text.contains("engine = \"0.2.0\""), "{text}");
        // Only the one file, and nothing left beside it.
        let names: Vec<_> = std::fs::read_dir(project.path().join(".gamestudio16x")).unwrap().collect();
        assert_eq!(names.len(), 1);
    }

    #[test]
    fn home_says_when_a_project_asks_for_another_engine_than_the_one_installed() {
        let config = tempfile::tempdir().unwrap();
        let games = tempfile::tempdir().unwrap();
        let ways: Vec<Arc<dyn Way>> = vec![Arc::new(crate::test_channel::Scripted::default())];
        let same = crate::test_channel::project(games.path(), "same");
        let other = crate::test_channel::project(games.path(), "other");
        std::fs::write(other.join("game.toml"), "name = \"other\"\nengine = \"0.9\"\n").unwrap();
        let files = StudioFiles::new(config.path());
        files.remember(&same).unwrap();
        files.remember(&other).unwrap();
        let rows = files.known_projects(&ways).unwrap();
        assert_eq!(
            rows[0].engine_mismatch.as_deref(),
            Some("This project asks for 0.9; the installed engine is 0.8.1.")
        );
        assert_eq!(rows[1].engine_mismatch, None);
        // None is left out of the JSON, so the rows read as they did.
        assert!(serde_json::to_value(&rows[1]).unwrap().get("engine_mismatch").is_none());
    }
}
