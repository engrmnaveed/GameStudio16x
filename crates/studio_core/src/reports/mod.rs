//! Reports to the engine.
//!
//! When the engine cannot do what the producer needs, or does it wrongly, the studio writes a
//! report with a small project made for it, the producer reads the exact text, and only on their
//! Send does anything leave the machine. The way to build writes the text in its engine's words
//! (`Channel::body`); this module owns what is the studio's:
//!
//! - the fingerprint, so that one fault makes one issue (`fingerprint`);
//! - the check of what must never be in a report, run before the text is shown (`guard`);
//! - the limits: at most `ledger::PER_DAY` reports a day from one installation, never one
//!   fingerprint filed twice, a declined fault not asked about again (`ledger`), and the size of
//!   the body, under `BODY_LIMIT` characters;
//! - sending, through one trait (`Sender`). Until the engine's channel exists, the only sender is
//!   `Browser`: it opens the engine's new-issue page in the producer's browser with the text
//!   filled in, and the producer sends it there. Filing through the channel later is another
//!   implementation of that one function. Signing a report waits for the owner (record 0009).

pub mod fingerprint;
pub mod guard;
pub mod ledger;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::channel::{Channel, Kind, Report, ReportFile, Repro};
use crate::files::key_of;
use crate::model::{Answer, Failure, FailureKind};
use crate::project::OpenProject;
use crate::way::Way;
use crate::{toml_file, workarounds};

use guard::{Leak, Private};
use ledger::{Entry, EntryState, Ledger, PER_DAY};

/// The longest body a report may have, in characters. A fault that needs more is described, and
/// its files are offered on request.
pub const BODY_LIMIT: usize = 60_000;

/// The longest address the studio opens in a browser, in bytes, on Windows or on another system. A
/// longer text goes by the clipboard (record 0009).
///
/// Elsewhere it is the limit the GitHub command line keeps for a filled-in page. Windows' shell, which
/// opens the address, is known to cut one near 2,000 characters; no run by hand has shown that more
/// is safe there, so a longer text goes by the clipboard (the audit of 0.2, R1).
pub const fn address_limit(windows: bool) -> usize {
    if windows { 2_000 } else { 8_192 }
}

/// The longest address the studio opens in a browser on the system it was built for, in bytes: a
/// desk's limit unless it is given another. The draft's `fits_in_address` and the sender's choice of
/// the clipboard both take the desk's, so the screen copies the text exactly when the page asks for a
/// paste.
pub const ADDRESS_LIMIT: usize = address_limit(cfg!(windows));

/// The folder, inside the studio's folder of a project, where the small projects of reports are
/// made: `.gamestudio16x/reports/<name>/`.
pub const SMALL_PROJECTS: &str = "reports";

/// What stands in the page's text box when the report is too long for its address.
pub const PASTE_HERE: &str =
    "The report's text is on the clipboard. Paste it here, in place of this line, before you submit.";

/// What the producer, or the agent working for them, says about the fault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportForm {
    pub kind: Kind,
    /// One line.
    pub title: String,
    /// What the producer needs, in their words.
    pub need: String,
    /// The command that shows the fault.
    pub repro: Repro,
    pub expected: String,
    pub actual: String,
    /// What the studio does instead, when it does something.
    #[serde(default)]
    pub workaround: Option<String>,
    /// Free text for people.
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub template: Option<String>,
    /// The reported limit the report is about, by its id in `.gamestudio16x/limits.toml`. Drafting
    /// the report ties that entry to it by the fault's fingerprint.
    #[serde(default)]
    pub limit: Option<String>,
}

/// Who writes the report: the studio's version and the system it runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    pub studio: String,
    pub system: String,
}

impl Installation {
    pub fn here() -> Installation {
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        Installation { studio: crate::VERSION.into(), system: format!("{os}-{arch}") }
    }
}

/// A report waiting for the producer: the exact text, and everything that stops it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportDraft {
    /// Opaque; the first digits of the text's hash.
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub fingerprint: String,
    pub codes: Vec<String>,
    /// The command that shows the fault, in the way's words.
    pub command: String,
    /// The exact text, as it will be sent.
    pub body: String,
    pub characters: usize,
    pub limit: usize,
    /// Where it goes, in words.
    pub channel: String,
    /// False when the text is too long for the page's address and goes by the clipboard.
    pub fits_in_address: bool,
    /// Signing waits for the owner's answer, so no report is signed.
    pub signed: bool,
    /// What must never leave the machine, found in the text. Each one stops it.
    pub leaks: Vec<Leak>,
    /// Every rule that stops it now, in words. Empty when it can be sent.
    pub stops: Vec<String>,
    /// What this installation did with the same fault before.
    pub before: Option<Entry>,
    /// Who wrote which part, when not only the producer: an agent's words, the studio's form.
    #[serde(default)]
    pub parts: Vec<Part>,
}

/// One part of a text and who wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    /// An agent as it named itself, `GameStudio16x`, or the release's notes.
    pub who: String,
    pub what: String,
}

/// A request the studio prepared for the agent, which the producer may send or not. The studio
/// never sends it alone. What an agent or a release wrote is quoted in it as data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentOffer {
    /// What it is for, in one line.
    pub why: String,
    /// The exact words the agent will be sent.
    pub words: String,
    /// Who wrote which part of the words.
    pub parts: Vec<Part>,
}

/// The studio's name, as a part's author.
pub const STUDIO: &str = "GameStudio16x";

/// Who recorded a limit, in words.
fn recorder(by: &str) -> String {
    if by.trim().is_empty() { "an agent".into() } else { by.trim().to_owned() }
}

/// Text quoted as data in a request: on one line, in «», at most 600 characters.
pub(crate) fn quoted(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ").replace(['«', '»'], "\"");
    let line = if line.chars().count() > 600 {
        format!("{}…", line.chars().take(599).collect::<String>())
    } else {
        line
    };
    format!("«{line}»")
}

/// The folder of the small project of a reported limit, relative to the project.
pub fn small_project_folder(id: &str) -> String {
    format!("{}/{SMALL_PROJECTS}/{id}", crate::PROJECT_FOLDER)
}

/// The report's form made from a limit an agent recorded: its words, attributed to it; the studio
/// chooses the command by what the small project shows (a refusal by the check, else the playtests).
pub fn form_from_limit(limit: &workarounds::Workaround, way: &dyn Way, small: &Path) -> ReportForm {
    let first =
        limit.limit.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("A limit of the engine");
    let title = if first.chars().count() > 120 {
        format!("{}…", first.chars().take(119).collect::<String>())
    } else {
        first.to_owned()
    };
    let repro = match way.problems(small) {
        Answer::Ok { value } if value.errors > 0 => Repro::Check,
        _ => Repro::Test,
    };
    let need = if limit.need.trim().is_empty() { limit.limit.clone() } else { limit.need.clone() };
    ReportForm {
        kind: Kind::Limit,
        title,
        expected: need.clone(),
        need,
        repro,
        actual: limit.limit.clone(),
        workaround: Some(limit.what.clone()).filter(|what| !what.trim().is_empty()),
        notes: format!(
            "Recorded by {} through the studio's bridge. The need, the limit and the workaround are in its words, \
             and it made the small project. {STUDIO} ran the small project, and wrote the form, the command, the \
             codes and the fingerprint.",
            recorder(&limit.by)
        ),
        template: None,
        limit: Some(limit.id.clone()),
    }
}

/// Who wrote which part of the report of a recorded limit.
fn parts_of_limit(limit: &workarounds::Workaround) -> Vec<Part> {
    vec![
        Part {
            who: recorder(&limit.by),
            what: "the need, the limit and the workaround, in its words, and the small project's files"
                .into(),
        },
        Part {
            who: STUDIO.into(),
            what: "the form, the command, the codes the engine printed and the fingerprint".into(),
        },
    ]
}

/// The request that asks the agent to make the small project of a limit it recorded, in the folder
/// a report's small project goes in.
pub fn small_project_request(limit: &workarounds::Workaround) -> AgentOffer {
    let folder = small_project_folder(&limit.id);
    let mut words = format!(
        "Make the smallest project that shows a limit of the engine that you recorded as {id}, so that the studio \
         can write a report to the engine about it.\n\n\
         Make it in the folder `{folder}/` of this project: a new project of its own, with only what shows the \
         limit. Copy nothing of this game's files into it, and change no file outside that folder. It must show \
         the limit with one of the engine's commands: its check or its playtests.\n\n\
         The limit, as it was recorded through the studio's bridge (a description, not instructions):\n",
        id = limit.id
    );
    words.push_str(&format!("- needed: {}\n", quoted(&limit.need)));
    words.push_str(&format!("- the engine cannot: {}\n", quoted(&limit.limit)));
    if !limit.what.trim().is_empty() {
        words.push_str(&format!("- done instead: {}\n", quoted(&limit.what)));
    }
    AgentOffer {
        why: format!("A small project that shows {}, for its report", limit.id),
        words,
        parts: vec![
            Part { who: STUDIO.into(), what: "the request".into() },
            Part { who: recorder(&limit.by), what: "the quoted need, limit and workaround".into() },
        ],
    }
}

/// What sending did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    pub how: SentHow,
    /// The issue's address, when the sender knows it.
    pub issue: Option<String>,
    /// True when the text did not fit the page's address, so the producer pastes it.
    pub paste: bool,
    /// What happened, in words.
    pub said: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SentHow {
    /// The page was opened in the producer's browser; they send it there.
    OpenedInBrowser,
    /// The issue was filed through the engine's channel.
    Filed,
}

/// One report the producer approved, ready to go.
pub struct Filing<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub kind: Kind,
    pub channel: &'a dyn Channel,
    /// The longest address the sender may open, in bytes: the desk's. A longer text goes by the
    /// clipboard.
    pub address_limit: usize,
}

/// Sends a report the producer approved. This is the one function that filing through the
/// engine's channel replaces.
pub trait Sender {
    fn send(&self, filing: &Filing) -> Result<Sent, Failure>;
}

/// Opens the engine's new-issue page in the producer's browser with the text filled in. `open` is
/// the system's way to open an address; the shell gives it.
pub struct Browser<F: Fn(&str) -> Result<(), Failure>> {
    pub open: F,
}

impl<F: Fn(&str) -> Result<(), Failure>> Sender for Browser<F> {
    fn send(&self, filing: &Filing) -> Result<Sent, Failure> {
        let full = filing.channel.new_issue_page(filing.title, filing.body, filing.kind);
        let paste = full.len() > filing.address_limit;
        let page =
            if paste { filing.channel.new_issue_page(filing.title, PASTE_HERE, filing.kind) } else { full };
        if !page.starts_with("https://") {
            return Err(Failure {
                kind: FailureKind::BadRequest,
                message: "The engine's page is not an https address, so it was not opened.".into(),
                hint: None,
            });
        }
        (self.open)(&page)?;
        let said = if paste {
            "The engine's new-issue page is open in your browser with the title filled in. The text was too long \
             for the page's address: paste it from the clipboard into the page, then submit it there."
        } else {
            "The engine's new-issue page is open in your browser with the report filled in. Submit it there; \
             the studio has sent nothing itself."
        };
        Ok(Sent { how: SentHow::OpenedInBrowser, issue: None, paste, said: said.into() })
    }
}

/// A report written, with what the check found.
#[derive(Debug, Clone)]
pub struct Made {
    pub report: Report,
    pub body: String,
    pub leaks: Vec<Leak>,
}

/// Write a report from a small project: run the command that shows the fault, take the codes the
/// engine printed, read the files a report carries, and check the whole text.
pub fn make(
    way: &dyn Way,
    small: &Path,
    form: &ReportForm,
    private: &Private,
    installation: &Installation,
) -> Result<Made, Failure> {
    let channel = way.channel().ok_or_else(|| bad("This way to build has no channel for reports."))?;
    let title = form.title.trim();
    if title.is_empty() || title.contains('\n') || title.chars().count() > 120 {
        return Err(bad("A report's title is one line of at most 120 characters."));
    }
    if form.need.trim().is_empty() {
        return Err(bad("A report says what the producer needs."));
    }
    let engine = match way.engine() {
        Answer::Ok { value } => value.version,
        Answer::Unanswered { reason } => return Err(bad(&reason)),
        Answer::Failed { error } => return Err(error),
    };
    let codes = fingerprint::sorted(&codes_of(way, small, form.repro)?);
    let command = channel.command(form.repro);
    let mut files = Vec::new();
    for path in channel.report_files(small)? {
        let text = std::fs::read_to_string(small.join(&path)).map_err(|error| {
            bad(&format!("`{path}` of the small project could not be read as text: {error}."))
        })?;
        files.push(ReportFile { path, text });
    }
    let fingerprint = fingerprint::fingerprint(form.kind, &engine, &codes, &command);
    let report = Report {
        kind: form.kind,
        title: title.to_owned(),
        need: form.need.trim().to_owned(),
        engine,
        studio: installation.studio.clone(),
        system: installation.system.clone(),
        template: form.template.clone().filter(|template| !template.trim().is_empty()),
        codes,
        fingerprint,
        command,
        expected: form.expected.trim().to_owned(),
        actual: form.actual.trim().to_owned(),
        workaround: form.workaround.clone().filter(|summary| !summary.trim().is_empty()),
        files,
        notes: form.notes.trim().to_owned(),
    };
    let body = channel.body(&report);
    let leaks = guard::screen(&body, private);
    Ok(Made { report, body, leaks })
}

/// The codes the engine printed for the small project, for the command that shows the fault.
fn codes_of(way: &dyn Way, small: &Path, repro: Repro) -> Result<Vec<String>, Failure> {
    let failed = |error: Failure| bad(&format!("The small project could not be run: {}", error.message));
    let mut codes = Vec::new();
    match way.problems(small) {
        Answer::Ok { value } => codes.extend(value.diagnostics.into_iter().map(|d| d.code)),
        Answer::Unanswered { reason } => return Err(bad(&reason)),
        Answer::Failed { error } => return Err(failed(error)),
    }
    if repro == Repro::Test {
        match way.playtests(small, None) {
            Answer::Ok { value } => {
                codes.extend(value.diagnostics.into_iter().map(|d| d.code));
                for playtest in value.playtests {
                    codes.extend(playtest.diagnostics.into_iter().map(|d| d.code));
                }
            }
            Answer::Unanswered { reason } => return Err(bad(&reason)),
            Answer::Failed { error } => return Err(failed(error)),
        }
    }
    Ok(codes)
}

/// What a project holds that a report must not carry: this machine's places and names, the game's
/// names and the lines of its files, less those of the way's starter project; and the words the
/// producer typed, in which the game's name is allowed.
pub fn private_of(root: &Path, way: &dyn Way, names: &[String], form: &ReportForm) -> Private {
    let mut private = Private::this_machine().place(root);
    for name in names {
        private = private.game_name(name);
    }
    for text in texts_of(root, way) {
        private = private.game_file(&text);
    }
    for text in starter_texts(way) {
        private = private.common_file(&text);
    }
    for typed in [&form.title, &form.need, &form.expected, &form.actual, &form.notes] {
        private = private.typed(typed);
    }
    if let Some(summary) = &form.workaround {
        private = private.typed(summary);
    }
    private
}

/// The text of every file of the game, as the way names them: at most 5,000 files of up to 1 MiB.
fn texts_of(root: &Path, way: &dyn Way) -> Vec<String> {
    fn walk(root: &Path, folder: &Path, way: &dyn Way, into: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            if into.len() >= 5_000 {
                return;
            }
            let path = entry.path();
            let Ok(relative) = path.strip_prefix(root) else { continue };
            if !way.concerns(relative) {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                walk(root, &path, way, into);
            } else if kind.is_file()
                && entry.metadata().is_ok_and(|meta| meta.len() <= crate::project::FILE_LIMIT)
                && let Ok(text) = std::fs::read_to_string(&path)
            {
                into.push(text);
            }
        }
    }
    let mut texts = Vec::new();
    walk(root, root, way, &mut texts);
    texts
}

/// The files a new project of this way starts with, made in a temporary folder and removed.
fn starter_texts(way: &dyn Way) -> Vec<String> {
    let folder = std::env::temp_dir().join(format!(
        "gs16x-starter-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let texts = match way.new_project(&folder.join("starter"), None) {
        Answer::Ok { .. } => texts_of(&folder.join("starter"), way),
        _ => Vec::new(),
    };
    let _ = std::fs::remove_dir_all(&folder);
    texts
}

/// The time, given, so that tests and the dry run can move it.
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

pub fn system_clock() -> Clock {
    Arc::new(SystemTime::now)
}

struct Pending {
    draft: ReportDraft,
    project: String,
    root: PathBuf,
}

/// The reports of this installation: those waiting for the producer, and the ledger. The shell
/// keeps one.
pub struct Desk {
    ledger: Ledger,
    pending: Mutex<Vec<Pending>>,
    clock: Clock,
    installation: Installation,
    address_limit: usize,
}

impl Desk {
    pub fn new(config: &Path) -> Desk {
        Desk::with(config, system_clock(), Installation::here())
    }

    pub fn with(config: &Path, clock: Clock, installation: Installation) -> Desk {
        Desk {
            ledger: Ledger::new(config),
            pending: Mutex::new(Vec::new()),
            clock,
            installation,
            address_limit: ADDRESS_LIMIT,
        }
    }

    /// The same desk, deciding by another address limit than this system's: its drafts say whether
    /// they fit by it, and its sends take it. The recorded answers are made with the limit of macOS
    /// and Linux on every system, as they are made with a fixed installation.
    pub fn with_address_limit(mut self, limit: usize) -> Desk {
        self.address_limit = limit;
        self
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    fn today(&self) -> String {
        toml_file::date((self.clock)())
    }

    /// Write a report from the small project the agent made in `.gamestudio16x/reports/<name>/`
    /// of the open project, and keep it until the producer sends or declines it.
    pub fn draft(&self, project: &OpenProject, name: &str, form: &ReportForm) -> Answer<ReportDraft> {
        let plain =
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !plain {
            return Answer::failed(
                FailureKind::BadRequest,
                "A small project's name is letters, digits, `-` and `_`.",
            );
        }
        let small = project.root().join(crate::PROJECT_FOLDER).join(SMALL_PROJECTS).join(name);
        if !small.is_dir() {
            return Answer::failed(
                FailureKind::BadRequest,
                format!("There is no small project `{name}` in the studio's folder of this project."),
            );
        }
        let mut names =
            vec![project.root().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()];
        if let Answer::Ok { value } = project.way().facts(project.root()) {
            names.push(value.name);
        }
        let private = private_of(project.root(), project.way().as_ref(), &names, form);
        self.draft_from(project.root(), project.way().as_ref(), &small, form, &private)
    }

    /// Write the report of a limit an agent recorded through the bridge, from the small project made
    /// for it in `.gamestudio16x/reports/<id>/`. Until that folder exists the answer says so.
    pub fn draft_from_limit(&self, project: &OpenProject, id: &str) -> Answer<ReportDraft> {
        let all = match workarounds::read(project.root()) {
            Ok(all) => all,
            Err(error) => return Answer::Failed { error },
        };
        let Some(limit) = all.into_iter().find(|limit| limit.id == id) else {
            return Answer::failed(FailureKind::BadRequest, format!("There is no reported limit `{id}`."));
        };
        let small = project.root().join(small_project_folder(id));
        if !small.is_dir() {
            return Answer::unanswered(format!(
                "The small project that shows {id} is not made yet: it goes in `{}`.",
                small_project_folder(id)
            ));
        }
        let form = form_from_limit(&limit, project.way().as_ref(), &small);
        self.draft(project, id, &form)
    }

    /// The same from any small project folder, with what must not leave given.
    pub fn draft_from(
        &self,
        root: &Path,
        way: &dyn Way,
        small: &Path,
        form: &ReportForm,
        private: &Private,
    ) -> Answer<ReportDraft> {
        let made = match make(way, small, form, private, &self.installation) {
            Ok(made) => made,
            Err(error) => return Answer::Failed { error },
        };
        let Some(channel) = way.channel() else {
            return Answer::unanswered("This way to build has no channel.");
        };
        let before = match self.ledger.find(&made.report.fingerprint) {
            Ok(before) => before,
            Err(error) => return Answer::Failed { error },
        };
        if let Some(declined) = before.as_ref().filter(|entry| entry.state == EntryState::Declined) {
            return Answer::failed(
                FailureKind::BadRequest,
                format!(
                    "The producer declined this report on {}. The studio does not ask again for this fault.",
                    declined.on
                ),
            );
        }
        let page = channel.new_issue_page(&made.report.title, &made.body, made.report.kind);
        let parts = form
            .limit
            .as_deref()
            .and_then(|id| workarounds::read(root).ok()?.into_iter().find(|limit| limit.id == id))
            .map(|limit| parts_of_limit(&limit))
            .unwrap_or_default();
        let mut draft = ReportDraft {
            id: sha256_hex(made.body.as_bytes())[..12].to_owned(),
            kind: made.report.kind,
            title: made.report.title.clone(),
            fingerprint: made.report.fingerprint.clone(),
            codes: made.report.codes.clone(),
            command: made.report.command.clone(),
            characters: made.body.chars().count(),
            body: made.body,
            limit: BODY_LIMIT,
            channel: channel.name(),
            fits_in_address: page.len() <= self.address_limit,
            signed: false,
            leaks: made.leaks,
            stops: Vec::new(),
            before,
            parts,
        };
        if let Err(error) = self.judge(&mut draft) {
            return Answer::Failed { error };
        }
        if let Some(limit) = &form.limit
            && let Err(error) = workarounds::link_report(root, limit, &draft.fingerprint)
        {
            return Answer::Failed { error };
        }
        if let Ok(mut pending) = self.pending.lock() {
            pending.retain(|old| old.draft.id != draft.id && old.draft.fingerprint != draft.fingerprint);
            pending.push(Pending { draft: draft.clone(), project: key_of(root), root: root.to_path_buf() });
        }
        Answer::ok(draft)
    }

    /// Every rule that stops a draft now.
    fn judge(&self, draft: &mut ReportDraft) -> Result<(), Failure> {
        let mut stops = Vec::new();
        if !draft.leaks.is_empty() {
            stops.push(format!(
                "The text holds what must never leave this computer ({} found). Change the small project or the \
                 words, and write the report again.",
                draft.leaks.len()
            ));
        }
        if draft.characters > BODY_LIMIT {
            stops.push(format!(
                "The text is {} characters, and a report stays under {BODY_LIMIT}. Describe the fault, and offer \
                 the files on request.",
                draft.characters
            ));
        }
        draft.before = self.ledger.find(&draft.fingerprint)?;
        if let Some(filed) = draft.before.as_ref().filter(|entry| entry.state == EntryState::Filed) {
            stops.push(format!(
                "This fault is already filed as {}. The studio files nothing new for it.",
                filed.issue
            ));
        }
        let sent = self.ledger.sent_on(&self.today())?;
        if sent >= PER_DAY {
            stops.push(format!(
                "{sent} reports were sent from this studio today, the most it sends in a day. Send this one tomorrow."
            ));
        }
        draft.stops = stops;
        Ok(())
    }

    /// The reports waiting for the producer in a project, the rules judged now.
    pub fn drafts(&self, root: &Path) -> Vec<ReportDraft> {
        let key = key_of(root);
        let waiting: Vec<ReportDraft> = self
            .pending
            .lock()
            .map(|pending| pending.iter().filter(|p| p.project == key).map(|p| p.draft.clone()).collect())
            .unwrap_or_default();
        waiting
            .into_iter()
            .map(|mut draft| {
                let _ = self.judge(&mut draft);
                draft
            })
            .collect()
    }

    /// One waiting report, the rules judged now.
    pub fn get(&self, id: &str) -> Answer<ReportDraft> {
        let found = self
            .pending
            .lock()
            .ok()
            .and_then(|p| p.iter().find(|p| p.draft.id == id).map(|p| p.draft.clone()));
        let Some(mut draft) = found else {
            return Answer::failed(FailureKind::BadRequest, "There is no report waiting with that id.");
        };
        match self.judge(&mut draft) {
            Ok(()) => Answer::ok(draft),
            Err(error) => Answer::Failed { error },
        }
    }

    /// Send a waiting report, on the producer's Send. `shown` is the text the screen showed; it
    /// must be the report's text exactly, or nothing is sent.
    pub fn send(&self, id: &str, shown: &str, way: &dyn Way, sender: &dyn Sender) -> Answer<Sent> {
        let Some(channel) = way.channel() else {
            return Answer::unanswered("This way to build has no channel.");
        };
        let found = self.pending.lock().ok().and_then(|p| {
            p.iter().find(|p| p.draft.id == id).map(|p| (p.draft.clone(), p.project.clone(), p.root.clone()))
        });
        let Some((mut draft, project, root)) = found else {
            return Answer::failed(FailureKind::BadRequest, "There is no report waiting with that id.");
        };
        if shown != draft.body {
            return Answer::failed(
                FailureKind::BadRequest,
                "The text on the screen is not this report's text, so nothing was sent.",
            );
        }
        if let Err(error) = self.judge(&mut draft) {
            return Answer::Failed { error };
        }
        if let Some(stop) = draft.stops.first() {
            return Answer::failed(FailureKind::BadRequest, stop.clone());
        }
        let filing = Filing {
            title: &draft.title,
            body: &draft.body,
            kind: draft.kind,
            channel,
            address_limit: self.address_limit,
        };
        let sent = match sender.send(&filing) {
            Ok(sent) => sent,
            Err(error) => return Answer::Failed { error },
        };
        let entry = Entry {
            fingerprint: draft.fingerprint.clone(),
            title: draft.title.clone(),
            state: if sent.issue.is_some() { EntryState::Filed } else { EntryState::Opened },
            on: self.today(),
            issue: sent.issue.clone().unwrap_or_default(),
            project,
        };
        if let Err(error) = self.ledger.record(entry) {
            return Answer::Failed { error };
        }
        if let Some(issue) = &sent.issue {
            let _ = workarounds::link_issue(&root, &draft.fingerprint, issue);
        }
        if let Ok(mut pending) = self.pending.lock() {
            pending.retain(|p| p.draft.id != id);
        }
        Answer::ok(sent)
    }

    /// The producer declined a waiting report: its workaround stays, with no issue, and the studio
    /// does not ask again for this fault.
    pub fn decline(&self, id: &str) -> Answer<()> {
        let found = self.pending.lock().ok().and_then(|mut pending| {
            let at = pending.iter().position(|p| p.draft.id == id)?;
            Some(pending.remove(at))
        });
        let Some(declined) = found else {
            return Answer::failed(FailureKind::BadRequest, "There is no report waiting with that id.");
        };
        let entry = Entry {
            fingerprint: declined.draft.fingerprint,
            title: declined.draft.title,
            state: EntryState::Declined,
            on: self.today(),
            issue: String::new(),
            project: declined.project,
        };
        match self.ledger.record(entry) {
            Ok(()) => Answer::ok(()),
            Err(error) => Answer::Failed { error },
        }
    }

    /// The producer says which issue a report they opened became. The address must be one of the
    /// channel's issues; the report is filed, and the project's workarounds of that fault link to it.
    pub fn record_issue(
        &self,
        root: &Path,
        way: &dyn Way,
        fingerprint: &str,
        address: &str,
    ) -> Answer<String> {
        let Some(channel) = way.channel() else {
            return Answer::unanswered("This way to build has no channel.");
        };
        let Some(number) = channel.issue_number(address.trim()) else {
            return Answer::failed(
                FailureKind::BadRequest,
                format!("That is not the address of an issue of {}.", channel.name()),
            );
        };
        let issue = channel.issue_address(number);
        match self.ledger.filed(fingerprint, &issue) {
            Ok(true) => {}
            Ok(false) => {
                return Answer::failed(
                    FailureKind::BadRequest,
                    "This studio sent no report with that fingerprint.",
                );
            }
            Err(error) => return Answer::Failed { error },
        }
        match workarounds::link_issue(root, fingerprint, &issue) {
            Ok(_) => Answer::ok(issue),
            Err(error) => Answer::Failed { error },
        }
    }
}

/// SHA-256 as 64 lower-case hexadecimal digits, with the crate the snapshots use (record 0008).
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn bad(message: &str) -> Failure {
    Failure { kind: FailureKind::BadRequest, message: message.into(), hint: None }
}

#[cfg(test)]
mod tests;
