//! A way to build with a channel, for the core's own tests of reports, workarounds and the move.
//! No engine and no network: plain files and rules written here.
//!
//! A project is a folder with `game.toml` (`name = "…"` and `engine = "…"`). A line holding
//! `refused` is a problem with code `E9`. Every `tests/*.toml` is a playtest: it passes unless it
//! holds `fail` or the engine `breaks`, and its state hash is a hash of the lines of the game's
//! files that are not comments, salted when the engine `changes` hashes. An engine's program is a
//! file of `key = value` lines: `version`, `breaks`, `changes`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::channel::{Channel, Kind, Marks, ReleaseNotes, Report, Repro};
use crate::files::fnv1a;
use crate::model::{
    Answer, Diagnostic, EngineInfo, Explanation, Failure, FailureKind, Moment, Picture, Playtest, Playtests,
    Problems, Severity, WayInfo, World,
};
use crate::way::{Live, ProjectFacts, Way};

#[derive(Debug, Clone)]
pub struct Scripted {
    pub version: String,
    pub breaks: bool,
    pub changes: bool,
    /// Where the latest release is asked for.
    pub releases: Option<String>,
}

impl Default for Scripted {
    fn default() -> Self {
        Scripted { version: "0.8.1".into(), breaks: false, changes: false, releases: None }
    }
}

/// Write an engine's program, as `Scripted::pinned` reads it.
pub fn program(folder: &Path, version: &str, breaks: bool, changes: bool) -> PathBuf {
    let path = folder.join(format!("engine-{version}-{breaks}-{changes}"));
    std::fs::write(&path, format!("version = {version}\nbreaks = {breaks}\nchanges = {changes}\n")).unwrap();
    path
}

/// A project of this way: a game file, a scene and a playtest.
pub fn project(folder: &Path, name: &str) -> PathBuf {
    let root = folder.join(name);
    std::fs::create_dir_all(root.join("scenes")).unwrap();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    std::fs::write(root.join("game.toml"), format!("name = \"{name}\"\nengine = \"0.8\"\n")).unwrap();
    std::fs::write(root.join("scenes/main.toml"), "[scene]\nsize = 4\n").unwrap();
    std::fs::write(root.join("tests/walk.toml"), "[test]\nframes = 10\n").unwrap();
    root.canonicalize().unwrap()
}

fn toml_files(folder: &Path) -> Vec<String> {
    fn walk(root: &Path, folder: &Path, into: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let relative = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            if relative.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, into);
            } else if relative.ends_with(".toml") {
                into.push(relative);
            }
        }
    }
    let mut files = Vec::new();
    walk(folder, folder, &mut files);
    files.sort();
    files
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

impl Way for Scripted {
    fn info(&self) -> WayInfo {
        WayInfo { id: "scripted".into(), name: "Scripted".into() }
    }
    fn use_program(&self, _: Option<&Path>) {}
    fn is_project(&self, folder: &Path) -> bool {
        folder.join("game.toml").is_file()
    }
    fn engine(&self) -> Answer<EngineInfo> {
        Answer::ok(EngineInfo { way: self.info(), version: self.version.clone(), source: "a test".into() })
    }
    fn facts(&self, project: &Path) -> Answer<ProjectFacts> {
        let text = std::fs::read_to_string(project.join("game.toml")).unwrap_or_default();
        let field = |key: &str| {
            text.lines().find_map(|line| {
                line.strip_prefix(key)?
                    .trim()
                    .strip_prefix('=')
                    .map(|v| v.trim().trim_matches('"').to_owned())
            })
        };
        Answer::ok(ProjectFacts {
            name: field("name").unwrap_or_default(),
            engine_wanted: field("engine"),
            areas: vec!["problems".into(), "engine".into()],
        })
    }
    fn problems(&self, project: &Path) -> Answer<Problems> {
        if !self.is_project(project) {
            return Answer::failed(FailureKind::NotAProject, "not a project");
        }
        let mut diagnostics = Vec::new();
        for file in toml_files(project) {
            let text = std::fs::read_to_string(project.join(&file)).unwrap();
            for (index, line) in text.lines().enumerate() {
                if line.contains("refused") && !line.trim_start().starts_with('#') {
                    diagnostics.push(Diagnostic {
                        code: "E9".into(),
                        severity: Severity::Error,
                        message: "a refused key".into(),
                        file: Some(file.clone()),
                        line: Some(index as u32 + 1),
                        column: Some(1),
                        hint: None,
                        notes: vec![],
                    });
                }
            }
        }
        let errors = diagnostics.len() as u32;
        Answer::ok(Problems {
            ok: errors == 0,
            errors,
            warnings: 0,
            diagnostics,
            contents: vec![],
            took_ms: 0.1,
        })
    }
    fn explain(&self, topic: &str) -> Answer<Explanation> {
        Answer::ok(Explanation { topic: topic.into(), title: None, text: String::new() })
    }
    fn playtests(&self, project: &Path, only: Option<&str>) -> Answer<Playtests> {
        if !self.is_project(project) {
            return Answer::failed(FailureKind::NotAProject, "not a project");
        }
        let game: String = toml_files(project)
            .iter()
            .filter(|file| !file.starts_with("tests/"))
            .flat_map(|file| {
                std::fs::read_to_string(project.join(file))
                    .unwrap()
                    .lines()
                    .filter(|line| !line.trim_start().starts_with('#'))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        let salt = if self.changes { "changed" } else { "" };
        let mut playtests = Vec::new();
        for file in toml_files(project).into_iter().filter(|file| file.starts_with("tests/")) {
            let name = file.trim_start_matches("tests/").trim_end_matches(".toml").to_owned();
            if only.is_some_and(|only| !name.contains(only)) {
                continue;
            }
            let text = std::fs::read_to_string(project.join(&file)).unwrap();
            let ok = !self.breaks && !text.contains("fail") && !game.contains("refused");
            playtests.push(Playtest {
                name,
                path: file,
                ok,
                loaded: true,
                scene: None,
                frames: 10,
                seed: None,
                state_hash: Some(format!("{:016x}", fnv1a(format!("{game}{salt}").as_bytes()))),
                expects: 1,
                pictures: vec![],
                diagnostics: vec![],
            });
        }
        let passed = playtests.iter().filter(|p| p.ok).count() as u32;
        let failed = playtests.len() as u32 - passed;
        Answer::ok(Playtests {
            ok: failed == 0,
            passed,
            failed,
            playtests,
            diagnostics: vec![],
            took_ms: 0.1,
        })
    }
    fn world(&self, _: &Path, _: &Moment) -> Answer<World> {
        Answer::unanswered("no world")
    }
    fn picture(&self, _: &Path, _: &Moment, _: &Path, _: &str) -> Answer<Picture> {
        Answer::unanswered("no pictures")
    }
    fn live(&self, _: &Path) -> Answer<Box<dyn Live>> {
        Answer::unanswered("no live view")
    }
    fn new_project(&self, folder: &Path, _: Option<&str>) -> Answer<ProjectFacts> {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("game.toml"), "name = \"new\"\nengine = \"0.8\"\n[display]\nwidth = 640\nheight = 480\nbackground = \"#000\"\n[sim]\nseed = 1\n").unwrap();
        self.facts(folder)
    }
    fn concerns(&self, relative: &Path) -> bool {
        let first = relative.components().next().and_then(|part| part.as_os_str().to_str());
        !matches!(first, Some(crate::PROJECT_FOLDER | "out") | None)
    }
    fn channel(&self) -> Option<&dyn Channel> {
        Some(self)
    }
    fn pinned(&self, program: &Path) -> Option<Arc<dyn Way>> {
        let text = std::fs::read_to_string(program).ok()?;
        let field = |key: &str| {
            text.lines().find_map(|line| {
                line.strip_prefix(key)?.trim().strip_prefix('=').map(|v| v.trim().to_owned())
            })
        };
        Some(Arc::new(Scripted {
            version: field("version")?,
            breaks: field("breaks").as_deref() == Some("true"),
            changes: field("changes").as_deref() == Some("true"),
            releases: self.releases.clone(),
        }))
    }
}

impl Channel for Scripted {
    fn name(&self) -> String {
        "the test engine's issues".into()
    }
    fn command(&self, repro: Repro) -> String {
        match repro {
            Repro::Check => "engine check . --json".into(),
            Repro::Test => "engine test . --json".into(),
            Repro::Live => "engine serve .".into(),
        }
    }
    fn report_files(&self, folder: &Path) -> Result<Vec<String>, Failure> {
        Ok(toml_files(folder))
    }
    fn body(&self, report: &Report) -> String {
        let mut body = format!(
            "```toml report\nkind = \"{}\"\ntitle = \"{}\"\nengine = \"{}\"\ncodes = {:?}\nfingerprint = \"{}\"\ncommand = \"{}\"\n```\n",
            report.kind.word(),
            report.title,
            report.engine,
            report.codes,
            report.fingerprint,
            report.command
        );
        for file in &report.files {
            body.push_str(&format!("\n```toml file={}\n{}```\n", file.path, file.text));
        }
        body.push_str(&format!("\n{}\n{}\n", report.need, report.notes));
        body
    }
    fn new_issue_page(&self, title: &str, body: &str, kind: Kind) -> String {
        format!(
            "https://example.org/engine/issues/new?title={}&body={}&labels=kind:{}",
            encode(title),
            encode(body),
            kind.word()
        )
    }
    fn issue_address(&self, number: u64) -> String {
        format!("https://example.org/engine/issues/{number}")
    }
    fn issue_number(&self, address: &str) -> Option<u64> {
        address.strip_prefix("https://example.org/engine/issues/")?.parse().ok()
    }
    fn marks(&self, id: &str, issue: Option<u64>) -> Marks {
        let issue = issue.map(|n| format!(" (engine#{n})")).unwrap_or_default();
        Marks {
            begin: format!("# workaround {id} begin{issue}"),
            begin_prefix: format!("# workaround {id} begin"),
            end: format!("# workaround {id} end"),
        }
    }
    fn releases(&self) -> Result<String, String> {
        self.releases.clone().ok_or_else(|| "The test engine has no releases.".into())
    }
    fn release(&self, answer: &str) -> Result<ReleaseNotes, Failure> {
        #[derive(serde::Deserialize)]
        struct Notes {
            version: String,
            #[serde(default)]
            fixes: Vec<u64>,
            #[serde(default)]
            adds: Vec<String>,
            #[serde(default)]
            changes_state_hashes: bool,
            #[serde(default)]
            migrations: Vec<String>,
        }
        let notes: Notes = toml::from_str(answer).map_err(|error| Failure {
            kind: FailureKind::BadAnswer,
            message: error.message().into(),
            hint: None,
        })?;
        Ok(ReleaseNotes {
            version: notes.version,
            fixes: notes.fixes,
            adds: notes.adds,
            changes_state_hashes: notes.changes_state_hashes,
            migrations: notes.migrations,
            page: None,
        })
    }
    fn satisfies(&self, installed: &str, wanted: &str) -> bool {
        installed == wanted || installed.starts_with(&format!("{wanted}."))
    }
    fn set_engine(&self, project: &Path, version: &str) -> Result<bool, Failure> {
        let path = project.join("game.toml");
        let text = std::fs::read_to_string(&path).unwrap();
        let wanted = format!("engine = \"{}\"", crate::channel::minor(version));
        let changed: Vec<String> = text
            .lines()
            .map(|line| if line.starts_with("engine =") { wanted.clone() } else { line.to_owned() })
            .collect();
        let changed = changed.join("\n") + "\n";
        if changed == text {
            return Ok(false);
        }
        std::fs::write(&path, changed).unwrap();
        Ok(true)
    }
}
