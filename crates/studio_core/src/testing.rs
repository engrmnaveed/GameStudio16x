//! A way to build for the core's own tests: no engine, plain files.
//!
//! A project is a folder holding `game.txt`, whose text is the project's name.
//! Pictures are a few bytes; the live view is an address nobody serves.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::model::{
    Answer, EngineInfo, Explanation, ImageRef, ImageStore, LiveRequest, Moment, Picture, Playtests, Problems,
    WayInfo, World,
};
use crate::way::{Live, ProjectFacts, Way};

#[derive(Default)]
pub struct Plain {
    pub program: Mutex<Option<PathBuf>>,
    /// How many live views were started, and how many stopped.
    pub started: Arc<AtomicUsize>,
    pub stopped: Arc<AtomicUsize>,
    /// The moments asked for, in order.
    pub asked: Mutex<Vec<Moment>>,
}

pub struct PlainLive {
    stopped: Arc<AtomicUsize>,
}

impl Live for PlainLive {
    fn url(&self) -> &str {
        "http://127.0.0.1:9/"
    }
    fn url_for(&self, ask: &LiveRequest) -> String {
        match &ask.playtest {
            Some(playtest) => format!("http://127.0.0.1:9/?input={playtest}"),
            None => self.url().into(),
        }
    }
}

impl Drop for PlainLive {
    fn drop(&mut self) {
        self.stopped.fetch_add(1, Ordering::SeqCst);
    }
}

impl Way for Plain {
    fn info(&self) -> WayInfo {
        WayInfo { id: "plain".into(), name: "Plain".into() }
    }
    fn use_program(&self, program: Option<&Path>) {
        *self.program.lock().unwrap() = program.map(Path::to_path_buf);
    }
    fn is_project(&self, folder: &Path) -> bool {
        folder.join("game.txt").is_file()
    }
    fn engine(&self) -> Answer<EngineInfo> {
        Answer::ok(EngineInfo { way: self.info(), version: "1.2.3".into(), source: "a test".into() })
    }
    fn facts(&self, project: &Path) -> Answer<ProjectFacts> {
        let name = std::fs::read_to_string(project.join("game.txt")).unwrap_or_default();
        Answer::ok(ProjectFacts { name, engine_wanted: Some("1".into()), areas: vec!["problems".into()] })
    }
    fn problems(&self, project: &Path) -> Answer<Problems> {
        if !self.is_project(project) {
            return Answer::failed(crate::model::FailureKind::NotAProject, "not a project");
        }
        Answer::ok(Problems {
            ok: true,
            errors: 0,
            warnings: 0,
            diagnostics: vec![],
            contents: vec![],
            took_ms: 0.1,
        })
    }
    fn explain(&self, topic: &str) -> Answer<Explanation> {
        Answer::ok(Explanation { topic: topic.into(), title: None, text: "plain".into() })
    }
    fn playtests(&self, _: &Path, _: Option<&str>) -> Answer<Playtests> {
        Answer::unanswered("Plain projects have no playtests.")
    }
    fn world(&self, _: &Path, at: &Moment) -> Answer<World> {
        self.asked.lock().unwrap().push(at.clone());
        Answer::unanswered("Plain projects have no world.")
    }
    fn picture(&self, _: &Path, at: &Moment, out: &Path, out_name: &str) -> Answer<Picture> {
        self.asked.lock().unwrap().push(at.clone());
        if std::fs::write(out, b"\x89PNG plain").is_err() {
            return Answer::failed(crate::model::FailureKind::Io, "could not write");
        }
        Answer::ok(Picture {
            image: ImageRef { store: ImageStore::Cache, path: out_name.into() },
            width: 2,
            height: 1,
            frame: at.frame.unwrap_or(7),
            state_hash: None,
            image_hash: None,
            regions: vec![],
            issues: vec![],
            took_ms: 0.1,
        })
    }
    fn live(&self, _: &Path) -> Answer<Box<dyn Live>> {
        self.started.fetch_add(1, Ordering::SeqCst);
        Answer::ok(Box::new(PlainLive { stopped: self.stopped.clone() }))
    }
    fn new_project(&self, folder: &Path, name: Option<&str>) -> Answer<ProjectFacts> {
        if std::fs::create_dir_all(folder).is_err()
            || std::fs::write(folder.join("game.txt"), name.unwrap_or("new")).is_err()
        {
            return Answer::failed(crate::model::FailureKind::Io, "could not write");
        }
        self.facts(folder)
    }
    fn concerns(&self, relative: &Path) -> bool {
        let first = relative.components().next().and_then(|part| part.as_os_str().to_str());
        !matches!(first, Some("ignored" | crate::PROJECT_FOLDER) | None)
    }
}
