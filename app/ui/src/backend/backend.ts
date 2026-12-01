// What the screens ask of the core. One implementation talks to the desktop
// shell; another answers from the recorded answers in fixtures/ipc/, so every
// screen can be built, run in a plain browser and tested without an engine.
//
// The screens never start a program, build an address or read a file
// themselves. They call this and show what comes back.

import type {
  About,
  AgentInfo,
  Answer,
  Changes,
  Conversation,
  EngineInfo,
  EnginePage,
  Explanation,
  FileSides,
  FileText,
  ImageRef,
  KnownProject,
  LiveRequest,
  LiveView,
  Moment,
  MoveOutcome,
  Outcome,
  Pick,
  Picture,
  Playtests,
  Problems,
  Project,
  ProjectChanged,
  ReportDraft,
  Sent,
  Studio,
  StudioPage,
  World,
} from "./types";
import type { BridgeCall, LookingAt } from "./bridge";

export interface Backend {
  /** What the studio is, and the engine found for each way to build. */
  studio(): Promise<Studio>;

  /** The studio as built: its version, and the commit it was built from. */
  about(): Promise<About>;

  /** The third-party notices the app carries, as text; unanswered when this build has none. */
  notices(): Promise<Answer<string>>;

  /** Open a page of the studio's own in the person's browser. */
  openPage(page: StudioPage): Promise<Answer<null>>;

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

  /** Tell the core what the producer is looking at, for an agent that asks the bridge. */
  lookingAt(look: LookingAt): Promise<void>;

  /** The tool calls agents made through the bridge since the project opened, oldest first. */
  bridgeCalls(): Promise<Answer<BridgeCall[]>>;

  /** Called each time an agent calls a tool through the bridge. Returns how to stop listening. */
  onBridgeCall(listener: (call: BridgeCall) => void): () => void;

  /** What changed since the producer last accepted, grouped by the request during which it changed. */
  changes(): Promise<Answer<Changes>>;

  /** One changed file, as accepted and now. */
  fileSides(path: string): Promise<Answer<FileSides>>;

  /** Accept these files as they are now. */
  accept(picks: Pick[]): Promise<Answer<Outcome>>;

  /** Put these files back as they were accepted. Only ever on the producer's click. */
  reject(picks: Pick[]): Promise<Answer<Outcome>>;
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

  /** Write the report of a limit an agent recorded, once its small project is made. */
  draftFromLimit(id: string): Promise<Answer<ReportDraft>>;

  /** Close a workaround whose lines are gone: the studio runs the check and its proof first. */
  closeWorkaround(id: string): Promise<Answer<string>>;

  /** Turn asking for the engine's releases over the network on or off, on the person's click. */
  setReleasesOverNetwork(on: boolean): Promise<Answer<null>>;

  // The agent of the open project (0.2).

  /** Each agent the studio knows and where it stands, asked of its own command. */
  agents(): Promise<AgentInfo[]>;

  /** Ask the person for an agent's program, kept in Settings; each agent then. Null when they cancel. */
  chooseAgent(agentId: string): Promise<AgentInfo[] | null>;

  /** The conversation in the open project, or null when no agent was started there. */
  conversation(): Promise<Conversation | null>;

  /** Called each time the conversation changes, with all of it. Returns how to stop listening. */
  onConversation(listener: (conversation: Conversation) => void): () => void;

  /** Start an agent in the project, with the bridge, for a new conversation. */
  startAgent(agentId: string): Promise<Answer<Conversation>>;

  /** Send the producer's next request, with what they are looking at. */
  sendRequest(words: string, lookingAt: LookingAt | null): Promise<Answer<Conversation>>;

  /** The producer's answer to one request for permission. Only a click of the producer calls this. */
  answerPermission(askId: string, allow: boolean): Promise<Answer<Conversation>>;

  stopAgent(): Promise<Answer<Conversation>>;

  resumeAgent(): Promise<Answer<Conversation>>;
}

export interface LoadedImage {
  url: string;
  release(): void;
}
