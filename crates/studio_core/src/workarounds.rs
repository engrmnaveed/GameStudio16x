//! Workarounds that can be found again.
//!
//! When the studio, or the agent working through it, goes around a limit of the engine, it says so
//! in `.gamestudio16x/limits.toml`, the file in which the bridge's `report_limit` keeps each limit an
//! agent reported (`crate::bridge::records::LimitClaim`): one entry per limit is also the project's
//! record of its workaround, as the handover's part 3 describes it. The lines of the workaround in
//! a project file sit between two comments that the engine ignores, named by the entry's id (their
//! words are the way's: `Channel::marks`). Every workaround has a proof: a playtest that shows the
//! producer's need is met, which must pass before and after the workaround is removed.
//!
//! Reading, listing, adding an entry and finding the marked lines again never change a project
//! file. Replacing a workaround's lines does, so only the move to a newer engine calls it, on the
//! producer's yes (`newer::moving`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::bridge::records::{LimitClaim, Limits};
use crate::bridge::{LIMITS_FILE, LIMITS_HEADING};
use crate::channel::Marks;
use crate::model::{Failure, FailureKind};
use crate::{paths, toml_file};

/// A workaround as the studio shows and moves it: an entry of `limits.toml`, by its part 3 names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workaround {
    /// `l-0007`: unique in the project, never reused.
    pub id: String,
    /// The issue behind it, by its address. Empty when there is none yet, or the producer declined
    /// to report the fault.
    #[serde(default)]
    pub issue: String,
    /// The fingerprint of the fault.
    #[serde(default)]
    pub fingerprint: String,
    /// What it does instead, in words. Empty when no way around was found.
    pub what: String,
    /// The project files that hold its marked lines.
    #[serde(default)]
    pub files: Vec<String>,
    /// The playtest that must pass before and after it is removed, by its file.
    #[serde(default)]
    pub proof: String,
    /// The release that fixes its issue, once one does.
    #[serde(default)]
    pub fixed_in: String,
    /// What the producer needed.
    #[serde(default)]
    pub need: String,
    /// What the engine cannot do.
    #[serde(default)]
    pub limit: String,
    /// Who recorded it, as it named itself: an agent through the bridge. Empty when not said.
    #[serde(default)]
    pub by: String,
}

impl From<&LimitClaim> for Workaround {
    fn from(claim: &LimitClaim) -> Workaround {
        Workaround {
            id: claim.id.clone(),
            issue: claim.issue.clone(),
            fingerprint: claim.fingerprint.clone(),
            what: claim.workaround.clone(),
            files: claim.files.clone(),
            proof: claim.proof.clone(),
            fixed_in: claim.fixed_in.clone(),
            need: claim.need.clone(),
            limit: claim.limit.clone(),
            by: claim.by.clone(),
        }
    }
}

/// What is asked to add a workaround. The id is given by the studio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewWorkaround {
    /// What the producer needed.
    pub need: String,
    /// What the engine cannot do.
    pub limit: String,
    #[serde(default)]
    pub issue: String,
    #[serde(default)]
    pub fingerprint: String,
    pub what: String,
    pub files: Vec<String>,
    pub proof: String,
    /// The engine's version, when known.
    #[serde(default)]
    pub engine: String,
    /// Who records it, as it names itself. Empty when the studio records it.
    #[serde(default)]
    pub by: String,
}

/// Where a workaround's lines are in one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// The file, relative to the project.
    pub file: String,
    /// The lines of its two marks, from 1.
    pub begin: u32,
    pub end: u32,
    /// The lines between the marks.
    pub lines: String,
}

fn path_of(project: &Path) -> PathBuf {
    project.join(crate::PROJECT_FOLDER).join(LIMITS_FILE)
}

fn load(project: &Path) -> Result<Limits, Failure> {
    Ok(toml_file::read::<Limits>(&path_of(project))?.unwrap_or_default())
}

fn save(project: &Path, limits: &Limits) -> Result<(), Failure> {
    toml_file::write(&path_of(project), limits, LIMITS_HEADING)
}

/// Every workaround of the project, in the order of the file: every limit reported, with what was
/// done instead.
pub fn read(project: &Path) -> Result<Vec<Workaround>, Failure> {
    Ok(load(project)?.limits.iter().map(Workaround::from).collect())
}

/// Add a workaround to the file, with the next free id, as the bridge's `report_limit` does for an
/// agent. Its files and proof must be files of the project; it must have a proof.
pub fn add(project: &Path, new: NewWorkaround) -> Result<Workaround, Failure> {
    let root =
        project.canonicalize().map_err(|error| bad(format!("The project could not be read: {error}.")))?;
    if new.need.trim().is_empty() || new.limit.trim().is_empty() {
        return Err(bad("A workaround says what the producer needed and what the engine cannot do.".into()));
    }
    if new.proof.trim().is_empty() {
        return Err(bad("A workaround needs a proof: a playtest that shows the need is met.".into()));
    }
    if new.files.is_empty() {
        return Err(bad("A workaround names the files that hold its lines.".into()));
    }
    let files = new
        .files
        .iter()
        .map(|file| paths::inside(&root, file).map(|checked| checked.relative))
        .collect::<Result<Vec<_>, _>>()?;
    let proof = paths::inside(&root, &new.proof)?.relative;
    let mut all = load(project)?;
    let claim = LimitClaim {
        id: all.next_id(),
        at: crate::bridge::text::now(),
        by: new.by.trim().to_owned(),
        engine: new.engine,
        need: new.need.trim().to_owned(),
        limit: new.limit.trim().to_owned(),
        workaround: new.what,
        files,
        proof,
        issue: new.issue,
        fingerprint: new.fingerprint,
        fixed_in: String::new(),
    };
    let workaround = Workaround::from(&claim);
    all.limits.push(claim);
    save(project, &all)?;
    Ok(workaround)
}

/// Take a workaround's entry out of the file.
pub fn remove(project: &Path, id: &str) -> Result<(), Failure> {
    let mut all = load(project)?;
    let before = all.limits.len();
    all.limits.retain(|claim| claim.id != id);
    if all.limits.len() == before {
        return Err(bad(format!("There is no workaround `{id}`.")));
    }
    save(project, &all)
}

/// Set the issue of every workaround of a fault whose issue is not known yet. True when one changed.
pub fn link_issue(project: &Path, fingerprint: &str, issue: &str) -> Result<bool, Failure> {
    let mut all = load(project)?;
    let mut changed = false;
    for claim in all.limits.iter_mut().filter(|c| c.fingerprint == fingerprint && c.issue.is_empty()) {
        claim.issue = issue.to_owned();
        changed = true;
    }
    if changed {
        save(project, &all)?;
    }
    Ok(changed)
}

/// Write down the release that fixes a workaround's issue, after a move to it that kept the
/// workaround: nothing was given yet to put in its place.
pub fn set_fixed_in(project: &Path, id: &str, version: &str) -> Result<(), Failure> {
    let mut all = load(project)?;
    let Some(claim) = all.limits.iter_mut().find(|claim| claim.id == id) else {
        return Err(bad(format!("There is no workaround `{id}`.")));
    };
    if claim.fixed_in == version {
        return Ok(());
    }
    claim.fixed_in = version.to_owned();
    save(project, &all)
}

/// True when a workaround names files and none of them holds its first mark any more: its lines
/// were replaced, and its entry can go once its proof passes.
pub fn marks_gone(project: &Path, workaround: &Workaround, marks: &Marks) -> bool {
    let Ok(root) = project.canonicalize() else { return false };
    !workaround.files.is_empty()
        && workaround.files.iter().all(|file| {
            paths::inside(&root, file)
                .ok()
                .and_then(|checked| std::fs::read_to_string(checked.file).ok())
                .is_some_and(|text| !text.lines().any(|line| is_begin(line.trim(), &marks.begin_prefix)))
        })
}

/// Tie a reported limit to the report written about it, by the fault's fingerprint. True when it
/// changed.
pub fn link_report(project: &Path, id: &str, fingerprint: &str) -> Result<bool, Failure> {
    let mut all = load(project)?;
    let Some(claim) = all.limits.iter_mut().find(|claim| claim.id == id) else {
        return Err(bad(format!("There is no reported limit `{id}`.")));
    };
    if claim.fingerprint == fingerprint {
        return Ok(false);
    }
    claim.fingerprint = fingerprint.to_owned();
    save(project, &all)?;
    Ok(true)
}

/// The lines of a workaround with its two marks around them, to be written into a project file.
pub fn marked(marks: &Marks, lines: &str) -> String {
    let lines = lines.trim_end_matches('\n');
    format!("{}\n{lines}\n{}\n", marks.begin, marks.end)
}

/// Where the workaround's lines are, in each file it names. A file with no marks of it, or with a
/// first mark and no last, is a failure that says which.
pub fn find(project: &Path, workaround: &Workaround, marks: &Marks) -> Result<Vec<Place>, Failure> {
    let root =
        project.canonicalize().map_err(|error| bad(format!("The project could not be read: {error}.")))?;
    let mut places = Vec::new();
    for file in &workaround.files {
        let checked = paths::inside(&root, file)?;
        let text = std::fs::read_to_string(&checked.file).map_err(|error| Failure {
            kind: FailureKind::Io,
            message: format!("`{file}` could not be read: {error}."),
            hint: None,
        })?;
        let found = places_in(&text, marks);
        if found.is_empty() {
            return Err(bad(format!("`{file}` holds no lines of workaround {}.", workaround.id)));
        }
        for (begin, end) in found {
            let Some(end) = end else {
                return Err(bad(format!(
                    "In `{file}`, workaround {} begins at line {begin} and never ends.",
                    workaround.id
                )));
            };
            let lines: Vec<&str> = text.lines().collect();
            places.push(Place {
                file: checked.relative.clone(),
                begin,
                end,
                lines: lines[begin as usize..(end - 1) as usize]
                    .iter()
                    .map(|line| format!("{line}\n"))
                    .collect(),
            });
        }
    }
    Ok(places)
}

/// The lines of each first mark and its last, from 1.
fn places_in(text: &str, marks: &Marks) -> Vec<(u32, Option<u32>)> {
    let mut found = Vec::new();
    let mut open: Option<u32> = None;
    for (index, line) in text.lines().enumerate() {
        let number = (index + 1) as u32;
        let line = line.trim();
        if open.is_none() && is_begin(line, &marks.begin_prefix) {
            open = Some(number);
        } else if line == marks.end.trim()
            && let Some(begin) = open.take()
        {
            found.push((begin, Some(number)));
        }
    }
    if let Some(begin) = open {
        found.push((begin, None));
    }
    found
}

/// The prefix ends the id: `… l-0007 begin` is not the start of `… l-00071 begin`.
fn is_begin(line: &str, prefix: &str) -> bool {
    line.strip_prefix(prefix.trim()).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}

/// Replace a workaround's lines, its two marks included, with `with`. Only the move to a newer
/// engine calls this, on the producer's yes. The file must still hold the marks where `place`
/// says.
pub fn replace(project: &Path, place: &Place, marks: &Marks, with: &str) -> Result<(), Failure> {
    let root =
        project.canonicalize().map_err(|error| bad(format!("The project could not be read: {error}.")))?;
    let checked = paths::inside(&root, &place.file)?;
    let text = std::fs::read_to_string(&checked.file)
        .map_err(|error| bad(format!("`{}` could not be read: {error}.", place.file)))?;
    let lines: Vec<&str> = text.lines().collect();
    let (begin, end) = (place.begin as usize, place.end as usize);
    let still = begin >= 1
        && end <= lines.len()
        && is_begin(lines[begin - 1].trim(), &marks.begin_prefix)
        && lines[end - 1].trim() == marks.end.trim();
    if !still {
        return Err(bad(format!(
            "`{}` changed: the workaround is no longer at lines {begin} to {end}.",
            place.file
        )));
    }
    let mut out: Vec<String> = lines[..begin - 1].iter().map(|line| (*line).to_owned()).collect();
    out.extend(with.trim_end_matches('\n').lines().map(str::to_owned));
    out.extend(lines[end..].iter().map(|line| (*line).to_owned()));
    let mut joined = out.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    std::fs::write(&checked.file, joined).map_err(|error| Failure {
        kind: FailureKind::Io,
        message: format!("`{}` could not be written: {error}.", place.file),
        hint: None,
    })
}

fn bad(message: String) -> Failure {
    Failure { kind: FailureKind::BadRequest, message, hint: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(id: &str) -> Marks {
        Marks {
            begin: format!("# workaround {id} begin (engine#12)"),
            begin_prefix: format!("# workaround {id} begin"),
            end: format!("# workaround {id} end"),
        }
    }

    fn project() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(folder.path().join("scenes")).unwrap();
        std::fs::create_dir_all(folder.path().join("tests")).unwrap();
        std::fs::write(folder.path().join("tests/proof.toml"), "[test]\n").unwrap();
        folder
    }

    fn new(files: &[&str]) -> NewWorkaround {
        NewWorkaround {
            need: "One rule for every tool.".into(),
            limit: "A rule cannot say \"not equal\".".into(),
            engine: String::new(),
            by: String::new(),
            issue: String::new(),
            fingerprint: "sha256:f".into(),
            what: "Two rules in place of one.".into(),
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            proof: "tests/proof.toml".into(),
        }
    }

    #[test]
    fn entries_are_added_with_the_next_id_and_read_back() {
        let folder = project();
        std::fs::write(folder.path().join("scenes/a.toml"), "x = 1\n").unwrap();
        assert!(read(folder.path()).unwrap().is_empty());
        let one = add(folder.path(), new(&["scenes/a.toml"])).unwrap();
        let two = add(folder.path(), new(&["./scenes/a.toml"])).unwrap();
        assert_eq!((one.id.as_str(), two.id.as_str()), ("l-0001", "l-0002"));
        assert_eq!(two.files, ["scenes/a.toml"]);
        remove(folder.path(), "l-0001").unwrap();
        let three = add(folder.path(), new(&["scenes/a.toml"])).unwrap();
        assert_eq!(three.id, "l-0003");
        assert_eq!(
            read(folder.path()).unwrap().iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
            ["l-0002", "l-0003"]
        );
        // An id is never used twice: with the highest gone, the next is still one more than any left.
        remove(folder.path(), "l-0003").unwrap();
        assert_eq!(add(folder.path(), new(&["scenes/a.toml"])).unwrap().id, "l-0003");
        remove(folder.path(), "l-0003").unwrap();
        assert!(link_issue(folder.path(), "sha256:f", "https://example.org/issues/12").unwrap());
        assert!(read(folder.path()).unwrap().iter().all(|w| w.issue == "https://example.org/issues/12"));
        assert!(link_report(folder.path(), "l-0002", "sha256:g").unwrap());
        assert!(!link_report(folder.path(), "l-0002", "sha256:g").unwrap());
        let text = std::fs::read_to_string(folder.path().join(".gamestudio16x/limits.toml")).unwrap();
        assert!(
            text.contains("[[limit]]")
                && text.contains("id = \"l-0002\"")
                && text.contains("proof = \"tests/proof.toml\""),
            "{text}"
        );
        // The bridge reads the same entries.
        let claims = crate::bridge::limits(folder.path()).unwrap();
        assert_eq!(
            (claims[0].id.as_str(), claims[0].workaround.as_str()),
            ("l-0002", "Two rules in place of one.")
        );
    }

    #[test]
    fn a_workaround_needs_a_proof_and_files_inside_the_project() {
        let folder = project();
        let mut no_proof = new(&["tests/proof.toml"]);
        no_proof.proof = " ".into();
        assert!(add(folder.path(), no_proof).unwrap_err().message.contains("needs a proof"));
        let mut no_limit = new(&["tests/proof.toml"]);
        no_limit.limit = String::new();
        assert!(add(folder.path(), no_limit).unwrap_err().message.contains("what the engine cannot do"));
        assert_eq!(add(folder.path(), new(&["../outside.toml"])).unwrap_err().kind, FailureKind::BadRequest);
        assert_eq!(add(folder.path(), new(&["scenes/none.toml"])).unwrap_err().kind, FailureKind::BadRequest);
        assert!(read(folder.path()).unwrap().is_empty());
    }

    #[test]
    fn marked_lines_are_found_again_and_replaced_marks_and_all() {
        let folder = project();
        let m = marks("l-0001");
        let text = format!("[scene]\nname = \"a\"\n{}after = 1\n", marked(&m, "one = 1\ntwo = 2"));
        std::fs::write(folder.path().join("scenes/a.toml"), &text).unwrap();
        let w = add(folder.path(), new(&["scenes/a.toml"])).unwrap();
        let places = find(folder.path(), &w, &m).unwrap();
        assert_eq!(
            places,
            [Place { file: "scenes/a.toml".into(), begin: 3, end: 6, lines: "one = 1\ntwo = 2\n".into() }]
        );
        // Another workaround whose id starts the same is not this one.
        assert!(
            find(folder.path(), &Workaround { id: "l-00011".into(), ..w.clone() }, &marks("l-00011"))
                .is_err()
        );
        replace(folder.path(), &places[0], &m, "both = 3\n").unwrap();
        let after = std::fs::read_to_string(folder.path().join("scenes/a.toml")).unwrap();
        assert_eq!(after, "[scene]\nname = \"a\"\nboth = 3\nafter = 1\n");
        // The marks are gone, so it is not found, and the old place is refused.
        assert!(find(folder.path(), &w, &m).unwrap_err().message.contains("holds no lines"));
        assert!(replace(folder.path(), &places[0], &m, "x").unwrap_err().message.contains("changed"));
    }

    #[test]
    fn a_mark_that_never_ends_is_told_with_its_line() {
        let folder = project();
        let m = marks("l-0001");
        std::fs::write(folder.path().join("scenes/a.toml"), format!("a = 1\n{}\nb = 2\n", m.begin)).unwrap();
        let w = add(folder.path(), new(&["scenes/a.toml"])).unwrap();
        let failure = find(folder.path(), &w, &m).unwrap_err();
        assert_eq!(failure.message, "In `scenes/a.toml`, workaround l-0001 begins at line 2 and never ends.");
    }
}
