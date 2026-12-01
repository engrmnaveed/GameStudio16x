//! A way to build a game, as the studio sees it.
//!
//! The studio asks a way to build a few questions and never calls an engine
//! itself. This trait is those questions. It is written for the one way that
//! exists; when a second arrives it will show what this got wrong, and that is
//! the time to change it.
//!
//! Every method is called off the window's thread and may start a program.

use std::path::Path;
use std::sync::Arc;

use crate::channel::Channel;
use serde_json::{Map, Value};

use crate::model::{
    Answer, EngineInfo, Explanation, LiveRequest, Moment, Picture, Playtests, Problems, WayInfo, World,
};
use crate::tools::{Tool, ToolRun};

/// What a way to build says about a folder that is one of its projects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFacts {
    /// The project's own name, from its files.
    pub name: String,
    /// The engine version the project's files ask for, as written there.
    pub engine_wanted: Option<String>,
    /// The areas of the layout this project can fill, by id. See `areas`.
    pub areas: Vec<String>,
}

/// A game that is running for Live view. Dropping it stops the game.
pub trait Live: Send {
    /// The local address the window shows.
    fn url(&self) -> &str;
    /// The address that replays a playtest, or plays live for the default request.
    fn url_for(&self, ask: &LiveRequest) -> String;
}

pub trait Way: Send + Sync {
    fn info(&self) -> WayInfo;

    /// The engine's program the studio's settings name for this way, if any. A way looks
    /// for its engine in its own order and tries this one where that order says.
    fn use_program(&self, program: Option<&Path>);

    /// Is this folder a project of yours?
    fn is_project(&self, folder: &Path) -> bool;

    /// Which engine answers on this machine, and which version is it?
    fn engine(&self) -> Answer<EngineInfo>;

    /// What is this project called, and what can it show?
    fn facts(&self, project: &Path) -> Answer<ProjectFacts>;

    /// What is wrong with the project?
    fn problems(&self, project: &Path) -> Answer<Problems>;

    /// What does this code or word mean?
    fn explain(&self, topic: &str) -> Answer<Explanation>;

    /// Does it still work? `only` narrows the run to playtests whose name contains it.
    fn playtests(&self, project: &Path, only: Option<&str>) -> Answer<Playtests>;

    /// What is in the world at this moment, and why?
    fn world(&self, project: &Path, at: &Moment) -> Answer<World>;

    /// Draw this moment into `out` (a file in the studio's cache) and say what is drawn where.
    /// The returned picture's image is `ImageStore::Cache` with the path the caller names in `out_name`.
    fn picture(&self, project: &Path, at: &Moment, out: &Path, out_name: &str) -> Answer<Picture>;

    /// Show it running.
    fn live(&self, project: &Path) -> Answer<Box<dyn Live>>;

    /// Start a new project in `folder`, which does not exist yet or is empty.
    fn new_project(&self, folder: &Path, name: Option<&str>) -> Answer<ProjectFacts>;

    /// Does a change to this file, relative to the project folder, change the game?
    /// False for the engine's own output and for the studio's folder.
    fn concerns(&self, relative: &Path) -> bool;

    // Reports to the engine, workarounds and moving to a newer engine (record 0009).

    /// The way's channel to its engine, if it has one.
    fn channel(&self) -> Option<&dyn Channel> {
        None
    }

    /// The same way, always running this engine's program, whatever the settings and the
    /// environment say. The move to a newer engine runs the old and the new side by side.
    fn pinned(&self, _program: &Path) -> Option<Arc<dyn Way>> {
        None
    }

    /// The tools this way offers an agent through the bridge, each a thin cover over one of its
    /// commands, as the installed engine describes them. See `tools`.
    fn tools(&self) -> Answer<Vec<Tool>> {
        crate::tools::none()
    }

    /// Run one of the tools it offers, for a project. The bridge has checked the input's form
    /// against the tool's schema; the way checks what each value means. A picture the tool draws
    /// goes into `pictures`, a folder of the studio's outside the project. No tool writes a file
    /// of the project, starts another program than the engine, or reaches the network.
    fn run_tool(
        &self,
        project: &Path,
        tool: &str,
        input: &Map<String, Value>,
        pictures: &Path,
    ) -> Answer<ToolRun> {
        let _ = (project, tool, input, pictures);
        crate::tools::none()
    }
}
