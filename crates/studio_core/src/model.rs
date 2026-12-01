//! What the studio knows about a project, as the screens receive it.
//!
//! These types are the contract between the core and the screens. Their JSON
//! form is recorded in `fixtures/ipc/` and mirrored by hand in
//! `app/ui/src/backend/types.ts`; a test on each side keeps the three in step.
//! Field names are snake_case on the wire.
//!
//! Nothing here names an engine. A way to build fills these in its own words:
//! every label a person reads (a group of files, an event's kind, a property)
//! is a string the way gave, and the screens show it as it is.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// An answer to one of the studio's questions.
///
/// A way to build may leave a question unanswered; the screen for it then says
/// so in words. An unanswered question is not a failure and not an empty result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Answer<T> {
    Ok {
        value: T,
    },
    /// The way to build has no answer to this question. `reason` is for people.
    Unanswered {
        reason: String,
    },
    /// The question has an answer and getting it failed.
    Failed {
        error: Failure,
    },
}

impl<T> Answer<T> {
    pub fn ok(value: T) -> Self {
        Answer::Ok { value }
    }
    pub fn unanswered(reason: impl Into<String>) -> Self {
        Answer::Unanswered { reason: reason.into() }
    }
    pub fn failed(kind: FailureKind, message: impl Into<String>) -> Self {
        Answer::Failed { error: Failure { kind, message: message.into(), hint: None } }
    }
    pub fn value(self) -> Option<T> {
        match self {
            Answer::Ok { value } => Some(value),
            _ => None,
        }
    }
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Answer<U> {
        match self {
            Answer::Ok { value } => Answer::Ok { value: f(value) },
            Answer::Unanswered { reason } => Answer::Unanswered { reason },
            Answer::Failed { error } => Answer::Failed { error },
        }
    }
}

/// Why an answer could not be had. `message` is one clear line for people.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub kind: FailureKind,
    pub message: String,
    /// What the person can do about it, when the studio knows.
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    /// No engine is set up, or the one that is set up cannot be started.
    EngineMissing,
    /// The engine answered in a layout this studio does not know.
    UnknownLayout,
    /// The engine's answer could not be read as what it should be.
    BadAnswer,
    /// The folder is not a project of any way to build the studio knows.
    NotAProject,
    /// Reading or writing a file, or starting a program, failed.
    Io,
    /// The request itself was wrong: a path outside the project, a name that does not exist.
    BadRequest,
    /// The engine would not answer because the project has problems. `message` is the first of them.
    Refused,
}

/// A way to build a game, as a person sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WayInfo {
    /// Stable, lower case, used in the studio's own files.
    pub id: String,
    /// The name people know it by.
    pub name: String,
}

/// The engine a way to build runs on this machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineInfo {
    pub way: WayInfo,
    /// The version the installed engine reports.
    pub version: String,
    /// Where it comes from, in words for people. Never a path.
    pub source: String,
}

/// A project that is open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// The project's own name, from its files.
    pub name: String,
    /// The folder's last path component. The full path stays in the core.
    pub folder: String,
    pub way: WayInfo,
    /// The engine version the project's files ask for, as written there.
    pub engine_wanted: Option<String>,
    /// The engine that answers for it now.
    pub engine: Answer<EngineInfo>,
    /// The areas of the layout this project can fill, by id (`live`, `problems`, ...).
    /// An area that is not listed is not shown for this project.
    pub areas: Vec<String>,
}

/// A project the studio has opened before, for Home.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnownProject {
    pub name: String,
    /// The folder, shortened for people (the home folder shown as `~`).
    pub place: String,
    /// An opaque key to open it again. The screens never read it.
    pub key: String,
    pub way: Option<WayInfo>,
    pub engine_wanted: Option<String>,
    /// False when the folder is gone or no longer a project.
    pub present: bool,
    /// In words, when the project's files ask for another engine version than the one installed for
    /// its way (record 0009). Left out of the JSON when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_mismatch: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    /// Anything the engine calls something else. Shown, never counted as an error.
    Note,
}

/// One problem, as the engine reported it. Nothing is reworded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    /// Relative to the project folder, with `/` between parts.
    pub file: Option<String>,
    /// From 1.
    pub line: Option<u32>,
    /// From 1.
    pub column: Option<u32>,
    pub hint: Option<String>,
    pub notes: Vec<String>,
}

/// A named list of things a project is made of, in the way's own words
/// ("scenes", "prefabs", "playtests").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub label: String,
    pub items: Vec<String>,
}

/// The answer to "what is wrong with the project?".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problems {
    pub ok: bool,
    pub errors: u32,
    pub warnings: u32,
    pub diagnostics: Vec<Diagnostic>,
    /// What the check found in the project. Empty when the check could not get that far.
    pub contents: Vec<Group>,
    /// How long the engine took to answer, in milliseconds.
    pub took_ms: f64,
}

/// What a code, a file format or a command means, from the engine's own help.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Explanation {
    pub topic: String,
    pub title: Option<String>,
    pub text: String,
}

/// A picture the screens can ask the core for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageRef {
    pub store: ImageStore,
    /// Relative to the store's folder, with `/` between parts.
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageStore {
    /// A file of the project, such as a reference picture.
    Project,
    /// A picture the studio made for itself, in its cache.
    Cache,
    /// A picture as one of the studio's snapshots keeps it. `path` is the snapshot's id, then
    /// the picture's path in the project: `3/tests/refs/hamlet.png`.
    Snapshot,
}

/// The answer to "does it still work?".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playtests {
    pub ok: bool,
    pub passed: u32,
    pub failed: u32,
    pub playtests: Vec<Playtest>,
    /// Problems that belong to no single playtest.
    pub diagnostics: Vec<Diagnostic>,
    pub took_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playtest {
    pub name: String,
    /// The playtest's file, relative to the project folder.
    pub path: String,
    pub ok: bool,
    /// False when the playtest could not be loaded (its scene or a prefab has an error), so
    /// it did not run: it has no state, frames or expectations, and the reason is among the
    /// answer's own diagnostics.
    pub loaded: bool,
    pub scene: Option<String>,
    /// 0 when the playtest did not load.
    pub frames: u64,
    pub seed: Option<u64>,
    /// The state the run ended in. Two runs are the same when these are equal.
    /// Absent when the playtest did not load.
    pub state_hash: Option<String>,
    /// How many things the playtest expects to be true. 0 when it did not load.
    pub expects: u32,
    pub pictures: Vec<PictureCheck>,
    /// The problems this playtest raised: failed expectations, pictures that differ.
    pub diagnostics: Vec<Diagnostic>,
}

/// One reference picture of a playtest, compared with what the game draws now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PictureCheck {
    pub frame: u64,
    pub status: PictureStatus,
    /// The engine's own word for the status, shown when `status` is `other`.
    pub status_word: String,
    pub reference: ImageRef,
    /// What the game draws now. Present when it differs from the reference.
    pub actual: Option<ImageRef>,
    /// The difference, marked. Present when the two differ.
    pub difference: Option<ImageRef>,
    pub diff_pixels: u64,
    pub total_pixels: u64,
    /// How many pixels the playtest allows to differ.
    pub allowed_diff_pixels: u64,
    pub image_hash: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureStatus {
    Match,
    Mismatch,
    /// The reference picture does not exist yet.
    Missing,
    Other,
}

/// A moment of a run: which scene, driven by which playtest's input, at which frame.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Moment {
    /// A playtest's file, relative to the project folder. Its input drives the run.
    pub playtest: Option<String>,
    /// A scene's file. Default: the playtest's scene, else the project's first scene.
    pub scene: Option<String>,
    /// Default: the playtest's last frame, else 0.
    pub frame: Option<u64>,
}

/// The answer to "what is in the world at this moment, and why?".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub frame: u64,
    pub state_hash: String,
    pub scene: Option<String>,
    pub playtest: Option<String>,
    pub entities: Vec<Entity>,
    /// What happened and what was refused, oldest first, each with its reason.
    pub events: Vec<Event>,
    /// How many events of each kind, in the engine's words.
    pub event_counts: BTreeMap<String, u64>,
    /// Everything else the engine says about this moment (the camera, the ground, ...),
    /// as it gave it. The screens show it as a tree and assume nothing about its shape.
    pub more: BTreeMap<String, Value>,
    pub took_ms: f64,
}

/// One thing in the world. A position is whatever the engine says it is: the
/// screens show `properties` as given and never assume a grid of cells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    /// Unique within one answer. The engine's own id, as text.
    pub id: String,
    pub name: Option<String>,
    /// What it is a copy of, when the engine says (a prefab's name).
    pub kind: Option<String>,
    pub enabled: bool,
    /// One line that says where it is, in the engine's terms, for a list row.
    pub place: Option<String>,
    /// Every property the engine gave, unchanged.
    pub properties: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub frame: u64,
    /// The engine's word: `tap`, `spawned`, `skipped`, `refused`, ...
    pub kind: String,
    /// The entity it is about, in the engine's own words, when it is about one.
    pub entity_label: Option<String>,
    /// The same entity by `Entity::id`, when it is among this answer's entities.
    pub entity: Option<String>,
    /// What happened and why, as the engine wrote it.
    pub message: String,
    /// The rest of the event, unchanged.
    pub details: BTreeMap<String, Value>,
}

/// A picture of a moment, with what is drawn where.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub image: ImageRef,
    pub width: u32,
    pub height: u32,
    pub frame: u64,
    pub state_hash: Option<String>,
    pub image_hash: Option<String>,
    /// Where each entity is drawn, in the order the engine listed them.
    pub regions: Vec<Region>,
    /// What the engine noticed about the frame: something hidden, off the frame, cut off.
    pub issues: Vec<Diagnostic>,
    pub took_ms: f64,
}

/// Where one entity is drawn in a picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Region {
    /// `Entity::id` of the entity drawn here.
    pub entity: String,
    /// The engine's own words for it.
    pub label: Option<String>,
    /// Left, top, width, height in pixels of the picture.
    pub rect: [i32; 4],
    /// The share of it that can be seen, 0 to 1.
    pub visible: Option<f64>,
    pub offscreen: bool,
    pub clipped: bool,
    /// What is drawn over it, in the engine's own words.
    pub covered_by: Vec<String>,
}

/// What Live view is asked to show.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LiveRequest {
    /// Replay this playtest's input instead of playing live.
    pub playtest: Option<String>,
    /// With a playtest: run to this frame and pause there.
    pub pause_at: Option<u64>,
}

/// The game, running, at an address the window can show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveView {
    /// A local address. The screens show it in a frame and build no address of their own.
    pub url: String,
}

/// A file of the project, to read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileText {
    /// Relative to the project folder.
    pub path: String,
    pub text: String,
}

/// What the studio is, for the About line and for Home.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Studio {
    pub name: String,
    pub version: String,
    /// The ways to build this studio knows, each with the engine found for it.
    pub ways: Vec<WayStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WayStatus {
    pub way: WayInfo,
    pub engine: Answer<EngineInfo>,
}

/// Sent to the screens when the project's files changed and were checked again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectChanged {
    /// The files that changed, relative to the project folder.
    pub files: Vec<String>,
    pub problems: Answer<Problems>,
    /// From the change being noticed to the problems being known, in milliseconds.
    pub took_ms: f64,
}

// Changes: what changed since the producer last accepted the project (record 0008).

/// A request to an agent, as the studio records it beside its snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// Unique within the project. Given by whoever starts the request.
    pub id: String,
    /// The words the producer asked, as they were sent.
    pub words: String,
    /// When it was asked, in milliseconds since 1970-01-01 UTC.
    pub at_ms: u64,
    /// True when the studio itself made the change, on the producer's click (the move to a newer
    /// engine, record 0009), and no agent was asked. Left out of the JSON when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_studio: bool,
}

/// Why a snapshot was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotKind {
    /// The first time the studio opened the project: the first accepted state.
    FirstOpen,
    /// The producer accepted every change.
    Accepted,
    /// The producer accepted some changes: the accepted state before, with those files as they
    /// were. It is not a copy of the folder at one moment, and it has no playtests of its own.
    AcceptedInPart,
    /// A request to an agent began.
    RequestStarted,
    /// A request to an agent ended, however it ended.
    RequestEnded,
}

/// One of the studio's snapshots, without its files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotInfo {
    /// Unique within the project, and growing: a later snapshot has a larger number.
    pub id: String,
    pub kind: SnapshotKind,
    /// When it was taken, in milliseconds since 1970-01-01 UTC.
    pub at_ms: u64,
    /// The request that was running once it was taken.
    pub request: Option<Request>,
    /// The engine version that answered, as it reported it.
    pub engine: Option<String>,
    /// How many files it holds.
    pub files: u64,
    /// The bytes it added to the studio's store: files no snapshot held before.
    pub added_bytes: u64,
    pub took_ms: f64,
}

/// The answer to "what changed since I last accepted?".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    /// The accepted state the changes are counted from.
    pub accepted: SnapshotInfo,
    /// The changes, by the request during which they were made, oldest first. Empty when
    /// nothing changed.
    pub groups: Vec<ChangeGroup>,
    /// Files of the project the studio does not keep or compare, each with why.
    pub not_kept: Vec<FileNote>,
    pub took_ms: f64,
}

/// The files that changed during one request, or while no request ran.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangeGroup {
    /// Opaque. Stable while the snapshots it comes from are kept.
    pub id: String,
    /// The request during which these files changed. Absent for changes made while no request
    /// ran (by hand, or by something outside the studio), and when that is not `known`.
    pub request: Option<Request>,
    /// False when the studio let go of the snapshots that would say during which request these
    /// files changed: they changed between `from_ms` and `to_ms`, by whom is not known.
    pub known: bool,
    /// True while the request is still running: more may change.
    pub running: bool,
    /// When it began. Absent when that is older than every snapshot the studio keeps.
    pub from_ms: Option<u64>,
    /// When it ended. Absent when it runs to now.
    pub to_ms: Option<u64>,
    /// The playtests as they were when it began, recorded then. Absent when none were recorded.
    pub before: Option<Answer<Playtests>>,
    /// The playtests as they were when it ended, recorded then. Absent when it runs to now: the
    /// latest run of the playtests is then the evidence.
    pub after: Option<Answer<Playtests>>,
    /// Sorted by path.
    pub files: Vec<FileChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
}

/// How the screens can show a file's two sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Text,
    Picture,
    /// Neither text nor a picture, or too large to show as text.
    Other,
}

/// One file that differs from the accepted state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileChange {
    /// Relative to the project folder, with `/` between parts.
    pub path: String,
    pub change: ChangeKind,
    pub kind: FileKind,
    pub size_before: Option<u64>,
    pub size_after: Option<u64>,
    /// An opaque word for the file's content now; absent when it was removed. Hand it back to
    /// accept or reject the file, so that a file changed again since is left alone.
    pub version: Option<String>,
    /// Other groups that changed this file since it was as accepted, oldest first, by id.
    /// Putting it back undoes theirs too.
    pub earlier: Vec<String>,
    /// False when the studio did not keep the accepted version (it was too large), so it cannot
    /// put it back.
    pub can_put_back: bool,
}

/// A file, and one line in words about it: why the studio does not keep it, why it was left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileNote {
    pub path: String,
    pub reason: String,
}

/// Both sides of one changed file: as accepted, and now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileSides {
    pub path: String,
    pub change: ChangeKind,
    pub sides: Sides,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Sides {
    /// Every line of both sides, in order, the changed ones marked.
    Text { lines: Vec<DiffLine> },
    /// The picture as accepted and the picture now. Absent where the file is absent.
    Picture { before: Option<ImageRef>, after: Option<ImageRef> },
    /// Nothing the screens can show; `reason` says why, in words.
    Other { reason: String },
}

/// One line of a text file's two sides.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffLine {
    pub change: LineChange,
    /// Its number in the accepted file, from 1. Absent for an added line.
    pub before: Option<u32>,
    /// Its number in the file now, from 1. Absent for a removed line.
    pub after: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineChange {
    Same,
    Added,
    Removed,
}

/// A file the producer accepts or rejects: its path, and the version they saw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub path: String,
    /// `FileChange::version` as the screen received it.
    pub version: Option<String>,
}

/// What accepting or rejecting did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// After accepting: the new accepted state. Absent when nothing was accepted.
    pub snapshot: Option<SnapshotInfo>,
    /// The files accepted, or put back as they were accepted.
    pub done: Vec<String>,
    /// After rejecting: the files that were added since, and were removed.
    pub removed: Vec<String>,
    /// The files left as they are, each with why.
    pub left: Vec<FileNote>,
    pub took_ms: f64,
}

// Agents (0.2). An agent the studio starts by its command line, and the conversation with it.

/// An agent the studio can start, as the Agent screen lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentInfo {
    /// Stable, lower case: `claude-code`, `codex`.
    pub id: String,
    /// The name people know it by.
    pub name: String,
    pub state: AgentState,
    /// The version its command reports, when it is installed in a version the studio knows.
    pub version: Option<String>,
    /// How it is signed in, in the agent's own word (`claude.ai`), when it said.
    pub signed_in_with: Option<String>,
    /// The page where its maker says how to install it and sign in.
    pub install_page: String,
}

/// Where an agent, or a conversation with it, stands. Told on screen by a word as well as a colour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AgentState {
    NotInstalled,
    /// Installed; its own command says it is not signed in. The studio never signs in for anyone.
    NotSignedIn,
    Ready,
    Working,
    /// It asks the producer's permission and waits.
    WaitingForProducer,
    /// The producer stopped it. It can be resumed.
    Stopped,
    /// `reason` is one line for people: what happened, and what the studio knows.
    Failed {
        reason: String,
    },
}

/// The conversation with an agent the studio started, in this project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    /// `AgentInfo::id`.
    pub agent: String,
    pub agent_name: String,
    /// The version its command reported when it was started.
    pub version: String,
    pub state: AgentState,
    /// Each request the producer sent, oldest first, with what the agent did for it.
    pub requests: Vec<AgentRequest>,
    /// It stopped, and the agent saved the conversation under an id it can be resumed by.
    pub resumable: bool,
    /// What the agent last reported about costs and limits, in its own names. Nothing else: costs
    /// and limits belong to the producer's plan with the agent's maker.
    pub reported: Vec<Reported>,
    /// What the studio noticed outside any request, in its own words.
    pub notes: Vec<String>,
}

/// One request the producer sent to the agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentRequest {
    /// `r1`, `r2`, … in the order they were sent.
    pub id: String,
    /// What the producer asked, as they wrote it.
    pub words: String,
    /// What the producer was looking at when they asked, sent with the words. The bridge's own
    /// record of it, the same that answers an agent's `looking_at`.
    pub looking_at: Option<crate::bridge::records::LookingAt>,
    /// What the agent said and did for it, in order.
    pub turns: Vec<Turn>,
    /// How it ended. `None` while the agent works on it.
    pub outcome: Option<RequestOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RequestOutcome {
    /// The agent said it finished.
    Done,
    /// It could not finish. `reason` is one line for people.
    Failed { reason: String },
    /// The producer stopped the agent while it worked on this.
    Stopped,
}

/// One thing the agent said or did for a request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Turn {
    /// What the agent said, as it said it.
    Said { text: String },
    /// A tool it used, and what came back once it did.
    Ran { id: String, action: AgentAction, input: Value, came_back: Option<CameBack> },
    /// Files it changed, relative to the project when inside it.
    Changed { files: Vec<String> },
    /// It asked the producer's permission.
    Asked { ask: PermissionAsk },
    /// Something the producer should know, in the studio's words.
    Note { text: String },
}

/// What an agent did or asks to do, in plain words. The subject is exactly what the agent gave.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentAction {
    /// The agent's own name for the tool.
    pub tool: String,
    /// To follow "asks to": "run the command".
    pub ask: String,
    /// To follow the agent's name: "ran the command".
    pub did: String,
    /// The command, the file, the address, as the agent gave it.
    pub subject: Option<String>,
    /// The subject is a file outside the project folder.
    pub outside_project: bool,
}

/// What came back from a tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameBack {
    pub ok: bool,
    /// As the tool gave it, cut to a few thousand characters.
    pub text: String,
    /// What it means in one line, when the studio knows: for a tool of the bridge, said by the way
    /// to build ("1 of 7 playtests failed."). `None` until the bridge says.
    pub summary: Option<String>,
}

/// A request for the producer's permission. Nothing is allowed until the producer answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PermissionAsk {
    /// Unique in the conversation. The screen sends it back with the answer.
    pub id: String,
    pub action: AgentAction,
    /// Why, in the agent's own words, when it said.
    pub reason: Option<String>,
    /// Everything the agent gave for it, unchanged.
    pub input: Value,
    /// `None` while it waits.
    pub answer: Option<PermissionAnswer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAnswer {
    Allowed,
    Denied,
    /// The agent took it back before the producer answered.
    Withdrawn,
}

/// One number the agent reported about costs or limits, by its own name for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reported {
    pub name: String,
    pub value: String,
}
