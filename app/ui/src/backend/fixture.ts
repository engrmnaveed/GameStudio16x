// A backend that answers from the recorded answers in fixtures/ipc/.
//
// It lets every screen be built, run in a plain browser and tested without an
// engine and without the desktop shell. The answers were recorded from a real
// engine in four situations (fixtures/README.md):
//
//   clean    the project as it is: no problems, 7 of 7 playtests pass
//   mistake  a wrong name in a scene: three problems with the engine's hint, and
//            5 of 7 playtests fail because they cannot load
//   repaint  a prefab repainted: 4 of 7 playtests fail, with picture differences
//   review   a request to an agent changed three files, then a note was added by
//            hand: two groups of changes to accept or reject
//
// In every situation the Engine screen answers from the engine situation: a
// workaround, a newer release that fixes it, and a report waiting for the
// producer. A move answers `move.ok` (or `move.failed`, by the option `move`).
//
// In a browser, `?situation=mistake` starts in a situation, and
// `window.gsFixture.change("mistake")` moves to one as if a file had changed.
// The agent has situations of its own (fixtureAgent.ts): `?agent=waiting`.
//
// The world and its picture are recorded at one moment, the last frame of one
// playtest. Any other moment is unanswered: showing the recorded one under
// another playtest's name would say something false about it.
//
// Accepting and rejecting put nothing on disk: the files picked leave the list,
// and once a reject leaves none, the project is clean again, as the watcher
// would then tell.

import type { Backend, LoadedImage } from "./backend";
import { fixtureAgent } from "./fixtureAgent";
import type { AgentSituation, FixtureAgent } from "./fixtureAgent";
import type { BridgeCall, LookingAt } from "./bridge";
import type {
  Answer,
  ChangeGroup,
  Changes,
  EngineInfo,
  EnginePage,
  Explanation,
  FileNote,
  FileSides,
  FileText,
  ImageRef,
  KnownProject,
  LiveRequest,
  LiveView,
  Moment,
  Outcome,
  Pick,
  MoveOutcome,
  Picture,
  Playtests,
  Problems,
  Project,
  ProjectChanged,
  SnapshotInfo,
  ReportDraft,
  Sent,
  Studio,
  StudioPage,
  World,
} from "./types";

export type Situation = "clean" | "mistake" | "repaint" | "review";
export type { AgentSituation } from "./fixtureAgent";

const answers = import.meta.glob<unknown>("@fixtures/*.json", { eager: true, import: "default" });
const images = import.meta.glob<string>("@fixtures/images/**/*.png", {
  eager: true,
  query: "?url",
  import: "default",
});

/** The recorded answer in fixtures/ipc/<name>.json. */
export function recorded<T>(name: string): T {
  const key = Object.keys(answers).find((path) => path.endsWith(`/${name}.json`));
  if (!key) throw new Error(`no recorded answer named ${name}`);
  return structuredClone(answers[key]) as T;
}

/** Every recorded answer's name. */
export function recordedNames(): string[] {
  return Object.keys(answers).map((path) => path.slice(path.lastIndexOf("/") + 1, -".json".length));
}

/**
 * A recorded picture. A picture is recorded once: a situation's own picture of the project
 * under images/<situation>/project/, and a snapshot's picture only where it differs from the
 * picture of the same path in images/project/ (fixtures/README.md).
 */
function recordedImage(ref: ImageRef, situation: Situation): string | null {
  const places = [`/images/${ref.store}/${ref.path}`];
  if (ref.store === "project") places.unshift(`/images/${situation}/project/${ref.path}`);
  if (ref.store === "snapshot") places.push(`/images/project/${ref.path.slice(ref.path.indexOf("/") + 1)}`);
  for (const wanted of places) {
    const key = Object.keys(images).find((path) => path.endsWith(wanted));
    if (key) return images[key] ?? null;
  }
  return null;
}

/** A recorded file's name: `scenes/valley.toml` is `scenes-valley`. */
function stem(path: string): string {
  return path.replace(/\.[^./]+$/, "").replaceAll("/", "-");
}

/** The recorded answer about a moment, when it is the one recorded; why there is none otherwise. */
function atMoment<T>(asked: Moment, name: "world.hamlet" | "picture.hamlet"): Answer<T> {
  const world = recorded<Answer<World>>("world.hamlet");
  if (world.status === "ok") {
    const { playtest, scene, frame } = world.value;
    const held =
      asked.playtest === playtest &&
      (asked.scene === null || asked.scene === scene) &&
      (asked.frame === null || asked.frame === frame);
    if (!held) {
      return { status: "unanswered", reason: `The recorded answers hold one moment only: frame ${frame} of ${playtest}.` };
    }
  }
  return recorded<Answer<T>>(name);
}

const CHANGED_AGAIN = "It changed again since you looked; look at it again first.";

export interface FixtureOptions {
  situation?: Situation;
  /** How long an answer takes, in milliseconds. 0 in tests. */
  delay?: number;
  /** The address of a running game for Live view. Without it, Live view is unanswered. */
  liveUrl?: string;
  /** How a move to a newer engine ends. */
  move?: "ok" | "failed";
  /** Where the agent stands. Default: `ready`, with no conversation yet. */
  agent?: AgentSituation;
}

export interface FixtureBackend extends Backend, FixtureAgent {
  /** Move to a situation as if the project's files had changed: these files, or the situation's own. */
  change(situation: Situation, files?: string[]): void;
  situation(): Situation;
  /** What the screens last said the producer is looking at. */
  looked(): LookingAt | null;
  /** The studio's pages the screens asked to open, oldest first. */
  pagesOpened(): StudioPage[];
  /** A call reaches the bridge, as if an agent in its own app made one. */
  callBridge(call: BridgeCall): void;
}

export function fixtureBackend(options: FixtureOptions = {}): FixtureBackend {
  let situation: Situation = options.situation ?? "clean";
  let open = false;
  // The files accepted or rejected in this situation, and the accepted state since an accept.
  let settled = new Set<string>();
  let acceptedNow: SnapshotInfo | null = null;
  let nextSnapshot = 4;
  let looked: LookingAt | null = null;
  const opened: StudioPage[] = [];
  const calls: BridgeCall[] = [];
  const callListeners = new Set<(call: BridgeCall) => void>();
  const listeners = new Set<(change: ProjectChanged) => void>();
  const delay = options.delay ?? 60;

  const later = <T>(value: T): Promise<T> =>
    delay > 0 ? new Promise((resolve) => setTimeout(() => resolve(value), delay)) : Promise.resolve(value);

  const agent = fixtureAgent(options.agent ?? "ready", recorded, later);

  const problemsNow = (): Answer<Problems> =>
    recorded<Answer<Problems>>(situation === "mistake" ? "problems.mistake" : "problems.clean");

  const changesNow = (): Answer<Changes> => {
    const answer = recorded<Answer<Changes>>(`changes.${situation}`);
    if (answer.status !== "ok") return answer;
    const groups: ChangeGroup[] = answer.value.groups
      .map((group) => ({ ...group, files: group.files.filter((file) => !settled.has(file.path)) }))
      .filter((group) => group.files.length > 0);
    return { status: "ok", value: { ...answer.value, groups, accepted: acceptedNow ?? answer.value.accepted } };
  };

  /** Settle the files picked: those that are changes, at the version seen. */
  const settle = (picks: Pick[]): { done: string[]; added: string[]; left: FileNote[]; rest: number } => {
    const now = changesNow();
    const files = now.status === "ok" ? now.value.groups.flatMap((group) => group.files) : [];
    const done: string[] = [];
    const added: string[] = [];
    const left: FileNote[] = [];
    for (const pick of picks) {
      const file = files.find((candidate) => candidate.path === pick.path);
      if (!file) left.push({ path: pick.path, reason: "It has not changed since you accepted." });
      else if (file.version !== pick.version) left.push({ path: pick.path, reason: CHANGED_AGAIN });
      else {
        settled.add(file.path);
        (file.change === "added" ? added : done).push(file.path);
      }
    }
    return { done, added, left, rest: files.filter((file) => !settled.has(file.path)).length };
  };

  // The Engine screen's page, which a sent or declined report leaves.
  let enginePage = recorded<Answer<EnginePage>>("engine");
  const waiting = (): ReportDraft[] => (enginePage.status === "ok" ? enginePage.value.waiting : []);
  const settleReport = (id: string, state: "opened" | "declined") => {
    if (enginePage.status !== "ok") return;
    const draft = enginePage.value.waiting.find((candidate) => candidate.id === id);
    if (!draft) return;
    enginePage.value.waiting = enginePage.value.waiting.filter((candidate) => candidate.id !== id);
    enginePage.value.reports.push({ fingerprint: draft.fingerprint, title: draft.title, state, on: "2026-12-01", issue: "", project: "" });
  };

  const notOpen = <T>(): Answer<T> => ({
    status: "failed",
    error: { kind: "bad_request", message: "No project is open.", hint: null },
  });

  const backend: FixtureBackend = {
    ...agent,

    situation: () => situation,
    looked: () => looked,
    pagesOpened: () => [...opened],

    change(next, told) {
      situation = next;
      settled = new Set();
      acceptedNow = null;
      const problems = problemsNow();
      const files =
        told ??
        (next === "repaint"
          ? ["prefabs/house.toml"]
          : next === "review"
            ? ["notes.md", "prefabs/house.toml", "tests/catalog.toml", "tests/refs/hamlet.png"]
            : ["scenes/valley.toml"]);
      for (const listener of listeners) listener({ files, problems, took_ms: 41 });
    },

    about: () => later({ version: recorded<Studio>("studio").version, commit: null }),

    // The recorded answers carry no notices: the shell reads the file the app bundles.
    notices: () =>
      later<Answer<string>>({ status: "unanswered", reason: "The recorded answers hold no third-party notices." }),

    openPage(page) {
      opened.push(page);
      return later<Answer<null>>({ status: "ok", value: null });
    },

    studio: () => later(recorded<Studio>("studio")),

    knownProjects: () => later(recorded<KnownProject[]>("known-projects")),

    chooseFolder: () => later("k1"),

    chooseEngine: () => later(recorded<Studio>("studio").ways[0]?.engine ?? null) as Promise<Answer<EngineInfo> | null>,

    openProject(key) {
      const known = recorded<KnownProject[]>("known-projects").find((project) => project.key === key);
      if (known && !known.present) {
        return later<Answer<Project>>({
          status: "failed",
          error: { kind: "not_a_project", message: `The folder ${known.place} is gone.`, hint: null },
        });
      }
      open = true;
      return later(recorded<Answer<Project>>("project"));
    },

    newProject() {
      open = true;
      return later(recorded<Answer<Project>>("project"));
    },

    closeProject() {
      open = false;
      return later(undefined);
    },

    problems: () => later(open ? problemsNow() : notOpen<Problems>()),

    onProjectChanged(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },

    explain(topic) {
      const known = recordedNames().includes(`explain.${topic}`);
      return later<Answer<Explanation>>(
        known
          ? recorded<Answer<Explanation>>(`explain.${topic}`)
          : { status: "unanswered", reason: `The recorded answers have no explanation of ${topic}.` },
      );
    },

    playtests(only) {
      if (!open) return later(notOpen<Playtests>());
      const name = {
        clean: "playtests.pass",
        mistake: "playtests.mistake",
        repaint: "playtests.fail",
        review: "playtests.review",
      }[situation];
      const answer = recorded<Answer<Playtests>>(name);
      if (only && answer.status === "ok") {
        const kept = answer.value.playtests.filter((playtest) => playtest.name.includes(only));
        answer.value.playtests = kept;
        answer.value.passed = kept.filter((playtest) => playtest.ok).length;
        answer.value.failed = kept.length - answer.value.passed;
        answer.value.ok = answer.value.failed === 0;
      }
      return later(answer);
    },

    world(moment: Moment) {
      return later(open ? atMoment<World>(moment, "world.hamlet") : notOpen<World>());
    },

    picture(moment: Moment) {
      return later(open ? atMoment<Picture>(moment, "picture.hamlet") : notOpen<Picture>());
    },

    image(ref) {
      const url = recordedImage(ref, situation);
      return later<LoadedImage | null>(url ? { url, release() {} } : null);
    },

    live(ask: LiveRequest) {
      if (!options.liveUrl) {
        return later<Answer<LiveView>>({
          status: "unanswered",
          reason: "The recorded answers have no running game. Set VITE_LIVE_URL to the address of one.",
        });
      }
      // The player's own words for a replay, as the core writes them.
      const url = new URL(options.liveUrl);
      if (ask.playtest) {
        url.searchParams.set("input", ask.playtest);
        if (ask.pause_at !== null) url.searchParams.set("frames", String(ask.pause_at));
      }
      return later<Answer<LiveView>>({ status: "ok", value: { url: url.toString() } });
    },

    changes: () => later(open ? changesNow() : notOpen<Changes>()),

    fileSides(path) {
      const name = `sides.${stem(path)}`;
      const shown = changesNow();
      const listed = shown.status === "ok" && shown.value.groups.some((group) => group.files.some((file) => file.path === path));
      return later<Answer<FileSides>>(
        listed && recordedNames().includes(name)
          ? recorded<Answer<FileSides>>(name)
          : { status: "failed", error: { kind: "bad_request", message: `\`${path}\` has not changed since you accepted.`, hint: null } },
      );
    },

    accept(picks) {
      if (!open) return later(notOpen<Outcome>());
      const before = changesNow();
      const { done, added, left, rest } = settle(picks);
      const accepted = [...done, ...added];
      let snapshot: SnapshotInfo | null = null;
      if (accepted.length > 0 && before.status === "ok") {
        snapshot = {
          ...before.value.accepted,
          id: String(nextSnapshot++),
          kind: rest === 0 ? "accepted" : "accepted_in_part",
          at_ms: Date.now(),
          added_bytes: 0,
        };
        acceptedNow = snapshot;
      }
      return later<Answer<Outcome>>({ status: "ok", value: { snapshot, done: accepted, removed: [], left, took_ms: 3 } });
    },

    reject(picks) {
      if (!open) return later(notOpen<Outcome>());
      const { done, added, left, rest } = settle(picks);
      const outcome: Answer<Outcome> = { status: "ok", value: { snapshot: null, done, removed: added, left, took_ms: 7 } };
      const files = [...done, ...added];
      if (files.length > 0) {
        // The watcher tells what was put back, as it tells any change of the files.
        setTimeout(() => {
          if (rest === 0) backend.change("clean", files);
          else for (const listener of listeners) listener({ files, problems: problemsNow(), took_ms: 41 });
        }, delay);
      }
      return later(outcome);
    },

    engine: () => later(open ? structuredClone(enginePage) : notOpen<EnginePage>()),

    reportDraft(id) {
      const draft = waiting().find((candidate) => candidate.id === id);
      return later<Answer<ReportDraft>>(
        draft ? { status: "ok", value: structuredClone(draft) } : { status: "failed", error: { kind: "bad_request", message: "There is no report waiting with that id.", hint: null } },
      );
    },

    sendReport(id, shown) {
      const draft = waiting().find((candidate) => candidate.id === id);
      if (!draft || draft.body !== shown) {
        return later<Answer<Sent>>({
          status: "failed",
          error: { kind: "bad_request", message: "The text on the screen is not this report's text, so nothing was sent.", hint: null },
        });
      }
      settleReport(id, "opened");
      return later(recorded<Answer<Sent>>("report-sent"));
    },

    declineReport(id) {
      settleReport(id, "declined");
      return later<Answer<null>>({ status: "ok", value: null });
    },

    recordIssue(fingerprint, address) {
      const number = /^https:\/\/github\.com\/[^/]+\/[^/]+\/issues\/(\d+)/.exec(address.trim())?.[1];
      if (!number) {
        return later<Answer<string>>({ status: "failed", error: { kind: "bad_request", message: "That is not the address of an issue.", hint: null } });
      }
      if (enginePage.status === "ok") {
        for (const entry of enginePage.value.reports) {
          if (entry.fingerprint === fingerprint) Object.assign(entry, { state: "filed", issue: address.trim() });
        }
      }
      return later<Answer<string>>({ status: "ok", value: address.trim() });
    },

    draftFromLimit(id) {
      const row = enginePage.status === "ok" ? enginePage.value.workarounds.find((candidate) => candidate.workaround.id === id) : undefined;
      const draft = waiting().find((candidate) => candidate.id === row?.draft) ?? (row?.small_project?.made ? waiting()[0] : undefined);
      if (!draft) {
        return later<Answer<ReportDraft>>({
          status: "unanswered",
          reason: `The small project that shows ${id} is not made yet: it goes in \`.gamestudio16x/reports/${id}\`.`,
        });
      }
      return later<Answer<ReportDraft>>({ status: "ok", value: structuredClone(draft) });
    },

    setReleasesOverNetwork(on) {
      if (enginePage.status !== "ok") return later(notOpen<null>());
      enginePage.value.releases_over_network = on;
      return later<Answer<null>>({ status: "ok", value: null });
    },

    closeWorkaround(id) {
      if (enginePage.status !== "ok") return later(notOpen<string>());
      const row = enginePage.value.workarounds.find((candidate) => candidate.workaround.id === id);
      if (!row?.closable) {
        return later<Answer<string>>({
          status: "failed",
          error: { kind: "bad_request", message: `The lines of ${id} are still there: they go first, its two marks with them.`, hint: null },
        });
      }
      enginePage.value.workarounds = enginePage.value.workarounds.filter((candidate) => candidate !== row);
      return later<Answer<string>>({
        status: "ok",
        value: `Workaround ${id} is closed: its lines are gone, the check finds no error, and its proof ${row.workaround.proof} passes.`,
      });
    },

    moveEngine: () => later(recorded<Answer<MoveOutcome>>(options.move === "failed" ? "move.failed" : "move.ok")),

    readFile(path) {
      const name = `file.${path.replace(/\.[^.]+$/, "").replaceAll("/", "-")}`;
      return later<Answer<FileText>>(
        recordedNames().includes(name)
          ? recorded<Answer<FileText>>(name)
          : { status: "failed", error: { kind: "io", message: `The recorded answers have no file ${path}.`, hint: null } },
      );
    },

    lookingAt(look) {
      looked = look;
      return later(undefined);
    },

    // The recorded answers hold no agent: no call arrives unless a test makes one with `callBridge`.
    bridgeCalls: () =>
      later<Answer<BridgeCall[]>>(open ? { status: "ok", value: structuredClone(calls) } : notOpen<BridgeCall[]>()),

    onBridgeCall(listener) {
      callListeners.add(listener);
      return () => callListeners.delete(listener);
    },

    callBridge(call) {
      calls.push(call);
      for (const listener of callListeners) listener(structuredClone(call));
    },
  };
  return backend;
}
