// What the screens ask of the core. One implementation talks to the desktop
// shell; another answers from the recorded answers in fixtures/ipc/, so every
// screen can be built, run in a plain browser and tested without an engine.
//
// The screens never start a program, build an address or read a file
// themselves. They call this and show what comes back.

import type {
  Answer,
  EngineInfo,
  EnginePage,
  Explanation,
  FileText,
  ImageRef,
  KnownProject,
  LiveRequest,
  LiveView,
  Moment,
  MoveOutcome,
  Picture,
  Playtests,
  Problems,
  Project,
  ProjectChanged,
  ReportDraft,
  Sent,
  Studio,
  World,
} from "./types";

export interface Backend {
  /** What the studio is, and the engine found for each way to build. */
  studio(): Promise<Studio>;

  /** The projects opened before, most recent first. */
  knownProjects(): Promise<KnownProject[]>;

  /** Ask the person for a folder. Null when they cancel. The key is opaque. */
  chooseFolder(): Promise<string | null>;

  /** Ask the person for the engine's program of a way to build, and keep it. Null when they cancel. */
  chooseEngine(wayId: string): Promise<Answer<EngineInfo> | null>;

  /** Open the project behind a key from `knownProjects` or `chooseFolder`. */
  openProject(key: string): Promise<Answer<Project>>;

  /** Start a new project in a new folder `name` inside the chosen folder, and open it. */
  newProject(parentKey: string, name: string): Promise<Answer<Project>>;

  /** Close the open project: its live view stops, its files are no longer watched. */
  closeProject(): Promise<void>;

  // Everything below is about the open project.

  problems(): Promise<Answer<Problems>>;

  /** Called each time the project's files changed and were checked again. Returns how to stop listening. */
  onProjectChanged(listener: (change: ProjectChanged) => void): () => void;

  explain(topic: string): Promise<Answer<Explanation>>;

  /** Run the playtests: all of them, or those whose name contains `only`. */
  playtests(only?: string): Promise<Answer<Playtests>>;

  world(moment: Moment): Promise<Answer<World>>;

  picture(moment: Moment): Promise<Answer<Picture>>;

  /** An address the page can show for a picture, or null when it cannot be had. Call `release` when done. */
  image(ref: ImageRef): Promise<LoadedImage | null>;

  live(ask: LiveRequest): Promise<Answer<LiveView>>;

  /** The text of a project file, to read. */
  readFile(path: string): Promise<Answer<FileText>>;

  // The Engine screen: reports to the engine, workarounds, a newer engine (record 0009).

  /** The engine of the open project, a newer one, the workarounds and the reports. */
  engine(): Promise<Answer<EnginePage>>;

  /** A report waiting for the producer, with the rules judged now. */
  reportDraft(id: string): Promise<Answer<ReportDraft>>;

  /** Send a report on the producer's Send. `shown` is the exact text the screen showed. */
  sendReport(id: string, shown: string): Promise<Answer<Sent>>;

  /** The producer declined a report: the workaround stays, and the studio does not ask again. */
  declineReport(id: string): Promise<Answer<null>>;

  /** The issue a report the producer opened became, by its address. */
  recordIssue(fingerprint: string, address: string): Promise<Answer<string>>;

  /** Move the project to the newer engine: the producer chooses its program. Null when they cancel. */
  moveEngine(): Promise<Answer<MoveOutcome> | null>;
}

export interface LoadedImage {
  url: string;
  release(): void;
}
