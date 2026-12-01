//! An open project: a folder, the way it is built, and what the screens ask of it.
//!
//! The shell makes one from a folder and the ways to build it knows, and calls
//! it from background threads. Each question is asked of the project's way; the
//! core adds only what a way should not have to know: which way, where the
//! studio's cache is, and that every path a screen sends stays inside its root.
//!
//! It also keeps the studio's snapshots of the project (`snapshots`): what was
//! accepted, what changed since, and putting files back.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::agent::AgentDesk;
use crate::bridge::records::{BridgeCall, BridgeFile, LookingAt};
use crate::bridge::{Bridge, Setup};
use crate::files::{ProjectRecord, fnv1a, key_of, record_project};
use crate::model::{
    Answer, Changes, Explanation, Failure, FailureKind, FileSides, FileText, ImageRef, ImageStore,
    LiveRequest, LiveView, Moment, Outcome, Pick, Picture, Playtests, Problems, Project, ProjectChanged,
    Request, SnapshotInfo, World,
};
use crate::paths::{self, Checked};
use crate::snapshots::{self, Store};
use crate::watch::Watching;
use crate::way::{Live, Way};

/// The largest project file the studio reads as text: 1 MiB. River Town's largest is 23 KB.
pub const FILE_LIMIT: u64 = 1024 * 1024;
/// The largest picture the studio reads: 32 MiB. A 4096 × 4096 picture, the engine's largest
/// frame, is 64 MiB raw and a few MiB as PNG.
pub const IMAGE_LIMIT: u64 = 32 * 1024 * 1024;

pub struct OpenProject {
    /// The project's folder, canonical.
    root: PathBuf,
    way: Arc<dyn Way>,
    /// The studio's cache for this project: `<cache>/projects/<key>`.
    cache: PathBuf,
    live: Mutex<Option<Box<dyn Live>>>,
    watching: Mutex<Option<Watching>>,
    /// Held while the playtests run: one run at a time, so a snapshot keeps the pictures of its own run.
    /// Shared with the bridge, whose tools that write into the project hold it too.
    testing: Arc<Mutex<()>>,
    /// Held while the snapshots are read or written: one at a time.
    snapshots: Mutex<()>,
    /// The limits the snapshots keep to.
    pub(crate) limits: snapshots::Limits,
    /// The tool server an agent connects to, while the project is open.
    bridge: Mutex<Option<Bridge>>,
    /// The agent the studio started in this project, if any. Closing the project stops it.
    agent: AgentDesk,
}

impl OpenProject {
    /// Open a folder with the first of `ways` that says it is one of its projects. The
    /// studio's pictures for it go under `cache_root`, which is outside every project.
    pub fn open(folder: &Path, ways: &[Arc<dyn Way>], cache_root: &Path) -> Result<OpenProject, Failure> {
        let root = folder.canonicalize().map_err(|error| Failure {
            kind: if error.kind() == std::io::ErrorKind::NotFound {
                FailureKind::BadRequest
            } else {
                FailureKind::Io
            },
            message: format!("The folder could not be opened: {error}."),
            hint: None,
        })?;
        if !root.is_dir() {
            return Err(Failure {
                kind: FailureKind::NotAProject,
                message: "A project is a folder, and this is a file.".into(),
                hint: Some("Open the folder that holds the project's files.".into()),
            });
        }
        let Some(way) = ways.iter().find(|way| way.is_project(&root)).cloned() else {
            return Err(Failure {
                kind: FailureKind::NotAProject,
                message: "This folder is not a project of any way to build the studio knows.".into(),
                hint: Some("Open the folder that holds the project's files, or start a new project.".into()),
            });
        };
        let cache = cache_root.join("projects").join(key_of(&root));
        let agent = AgentDesk::new(&root, &cache.join("agents"));
        let project = OpenProject {
            root,
            way,
            cache,
            live: Mutex::new(None),
            watching: Mutex::new(None),
            testing: Arc::new(Mutex::new(())),
            snapshots: Mutex::new(()),
            limits: snapshots::Limits::default(),
            bridge: Mutex::new(None),
            agent,
        };
        project.record_engine();
        Ok(project)
    }

    /// Write down the engine version the project runs on now, inside the studio's folder,
    /// when it differs from what is written there. The project opens all the same if this
    /// cannot be written: the record is the studio's, not the game's.
    fn record_engine(&self) {
        if let Answer::Ok { value } = self.way.engine() {
            let record = ProjectRecord { way: self.way.info().id, engine: value.version };
            let _ = record_project(&self.root, &record);
        }
    }

    /// The project's folder, canonical. For the shell, never for a screen.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn way(&self) -> &Arc<dyn Way> {
        &self.way
    }

    /// The agent of this project: the conversation with the agent the studio started here.
    pub fn agent(&self) -> &AgentDesk {
        &self.agent
    }

    /// What the project is, which engine answers for it and which areas it fills. Agent and
    /// Changes are the studio's own, so every project fills them.
    pub fn project(&self) -> Answer<Project> {
        let engine = self.way.engine();
        self.way.facts(&self.root).map(|facts| {
            let mut areas = facts.areas;
            for own in [crate::areas::AGENT, crate::areas::CHANGES] {
                if !areas.iter().any(|area| area == own) {
                    areas.push(own.into());
                }
            }
            Project {
                name: facts.name,
                folder: self
                    .root
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                way: self.way.info(),
                engine_wanted: facts.engine_wanted,
                engine,
                areas,
            }
        })
    }

    pub fn problems(&self) -> Answer<Problems> {
        self.way.problems(&self.root)
    }

    /// The playtests, all of them or those whose name contains `only`. One run at a time.
    pub fn playtests(&self, only: Option<&str>) -> Answer<Playtests> {
        let _running = self.testing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.way.playtests(&self.root, only)
    }

    /// The lock on runs of the playtests. The move to a newer engine holds it while it runs them
    /// with two engines and writes the project's files, so that nothing runs beside it.
    pub fn playtests_lock(&self) -> &Mutex<()> {
        &self.testing
    }

    /// Put every file of the game back as snapshot `id` holds it: the move to a newer engine undoes
    /// itself with this when a step fails. Only after the producer's click.
    pub fn restore_snapshot(&self, id: u64) -> Answer<Outcome> {
        self.snapshots(|store| store.restore(id))
    }

    pub fn world(&self, at: &Moment) -> Answer<World> {
        match self.checked_moment(at) {
            Ok(at) => self.way.world(&self.root, &at),
            Err(error) => Answer::Failed { error },
        }
    }

    /// A picture of a moment, drawn into the studio's cache for this project. Its name says
    /// whose moment it is and which frame (`hamlet-f71-…png`), so the same moment drawn again
    /// replaces the old picture.
    pub fn picture(&self, at: &Moment) -> Answer<Picture> {
        let at = match self.checked_moment(at) {
            Ok(at) => at,
            Err(error) => return Answer::Failed { error },
        };
        if let Err(error) = std::fs::create_dir_all(&self.cache) {
            return Answer::failed(
                FailureKind::Io,
                format!("The studio's cache could not be made: {error}."),
            );
        }
        // Drawn under a name of its own first: the frame is known only from the answer.
        static DRAWING: AtomicU64 = AtomicU64::new(0);
        let drawing =
            format!(".drawing-{}-{}.png", std::process::id(), DRAWING.fetch_add(1, Ordering::Relaxed));
        let out = self.cache.join(&drawing);
        let answer = self.way.picture(&self.root, &at, &out, &drawing);
        let Answer::Ok { value: mut picture } = answer else {
            let _ = std::fs::remove_file(&out);
            return answer;
        };
        let name = picture_name(&at, picture.frame);
        if let Err(error) = std::fs::rename(&out, self.cache.join(&name)) {
            let _ = std::fs::remove_file(&out);
            return Answer::failed(
                FailureKind::Io,
                format!("The picture could not be kept in the cache: {error}."),
            );
        }
        picture.image = ImageRef { store: ImageStore::Cache, path: name };
        Answer::ok(picture)
    }

    pub fn explain(&self, topic: &str) -> Answer<Explanation> {
        self.way.explain(topic)
    }

    /// The game running, at an address that shows what was asked. The game is started once and
    /// kept until the project is closed or `stop_live` is called.
    pub fn live(&self, ask: &LiveRequest) -> Answer<LiveView> {
        let ask = match &ask.playtest {
            Some(playtest) => match self.in_project(playtest) {
                Ok(checked) => LiveRequest { playtest: Some(checked.relative), pause_at: ask.pause_at },
                Err(error) => return Answer::Failed { error },
            },
            None => ask.clone(),
        };
        let Ok(mut live) = self.live.lock() else {
            return Answer::failed(
                FailureKind::Io,
                "Live view is in a broken state; close the project and open it again.",
            );
        };
        if live.is_none() {
            match self.way.live(&self.root) {
                Answer::Ok { value } => *live = Some(value),
                Answer::Unanswered { reason } => return Answer::Unanswered { reason },
                Answer::Failed { error } => return Answer::Failed { error },
            }
        }
        let url = live.as_ref().map(|live| live.url_for(&ask)).unwrap_or_default();
        Answer::ok(LiveView { url })
    }

    /// Stop the game of Live view, if it runs.
    pub fn stop_live(&self) {
        let running = self.live.lock().map(|mut live| live.take()).unwrap_or(None);
        drop(running);
    }

    /// A file of the project, to read. Up to `FILE_LIMIT`, and text only.
    pub fn file(&self, path: &str) -> Answer<FileText> {
        let checked = match self.in_project(path) {
            Ok(checked) => checked,
            Err(error) => return Answer::Failed { error },
        };
        match read_limited(&checked, FILE_LIMIT) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => Answer::ok(FileText { path: checked.relative, text }),
                Err(_) => {
                    Answer::failed(FailureKind::BadRequest, format!("`{}` is not text.", checked.relative))
                }
            },
            Err(error) => Answer::Failed { error },
        }
    }

    /// The bytes of a picture: a file of the project, one the studio drew into its cache, or one
    /// a snapshot keeps.
    pub fn image(&self, image: &ImageRef) -> Answer<Vec<u8>> {
        if image.store == ImageStore::Snapshot {
            return match self.store().image(&image.path) {
                Ok(bytes) => Answer::ok(bytes),
                Err(error) => Answer::Failed { error },
            };
        }
        let checked = match image.store {
            ImageStore::Snapshot => unreachable!("answered above"),
            ImageStore::Project => self.in_project(&image.path),
            ImageStore::Cache => self
                .cache
                .canonicalize()
                .map_err(|_| Failure {
                    kind: FailureKind::BadRequest,
                    message: format!("There is no picture `{}` in the studio's cache.", image.path),
                    hint: None,
                })
                .and_then(|cache| paths::inside(&cache, &image.path)),
        };
        match checked.and_then(|checked| read_limited(&checked, IMAGE_LIMIT)) {
            Ok(bytes) => Answer::ok(bytes),
            Err(error) => Answer::Failed { error },
        }
    }

    /// Watch the project's files. Each burst of changes that concern the game is checked again
    /// and handed to `on_change`, on the watcher's own thread. Watching again replaces the old one.
    pub fn watch(&self, on_change: impl Fn(ProjectChanged) + Send + 'static) -> Answer<()> {
        let Ok(mut watching) = self.watching.lock() else {
            return Answer::failed(
                FailureKind::Io,
                "The watcher is in a broken state; close the project and open it again.",
            );
        };
        // The old watcher stops before the new one starts, so no change is told twice.
        drop(watching.take());
        match Watching::start(self.root.clone(), self.way.clone(), Box::new(on_change)) {
            Ok(started) => {
                *watching = Some(started);
                Answer::ok(())
            }
            Err(error) => Answer::Failed { error },
        }
    }

    // The studio's snapshots: what was accepted, what changed since, and putting files back.

    fn store(&self) -> Store<'_> {
        Store { root: &self.root, way: self.way.as_ref(), testing: &self.testing, limits: self.limits }
    }

    /// Ask the snapshots, one question at a time.
    fn snapshots<T>(&self, ask: impl FnOnce(&Store<'_>) -> Result<T, snapshots::Halt>) -> Answer<T> {
        let _held = self.snapshots.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        snapshots::answer(ask(&self.store()))
    }

    /// The accepted state, taken from the folder now the first time a project is opened. The
    /// shell calls this right after opening, off the window's thread: it runs the playtests.
    pub fn ensure_accepted(&self) -> Answer<SnapshotInfo> {
        self.snapshots(|store| store.ensure_accepted())
    }

    /// A request to an agent begins. Call it before the agent is given the request: the snapshot
    /// is the folder as it was before the agent touched it, with its playtests.
    pub fn request_started(&self, request: &Request) -> Answer<SnapshotInfo> {
        self.snapshots(|store| store.request_started(request))
    }

    /// A request to an agent has ended. Call it however the request ended: done, failed or
    /// stopped, and when the studio closes while one runs. Changes made after it are by hand.
    pub fn request_ended(&self, request_id: &str) -> Answer<SnapshotInfo> {
        self.snapshots(|store| store.request_ended(request_id))
    }

    /// What changed since the producer last accepted, grouped by request.
    pub fn changes(&self) -> Answer<Changes> {
        self.snapshots(|store| store.changes())
    }

    /// One changed file, as accepted and now.
    pub fn file_sides(&self, path: &str) -> Answer<FileSides> {
        self.snapshots(|store| store.sides(path))
    }

    /// Accept these files as they are now.
    pub fn accept(&self, picks: &[Pick]) -> Answer<Outcome> {
        self.snapshots(|store| store.accept(picks))
    }

    /// Put these files back as they were accepted, on the producer's click. The one time the
    /// studio writes a project's own files.
    pub fn reject(&self, picks: &[Pick]) -> Answer<Outcome> {
        self.snapshots(|store| store.reject(picks))
    }

    /// Start the bridge for this project and write `.gamestudio16x/bridge.json`. `on_call` hears
    /// of every tool call an agent makes, on the thread that served it. Starting again replaces
    /// the bridge before, with a new port and token.
    pub fn start_bridge(&self, on_call: impl Fn(BridgeCall) + Send + Sync + 'static) -> Answer<BridgeFile> {
        let Ok(mut bridge) = self.bridge.lock() else {
            return Answer::failed(
                FailureKind::Io,
                "The bridge is in a broken state; close the project and open it again.",
            );
        };
        drop(bridge.take());
        let setup = Setup {
            root: self.root.clone(),
            way: self.way.clone(),
            cache: self.cache.clone(),
            testing: self.testing.clone(),
        };
        match Bridge::start(setup, on_call) {
            Ok(started) => {
                let file = started.file().clone();
                *bridge = Some(started);
                Answer::ok(file)
            }
            Err(error) => Answer::Failed { error },
        }
    }

    /// Where the bridge is and its token, while it runs.
    pub fn bridge_file(&self) -> Option<BridgeFile> {
        self.bridge.lock().ok()?.as_ref().map(|bridge| bridge.file().clone())
    }

    /// What the producer is looking at now, for the agent's `looking_at`.
    pub fn look(&self, at: LookingAt) {
        if let Some(bridge) = self.bridge.lock().ok().as_ref().and_then(|bridge| bridge.as_ref()) {
            bridge.look(at);
        }
    }

    /// The tool calls agents made since the bridge started, oldest first.
    pub fn bridge_calls(&self) -> Vec<BridgeCall> {
        self.bridge.lock().ok().and_then(|bridge| bridge.as_ref().map(Bridge::calls)).unwrap_or_default()
    }

    /// Close the project: the bridge, the watcher, the live view and the agent stop. Dropping it does the same.
    pub fn close(self) {}

    fn in_project(&self, path: &str) -> Result<Checked, Failure> {
        paths::inside(&self.root, path)
    }

    /// The moment with its paths checked and tidied.
    fn checked_moment(&self, at: &Moment) -> Result<Moment, Failure> {
        let tidy = |path: &Option<String>| -> Result<Option<String>, Failure> {
            path.as_deref().map(|path| self.in_project(path).map(|checked| checked.relative)).transpose()
        };
        Ok(Moment { playtest: tidy(&at.playtest)?, scene: tidy(&at.scene)?, frame: at.frame })
    }
}

impl Drop for OpenProject {
    fn drop(&mut self) {
        // The agent first: it is connected to the bridge. A request it worked on ends with its
        // snapshot, as the changes package asks when the studio closes while one runs.
        if let Some(request) = self.agent.close() {
            let _ = self.request_ended(&request);
        }
        if let Ok(mut bridge) = self.bridge.lock() {
            drop(bridge.take());
        }
        if let Ok(mut watching) = self.watching.lock() {
            drop(watching.take());
        }
        self.stop_live();
    }
}

/// `hamlet-f71-3f2a9c.png`: the playtest's (or else the scene's) file name, the frame, and a
/// short hash of the moment's paths, so that two files of one name in two folders never share
/// a picture.
fn picture_name(at: &Moment, frame: u64) -> String {
    let stem = |path: &Option<String>| {
        path.as_deref().map(|path| {
            let file = path.rsplit('/').next().unwrap_or(path);
            file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_owned()
        })
    };
    let label = match (stem(&at.playtest), stem(&at.scene)) {
        (Some(playtest), Some(scene)) => format!("{playtest}-{scene}"),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => "start".into(),
    };
    let label: String = label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let paths = format!("{}\n{}", at.playtest.as_deref().unwrap_or(""), at.scene.as_deref().unwrap_or(""));
    format!("{label}-f{frame}-{:06x}.png", fnv1a(paths.as_bytes()) & 0xff_ffff)
}

fn read_limited(checked: &Checked, limit: u64) -> Result<Vec<u8>, Failure> {
    let size = std::fs::metadata(&checked.file).map(|meta| (meta.is_file(), meta.len()));
    match size {
        Ok((false, _)) => Err(Failure {
            kind: FailureKind::BadRequest,
            message: format!("`{}` is a folder, not a file.", checked.relative),
            hint: None,
        }),
        Ok((true, size)) if size > limit => Err(Failure {
            kind: FailureKind::BadRequest,
            message: format!(
                "`{}` is {} MiB; the studio reads files up to {} MiB.",
                checked.relative,
                size.div_ceil(1024 * 1024),
                limit / (1024 * 1024)
            ),
            hint: Some("Open it in an editor of your own.".into()),
        }),
        Ok(_) => std::fs::read(&checked.file).map_err(|error| Failure {
            kind: FailureKind::Io,
            message: format!("`{}` could not be read: {error}.", checked.relative),
            hint: None,
        }),
        Err(error) => Err(Failure {
            kind: FailureKind::Io,
            message: format!("`{}` could not be read: {error}.", checked.relative),
            hint: None,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plain;
    use std::sync::atomic::Ordering;

    struct Setup {
        _folders: (tempfile::TempDir, tempfile::TempDir),
        root: PathBuf,
        cache_root: PathBuf,
        plain: Arc<Plain>,
        ways: Vec<Arc<dyn Way>>,
    }

    fn setup() -> Setup {
        let games = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let root = games.path().join("tiny");
        std::fs::create_dir_all(root.join("scenes")).unwrap();
        std::fs::write(root.join("game.txt"), "Tiny").unwrap();
        std::fs::write(root.join("scenes/main.toml"), "[scene]\n").unwrap();
        std::fs::write(games.path().join("secret.txt"), "outside").unwrap();
        let plain = Arc::new(Plain::default());
        let ways: Vec<Arc<dyn Way>> = vec![plain.clone()];
        let cache_root = cache.path().to_path_buf();
        Setup { root, cache_root, plain, ways, _folders: (games, cache) }
    }

    fn failure<T: std::fmt::Debug>(answer: Answer<T>) -> Failure {
        match answer {
            Answer::Failed { error } => error,
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn a_project_opens_with_its_way_and_records_its_engine() {
        let s = setup();
        let project = OpenProject::open(&s.root, &s.ways, &s.cache_root).unwrap();
        let summary = project.project().value().unwrap();
        assert_eq!((summary.name.as_str(), summary.folder.as_str()), ("Tiny", "tiny"));
        assert_eq!(summary.way.id, "plain");
        assert_eq!(
            summary.areas,
            ["problems", "agent", "changes"],
            "the studio fills Agent and Changes itself"
        );
        assert_eq!(summary.engine.value().unwrap().version, "1.2.3");
        let record = crate::files::project_record(&s.root).unwrap();
        assert_eq!((record.way.as_str(), record.engine.as_str()), ("plain", "1.2.3"));
    }

    #[test]
    fn a_folder_of_no_way_does_not_open() {
        let s = setup();
        std::fs::remove_file(s.root.join("game.txt")).unwrap();
        let error = OpenProject::open(&s.root, &s.ways, &s.cache_root).err().unwrap();
        assert_eq!(error.kind, FailureKind::NotAProject);
        let error = OpenProject::open(&s.root.join("nothing"), &s.ways, &s.cache_root).err().unwrap();
        assert_eq!(error.kind, FailureKind::BadRequest);
        assert!(
            !s.root.join(crate::PROJECT_FOLDER).exists(),
            "nothing written into a folder that did not open"
        );
    }

    #[test]
    fn files_are_read_inside_the_project_only() {
        let s = setup();
        let project = OpenProject::open(&s.root, &s.ways, &s.cache_root).unwrap();
        let text = project.file("./scenes/main.toml").value().unwrap();
        assert_eq!((text.path.as_str(), text.text.as_str()), ("scenes/main.toml", "[scene]\n"));
        for hostile in
            ["../secret.txt", "/etc/passwd", "scenes/../../secret.txt", "scenes", "nothing.toml", ""]
        {
            assert_eq!(failure(project.file(hostile)).kind, FailureKind::BadRequest, "{hostile}");
        }
        std::fs::write(s.root.join("big.toml"), vec![b'a'; (FILE_LIMIT + 1) as usize]).unwrap();
        let error = failure(project.file("big.toml"));
        assert_eq!(error.message, "`big.toml` is 2 MiB; the studio reads files up to 1 MiB.");
        std::fs::write(s.root.join("picture.png"), [0x89, 0xff, 0xfe]).unwrap();
        assert_eq!(failure(project.file("picture.png")).message, "`picture.png` is not text.");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_out_of_the_project_is_refused_everywhere() {
        let s = setup();
        let project = OpenProject::open(&s.root, &s.ways, &s.cache_root).unwrap();
        std::os::unix::fs::symlink(
            s.root.parent().unwrap().join("secret.txt"),
            s.root.join("scenes/out.toml"),
        )
        .unwrap();
        assert_eq!(failure(project.file("scenes/out.toml")).kind, FailureKind::BadRequest);
        let image = ImageRef { store: ImageStore::Project, path: "scenes/out.toml".into() };
        assert_eq!(failure(project.image(&image)).kind, FailureKind::BadRequest);
        let at = Moment { playtest: Some("scenes/out.toml".into()), ..Moment::default() };
        assert_eq!(failure(project.world(&at)).kind, FailureKind::BadRequest);
        assert!(s.plain.asked.lock().unwrap().is_empty(), "the way was never asked");
    }

    #[test]
    fn a_picture_goes_into_the_cache_under_a_name_from_its_moment() {
        let s = setup();
        let project = OpenProject::open(&s.root, &s.ways, &s.cache_root).unwrap();
        let at = Moment { playtest: None, scene: Some("scenes/main.toml".into()), frame: None };
        let picture = project.picture(&at).value().unwrap();
        assert_eq!(picture.image.store, ImageStore::Cache);
        assert!(picture.image.path.starts_with("main-f7-"), "{}", picture.image.path);
        assert!(picture.image.path.ends_with(".png"));
        assert_eq!(project.image(&picture.image).value().unwrap(), b"\x89PNG plain");
        // The same moment again is the same file; nothing is left beside it.
        assert_eq!(project.picture(&at).value().unwrap().image, picture.image);
        let cache = s.cache_root.join("projects").join(key_of(project.root()));
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);
        assert!(!cache.starts_with(project.root()));
        // The cache's pictures are inside the cache only.
        for hostile in ["../projects", "../../x", "/etc/passwd", "nothing.png"] {
            let image = ImageRef { store: ImageStore::Cache, path: hostile.into() };
            assert_eq!(failure(project.image(&image)).kind, FailureKind::BadRequest, "{hostile}");
        }
        let bad = Moment { playtest: Some("../secret.txt".into()), ..Moment::default() };
        assert_eq!(failure(project.picture(&bad)).kind, FailureKind::BadRequest);
    }

    #[test]
    fn picture_names_differ_for_files_of_one_name_in_two_folders() {
        let one = Moment { playtest: Some("tests/a/hamlet.toml".into()), ..Moment::default() };
        let two = Moment { playtest: Some("tests/b/hamlet.toml".into()), ..Moment::default() };
        assert_ne!(picture_name(&one, 71), picture_name(&two, 71));
        assert!(picture_name(&one, 71).starts_with("hamlet-f71-"));
        let both = Moment {
            playtest: Some("tests/x y.toml".into()),
            scene: Some("scenes/v.toml".into()),
            frame: None,
        };
        assert!(picture_name(&both, 3).starts_with("x_y-v-f3-"));
    }

    #[test]
    fn the_live_view_starts_once_and_stops_when_the_project_closes() {
        let s = setup();
        let project = OpenProject::open(&s.root, &s.ways, &s.cache_root).unwrap();
        assert_eq!(project.live(&LiveRequest::default()).value().unwrap().url, "http://127.0.0.1:9/");
        let replay = LiveRequest { playtest: Some("./scenes/main.toml".into()), pause_at: None };
        assert_eq!(project.live(&replay).value().unwrap().url, "http://127.0.0.1:9/?input=scenes/main.toml");
        let hostile = LiveRequest { playtest: Some("../secret.txt".into()), pause_at: None };
        assert_eq!(failure(project.live(&hostile)).kind, FailureKind::BadRequest);
        assert_eq!(s.plain.started.load(Ordering::SeqCst), 1);
        project.close();
        assert_eq!(s.plain.stopped.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_watcher_tells_a_change_and_stops_when_the_project_closes() {
        let s = setup();
        let project = OpenProject::open(&s.root, &s.ways, &s.cache_root).unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        project.watch(move |changed| send.send(changed).unwrap()).value().unwrap();
        std::fs::write(s.root.join("ignored.txt"), "x").unwrap();
        std::fs::create_dir(s.root.join("ignored")).unwrap();
        std::fs::write(s.root.join("ignored/x.png"), "x").unwrap();
        std::fs::write(s.root.join("scenes/main.toml"), "[scene]\nchanged = true\n").unwrap();
        let mut files = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !files.contains(&"scenes/main.toml".to_string()) {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let changed = receive.recv_timeout(left).expect("a change within 5 s");
            assert!(changed.problems.clone().value().is_some());
            files.extend(changed.files);
        }
        assert!(!files.iter().any(|file| file.starts_with("ignored/")), "{files:?}");
        project.close();
        // The callback went with the watcher: once what was sent is read, the channel is closed.
        loop {
            match receive.recv_timeout(std::time::Duration::from_secs(2)) {
                Ok(_) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("the watcher still runs"),
            }
        }
    }
}
