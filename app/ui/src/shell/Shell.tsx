// The window of an open project: the rail of areas, the area in view, and the
// line of evidence at the foot.

import { useEffect, useLayoutEffect, useRef } from "react";
import type { KeyboardEvent, ReactNode } from "react";

import { Button, count, Icon, Mono, State } from "../parts";
import { AgentScreen } from "../screens/agent/AgentScreen";
import { ChangesScreen } from "../screens/changes/ChangesScreen";
import { EngineScreen } from "../screens/engine/EngineScreen";
import { LiveScreen } from "../screens/live/LiveScreen";
import { NotYet } from "../screens/NotYet";
import { PlaytestsScreen } from "../screens/playtests/PlaytestsScreen";
import { ProblemsScreen } from "../screens/problems/ProblemsScreen";
import { WorldScreen } from "../screens/world/WorldScreen";
import { AboutButton } from "../screens/about/About";
import { useStudio } from "../state/studio";
import type { StudioState } from "../state/studio";
import { AREAS, areaState } from "./areas";
import type { Area, AreaGroup, AreaId } from "./areas";
import styles from "./shell.module.css";

const GROUPS: { id: AreaGroup; label: string }[] = [
  { id: "game", label: "Game" },
  { id: "work", label: "Work" },
  { id: "project", label: "Project" },
];

/** The areas the rail shows, in its order: those a project fills by group, then those that come later. */
function railAreas(filled: readonly string[]): { label: string; later: boolean; areas: Area[] }[] {
  const sections = GROUPS.map((group) => ({
    label: group.label,
    later: false,
    areas: AREAS.filter((area) => area.group === group.id && areaState(area, filled) === "ready"),
  }));
  const later = AREAS.filter((area) => areaState(area, filled) === "not_yet");
  return [...sections, { label: "Later", later: true, areas: later }].filter((section) => section.areas.length > 0);
}

const MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

/** The keys that show an area: ⌘1 on a Mac, Ctrl+1 elsewhere, for the first nine ready areas. */
function shortcutOf(index: number): { label: string; aria: string } | null {
  if (index >= 9) return null;
  const key = String(index + 1);
  return MAC ? { label: `⌘${key}`, aria: `Meta+${key}` } : { label: `Ctrl+${key}`, aria: `Control+${key}` };
}

/** The screens that exist. An area without one shows what it will hold. */
const SCREENS: Partial<Record<AreaId, () => ReactNode>> = {
  live: () => <LiveScreen />,
  problems: () => <ProblemsScreen />,
  playtests: () => <PlaytestsScreen />,
  world: () => <WorldScreen />,
  agent: () => <AgentScreen />,
  changes: () => <ChangesScreen />,
  engine: () => <EngineScreen />,
};

/** What the rail says beside an area: the state of what is in it, in a word. */
function areaNote(area: Area, studio: StudioState): ReactNode {
  if (area.id === "problems" && studio.problems?.status === "ok") {
    const { errors, warnings } = studio.problems.value;
    if (errors > 0) return <State state="failed">{errors}</State>;
    if (warnings > 0) return <State state="waiting">{warnings}</State>;
    return null;
  }
  if (area.id === "agent" && studio.conversation) {
    const { state } = studio.conversation.state;
    if (state === "waiting_for_producer") return <State state="waiting">asks</State>;
    if (state === "working") return <State state="working">working</State>;
    if (state === "failed") return <State state="failed">failed</State>;
    return null;
  }
  if (area.id === "changes" && studio.changes?.status === "ok") {
    // Something waits for the producer's review: how many files.
    const files = studio.changes.value.groups.reduce((sum, group) => sum + group.files.length, 0);
    return files > 0 ? <State state="waiting">{files}</State> : null;
  }
  if (area.id === "playtests" && studio.playtests?.status === "ok") {
    const { passed, failed } = studio.playtests.value;
    if (failed > 0) return <State state="failed">{failed} fail</State>;
    return <State state="passed">{passed}</State>;
  }
  return null;
}

function Rail() {
  const studio = useStudio();
  const project = studio.project;
  const nav = useRef<HTMLElement>(null);
  if (!project) return null;
  const engine = project.engine.status === "ok" ? project.engine.value.version : null;
  const sections = railAreas(project.areas);
  const ready = sections.filter((section) => !section.later).flatMap((section) => section.areas);
  const order = sections.flatMap((section) => section.areas);
  // One area is reached with Tab, the one in view; the arrows move among them.
  const current = order.some((area) => area.id === studio.area) ? studio.area : order[0]?.id;

  const move = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const buttons = [...(nav.current?.querySelectorAll<HTMLButtonElement>("[data-area]") ?? [])];
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0) return;
    const wanted = { ArrowUp: at - 1, ArrowDown: at + 1, Home: 0, End: buttons.length - 1 }[event.key];
    if (wanted === undefined) return;
    event.preventDefault();
    buttons[Math.min(Math.max(wanted, 0), buttons.length - 1)]?.focus();
  };

  return (
    <nav ref={nav} className={styles.rail} aria-label="Areas">
      <div className={styles.project}>
        <span className={styles.projectName} title={project.folder}>
          {project.name}
        </span>
        <span className={styles.projectEngine}>
          {project.way.name}
          {engine && (
            <>
              {" "}
              <Mono>{engine}</Mono>
            </>
          )}
        </span>
        <Button quiet className={styles.back} onClick={() => void studio.close()}>
          ← All projects
        </Button>
      </div>
      <div className={styles.areas} onKeyDown={move}>
        {sections.map((section) => (
          <section key={section.label} aria-label={section.label} className={section.later ? styles.later : undefined}>
            <h3 className={styles.groupLabel}>{section.label}</h3>
            <ul className={styles.group}>
              {section.areas.map((area) => {
                const keys = section.later ? null : shortcutOf(ready.indexOf(area));
                return (
                  <li key={area.id}>
                    <button
                      type="button"
                      className={styles.area}
                      data-area={area.id}
                      aria-current={studio.area === area.id ? "page" : undefined}
                      aria-describedby={`area-holds-${area.id}`}
                      aria-keyshortcuts={keys?.aria}
                      title={keys ? `${area.holds} (${keys.label})` : area.holds}
                      tabIndex={area.id === current ? 0 : -1}
                      onClick={() => studio.go(area.id)}
                    >
                      <Icon name={area.icon} />
                      <span className={styles.areaLabel}>{area.label}</span>
                      <span className={styles.areaNote}>{section.later ? null : areaNote(area, studio)}</span>
                    </button>
                    <span id={`area-holds-${area.id}`} className={styles.hidden}>
                      {section.later ? `Comes ${area.arrives === "a later version" ? "in a later version" : `in ${area.arrives}`}. ` : ""}
                      {area.holds}
                    </span>
                  </li>
                );
              })}
            </ul>
          </section>
        ))}
      </div>
      <div className={styles.railFoot}>
        <AboutButton className={styles.back} />
      </div>
    </nav>
  );
}

/** One line at the foot: what is true of the files as they are, with the proof beside the claim. */
function StatusLine() {
  const studio = useStudio();
  const problems = studio.problems?.status === "ok" ? studio.problems.value : null;
  const playtests = studio.playtests?.status === "ok" ? studio.playtests.value : null;
  const waiting =
    studio.can("changes") && studio.changes?.status === "ok"
      ? studio.changes.value.groups.reduce((sum, group) => sum + group.files.length, 0)
      : 0;
  const waitingClaim = waiting > 0 ? `${count(waiting, "changed file")} ${waiting === 1 ? "waits" : "wait"} for your review` : null;

  const playtestsClaim =
    studio.playtestsRunning && !playtests
      ? "Running the playtests…"
      : playtests
        ? playtests.failed > 0
          ? `${playtests.failed} of ${count(playtests.playtests.length, "playtest")} fail`
          : `${count(playtests.passed, "playtest")} pass`
        : "Playtests not run";
  const problemsClaim = problems
    ? problems.errors > 0
      ? count(problems.errors, "error")
      : problems.warnings > 0
        ? count(problems.warnings, "warning")
        : "No problems"
    : "Problems not known";

  return (
    <footer className={styles.status} aria-label="The project now">
      {/* Read out when a claim changes; the buttons below are not read again. */}
      <p role="status" className={styles.hidden}>
        {playtestsClaim}. {problemsClaim}.{waitingClaim && ` ${waitingClaim}.`}
      </p>
      <button type="button" className={styles.statusItem} onClick={() => studio.go("playtests")}>
        <State
          state={
            studio.playtestsRunning && !playtests
              ? "working"
              : playtests
                ? playtests.failed > 0
                  ? "failed"
                  : "passed"
                : "not_yet"
          }
        >
          {playtestsClaim}
        </State>
        {playtests && studio.playtestsRunning && <State state="working">running again</State>}
      </button>
      <button type="button" className={styles.statusItem} onClick={() => studio.go("problems")}>
        <State
          state={problems ? (problems.errors > 0 ? "failed" : problems.warnings > 0 ? "waiting" : "passed") : "not_yet"}
        >
          {problemsClaim}
        </State>
      </button>
      {waitingClaim && (
        <button type="button" className={styles.statusItem} onClick={() => studio.go("changes")}>
          <State state="waiting">{waitingClaim}</State>
        </button>
      )}
      <span className={styles.statusSpacer} />
      {studio.lastChange && (
        <span className={styles.statusChange}>
          Last change: <Mono>{studio.lastChange.files.slice(0, 2).join(", ")}</Mono>
          {studio.lastChange.files.length > 2 && ` and ${studio.lastChange.files.length - 2} more`}
        </span>
      )}
    </footer>
  );
}

/**
 * Ctrl or ⌘ with a digit shows the area of that number, as the rail lists them. The keys are
 * listened to from the same commit that shows the rail: a passive effect could run later, on a
 * slow machine after the producer has already pressed them.
 */
function useAreaKeys() {
  const studio = useStudio();
  const { project, go } = studio;
  useLayoutEffect(() => {
    if (!project) return;
    const ready = railAreas(project.areas)
      .filter((section) => !section.later)
      .flatMap((section) => section.areas);
    const onKey = (event: globalThis.KeyboardEvent) => {
      const held = MAC ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
      if (!held || event.altKey || event.shiftKey || !/^[1-9]$/.test(event.key)) return;
      const area = ready[Number(event.key) - 1];
      if (!area) return;
      event.preventDefault();
      go(area.id);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [project, go]);
}

export function Shell() {
  const studio = useStudio();
  useAreaKeys();
  const area = AREAS.find((candidate) => candidate.id === studio.area) ?? AREAS[0]!;
  const screen = SCREENS[area.id];
  const ready = studio.project ? areaState(area, studio.project.areas) === "ready" : false;

  return (
    <div className={styles.window}>
      <Rail />
      <main className={styles.main}>{ready && screen ? screen() : <NotYet area={area} />}</main>
      <StatusLine />
    </div>
  );
}

/**
 * A screen's frame: its title, what is true (the claim, with its state's sign), the proof of it
 * (smaller, after), its tools, and its body. `summary` is the proof when there is no claim.
 */
export function Screen({
  title,
  claim,
  summary,
  tools,
  children,
}: {
  title: string;
  claim?: ReactNode;
  summary?: ReactNode;
  tools?: ReactNode;
  children: ReactNode;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  // A screen that has just opened takes the focus, unless something in it already has it, so that
  // keys and a screen reader start from its title, not from a rail left behind.
  useEffect(() => {
    const now = document.activeElement;
    const here = heading.current?.closest("section");
    if (here?.contains(now) || now?.closest('[role="dialog"]')) return;
    heading.current?.focus({ preventScroll: true });
  }, []);
  return (
    <section className={styles.screen} aria-label={title}>
      <header className={styles.screenHeader}>
        <h1 ref={heading} tabIndex={-1} className={styles.screenTitle}>
          {title}
        </h1>
        {claim && <span className={styles.screenClaim}>{claim}</span>}
        {summary && <span className={styles.screenSummary}>{summary}</span>}
        {tools && <div className={styles.screenTools}>{tools}</div>}
      </header>
      <div className={styles.screenBody}>{children}</div>
    </section>
  );
}
