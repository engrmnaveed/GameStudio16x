// The selected playtest: what it is, what to do with it, its problems and its pictures.

import type { ReactNode, Ref } from "react";

import { AnswerView, AskAgent, Button, Mono, State, Term, took } from "../../parts";
import type { Answer, Playtest, Playtests } from "../../backend";
import { useStudio } from "../../state/studio";
import { PictureBlock } from "./PictureBlock";
import { ProblemList } from "./ProblemList";
import styles from "./playtests.module.css";
import { number, runKey } from "./results";

function Fact({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <div className={styles.fact}>
      <dt>{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/** What the last run of this playtest on its own gave. */
function OnItsOwn({ path, answer }: { path: string; answer: Answer<Playtests> }) {
  if (answer.status !== "ok") {
    return (
      <div className={styles.single}>
        <p>Running it on its own gave no result. What is below is from the run before.</p>
        <AnswerView answer={answer}>{() => null}</AnswerView>
      </div>
    );
  }
  const { playtests, diagnostics, took_ms } = answer.value;
  return (
    <div className={styles.single}>
      {playtests.some((playtest) => playtest.path === path) ? (
        <p>
          Run on its own in <Mono>{took(took_ms)}</Mono>. This is that result.
        </p>
      ) : (
        <p>The run on its own did not include this playtest. What is below is from the run before.</p>
      )}
      {diagnostics.length > 0 && <ProblemList diagnostics={diagnostics} />}
    </div>
  );
}

/** A failed playtest, while changes wait for review: one step to them, where they can be put back. */
function ChangesWaiting() {
  const { changes, can, go } = useStudio();
  if (!can("changes") || changes?.status !== "ok") return null;
  const files = changes.value.groups.reduce((sum, group) => sum + group.files.length, 0);
  if (files === 0) return null;
  return (
    <p className={styles.waiting}>
      <State state="waiting">
        {files} changed {files === 1 ? "file waits" : "files wait"} for your review
      </State>{" "}
      <span>The playtests before and after each change are there.</span>{" "}
      <Button quiet onClick={() => go("changes")}>
        Review the changes
      </Button>
    </p>
  );
}

export interface DetailProps {
  ref?: Ref<HTMLElement>;
  playtest: Playtest;
  /** The answer of its last run on its own, if any since the last full run. */
  single: Answer<Playtests> | undefined;
  /** True while this playtest runs on its own. */
  running: boolean;
  /** False while any run is going: one at a time. */
  canRun: boolean;
  onRun: () => void;
  /** Absent when the project cannot fill that area. */
  onWatch?: () => void;
  onWorld?: () => void;
  onClose: () => void;
}

export function Detail({ ref, playtest, single, running, canRun, onRun, onWatch, onWorld, onClose }: DetailProps) {
  const run = runKey(playtest);

  return (
    <section ref={ref} className={styles.detail} aria-label={`Playtest ${playtest.name}`}>
      <header className={styles.detailHead}>
        <h2>
          <Mono>{playtest.name}</Mono>
        </h2>
        <State state={playtest.ok ? "passed" : "failed"}>{playtest.ok ? "passed" : "failed"}</State>
        <Button quiet className={styles.close} onClick={onClose}>
          Close
        </Button>
      </header>


      <div className={styles.tools}>
        <Button onClick={onRun} disabled={!canRun}>
          {running ? "Running…" : "Run this playtest"}
        </Button>
        {onWatch && <Button onClick={onWatch}>Watch in Live view</Button>}
        {onWorld && <Button onClick={onWorld}>See the world at its last frame</Button>}
        <AskAgent about="playtest" />
      </div>

      {!playtest.ok && <ChangesWaiting />}

      {single && !running && <OnItsOwn path={playtest.path} answer={single} />}

      {(playtest.diagnostics.length > 0 || !playtest.ok) && (
        <section className={styles.part} aria-label="Problems of this playtest">
          <h3>Problems</h3>
          {playtest.diagnostics.length > 0 ? (
            <ProblemList diagnostics={playtest.diagnostics} />
          ) : (
            <p className={styles.quietLine}>The engine says it failed and gave no problem to show.</p>
          )}
        </section>
      )}

      <section className={styles.part} aria-label="Pictures">
        <h3>Pictures</h3>
        {playtest.pictures.length === 0 ? (
          <p className={styles.quietLine}>This playtest has no pictures.</p>
        ) : (
          playtest.pictures.map((check, index) => (
            <PictureBlock key={`${check.frame}:${index}`} playtest={playtest.name} run={run} check={check} />
          ))
        )}
      </section>

      <dl className={styles.facts} aria-label="Facts of this playtest">
        <Fact label="File">
          <Mono>{playtest.path}</Mono>
        </Fact>
        <Fact label="Scene">{playtest.scene === null ? "not given" : <Mono>{playtest.scene}</Mono>}</Fact>
        <Fact label={<Term name="seed">Seed</Term>}>{playtest.seed === null ? "not given" : <Mono>{playtest.seed}</Mono>}</Fact>
        <Fact label="Frames">
          <Mono>{number(playtest.frames)}</Mono>
        </Fact>
        <Fact label="Expects">
          <Mono>{number(playtest.expects)}</Mono> {playtest.expects === 1 ? "thing" : "things"}
        </Fact>
        <Fact label={<Term name="state hash">State hash</Term>}>
          {playtest.state_hash === null ? "none: it did not load" : <Mono>{playtest.state_hash}</Mono>}
        </Fact>
      </dl>
    </section>
  );
}
