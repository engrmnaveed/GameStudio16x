//! rwgpuengine: the studio's first way to build a game.
//!
//! A game is a folder of text files, and the engine is one program, `rwgpu`,
//! that checks, runs, draws and inspects them. The program's command line is
//! the contract: every command prints one JSON object with `--json`, and what
//! the installed program prints is the truth for its version.
//!
//! This module is the one place in the studio that knows any of that:
//! `program` finds the engine, `call` runs it, `map` reads its answers,
//! `serve` runs the game for Live view, `tools` offers its commands to an agent,
//! `channel` writes reports to it and reads its releases.

mod call;
mod channel;
mod map;
mod program;
mod serve;
mod tools;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use studio_core::areas;
use studio_core::channel::Channel;
use studio_core::model::{
    Answer, EngineInfo, Explanation, Failure, FailureKind, Moment, Picture, Playtests, Problems, WayInfo,
    World,
};
use studio_core::tools::{Tool, ToolRun};
use studio_core::way::{Live, ProjectFacts, Way};

use call::{LIMIT_PLAYTESTS, LIMIT_PROBE, LIMIT_QUESTION, Reply, call};

/// The file that makes a folder a project of this engine.
const PROJECT_FILE: &str = "rwgpu.toml";

/// The folder the engine writes its own output into, inside the project.
const OUTPUT_FOLDER: &str = "out";

pub fn way() -> Arc<dyn Way> {
    Arc::new(Rwgpuengine::default())
}

/// The way with a test repository in place of the engine's and a source of releases: for the dry
/// run of the channel and the recorded answers, never for the app.
pub fn with_test_sources(repository: Option<&str>, releases: Option<&str>) -> Option<Arc<dyn Way>> {
    if repository.is_some_and(|repository| !channel::plain_repository(repository)) {
        return None;
    }
    let sources =
        Sources { repository: repository.map(str::to_owned), releases: releases.map(str::to_owned) };
    Some(Arc::new(Rwgpuengine { sources, ..Rwgpuengine::default() }))
}

/// Where reports go and releases are told: the engine's own, unless a test names others.
#[derive(Debug, Clone, Default)]
struct Sources {
    /// `owner/name` of a test repository.
    repository: Option<String>,
    /// The address of the latest release. The engine has none yet.
    releases: Option<String>,
}

#[derive(Default)]
struct Rwgpuengine {
    sources: Sources,
    /// The program the studio's settings name.
    settings: RwLock<Option<PathBuf>>,
    /// The program this way always runs, whatever the settings and the environment say: the old
    /// and the new engine of a move side by side.
    pinned: Option<PathBuf>,
}

impl Rwgpuengine {
    fn program(&self) -> Result<program::Program, Failure> {
        if let Some(pinned) = &self.pinned {
            return program::pinned(pinned);
        }
        let settings = self.settings.read().map(|chosen| chosen.clone()).unwrap_or(None);
        program::find(settings.as_deref())
    }

    /// Ask the engine about a project: the program found, run in the project's folder.
    fn ask(
        &self,
        project: &Path,
        command: &str,
        args: Vec<OsString>,
        limit: std::time::Duration,
    ) -> Result<Reply, Failure> {
        if !self.is_project(project) {
            return Err(not_a_project());
        }
        let program = self.program()?;
        call(&program.path, Some(project), command, &args, limit)
    }

    /// The arguments that name a moment: a scene file, a playtest's input, a frame.
    fn moment(at: &Moment) -> Result<Vec<OsString>, Failure> {
        let mut args = Vec::new();
        if let Some(scene) = &at.scene {
            args.push(argument(scene)?.into());
        }
        if let Some(playtest) = &at.playtest {
            args.extend(["--input".into(), argument(playtest)?.into()]);
        }
        if let Some(frame) = at.frame {
            args.extend(["--frame".into(), frame.to_string().into()]);
        }
        Ok(args)
    }
}

impl Way for Rwgpuengine {
    fn info(&self) -> WayInfo {
        WayInfo { id: "rwgpuengine".into(), name: "rwgpuengine".into() }
    }

    fn use_program(&self, program: Option<&Path>) {
        if let Ok(mut chosen) = self.settings.write() {
            *chosen = program.map(Path::to_path_buf);
        }
    }

    fn is_project(&self, folder: &Path) -> bool {
        folder.join(PROJECT_FILE).is_file()
    }

    fn engine(&self) -> Answer<EngineInfo> {
        answer(self.program().and_then(|program| {
            let reply = call(&program.path, None, "version", &[], LIMIT_PROBE)?;
            Ok(EngineInfo {
                way: self.info(),
                version: map::version(&reply)?,
                source: program.source.words().into(),
            })
        }))
    }

    fn facts(&self, project: &Path) -> Answer<ProjectFacts> {
        answer(facts(project))
    }

    fn problems(&self, project: &Path) -> Answer<Problems> {
        answer(
            self.ask(project, "check", vec![".".into()], LIMIT_QUESTION).map(|reply| map::problems(&reply)),
        )
    }

    fn explain(&self, topic: &str) -> Answer<Explanation> {
        answer(argument(topic).and_then(|topic| {
            let program = self.program()?;
            let reply = call(&program.path, None, "explain", &[topic.into()], LIMIT_QUESTION)?;
            map::explanation(&reply, topic)
        }))
    }

    fn playtests(&self, project: &Path, only: Option<&str>) -> Answer<Playtests> {
        answer((|| {
            let mut args: Vec<OsString> = vec![".".into()];
            if let Some(only) = only {
                args.extend(["--filter".into(), argument(only)?.into()]);
            }
            map::playtests(&self.ask(project, "test", args, LIMIT_PLAYTESTS)?)
        })())
    }

    fn world(&self, project: &Path, at: &Moment) -> Answer<World> {
        answer((|| {
            let mut args = Self::moment(at)?;
            args.push("--events".into());
            map::world(&self.ask(project, "inspect", args, LIMIT_QUESTION)?)
        })())
    }

    fn picture(&self, project: &Path, at: &Moment, out: &Path, out_name: &str) -> Answer<Picture> {
        answer((|| {
            let mut args = Self::moment(at)?;
            args.extend(["--out".into(), out.as_os_str().to_owned()]);
            map::picture(&self.ask(project, "shot", args, LIMIT_QUESTION)?, out_name)
        })())
    }

    fn live(&self, project: &Path) -> Answer<Box<dyn Live>> {
        answer((|| {
            if !self.is_project(project) {
                return Err(not_a_project());
            }
            let program = self.program()?;
            Ok(Box::new(serve::start(&program.path, project)?) as Box<dyn Live>)
        })())
    }

    fn new_project(&self, folder: &Path, name: Option<&str>) -> Answer<ProjectFacts> {
        answer((|| {
            let program = self.program()?;
            let mut args = vec![folder_argument(folder)?];
            if let Some(name) = name {
                args.extend(["--name".into(), argument(name)?.into()]);
            }
            let reply = call(&program.path, None, "new", &args, LIMIT_QUESTION)?;
            if !reply.ok {
                let (message, hint) = call::first_diagnostic(&reply.json)
                    .unwrap_or_else(|| ("The engine did not make the project.".into(), None));
                return Err(Failure { kind: FailureKind::BadRequest, message, hint });
            }
            facts(folder)
        })())
    }

    fn concerns(&self, relative: &Path) -> bool {
        let first = relative.components().next().and_then(|part| part.as_os_str().to_str());
        !matches!(first, Some(OUTPUT_FOLDER | ".git") | None) && first != Some(studio_core::PROJECT_FOLDER)
    }

    fn channel(&self) -> Option<&dyn Channel> {
        Some(self)
    }

    fn pinned(&self, program: &Path) -> Option<Arc<dyn Way>> {
        Some(Arc::new(Rwgpuengine {
            settings: RwLock::new(None),
            pinned: Some(program.to_path_buf()),
            sources: self.sources.clone(),
        }))
    }

    fn tools(&self) -> Answer<Vec<Tool>> {
        answer(self.program().and_then(|program| tools::tools(&program.path)))
    }

    fn run_tool(
        &self,
        project: &Path,
        tool: &str,
        input: &serde_json::Map<String, serde_json::Value>,
        pictures: &Path,
    ) -> Answer<ToolRun> {
        answer(self.program().and_then(|program| tools::run(&program.path, project, tool, input, pictures)))
    }
}

/// The project's name and the engine version its files ask for, from `rwgpu.toml` read by its
/// published schema (`[project] name`, `engine`). A file that cannot be read still opens: its
/// problems are the engine's to report, and the folder's name stands in for the project's.
fn facts(project: &Path) -> Result<ProjectFacts, Failure> {
    let file = project.join(PROJECT_FILE);
    let text = std::fs::read_to_string(&file).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            not_a_project()
        } else {
            Failure {
                kind: FailureKind::Io,
                message: format!("{PROJECT_FILE} could not be read: {error}."),
                hint: None,
            }
        }
    })?;
    let table: Option<toml::Table> = text.parse().ok();
    let section = table.as_ref().and_then(|table| table.get("project")).and_then(toml::Value::as_table);
    let field = |key: &str| {
        section.and_then(|section| section.get(key)).and_then(toml::Value::as_str).map(str::to_owned)
    };
    let folder_name = project.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(ProjectFacts {
        name: field("name").unwrap_or(folder_name),
        engine_wanted: field("engine"),
        areas: areas_today(),
    })
}

/// The areas a project of this engine can fill today.
fn areas_today() -> Vec<String> {
    [areas::LIVE, areas::PROBLEMS, areas::PLAYTESTS, areas::WORLD, areas::ENGINE].map(String::from).to_vec()
}

/// A value from a screen given to the engine as an argument. One that starts with `-` would be
/// read as a flag, so it is refused.
fn argument(value: &str) -> Result<&str, Failure> {
    if value.is_empty() || value.starts_with('-') {
        return Err(Failure {
            kind: FailureKind::BadRequest,
            message: format!("`{value}` cannot be given to the engine: it is empty or starts with `-`."),
            hint: None,
        });
    }
    Ok(value)
}

fn folder_argument(folder: &Path) -> Result<OsString, Failure> {
    if folder.as_os_str().is_empty() || folder.as_os_str().to_string_lossy().starts_with('-') {
        return Err(Failure {
            kind: FailureKind::BadRequest,
            message: "A new project needs a folder whose name does not start with `-`.".into(),
            hint: None,
        });
    }
    Ok(folder.as_os_str().to_owned())
}

fn not_a_project() -> Failure {
    Failure {
        kind: FailureKind::NotAProject,
        message: format!("This folder is not an rwgpuengine project: it has no {PROJECT_FILE}."),
        hint: Some("Open the folder that holds the project's rwgpu.toml.".into()),
    }
}

fn answer<T>(result: Result<T, Failure>) -> Answer<T> {
    match result {
        Ok(value) => Answer::Ok { value },
        Err(error) => Answer::Failed { error },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concerns_skips_the_engines_output_git_and_the_studios_folder() {
        let way = Rwgpuengine::default();
        for skipped in ["out/tests/hamlet_f71.png", ".git/index", ".gamestudio16x/project.toml", ""] {
            assert!(!way.concerns(Path::new(skipped)), "{skipped}");
        }
        for kept in ["scenes/valley.toml", "rwgpu.toml", "outside/x.toml", "tests/refs/hamlet.png"] {
            assert!(way.concerns(Path::new(kept)), "{kept}");
        }
    }

    #[test]
    fn facts_come_from_the_project_file() {
        let folder = tempfile::tempdir().unwrap();
        let project = folder.path().join("my_game");
        std::fs::create_dir(&project).unwrap();
        let way = Rwgpuengine::default();
        assert!(!way.is_project(&project));
        let Answer::Failed { error } = way.facts(&project) else { panic!("not a project") };
        assert_eq!(error.kind, FailureKind::NotAProject);

        std::fs::write(project.join(PROJECT_FILE), "[project]\nname = \"Maze\"\nengine = \"0.1\"\n").unwrap();
        assert!(way.is_project(&project));
        let facts = way.facts(&project).value().unwrap();
        assert_eq!((facts.name.as_str(), facts.engine_wanted.as_deref()), ("Maze", Some("0.1")));
        assert_eq!(facts.areas, ["live", "problems", "playtests", "world", "engine"]);

        std::fs::write(project.join(PROJECT_FILE), "[project\nname = ").unwrap();
        let facts = way.facts(&project).value().unwrap();
        assert_eq!((facts.name.as_str(), facts.engine_wanted), ("my_game", None));
    }

    #[test]
    fn a_folder_that_is_not_a_project_is_never_given_to_the_engine() {
        let folder = tempfile::tempdir().unwrap();
        let way = Rwgpuengine::default();
        // Without rwgpu.toml here, the engine would look in the parent folders.
        for answer in
            [way.problems(folder.path()).map(|_| ()), way.playtests(folder.path(), None).map(|_| ())]
        {
            let Answer::Failed { error } = answer else { panic!("not a project") };
            assert_eq!(error.kind, FailureKind::NotAProject);
        }
        assert!(way.live(folder.path()).value().is_none());
    }

    #[test]
    fn a_value_that_looks_like_a_flag_is_refused() {
        assert!(argument("--out=/x").is_err());
        assert!(argument("").is_err());
        assert_eq!(argument("tests/hamlet.toml").unwrap(), "tests/hamlet.toml");
        let at = Moment { playtest: Some("-x".into()), scene: None, frame: None };
        assert_eq!(Rwgpuengine::moment(&at).unwrap_err().kind, FailureKind::BadRequest);
        let at = Moment {
            playtest: Some("tests/a.toml".into()),
            scene: Some("scenes/b.toml".into()),
            frame: Some(3),
        };
        let args: Vec<String> =
            Rwgpuengine::moment(&at).unwrap().into_iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["scenes/b.toml", "--input", "tests/a.toml", "--frame", "3"]);
    }
}
