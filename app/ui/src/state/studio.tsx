// What the window knows right now, and the few things a screen can ask for.
//
// Nothing here is a fact about the game that is not in its files: it is the
// latest answers of the core, kept so that every screen shows the same ones.
// Problems arrive by themselves when a file changes, and the playtests run
// again after each change, so "7 playtests pass" is true of the files as they are.

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";

import type {
  Answer,
  Backend,
  Conversation,
  Changes,
  Diagnostic,
  KnownProject,
  LiveRequest,
  Moment,
  Playtests,
  Problems,
  Project,
  ProjectChanged,
  Studio,
} from "../backend";
import type { AreaId } from "../shell/areas";
import { lookingAt } from "./looking";

/** What a screen should show when it is opened from somewhere else. */
export interface Targets {
  /** The problem to select, by its place in the list. */
  problems?: { index: number };
  /** The playtest to select, by name. */
  playtests?: { name: string };
  /** The moment to show, and the entity to select in it. */
  world?: { moment: Moment; entity?: string };
  /** What Live view should play. */
  live?: { ask: LiveRequest };
  /** Agent was opened to ask about what was in view: the request box takes the focus. A new
   *  number each time, so that each ask is acted on once. */
  agent?: { ask: number };
  /** The changes to bring into view: those of one request, or one file, opened. */
  changes?: { request?: string; file?: string };
}

export interface StudioState {
  backend: Backend;
  studio: Studio | null;
  known: KnownProject[] | null;

  /** The open project, or null on Home. */
  project: Project | null;
  /** True while a project is being opened. */
  opening: boolean;
  /** Why the last attempt to open a project did not give one. */
  openAnswer: Answer<Project> | null;

  /** The project's problems as of its last change. Null until first known. */
  problems: Answer<Problems> | null;
  /** The last change of the project's files, if any since it was opened. */
  lastChange: ProjectChanged | null;

  /** The last run of the playtests. Null until the first run ends. */
  playtests: Answer<Playtests> | null;
  playtestsRunning: boolean;
  /** True from a change of the files until a run of the playtests on those files has ended:
   *  the result on screen is about older files. */
  playtestsStale: boolean;
  /** Grows whenever pictures on disk may have changed under the same names: after a run of
   *  the playtests and after a change of the files. A shown picture is asked for again. */
  picturesEpoch: number;

  /** What changed since the producer last accepted, as of the last change of the files. Null until first known. */
  changes: Answer<Changes> | null;

  area: AreaId;
  targets: Targets;
  /** The last area in view other than Agent: what the producer points at when they write to the agent. */
  lastSeen: AreaId;

  /** The conversation with the agent started in this project, as of its last change. */
  conversation: Conversation | null;
  /** The problem selected in Problems, while it shows one. */
  selectedProblem: Diagnostic | null;

  open(key: string): Promise<void>;
  /** Ask for a folder and open the project in it. */
  openFolder(): Promise<void>;
  /** Ask where, then start a new project called `name` there and open it. */
  createProject(name: string): Promise<void>;
  /** Ask for the engine's program of a way to build. */
  chooseEngine(wayId: string): Promise<void>;
  close(): Promise<void>;
  refreshHome(): Promise<void>;
  /** Run every playtest again. */
  runPlaytests(): Promise<void>;
  /** Ask what changed again: after an accept or a reject, or when a request starts or ends. */
  refreshChanges(): Promise<void>;
  /** Show an area, optionally at a target. */
  go<A extends AreaId>(area: A, target?: A extends keyof Targets ? Targets[A] : never): void;
  /** Problems says which problem it shows selected. */
  selectProblem(problem: Diagnostic | null): void;
  /** Open Agent to ask about what is in view now: it stays what the request points at. */
  askAgent(): void;
  /** True when the open project has this area. */
  can(area: AreaId): boolean;
}

const StudioContext = createContext<StudioState | null>(null);

export function useStudio(): StudioState {
  const state = useContext(StudioContext);
  if (!state) throw new Error("useStudio is used outside StudioProvider");
  return state;
}

export function StudioProvider({ backend, children }: { backend: Backend; children: ReactNode }) {
  const [studio, setStudio] = useState<Studio | null>(null);
  const [known, setKnown] = useState<KnownProject[] | null>(null);
  const [project, setProject] = useState<Project | null>(null);
  const [opening, setOpening] = useState(false);
  const [openAnswer, setOpenAnswer] = useState<Answer<Project> | null>(null);
  const [problems, setProblems] = useState<Answer<Problems> | null>(null);
  const [lastChange, setLastChange] = useState<ProjectChanged | null>(null);
  const [playtests, setPlaytests] = useState<Answer<Playtests> | null>(null);
  const [playtestsRunning, setPlaytestsRunning] = useState(false);
  const [playtestsStale, setPlaytestsStale] = useState(false);
  const [picturesEpoch, setPicturesEpoch] = useState(0);
  const [changes, setChanges] = useState<Answer<Changes> | null>(null);
  const [area, setArea] = useState<AreaId>("live");
  const [targets, setTargets] = useState<Targets>({});
  const [lastSeen, setLastSeen] = useState<AreaId>("live");
  const [conversation, setConversation] = useState<Conversation | null>(null);
  const [selectedProblem, selectProblem] = useState<Diagnostic | null>(null);

  // One run of the playtests at a time. A change during a run asks for one more.
  const run = useRef({ running: false, again: false, project: 0 });
  // The same for asking what changed.
  const asking = useRef({ running: false, again: false });
  // The open project whose changes are taken, by its number in `run`; 0 while none is open. And how
  // many changes have been taken, so that an answer asked before one does not overwrite it.
  const watched = useRef(0);
  const changesTaken = useRef(0);

  const refreshHome = useCallback(async () => {
    const [nextStudio, nextKnown] = await Promise.all([backend.studio(), backend.knownProjects()]);
    setStudio(nextStudio);
    setKnown(nextKnown);
  }, [backend]);

  useEffect(() => {
    void refreshHome();
  }, [refreshHome]);

  const runPlaytests = useCallback(async () => {
    if (run.current.running) {
      run.current.again = true;
      return;
    }
    run.current.running = true;
    setPlaytestsRunning(true);
    const opened = run.current.project;
    try {
      do {
        run.current.again = false;
        const answer = await backend.playtests();
        if (run.current.project !== opened) return;
        setPlaytests(answer);
        setPicturesEpoch((epoch) => epoch + 1);
        // The result is about the files as they are only if nothing changed while it ran.
        if (!run.current.again) setPlaytestsStale(false);
      } while (run.current.again);
    } finally {
      run.current.running = false;
      setPlaytestsRunning(false);
    }
  }, [backend]);

  const refreshChanges = useCallback(async () => {
    if (asking.current.running) {
      asking.current.again = true;
      return;
    }
    asking.current.running = true;
    const opened = run.current.project;
    try {
      do {
        asking.current.again = false;
        const answer = await backend.changes();
        if (run.current.project !== opened) return;
        setChanges(answer);
      } while (asking.current.again);
    } finally {
      asking.current.running = false;
    }
  }, [backend]);

  // Take the answer to "open this project": show the project, or keep why not.
  const adopt = useCallback(
    async (asked: Promise<Answer<Project>>) => {
      setOpening(true);
      setOpenAnswer(null);
      const answer = await asked;
      setOpening(false);
      if (answer.status !== "ok") {
        setOpenAnswer(answer);
        return;
      }
      run.current.project += 1;
      const opened = run.current.project;
      // Changes the core reports from now on are this project's, however soon they come.
      watched.current = opened;
      setProject(answer.value);
      setProblems(null);
      setLastChange(null);
      setPlaytests(null);
      setChanges(null);
      setTargets({});
      setConversation(null);
      const first = answer.value.areas.includes("live") ? "live" : ((answer.value.areas[0] as AreaId | undefined) ?? "live");
      setArea(first);
      setLastSeen(first);
      const taken = changesTaken.current;
      const problemsNow = await backend.problems();
      // A change reported while this was asked carries fresher problems: those stay.
      if (run.current.project === opened && changesTaken.current === taken) setProblems(problemsNow);
      void runPlaytests();
      void refreshChanges();
    },
    [backend, runPlaytests, refreshChanges],
  );

  const open = useCallback((key: string) => adopt(backend.openProject(key)), [adopt, backend]);

  const openFolder = useCallback(async () => {
    const key = await backend.chooseFolder();
    if (key !== null) await open(key);
  }, [backend, open]);

  const createProject = useCallback(
    async (name: string) => {
      const parent = await backend.chooseFolder();
      if (parent !== null) await adopt(backend.newProject(parent, name));
    },
    [adopt, backend],
  );

  const chooseEngine = useCallback(
    async (wayId: string) => {
      const answer = await backend.chooseEngine(wayId);
      if (answer !== null) await refreshHome();
    },
    [backend, refreshHome],
  );

  const close = useCallback(async () => {
    run.current.project += 1;
    watched.current = 0;
    await backend.closeProject();
    setProject(null);
    setProblems(null);
    setLastChange(null);
    setPlaytests(null);
    setChanges(null);
    setOpenAnswer(null);
    setConversation(null);
    await refreshHome();
  }, [backend, refreshHome]);

  // The core says when the project's files changed, with fresh problems. The studio listens from its
  // start, not from an effect of the project's own: that would run after the open, and a change the
  // core reported straight after it would be missed until the next. A change while no project is
  // open, or about one closed since, is left alone.
  useEffect(
    () =>
      backend.onProjectChanged((change) => {
        if (watched.current === 0 || watched.current !== run.current.project) return;
        changesTaken.current += 1;
        setLastChange(change);
        setProblems(change.problems);
        setPlaytestsStale(true);
        setPicturesEpoch((epoch) => epoch + 1);
        void runPlaytests();
        void refreshChanges();
      }),
    [backend, runPlaytests, refreshChanges],
  );

  // The agent's conversation: as it is when the project opens, then each change as it happens.
  useEffect(() => {
    if (!project) return;
    let gone = false;
    const stop = backend.onConversation((changed) => {
      if (!gone) setConversation(changed);
    });
    void backend.conversation().then((now) => {
      if (!gone && now) setConversation((held) => held ?? now);
    });
    return () => {
      gone = true;
      stop();
    };
  }, [backend, project]);
  // The core keeps what the producer is looking at, for an agent that asks the bridge.
  useEffect(() => {
    if (!project) return;
    void backend.lookingAt(lookingAt(area, targets, selectedProblem, playtests));
  }, [backend, project, area, targets, selectedProblem, playtests]);

  const go = useCallback<StudioState["go"]>((nextArea, target) => {
    setArea(nextArea);
    if (nextArea !== "agent") setLastSeen(nextArea);
    if (target !== undefined) setTargets((old) => ({ ...old, [nextArea]: target }));
  }, []);

  const asks = useRef(0);
  const askAgent = useCallback(() => {
    asks.current += 1;
    go("agent", { ask: asks.current });
  }, [go]);

  const can = useCallback((wanted: AreaId) => project?.areas.includes(wanted) ?? false, [project]);

  const state = useMemo<StudioState>(
    () => ({
      backend,
      studio,
      known,
      project,
      opening,
      openAnswer,
      problems,
      lastChange,
      playtests,
      playtestsRunning,
      playtestsStale,
      picturesEpoch,
      changes,
      area,
      targets,
      lastSeen,
      conversation,
      selectedProblem,
      open,
      openFolder,
      createProject,
      chooseEngine,
      close,
      refreshHome,
      runPlaytests,
      refreshChanges,
      go,
      selectProblem,
      askAgent,
      can,
    }),
    [
      backend,
      studio,
      known,
      project,
      opening,
      openAnswer,
      problems,
      lastChange,
      playtests,
      playtestsRunning,
      playtestsStale,
      picturesEpoch,
      changes,
      area,
      targets,
      lastSeen,
      conversation,
      selectedProblem,
      open,
      openFolder,
      createProject,
      chooseEngine,
      close,
      refreshHome,
      runPlaytests,
      refreshChanges,
      go,
      selectProblem,
      askAgent,
      can,
    ],
  );

  return <StudioContext.Provider value={state}>{children}</StudioContext.Provider>;
}
