// The window of an open project: the rail of areas, the area in view, and the
// line of evidence at the foot.

import type { ReactNode } from "react";

import { Button, count, Icon, Mono, State } from "../parts";
import { AgentScreen } from "../screens/agent/AgentScreen";
import { ChangesScreen } from "../screens/changes/ChangesScreen";
import { EngineScreen } from "../screens/engine/EngineScreen";
import { LiveScreen } from "../screens/live/LiveScreen";
import { NotYet } from "../screens/NotYet";
import { PlaytestsScreen } from "../screens/playtests/PlaytestsScreen";
import { ProblemsScreen } from "../screens/problems/ProblemsScreen";
import { WorldScreen } from "../screens/world/WorldScreen";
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
    if (state === "working") return <State state="passed">working</State>;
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
  if (!project) return null;
  const engine = project.engine.status === "ok" ? project.engine.value.version : null;

  return (
    <nav className={styles.rail} aria-label="Areas">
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
      <div className={styles.areas}>
        {GROUPS.map((group) => {
          const shown = AREAS.filter((area) => area.group === group.id && areaState(area, project.areas) !== "hidden");
          if (shown.length === 0) return null;
          return (
            <section key={group.id} aria-label={group.label}>
              <h3 className={styles.groupLabel}>{group.label}</h3>
              <ul className={styles.group}>
                {shown.map((area) => {
                  const state = areaState(area, project.areas);
                  return (
                    <li key={area.id}>
                      <button
                        type="button"
                        className={styles.area}
                        aria-current={studio.area === area.id ? "page" : undefined}
                        onClick={() => studio.go(area.id)}
                      >
                        <Icon name={area.icon} />
                        <span className={styles.areaLabel}>{area.label}</span>
                        <span className={styles.areaNote}>
                          {state === "not_yet" ? <State state="not_yet">not yet</State> : areaNote(area, studio)}
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            </section>
          );
        })}
      </div>
    </nav>
  );
}

/** One line at the foot: what is true of the files as they are, with the proof beside the claim. */
function StatusLine() {
  const studio = useStudio();
  const problems = studio.problems?.status === "ok" ? studio.problems.value : null;
  const playtests = studio.playtests?.status === "ok" ? studio.playtests.value : null;

  return (
    <footer className={styles.status} role="status">
      <button type="button" className={styles.statusItem} onClick={() => studio.go("playtests")}>
        {studio.playtestsRunning && !playtests ? (
          <State state="not_yet">Running the playtests…</State>
        ) : playtests ? (
          playtests.failed > 0 ? (
            <State state="failed">
              {playtests.failed} of {count(playtests.playtests.length, "playtest")} fail
            </State>
          ) : (
            <State state="passed">{count(playtests.passed, "playtest")} pass</State>
          )
        ) : (
          <State state="not_yet">Playtests not run</State>
        )}
        {playtests && studio.playtestsRunning && <span>running again…</span>}
      </button>
      <button type="button" className={styles.statusItem} onClick={() => studio.go("problems")}>
        {problems ? (
          problems.errors > 0 ? (
            <State state="failed">{count(problems.errors, "error")}</State>
          ) : problems.warnings > 0 ? (
            <State state="waiting">{count(problems.warnings, "warning")}</State>
          ) : (
            <State state="passed">No problems</State>
          )
        ) : (
          <State state="not_yet">Problems not known</State>
        )}
      </button>
      <span className={styles.statusSpacer} />
      {studio.lastChange && (
        <span>
          Last change: <Mono>{studio.lastChange.files.slice(0, 2).join(", ")}</Mono>
          {studio.lastChange.files.length > 2 && ` and ${studio.lastChange.files.length - 2} more`}
        </span>
      )}
    </footer>
  );
}

export function Shell() {
  const studio = useStudio();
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

/** A screen's frame: its title, one line of summary, its tools, and its body. */
export function Screen({
  title,
  summary,
  tools,
  children,
}: {
  title: string;
  summary?: ReactNode;
  tools?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className={styles.screen} aria-label={title}>
      <header className={styles.screenHeader}>
        <h1 className={styles.screenTitle}>{title}</h1>
        {summary && <span className={styles.screenSummary}>{summary}</span>}
        {tools && <div className={styles.screenTools}>{tools}</div>}
      </header>
      <div className={styles.screenBody}>{children}</div>
    </section>
  );
}
