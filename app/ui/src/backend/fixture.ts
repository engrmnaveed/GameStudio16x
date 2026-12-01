// A backend that answers from the recorded answers in fixtures/ipc/.
//
// It lets every screen be built, run in a plain browser and tested without an
// engine and without the desktop shell. The answers were recorded from a real
// engine in three situations (fixtures/README.md):
//
//   clean    the project as it is: no problems, 7 of 7 playtests pass
//   mistake  a wrong name in a scene: three problems with the engine's hint, and
//            5 of 7 playtests fail because they cannot load
//   repaint  a prefab repainted: 4 of 7 playtests fail, with picture differences
//
// In a browser, `?situation=mistake` starts in a situation, and
// `window.gsFixture.change("mistake")` moves to one as if a file had changed.
// The agent has situations of its own (fixtureAgent.ts): `?agent=waiting`.

import type { Backend, LoadedImage } from "./backend";
import { fixtureAgent } from "./fixtureAgent";
import type { AgentSituation, FixtureAgent } from "./fixtureAgent";
import type { BridgeCall, LookingAt } from "./bridge";
import type {
  Answer,
  EngineInfo,
  Explanation,
  FileText,
  ImageRef,
  KnownProject,
  LiveRequest,
  LiveView,
  Moment,
  Picture,
  Playtests,
  Problems,
  Project,
  ProjectChanged,
  Studio,
  World,
} from "./types";

export type Situation = "clean" | "mistake" | "repaint";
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

function recordedImage(ref: ImageRef): string | null {
  const wanted = `/images/${ref.store}/${ref.path}`;
  const key = Object.keys(images).find((path) => path.endsWith(wanted));
  return key ? (images[key] ?? null) : null;
}

export interface FixtureOptions {
  situation?: Situation;
  /** How long an answer takes, in milliseconds. 0 in tests. */
  delay?: number;
  /** The address of a running game for Live view. Without it, Live view is unanswered. */
  liveUrl?: string;
  /** Where the agent stands. Default: `ready`, with no conversation yet. */
  agent?: AgentSituation;
}

export interface FixtureBackend extends Backend, FixtureAgent {
  /** Move to a situation as if the project's files had changed. */
  change(situation: Situation): void;
  situation(): Situation;
  /** What the screens last said the producer is looking at. */
  looked(): LookingAt | null;
  /** A call reaches the bridge, as if an agent in its own app made one. */
  callBridge(call: BridgeCall): void;
}

export function fixtureBackend(options: FixtureOptions = {}): FixtureBackend {
  let situation: Situation = options.situation ?? "clean";
  let open = false;
  let looked: LookingAt | null = null;
  const calls: BridgeCall[] = [];
  const callListeners = new Set<(call: BridgeCall) => void>();
  const listeners = new Set<(change: ProjectChanged) => void>();
  const delay = options.delay ?? 60;

  const later = <T>(value: T): Promise<T> =>
    delay > 0 ? new Promise((resolve) => setTimeout(() => resolve(value), delay)) : Promise.resolve(value);

  const agent = fixtureAgent(options.agent ?? "ready", recorded, later);

  const problemsNow = (): Answer<Problems> =>
    recorded<Answer<Problems>>(situation === "mistake" ? "problems.mistake" : "problems.clean");

  const notOpen = <T>(): Answer<T> => ({
    status: "failed",
    error: { kind: "bad_request", message: "No project is open.", hint: null },
  });

  return {
    ...agent,

    situation: () => situation,
    looked: () => looked,

    change(next) {
      situation = next;
      const problems = problemsNow();
      const files = next === "repaint" ? ["prefabs/house.toml"] : ["scenes/valley.toml"];
      for (const listener of listeners) listener({ files, problems, took_ms: 41 });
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
      const name = { clean: "playtests.pass", mistake: "playtests.mistake", repaint: "playtests.fail" }[situation];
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

    world(_moment: Moment) {
      return later(open ? recorded<Answer<World>>("world.hamlet") : notOpen<World>());
    },

    picture(_moment: Moment) {
      return later(open ? recorded<Answer<Picture>>("picture.hamlet") : notOpen<Picture>());
    },

    image(ref) {
      const url = recordedImage(ref);
      return later<LoadedImage | null>(url ? { url, release() {} } : null);
    },

    live(ask: LiveRequest) {
      if (!options.liveUrl) {
        return later<Answer<LiveView>>({
          status: "unanswered",
          reason: "The recorded answers have no running game. Set VITE_LIVE_URL to the address of one.",
        });
      }
      const url = new URL(options.liveUrl);
      if (ask.playtest) url.searchParams.set("replay", ask.playtest);
      return later<Answer<LiveView>>({ status: "ok", value: { url: url.toString() } });
    },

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
}
