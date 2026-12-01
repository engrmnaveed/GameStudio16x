// What the core tells the screens. A hand-kept mirror of
// crates/studio_core/src/model.rs: change the two together, with the recorded
// answers in fixtures/ipc/. A test reads every recorded answer through these
// types' checks (see fixture.test.ts).
//
// Nothing here names an engine. Every word a person reads about the game (a
// group of files, an event's kind, a property) is a string the core gave.

import type { LookingAt } from "./bridge";

/** An answer to one of the studio's questions. Unanswered is not a failure and not an empty result. */
export type Answer<T> =
  | { status: "ok"; value: T }
  | { status: "unanswered"; reason: string }
  | { status: "failed"; error: Failure };

export interface Failure {
  kind: FailureKind;
  /** One clear line for people. */
  message: string;
  /** What the person can do about it, when the studio knows. */
  hint: string | null;
}

export type FailureKind =
  | "engine_missing"
  | "unknown_layout"
  | "bad_answer"
  | "not_a_project"
  | "io"
  | "bad_request"
  | "refused";

export interface WayInfo {
  id: string;
  name: string;
}

export interface EngineInfo {
  way: WayInfo;
  version: string;
  /** Where it comes from, in words. Never a path. */
  source: string;
}

export interface Studio {
  name: string;
  version: string;
  ways: WayStatus[];
}

/** The studio as built: its version and the commit it was built from (the shell's `about`). */
export interface About {
  version: string;
  /** Short. Null when the build did not know it. */
  commit: string | null;
}

/** A page of the studio's own that the shell opens in the person's browser. Never an address. */
export type StudioPage = "guide" | "quick_start" | "releases";

export interface WayStatus {
  way: WayInfo;
  engine: Answer<EngineInfo>;
}

export interface Project {
  name: string;
  /** The folder's last path component. */
  folder: string;
  way: WayInfo;
  engine_wanted: string | null;
  engine: Answer<EngineInfo>;
  /** Ids of the areas this project can fill. See shell/areas.ts. */
  areas: string[];
}

export interface KnownProject {
  name: string;
  /** The folder, shortened for people. */
  place: string;
  /** Opaque. Hand it back to open the project. */
  key: string;
  way: WayInfo | null;
  engine_wanted: string | null;
  /** False when the folder is gone or no longer a project. */
  present: boolean;
  /** In words, when the project asks for another engine version than the one installed. Absent when not. */
  engine_mismatch?: string | null;
}

export type Severity = "error" | "warning" | "note";

/** One problem, as the engine reported it. Nothing is reworded. */
export interface Diagnostic {
  code: string;
  severity: Severity;
  message: string;
  /** Relative to the project folder. */
  file: string | null;
  /** From 1. */
  line: number | null;
  /** From 1. */
  column: number | null;
  hint: string | null;
  notes: string[];
}

export interface Group {
  label: string;
  items: string[];
}

export interface Problems {
  ok: boolean;
  errors: number;
  warnings: number;
  diagnostics: Diagnostic[];
  contents: Group[];
  took_ms: number;
}

export interface Explanation {
  topic: string;
  title: string | null;
  text: string;
}

export interface ImageRef {
  /** "snapshot": a picture as one of the studio's snapshots keeps it; `path` is the snapshot's id, then the path. */
  store: "project" | "cache" | "snapshot";
  path: string;
}

export interface Playtests {
  ok: boolean;
  passed: number;
  failed: number;
  playtests: Playtest[];
  /** Problems that belong to no single playtest. */
  diagnostics: Diagnostic[];
  took_ms: number;
}

export interface Playtest {
  name: string;
  path: string;
  ok: boolean;
  /** False when the playtest could not be loaded, so it did not run; the reason is among the answer's diagnostics. */
  loaded: boolean;
  scene: string | null;
  /** 0 when the playtest did not load. */
  frames: number;
  seed: number | null;
  /** The state the run ended in. Two runs are the same when these are equal. Null when it did not load. */
  state_hash: string | null;
  /** 0 when the playtest did not load. */
  expects: number;
  pictures: PictureCheck[];
  diagnostics: Diagnostic[];
}

export type PictureStatus = "match" | "mismatch" | "missing" | "other";

export interface PictureCheck {
  frame: number;
  status: PictureStatus;
  /** The engine's own word, shown when status is "other". */
  status_word: string;
  reference: ImageRef;
  /** What the game draws now. Present when it differs from the reference. */
  actual: ImageRef | null;
  difference: ImageRef | null;
  diff_pixels: number;
  total_pixels: number;
  allowed_diff_pixels: number;
  image_hash: string | null;
}

/** A moment of a run: which scene, driven by which playtest's input, at which frame. */
export interface Moment {
  playtest: string | null;
  scene: string | null;
  frame: number | null;
}

export interface World {
  frame: number;
  state_hash: string;
  scene: string | null;
  playtest: string | null;
  entities: Entity[];
  /** Oldest first, each with its reason. */
  events: WorldEvent[];
  event_counts: Record<string, number>;
  /** Everything else the engine says about this moment. Show it as a tree; assume nothing about its shape. */
  more: Record<string, unknown>;
  took_ms: number;
}

/** One thing in the world. Show `properties` as given: a position is not a cell. */
export interface Entity {
  id: string;
  name: string | null;
  kind: string | null;
  enabled: boolean;
  /** One line that says where it is, in the engine's terms. */
  place: string | null;
  properties: Record<string, unknown>;
}

export interface WorldEvent {
  frame: number;
  kind: string;
  /** The entity it is about, in the engine's own words. */
  entity_label: string | null;
  /** The same entity by Entity.id, when it is among this answer's entities. */
  entity: string | null;
  message: string;
  details: Record<string, unknown>;
}

export interface Picture {
  image: ImageRef;
  width: number;
  height: number;
  frame: number;
  state_hash: string | null;
  image_hash: string | null;
  regions: Region[];
  issues: Diagnostic[];
  took_ms: number;
}

export interface Region {
  /** Entity.id of the entity drawn here. */
  entity: string;
  label: string | null;
  /** Left, top, width, height in pixels of the picture. */
  rect: [number, number, number, number];
  visible: number | null;
  offscreen: boolean;
  clipped: boolean;
  covered_by: string[];
}

export interface LiveRequest {
  playtest: string | null;
  pause_at: number | null;
}

export interface LiveView {
  /** A local address to show in a frame. The screens build no address of their own. */
  url: string;
}

export interface FileText {
  path: string;
  text: string;
}

/** Sent when the project's files changed and were checked again. */
export interface ProjectChanged {
  files: string[];
  problems: Answer<Problems>;
  took_ms: number;
}

// Changes: what changed since the producer last accepted the project (record 0008).

/** A request to an agent, as the studio records it beside its snapshots. */
export interface Request {
  id: string;
  /** The words the producer asked, as they were sent. */
  words: string;
  /** Milliseconds since 1970-01-01 UTC. */
  at_ms: number;
  /** True when the studio itself made the change on the producer's click (a move to a newer engine).
   *  Absent when false. */
  by_studio?: boolean;
}

export type SnapshotKind = "first_open" | "accepted" | "accepted_in_part" | "request_started" | "request_ended";

/** One of the studio's snapshots, without its files. */
export interface SnapshotInfo {
  /** Growing: a later snapshot has a larger number. */
  id: string;
  kind: SnapshotKind;
  at_ms: number;
  /** The request that was running once it was taken. */
  request: Request | null;
  engine: string | null;
  files: number;
  /** The bytes it added to the studio's store. */
  added_bytes: number;
  took_ms: number;
}

/** The answer to "what changed since I last accepted?". */
export interface Changes {
  accepted: SnapshotInfo;
  /** Oldest first. Empty when nothing changed. */
  groups: ChangeGroup[];
  /** Files the studio does not keep or compare, each with why. */
  not_kept: FileNote[];
  took_ms: number;
}

/** The files that changed during one request, or while no request ran. */
export interface ChangeGroup {
  /** Opaque. */
  id: string;
  /** Null for changes made while no request ran (by hand, or outside the studio), and when not `known`. */
  request: Request | null;
  /** False when the studio let go of the snapshots that would say during which request these files changed. */
  known: boolean;
  /** True while the request still runs. */
  running: boolean;
  /** Null when older than every snapshot kept. */
  from_ms: number | null;
  /** Null: until now. */
  to_ms: number | null;
  /** The playtests when it began, as recorded then. */
  before: Answer<Playtests> | null;
  /** The playtests when it ended, as recorded then. Null when it runs to now: the latest run is the evidence. */
  after: Answer<Playtests> | null;
  files: FileChange[];
}

export type ChangeKind = "added" | "removed" | "changed";

export type FileKind = "text" | "picture" | "other";

/** One file that differs from the accepted state. */
export interface FileChange {
  path: string;
  change: ChangeKind;
  kind: FileKind;
  size_before: number | null;
  size_after: number | null;
  /** Opaque. Hand it back to accept or reject the file. Null when it was removed. */
  version: string | null;
  /** Other groups that changed it since it was as accepted, oldest first, by id. */
  earlier: string[];
  /** False when the accepted version was too large to keep. */
  can_put_back: boolean;
}

/** A file, and one line in words about it. */
export interface FileNote {
  path: string;
  reason: string;
}

/** Both sides of one changed file: as accepted, and now. */
export interface FileSides {
  path: string;
  change: ChangeKind;
  sides: Sides;
}

export type Sides =
  | { kind: "text"; lines: DiffLine[] }
  | { kind: "picture"; before: ImageRef | null; after: ImageRef | null }
  | { kind: "other"; reason: string };

export type LineChange = "same" | "added" | "removed";

export interface DiffLine {
  change: LineChange;
  /** From 1. Null for an added line. */
  before: number | null;
  /** From 1. Null for a removed line. */
  after: number | null;
  text: string;
}

/** A file the producer accepts or rejects: its path, and the version they saw. */
export interface Pick {
  path: string;
  version: string | null;
}

/** What accepting or rejecting did. */
export interface Outcome {
  /** After accepting: the new accepted state. */
  snapshot: SnapshotInfo | null;
  /** The files accepted, or put back as they were accepted. */
  done: string[];
  /** After rejecting: the files added since, removed. */
  removed: string[];
  /** The files left as they are, each with why. */
  left: FileNote[];
  took_ms: number;
}

// Agents (0.2): an agent the studio starts by its command line, and the conversation with it.

/** An agent the studio can start, with where it stands. */
export interface AgentInfo {
  /** "claude-code", "codex". */
  id: string;
  name: string;
  state: AgentState;
  /** The version its command reports, when installed in a version the studio knows. */
  version: string | null;
  /** How it is signed in, in the agent's own word ("claude.ai"), when it said. */
  signed_in_with: string | null;
  /** Where its maker says how to install it and sign in. */
  install_page: string;
}

/** Where an agent, or a conversation with it, stands. Shown with a word as well as a colour. */
export type AgentState =
  | { state: "not_installed" }
  | { state: "not_signed_in" }
  | { state: "ready" }
  | { state: "working" }
  | { state: "waiting_for_producer" }
  | { state: "stopped" }
  | { state: "failed"; reason: string };

/** The conversation with an agent the studio started, in this project. */
export interface Conversation {
  agent: string;
  agent_name: string;
  version: string;
  state: AgentState;
  /** Oldest first. */
  requests: AgentRequest[];
  /** It stopped, and can be taken up again where it was. */
  resumable: boolean;
  /** What the agent last reported about costs and limits, in its own names. Nothing else. */
  reported: Reported[];
  /** What the studio noticed outside any request. */
  notes: string[];
}

export interface AgentRequest {
  /** Unique in the project: the changes package groups what changed by it. */
  id: string;
  /** What the producer asked, as they wrote it. */
  words: string;
  /** What the producer was looking at when they asked: the bridge's own record of it. */
  looking_at: LookingAt | null;
  turns: Turn[];
  /** Null while the agent works on it. */
  outcome: RequestOutcome | null;
}

export type RequestOutcome =
  | { outcome: "done" }
  | { outcome: "failed"; reason: string }
  | { outcome: "stopped" };

/** One thing the agent said or did for a request. */
export type Turn =
  | { kind: "said"; text: string }
  | { kind: "ran"; id: string; action: AgentAction; input: unknown; came_back: CameBack | null }
  | { kind: "changed"; files: string[] }
  | { kind: "asked"; ask: PermissionAsk }
  | { kind: "note"; text: string };

/** What an agent did or asks to do. `subject` is exactly what the agent gave. */
export interface AgentAction {
  /** The agent's own name for the tool. */
  tool: string;
  /** To follow "asks to": "run the command". */
  ask: string;
  /** To follow the agent's name: "ran the command". */
  did: string;
  subject: string | null;
  /** The subject is a file outside the project folder. */
  outside_project: boolean;
}

export interface CameBack {
  ok: boolean;
  text: string;
  /** What it means in one line, when the studio knows ("1 of 7 playtests failed."). */
  summary: string | null;
}

/** A request for the producer's permission. Nothing is allowed until the producer answers. */
export interface PermissionAsk {
  id: string;
  action: AgentAction;
  /** Why, in the agent's own words. */
  reason: string | null;
  /** Everything the agent gave for it, unchanged. */
  input: unknown;
  /** Null while it waits. */
  answer: "allowed" | "denied" | "withdrawn" | null;
}

export interface Reported {
  name: string;
  value: string;
}

// Reports to the engine, workarounds and moving to a newer engine (record 0009). The types are in
// crates/studio_core/src/{reports,workarounds,newer,engine_page}.rs.

export type ReportKind = "bug" | "limit" | "feature";

export type LeakKind = "path" | "user_name" | "game_name" | "game_file" | "secret" | "address";

/** Something found in a report that must never leave the machine. Each one stops it. */
export interface Leak {
  kind: LeakKind;
  /** The line of the report's text, from 1. */
  line: number;
  what: string;
  /** The part of the line; a key shows only its first characters. */
  shown: string;
}

export type ReportEntryState = "opened" | "filed" | "declined";

/** What this installation did with a fault. */
export interface ReportEntry {
  fingerprint: string;
  title: string;
  state: ReportEntryState;
  /** The day, `2026-12-01`. */
  on: string;
  /** The issue's address, once known. */
  issue: string;
  project: string;
}

/** A report waiting for the producer: the exact text, and everything that stops it. */
export interface ReportDraft {
  id: string;
  kind: ReportKind;
  title: string;
  fingerprint: string;
  codes: string[];
  command: string;
  /** The exact text, as it will be sent. */
  body: string;
  characters: number;
  limit: number;
  /** Where it goes, in words. */
  channel: string;
  /** False when the text is too long for the page's address and goes by the clipboard. */
  fits_in_address: boolean;
  signed: boolean;
  /** Who wrote which part, when not only the producer. */
  parts?: Part[];
  leaks: Leak[];
  /** Every rule that stops it now. Empty when it can be sent. */
  stops: string[];
  before: ReportEntry | null;
}

export interface Sent {
  how: "opened_in_browser" | "filed";
  issue: string | null;
  /** True when the producer pastes the text into the page. */
  paste: boolean;
  said: string;
}

export interface ReleaseNotes {
  version: string;
  fixes: number[];
  adds: string[];
  changes_state_hashes: boolean;
  migrations: string[];
  page: string | null;
}

export interface ReleaseCheck {
  state: "off" | "not_checked" | "checked" | "failed";
  words: string;
  /** Seconds since 1970, UTC. */
  checked_at: number | null;
  latest: ReleaseNotes | null;
}

export interface Workaround {
  id: string;
  /** The issue's address; empty when there is none. */
  issue: string;
  fingerprint: string;
  what: string;
  files: string[];
  /** The playtest (or, in the studio, the test) that proves it. */
  proof: string;
  fixed_in: string;
  /** What the producer needed. */
  need: string;
  /** What the engine cannot do. */
  limit: string;
  /** Who recorded it, as it named itself: an agent through the bridge. Empty when not said. */
  by?: string;
}

/** One part of a text and who wrote it. */
export interface Part {
  who: string;
  what: string;
}

/** A request the studio prepared for the agent. The producer sends it or not; the studio never does alone. */
export interface AgentOffer {
  why: string;
  /** The exact words the agent will be sent. */
  words: string;
  parts: Part[];
}

export interface SmallProject {
  /** Relative to the project. */
  folder: string;
  made: boolean;
  /** While it is not made: the request that asks the agent to make it. */
  request: AgentOffer | null;
}

export interface WorkaroundPlace {
  file: string;
  begin: number;
  end: number;
  lines: string;
}

export interface WorkaroundRow {
  workaround: Workaround;
  issue_number: number | null;
  places: WorkaroundPlace[];
  /** Why its lines cannot be found, when they cannot. */
  problem: string | null;
  report: ReportEntry | null;
  fixed_by: string | null;
  /** For a limit with no report yet: its small project, and the request for it. */
  small_project: SmallProject | null;
  /** The report waiting for the producer that was written from it. */
  draft: string | null;
  /** Its lines are gone and it has a proof: the producer may close it. */
  closable: boolean;
}

export interface NewerEngine {
  notes: ReleaseNotes;
  /** Ids of this project's workarounds the release fixes. */
  fixes_here: string[];
  /** The question to the producer, in words. */
  prompt: string;
}

/** What the Engine screen shows for the open project. */
export interface EnginePage {
  engine: Answer<EngineInfo>;
  engine_wanted: string | null;
  /** In words, when the project's files ask for another version than the engine here. */
  mismatch: string | null;
  channel: string | null;
  releases: ReleaseCheck;
  /** Whether the person allows asking a source of releases that is not on this machine. Off until they turn it on. */
  releases_over_network: boolean;
  newer: NewerEngine | null;
  workarounds: WorkaroundRow[];
  /** After a move that kept workarounds the release fixes: one request for the agent. */
  replace_offer: AgentOffer | null;
  in_studio: Workaround[];
  waiting: ReportDraft[];
  reports: ReportEntry[];
  engine_states: string;
}

export interface MoveStep {
  number: number;
  title: string;
  state: "done" | "failed" | "not_reached";
  said: string;
}

export interface MoveRun {
  ok: boolean;
  state_hash: string | null;
}

export interface MovePlaytest {
  name: string;
  path: string;
  before: MoveRun | null;
  after: MoveRun | null;
}

export interface MoveOutcome {
  ok: boolean;
  from: string;
  to: string;
  steps: MoveStep[];
  failed_at: number | null;
  restored: boolean;
  playtests: MovePlaytest[];
  removed: string[];
  kept: { id: string; why: string }[];
  regression: boolean;
  said: string;
}
