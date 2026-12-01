//! rwgpuengine's channel for reports: the engine's words of the handover's part 3.
//!
//! - A report's body is one ```` ```toml rwgpu-report ```` block a program reads, then the files of
//!   the small project, each in a ```` ```toml file=PATH ```` block, then free text for people.
//!   The block has no `[channel]` section: signing a report waits for the owner (record 0009), so a
//!   report says nothing about its channel and the engine's intake treats it as any stranger's.
//! - A report is filed today by opening the engine's new-issue page with the text filled in.
//! - A workaround's lines sit between `# rwgpu-workaround w-0007 begin (rwgpuengine#123)` and
//!   `# rwgpu-workaround w-0007 end`.
//! - The engine has no releases yet, so the way names no source and the check is off. A way made
//!   for a test (`ways::with_test_sources`, for the dry run's stand-in) names a test repository and
//!   the address of its latest release. A release's notes a program reads are the
//!   ```` ```toml rwgpu-release ```` block of the release's text.

use std::path::Path;

use serde_json::Value;
use studio_core::channel::{Channel, Kind, Marks, ReleaseNotes, Report, Repro, minor};
use studio_core::model::{Failure, FailureKind};
use studio_core::workarounds::Workaround;

use super::{PROJECT_FILE, Rwgpuengine};

/// The engine's repository on GitHub.
pub const REPOSITORY: &str = "engrmnaveed/rwgpuengine";

/// The name of a report's block, and of a release's.
const REPORT_BLOCK: &str = "rwgpu-report";
const RELEASE_BLOCK: &str = "rwgpu-release";
/// The first word of a workaround's marks.
const MARK: &str = "# rwgpu-workaround";

/// A repository's name as GitHub writes it: `owner/name`, plain characters only.
pub fn plain_repository(repository: &str) -> bool {
    let mut parts = repository.split('/');
    let plain = |part: Option<&str>| {
        part.is_some_and(|p| {
            !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        })
    };
    plain(parts.next()) && plain(parts.next()) && parts.next().is_none()
}

impl Rwgpuengine {
    fn repository(&self) -> &str {
        self.sources.repository.as_deref().unwrap_or(REPOSITORY)
    }
}

/// A value written as a TOML string, escaped.
fn quoted(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

/// Percent-encoding of everything but the unreserved characters of RFC 3986.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// A fence longer than any run of backticks in the text.
fn fence(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat(longest.max(2) + 1)
}

impl Channel for Rwgpuengine {
    fn name(&self) -> String {
        let repository = self.repository();
        if repository == REPOSITORY {
            "rwgpuengine's issues on GitHub".into()
        } else {
            format!("the issues of the test repository {repository}")
        }
    }

    fn command(&self, repro: Repro) -> String {
        match repro {
            Repro::Check => "rwgpu check . --json",
            Repro::Test => "rwgpu test . --json",
            Repro::Live => "rwgpu serve . --port 0",
        }
        .into()
    }

    /// Every `.toml` file of the small project, the project file first. Not the engine's output,
    /// not the guides `new` writes for agents, not pictures.
    fn report_files(&self, folder: &Path) -> Result<Vec<String>, Failure> {
        fn walk(root: &Path, folder: &Path, into: &mut Vec<String>) -> std::io::Result<()> {
            for entry in std::fs::read_dir(folder)? {
                let entry = entry?;
                let path = entry.path();
                let relative = path
                    .strip_prefix(root)
                    .map(|r| r.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                let first = relative.split('/').next().unwrap_or("");
                if first.starts_with('.') || first == super::OUTPUT_FOLDER {
                    continue;
                }
                if entry.file_type()?.is_dir() {
                    walk(root, &path, into)?;
                } else if relative.ends_with(".toml") {
                    into.push(relative);
                }
            }
            Ok(())
        }
        let mut files = Vec::new();
        walk(folder, folder, &mut files).map_err(|error| Failure {
            kind: FailureKind::Io,
            message: format!("The small project could not be read: {error}."),
            hint: None,
        })?;
        if !files.iter().any(|file| file == PROJECT_FILE) {
            return Err(Failure {
                kind: FailureKind::BadRequest,
                message: format!("The small project has no {PROJECT_FILE}."),
                hint: None,
            });
        }
        files.sort_by_key(|file| (file != PROJECT_FILE, file.clone()));
        Ok(files)
    }

    fn body(&self, report: &Report) -> String {
        let mut block = String::new();
        block.push_str("[report]\nschema = 1\n");
        for (key, value) in [
            ("kind", report.kind.word()),
            ("title", &report.title),
            ("need", &report.need),
            ("engine", &report.engine),
            ("studio", &report.studio),
            ("system", &report.system),
        ] {
            block.push_str(&format!("{key} = {}\n", quoted(value)));
        }
        if let Some(template) = &report.template {
            block.push_str(&format!("template = {}\n", quoted(template)));
        }
        let codes: Vec<String> = report.codes.iter().map(|code| quoted(code)).collect();
        block.push_str(&format!("codes = [{}]\n", codes.join(", ")));
        block.push_str(&format!("fingerprint = {}\n", quoted(&report.fingerprint)));
        block.push_str(&format!(
            "\n[repro]\ncommand = {}\nexpected = {}\nactual = {}\n",
            quoted(&report.command),
            quoted(&report.expected),
            quoted(&report.actual)
        ));
        block.push_str(&format!("\n[workaround]\nused = {}\n", report.workaround.is_some()));
        if let Some(summary) = &report.workaround {
            block.push_str(&format!("summary = {}\n", quoted(summary)));
        }
        let mut body = format!("```toml {REPORT_BLOCK}\n{block}```\n");
        for file in &report.files {
            let mut text = file.text.clone();
            if !text.ends_with('\n') {
                text.push('\n');
            }
            let fence = fence(&text);
            body.push_str(&format!("\n{fence}toml file={}\n{text}{fence}\n", file.path));
        }
        body.push_str("\n---\n\n");
        if !report.notes.is_empty() {
            body.push_str(&report.notes);
            body.push_str("\n\n");
        }
        body.push_str(&format!(
            "Written by GameStudio16x {}. The producer read this exact text before it was sent. It is not signed: \
             the proof of the studio's channel waits for the engine's owner.\n",
            report.studio
        ));
        body
    }

    fn new_issue_page(&self, title: &str, body: &str, kind: Kind) -> String {
        format!(
            "https://github.com/{}/issues/new?title={}&body={}&labels={}",
            self.repository(),
            encoded(title),
            encoded(body),
            encoded(&format!("kind:{}", kind.word()))
        )
    }

    fn issue_address(&self, number: u64) -> String {
        format!("https://github.com/{}/issues/{number}", self.repository())
    }

    fn issue_number(&self, address: &str) -> Option<u64> {
        let rest =
            address.trim().strip_prefix(&format!("https://github.com/{}/issues/", self.repository()))?;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let after = &rest[digits.len()..];
        if !(after.is_empty() || after.starts_with(['/', '#', '?'])) {
            return None;
        }
        digits.parse().ok().filter(|number| *number > 0)
    }

    fn marks(&self, id: &str, issue: Option<u64>) -> Marks {
        let begin_prefix = format!("{MARK} {id} begin");
        Marks {
            begin: match issue {
                Some(number) => format!("{begin_prefix} (rwgpuengine#{number})"),
                None => begin_prefix.clone(),
            },
            begin_prefix,
            end: format!("{MARK} {id} end"),
        }
    }

    fn releases(&self) -> Result<String, String> {
        self.sources
            .releases
            .clone()
            .ok_or_else(|| "rwgpuengine has no releases yet, so the studio does not ask for one.".into())
    }

    /// The answer of GitHub's "latest release": `tag_name`, `html_url`, and a `body` whose
    /// ```` ```toml rwgpu-release ```` block is the notes a program reads.
    fn release(&self, answer: &str) -> Result<ReleaseNotes, Failure> {
        let bad = |message: String| Failure { kind: FailureKind::BadAnswer, message, hint: None };
        let json: Value = serde_json::from_str(answer)
            .map_err(|error| bad(format!("The release is not JSON: {error}.")))?;
        let tag = json.get("tag_name").and_then(Value::as_str).unwrap_or("").to_owned();
        let text = json.get("body").and_then(Value::as_str).unwrap_or("");
        let opening = format!("```toml {RELEASE_BLOCK}");
        let block: Option<String> = text.split_once(&opening).and_then(|(_, rest)| {
            let rest = rest.split_once('\n')?.1;
            rest.split_once("\n```")
                .map(|(block, _)| block.to_owned())
                .or_else(|| rest.strip_suffix("```").map(str::to_owned))
        });
        let Some(block) = block else {
            return Err(bad(format!("The release {tag} has no notes a program can read.")));
        };
        let table: toml::Table = block.parse().map_err(|error: toml::de::Error| {
            bad(format!("The notes of release {tag} cannot be read: {}", error.message()))
        })?;
        let strings = |key: &str| -> Vec<String> {
            table
                .get(key)
                .and_then(toml::Value::as_array)
                .map(|list| list.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                .unwrap_or_default()
        };
        let version = table
            .get("version")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| bad(format!("The notes of release {tag} name no version.")))?;
        let fixes = table
            .get("fixes")
            .and_then(toml::Value::as_array)
            .map(|list| {
                list.iter().filter_map(|v| v.as_integer().and_then(|n| u64::try_from(n).ok())).collect()
            })
            .unwrap_or_default();
        Ok(ReleaseNotes {
            version,
            fixes,
            adds: strings("adds"),
            changes_state_hashes: table
                .get("changes_state_hashes")
                .and_then(toml::Value::as_bool)
                .unwrap_or(false),
            migrations: strings("migrations"),
            page: json
                .get("html_url")
                .and_then(Value::as_str)
                .filter(|url| url.starts_with("https://"))
                .map(str::to_owned),
        })
    }

    /// The studio's own workaround of this engine: its reading of Windows paths in `map.rs`.
    fn in_the_studio(&self) -> Vec<Workaround> {
        vec![Workaround {
            id: "s-0001".into(),
            issue: String::new(),
            fingerprint: String::new(),
            what: "The studio reads those paths with `/`, only where the system's separator is `\\`.".into(),
            files: vec!["crates/ways/src/rwgpuengine/map.rs".into()],
            proof: "a_windows_playtest_answer_reads_the_same_as_one_with_slashes".into(),
            fixed_in: String::new(),
            need: "The studio reads the engine's JSON the same way on every system.".into(),
            limit: "On Windows the JSON writes paths inside a project with `\\` between their parts.".into(),
            by: "GameStudio16x".into(),
        }]
    }

    /// The engine's rule for `[project] engine`: a wanted version is met on as many parts as it names.
    /// `0.1` is met by any 0.1.x (the engine's own hint asks for the minor), `0.1.2` by 0.1.2 only.
    fn satisfies(&self, installed: &str, wanted: &str) -> bool {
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

    /// `[project] engine` of `rwgpu.toml`, set to the version's minor (`"0.8"`), as the engine's own
    /// hint asks. The line is changed in place and the rest of the file is kept. A file without
    /// the key is refused: the studio adds no key to an engine file.
    fn set_engine(&self, project: &Path, version: &str) -> Result<bool, Failure> {
        let path = project.join(PROJECT_FILE);
        let io = |error: std::io::Error| Failure {
            kind: FailureKind::Io,
            message: format!("{PROJECT_FILE} could not be changed: {error}."),
            hint: None,
        };
        let text = std::fs::read_to_string(&path).map_err(io)?;
        let wanted = minor(version);
        let mut section = String::new();
        let mut changed = None;
        let mut lines: Vec<String> = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with('[') {
                section = trimmed.trim_start_matches('[').split(']').next().unwrap_or("").trim().to_owned();
            }
            let is_engine = section == "project"
                && trimmed.strip_prefix("engine").is_some_and(|rest| rest.trim_start().starts_with('='));
            if is_engine && changed.is_none() {
                let (before, value) = line.split_once('=').unwrap_or((line, ""));
                let value = value.trim_start();
                let rest = value.strip_prefix('"').and_then(|v| v.split_once('"'));
                let Some((old, rest)) = rest else {
                    return Err(Failure {
                        kind: FailureKind::BadRequest,
                        message: format!(
                            "The `engine` of {PROJECT_FILE} is not a quoted version, so it was left alone."
                        ),
                        hint: None,
                    });
                };
                changed = Some(old != wanted);
                lines.push(format!("{}= \"{wanted}\"{rest}", before.trim_end().to_owned() + " "));
                continue;
            }
            lines.push(line.to_owned());
        }
        match changed {
            None => Err(Failure {
                kind: FailureKind::BadRequest,
                message: format!(
                    "{PROJECT_FILE} names no engine version, and the studio adds no key to an engine file."
                ),
                hint: Some(format!("Add `engine = \"{wanted}\"` under [project] by hand, then move again.")),
            }),
            Some(false) => Ok(false),
            Some(true) => {
                let mut out = lines.join("\n");
                if text.ends_with('\n') {
                    out.push('\n');
                }
                std::fs::write(&path, out).map_err(io)?;
                Ok(true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::channel::ReportFile;

    fn report() -> Report {
        Report {
            kind: Kind::Limit,
            title: "A `when` cannot say \"not equal\"".into(),
            need: "A button that works for every tool except the one already chosen.".into(),
            engine: "0.8.1".into(),
            studio: "0.2.0".into(),
            system: "macos-aarch64".into(),
            template: None,
            codes: vec![],
            fingerprint: "sha256:6f1c".into(),
            command: "rwgpu test . --json".into(),
            expected: "One connection covers the other nine tools.".into(),
            actual: "Nine near-identical connections are needed.".into(),
            workaround: Some("One connection per other tool.".into()),
            files: vec![
                ReportFile { path: "rwgpu.toml".into(), text: "[project]\nname = \"repro\"\n".into() },
                ReportFile { path: "scenes/main.toml".into(), text: "a = \"```\"".into() },
            ],
            notes: "Seen while building a tool bar.".into(),
        }
    }

    #[test]
    fn the_body_is_the_block_then_the_files_then_words_for_people() {
        let body = Rwgpuengine::default().body(&report());
        let expected_block = "```toml rwgpu-report\n[report]\nschema = 1\nkind = \"limit\"\ntitle = 'A `when` cannot say \"not equal\"'\n";
        assert!(body.starts_with(expected_block), "{body}");
        assert!(body.contains(
            "codes = []\nfingerprint = \"sha256:6f1c\"\n\n[repro]\ncommand = \"rwgpu test . --json\"\n"
        ));
        assert!(
            body.contains("[workaround]\nused = true\nsummary = \"One connection per other tool.\"\n```\n")
        );
        assert!(body.contains("\n```toml file=rwgpu.toml\n[project]\nname = \"repro\"\n```\n"));
        assert!(
            body.contains("\n````toml file=scenes/main.toml\na = \"```\"\n````\n"),
            "a longer fence: {body}"
        );
        assert!(body.ends_with("the proof of the studio's channel waits for the engine's owner.\n"));
        assert!(!body.contains("[channel]"));
        // The block reads back as TOML with the keys of part 3.
        let block = body.split("```toml rwgpu-report\n").nth(1).unwrap().split("```\n").next().unwrap();
        let table: toml::Table = block.parse().unwrap();
        assert_eq!(table["report"]["title"].as_str(), Some("A `when` cannot say \"not equal\""));
        assert_eq!(table["repro"]["actual"].as_str(), Some("Nine near-identical connections are needed."));
        assert_eq!(table["workaround"]["used"].as_bool(), Some(true));
    }

    #[test]
    fn the_new_issue_page_is_the_engines_with_everything_encoded() {
        let page = Rwgpuengine::default().new_issue_page("a & b", "x=1\n#2", Kind::Bug);
        assert_eq!(
            page,
            "https://github.com/engrmnaveed/rwgpuengine/issues/new?title=a%20%26%20b&body=x%3D1%0A%232&labels=kind%3Abug"
        );
    }

    #[test]
    fn issues_and_marks_in_the_engines_words() {
        let way = Rwgpuengine::default();
        assert_eq!(way.issue_address(123), "https://github.com/engrmnaveed/rwgpuengine/issues/123");
        for (address, number) in [
            ("https://github.com/engrmnaveed/rwgpuengine/issues/123", Some(123)),
            ("https://github.com/engrmnaveed/rwgpuengine/issues/123#issuecomment-9", Some(123)),
            (" https://github.com/engrmnaveed/rwgpuengine/issues/7/ ", Some(7)),
            ("https://github.com/engrmnaveed/rwgpuengine/issues/12x", None),
            ("https://github.com/engrmnaveed/rwgpuengine/pull/123", None),
            ("https://github.com/someone/rwgpuengine/issues/123", None),
            ("https://github.com/engrmnaveed/rwgpuengine/issues/0", None),
        ] {
            assert_eq!(way.issue_number(address), number, "{address}");
        }
        let marks = way.marks("w-0007", Some(123));
        assert_eq!(marks.begin, "# rwgpu-workaround w-0007 begin (rwgpuengine#123)");
        assert_eq!(marks.end, "# rwgpu-workaround w-0007 end");
        assert_eq!(way.marks("w-0007", None).begin, marks.begin_prefix);
    }

    #[test]
    fn a_release_is_read_from_its_block() {
        let way = Rwgpuengine::default();
        let answer = serde_json::json!({
            "tag_name": "v0.8.2",
            "html_url": "https://github.com/engrmnaveed/rwgpuengine/releases/tag/v0.8.2",
            "body": "Notes for people.\n\n```toml rwgpu-release\nversion = \"0.8.2\"\nfixes = [123]\nadds = [\"`ne` in a `when`\"]\nchanges_state_hashes = false\nmigrations = []\n```\n"
        });
        let notes = way.release(&answer.to_string()).unwrap();
        assert_eq!(notes.version, "0.8.2");
        assert_eq!((notes.fixes, notes.adds), (vec![123], vec!["`ne` in a `when`".to_owned()]));
        assert!(!notes.changes_state_hashes && notes.migrations.is_empty());
        assert_eq!(
            notes.page.as_deref(),
            Some("https://github.com/engrmnaveed/rwgpuengine/releases/tag/v0.8.2")
        );
        let none = serde_json::json!({"tag_name": "v0.8.3", "body": "only words"});
        assert_eq!(
            way.release(&none.to_string()).unwrap_err().message,
            "The release v0.8.3 has no notes a program can read."
        );
        assert!(way.release("not json").is_err());
    }

    #[test]
    fn the_engine_key_is_changed_in_place_and_never_added() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(PROJECT_FILE);
        let text = "# a comment\n[project]\nname = \"x\"\nengine = \"0.8\"   # pinned\n\n[display]\nengine = \"other\"\n";
        std::fs::write(&file, text).unwrap();
        let way = Rwgpuengine::default();
        assert!(!way.set_engine(folder.path(), "0.8.2").unwrap());
        assert!(way.set_engine(folder.path(), "0.9.0").unwrap());
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "# a comment\n[project]\nname = \"x\"\nengine = \"0.9\"   # pinned\n\n[display]\nengine = \"other\"\n"
        );
        std::fs::write(&file, "[project]\nname = \"x\"\n").unwrap();
        let failure = way.set_engine(folder.path(), "0.9.0").unwrap_err();
        assert!(failure.message.contains("adds no key"), "{}", failure.message);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[project]\nname = \"x\"\n");
    }

    #[test]
    fn the_files_of_a_small_project_are_its_toml_the_project_file_first() {
        let folder = tempfile::tempdir().unwrap();
        for file in [
            "rwgpu.toml",
            "scenes/main.toml",
            "prefabs/a.toml",
            "AGENTS.md",
            "out/x.toml",
            "tests/refs/a.png",
        ] {
            let path = folder.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let files = Rwgpuengine::default().report_files(folder.path()).unwrap();
        assert_eq!(files, ["rwgpu.toml", "prefabs/a.toml", "scenes/main.toml"]);
        std::fs::remove_file(folder.path().join("rwgpu.toml")).unwrap();
        assert!(Rwgpuengine::default().report_files(folder.path()).is_err());
    }

    #[test]
    fn the_check_is_off_while_the_engine_has_no_releases_and_a_test_names_its_own() {
        assert_eq!(
            Rwgpuengine::default().releases().unwrap_err(),
            "rwgpuengine has no releases yet, so the studio does not ask for one."
        );
        let test =
            super::super::with_test_sources(Some("someone/test-engine"), Some("http://127.0.0.1:9/latest"))
                .unwrap();
        let channel = test.channel().unwrap();
        assert_eq!(channel.releases().unwrap(), "http://127.0.0.1:9/latest");
        assert_eq!(channel.name(), "the issues of the test repository someone/test-engine");
        assert_eq!(channel.issue_number("https://github.com/someone/test-engine/issues/4"), Some(4));
        assert_eq!(channel.issue_number("https://github.com/engrmnaveed/rwgpuengine/issues/4"), None);
        assert!(plain_repository("a/b") && !plain_repository("a/b/c") && !plain_repository("a/b?x"));
    }

    #[test]
    fn the_studios_own_workarounds_are_marked_where_they_say() {
        let source = include_str!("map.rs");
        for workaround in Rwgpuengine::default().in_the_studio() {
            assert_eq!(workaround.files, ["crates/ways/src/rwgpuengine/map.rs"]);
            let begin = format!("// rwgpu-workaround {} begin", workaround.id);
            let end = format!("// rwgpu-workaround {} end", workaround.id);
            let (at_begin, at_end) = (source.find(&begin).unwrap(), source.find(&end).unwrap());
            assert!(at_begin < at_end, "{}", workaround.id);
            assert!(source.contains(&format!("fn {}()", workaround.proof)), "its proof is a test of map.rs");
        }
    }

    #[test]
    fn a_wanted_version_is_met_on_the_parts_it_names() {
        let way = Rwgpuengine::default();
        assert!(
            way.satisfies("0.8.1", "0.8") && way.satisfies("0.8.1", "0.8.1") && way.satisfies("v0.8.1", "0")
        );
        assert!(
            !way.satisfies("0.8.1", "0.8.2")
                && !way.satisfies("0.1.0", "0.8")
                && !way.satisfies("0.8", "0.8.0")
        );
        assert!(!way.satisfies("soon", "0.8") && !way.satisfies("0.8.1", "later"));
        assert_eq!(
            studio_core::channel::mismatch(&way, Some("0.8"), Some("0.1.0")).as_deref(),
            Some("This project asks for 0.8; the installed engine is 0.1.0.")
        );
        assert_eq!(studio_core::channel::mismatch(&way, Some("0.1"), Some("0.1.0")), None);
    }
}
