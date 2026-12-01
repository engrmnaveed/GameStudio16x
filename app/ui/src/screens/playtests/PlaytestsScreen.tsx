// Playtests: the evidence that the game still works, laid out. Each playtest
// passed or failed, its state hash, and its reference pictures beside what the
// game draws now.

import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";

import { AnswerView, Button, Empty, Mono, State, took } from "../../parts";
import type { Answer, Playtest, Playtests, ProjectChanged } from "../../backend";
import { Screen } from "../../shell/Shell";
import { useStudio } from "../../state/studio";
import { Card } from "./Card";
import { Detail } from "./Detail";
import { ProblemList } from "./ProblemList";
import styles from "./playtests.module.css";
import { addSingle, merge, NO_SINGLES } from "./results";

/** True when the project's files changed after this answer arrived. */
function useChangedSince(answer: Answer<Playtests> | null, change: ProjectChanged | null): boolean {
  const [seen, setSeen] = useState({ answer, change });
  if (seen.answer !== answer) {
    setSeen({ answer, change });
    return false;
  }
  return seen.change !== change;
}

/** The engine's own count of failures, unless some were run again on their own since. */
function failedOf(run: Playtests, shown: Playtest[], again: number): number {
  return again === 0 ? run.failed : shown.filter((playtest) => !playtest.ok).length;
}

/** What is true of the run, first: how many pass or fail. */
function Claim({ run, shown, again }: { run: Playtests; shown: Playtest[]; again: number }) {
  const total = shown.length;
  const failed = failedOf(run, shown, again);
  return failed > 0 ? (
    <State state="failed">
      {failed} of {total} fail
    </State>
  ) : (
    <State state="passed">
      {total} of {total} pass
    </State>
  );
}

/** The proof beside it: how long the run took, and what else it said. */
function Summary({ run, shown, again }: { run: Playtests; shown: Playtest[]; again: number }) {
  const failed = failedOf(run, shown, again);
  const reported = failed === 0 && (run.diagnostics.length > 0 || (again === 0 && !run.ok));
  return (
    <>
      {reported && "but the run reported problems · "}ran in <Mono>{took(run.took_ms)}</Mono>
      {again > 0 && (
        <>
          {" "}
          · <Mono>{again}</Mono> run again since
        </>
      )}
    </>
  );
}

/** The arrows move among the cards, in the order they are shown; Home and End to the ends. */
function moveAmongCards(event: KeyboardEvent<HTMLUListElement>) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const cards = [...event.currentTarget.querySelectorAll<HTMLButtonElement>(":scope > li > button")];
  const at = cards.indexOf(document.activeElement as HTMLButtonElement);
  if (at < 0) return;
  const wanted = { ArrowRight: at + 1, ArrowDown: at + 1, ArrowLeft: at - 1, ArrowUp: at - 1, Home: 0, End: cards.length - 1 }[
    event.key
  ];
  if (wanted === undefined) return;
  event.preventDefault();
  cards[Math.min(Math.max(wanted, 0), cards.length - 1)]?.focus();
}

export function PlaytestsScreen() {
  const studio = useStudio();
  const { backend, project, playtests, playtestsRunning, playtestsStale, lastChange, go } = studio;
  const [singles, setSingles] = useState(NO_SINGLES);
  const [runningOne, setRunningOne] = useState<string | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const detailRef = useRef<HTMLElement>(null);

  // A change while no run is going is not flagged by `playtestsStale`, so also watch for it here.
  const changed = useChangedSince(playtests, lastChange);
  const stale = playtestsStale || (playtestsRunning && changed);

  const run = playtests?.status === "ok" ? playtests.value : null;
  const answers = singles.base === playtests ? singles.answers : NO_SINGLES.answers;
  const { playtests: shown, again } = run ? merge(run, answers) : { playtests: [], again: 0 };

  // The selection is the screen's target, so it stays when another area was in view.
  const wanted = studio.targets.playtests?.name ?? "";
  const selected = shown.find((playtest) => playtest.name === wanted) ?? null;
  const selectedPath = selected?.path;

  useEffect(() => {
    if (!selectedPath) return;
    listRef.current?.querySelector('[aria-current="true"]')?.scrollIntoView?.({ block: "nearest" });
    // On a narrow window the details are below the grid: bring them up.
    detailRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [selectedPath]);

  const select = (name: string) => go("playtests", { name });

  const close = () => {
    listRef.current?.querySelector<HTMLElement>('[aria-current="true"]')?.focus();
    select("");
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && selected) close();
  };

  const runOne = async (playtest: Playtest) => {
    const base = playtests;
    setRunningOne(playtest.path);
    let answer: Answer<Playtests>;
    try {
      answer = await backend.playtests(playtest.name);
    } catch (error) {
      answer = { status: "failed", error: { kind: "io", message: String(error), hint: null } };
    }
    // Kept on top of the run it started from: a newer full run replaces it.
    setSingles((old) => addSingle(old, base, playtest.path, answer));
    setRunningOne(null);
  };

  const can = (area: string) => project?.areas.includes(area) ?? false;

  let summary: ReactNode = null;
  const claim = run && shown.length > 0 ? <Claim run={run} shown={shown} again={again} /> : null;
  if (run) {
    summary = (
      <>
        {shown.length > 0 && <Summary run={run} shown={shown} again={again} />}
        {stale ? " · files changed since this run, running again" : playtestsRunning ? " · running again…" : null}
      </>
    );
  }

  return (
    <Screen
      title="Playtests"
      claim={claim}
      summary={summary}
      tools={
        <Button onClick={() => void studio.runPlaytests()} disabled={playtestsRunning}>
          {playtestsRunning ? "Running…" : "Run all"}
        </Button>
      }
    >
      <AnswerView answer={playtests} waiting="Running the playtests…">
        {(value) =>
          value.ok && value.playtests.length === 0 && value.diagnostics.length === 0 ? (
            <Empty centered>
              <p>This project has no playtests.</p>
            </Empty>
          ) : (
            <div className={styles.root} onKeyDown={onKeyDown}>
              <div className={styles.layout} data-open={selected ? "" : undefined}>
                <div ref={listRef} className={styles.list}>
                  {value.diagnostics.length > 0 && (
                    <section className={styles.general} aria-label="Problems of the run">
                      <h3>Problems outside any playtest</h3>
                      <ProblemList diagnostics={value.diagnostics} />
                    </section>
                  )}
                  {shown.length === 0 && <p className={styles.quietLine}>No playtest ran.</p>}
                  {wanted !== "" && !selected && shown.length > 0 && (
                    <p className={styles.quietLine}>
                      There is no playtest named <Mono>{wanted}</Mono> in this run.
                    </p>
                  )}
                  {shown.length > 0 && (
                    <ul className={styles.grid} aria-label="All playtests" onKeyDown={moveAmongCards}>
                      {shown.map((playtest) => (
                        <li key={playtest.path}>
                          <Card
                            playtest={playtest}
                            selected={playtest === selected}
                            onSelect={() => select(playtest.name)}
                          />
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
                {selected && (
                  <Detail
                    // A new element for each playtest: it starts at its top, with nothing flipped.
                    key={selected.path}
                    ref={detailRef}
                    playtest={selected}
                    single={answers.get(selected.path)}
                    running={runningOne === selected.path}
                    canRun={runningOne === null && !playtestsRunning}
                    onRun={() => void runOne(selected)}
                    onWatch={
                      can("live") ? () => go("live", { ask: { playtest: selected.path, pause_at: null } }) : undefined
                    }
                    onWorld={
                      can("world")
                        ? () => go("world", { moment: { playtest: selected.path, scene: null, frame: null } })
                        : undefined
                    }
                    onClose={close}
                  />
                )}
              </div>
            </div>
          )
        }
      </AnswerView>
    </Screen>
  );
}
