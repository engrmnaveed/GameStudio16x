//! rwgpuengine: the studio's first way to build a game.
//!
//! A game is a folder of text files, and the engine is one program, `rwgpu`,
//! that checks, runs, draws and inspects them. The program's command line is
//! the contract: every command prints one JSON object with `--json`, and what
//! the installed program prints is the truth for its version.
//!
//! This module is the one place in the studio that knows any of that.

use std::path::Path;
use std::sync::Arc;

use studio_core::areas;
use studio_core::model::{
    Answer, EngineInfo, Explanation, Moment, Picture, Playtests, Problems, WayInfo, World,
};
use studio_core::way::{Live, ProjectFacts, Way};

/// The file that makes a folder a project of this engine.
const PROJECT_FILE: &str = "rwgpu.toml";

const NOT_BUILT: &str = "This part of the studio is not built yet.";

pub fn way() -> Arc<dyn Way> {
    Arc::new(Rwgpuengine)
}

struct Rwgpuengine;

impl Way for Rwgpuengine {
    fn info(&self) -> WayInfo {
        WayInfo { id: "rwgpuengine".into(), name: "rwgpuengine".into() }
    }

    fn is_project(&self, folder: &Path) -> bool {
        folder.join(PROJECT_FILE).is_file()
    }

    fn engine(&self) -> Answer<EngineInfo> {
        Answer::unanswered(NOT_BUILT)
    }

    fn facts(&self, _project: &Path) -> Answer<ProjectFacts> {
        Answer::unanswered(NOT_BUILT)
    }

    fn problems(&self, _project: &Path) -> Answer<Problems> {
        Answer::unanswered(NOT_BUILT)
    }

    fn explain(&self, _topic: &str) -> Answer<Explanation> {
        Answer::unanswered(NOT_BUILT)
    }

    fn playtests(&self, _project: &Path, _only: Option<&str>) -> Answer<Playtests> {
        Answer::unanswered(NOT_BUILT)
    }

    fn world(&self, _project: &Path, _at: &Moment) -> Answer<World> {
        Answer::unanswered(NOT_BUILT)
    }

    fn picture(&self, _project: &Path, _at: &Moment, _out: &Path, _out_name: &str) -> Answer<Picture> {
        Answer::unanswered(NOT_BUILT)
    }

    fn live(&self, _project: &Path) -> Answer<Box<dyn Live>> {
        Answer::unanswered(NOT_BUILT)
    }

    fn new_project(&self, _folder: &Path, _name: Option<&str>) -> Answer<ProjectFacts> {
        Answer::unanswered(NOT_BUILT)
    }

    fn concerns(&self, relative: &Path) -> bool {
        let first = relative.components().next().and_then(|part| part.as_os_str().to_str());
        !matches!(first, Some("out" | ".git") | None) && first != Some(studio_core::PROJECT_FOLDER)
    }
}

/// The areas a project of this engine can fill today.
#[allow(dead_code)]
fn areas_today() -> Vec<String> {
    [areas::LIVE, areas::PROBLEMS, areas::PLAYTESTS, areas::WORLD].map(String::from).to_vec()
}
