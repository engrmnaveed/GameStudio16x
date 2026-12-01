// The playtests on both sides of a group: as they were when it began, and when it
// ended (or now). Passed and failed, state hashes, and which ones changed, with
// the pictures of a changed playtest side by side.

import { useState } from "react";
import type { ReactNode } from "react";

import { Button, Mono, Picture, State, count } from "../../parts";
import type { Answer, Playtest, Playtests } from "../../backend";
import { useStudio } from "../../state/studio";
import styles from "./changes.module.css";
import { comparePlaytests, passWords } from "./model";
import type { PlaytestRow } from "./model";

/** One side's playtests, or why there are none, in words. */
function side(answer: Answer<Playtests> | null, missing: string): { playtests: Playtests | null; words: ReactNode } {
  if (answer === null) return { playtests: null, words: missing };
  if (answer.status === "unanswered") return { playtests: null, words: answer.reason };
  if (answer.status === "failed") return { playtests: null, words: <>they could not be run: {answer.error.message}</> };
  return { playtests: answer.value, words: passWords(answer.value) };
}

function Result({ playtest }: { playtest: Playtest | null }) {
  if (!playtest) return <span className={styles.quiet}>not there</span>;
  return (
    <span className={styles.result}>
      <State state={playtest.ok ? "passed" : "failed"}>{playtest.ok ? "passed" : "failed"}</State>
      {playtest.state_hash === null ? <span className={styles.quiet}>did not load</span> : <Mono>{playtest.state_hash}</Mono>}
    </span>
  );
}

/** The first picture of a playtest: what the game drew when that differed, else the reference. */
function firstPicture(playtest: Playtest | null) {
  const check = playtest?.pictures[0];
  return check ? (check.actual ?? check.reference) : null;
}

function Row({ row, afterLabel }: { row: PlaytestRow; afterLabel: string }) {
  const [open, setOpen] = useState(false);
  const { go, can } = useStudio();
  const before = firstPicture(row.before);
  const after = firstPicture(row.after);
  return (
    <>
      <tr>
        <th scope="row">
          {can("playtests") && row.after ? (
            <button
              type="button"
              className={styles.playtestLink}
              title={`Open ${row.name} in Playtests`}
              onClick={() => go("playtests", { name: row.name })}
            >
              <Mono>{row.name}</Mono>
            </button>
          ) : (
            <Mono>{row.name}</Mono>
          )}
        </th>
        <td>
          <Result playtest={row.before} />
        </td>
        <td>
          <Result playtest={row.after} />
        </td>
        <td>
          <span className={styles.verdict}>
            {row.changed ? <span className={styles.changedWord}>changed</span> : <span className={styles.quiet}>the same</span>}
            {row.changed && (before || after) && (
              <Button quiet aria-expanded={open} onClick={() => setOpen(!open)}>
                {open ? "Hide pictures" : "Pictures"}
              </Button>
            )}
          </span>
        </td>
      </tr>
      {open && (
        <tr>
          <td colSpan={4}>
            <div className={styles.pictures}>
              {(
                [
                  ["Before", before, row.before],
                  [afterLabel, after, row.after],
                ] as const
              ).map(([label, image, playtest]) => (
                <figure key={label} className={styles.figure}>
                  <figcaption>
                    {label}
                    {playtest?.pictures[0] && (
                      <>
                        , frame <Mono>{playtest.pictures[0].frame}</Mono>
                      </>
                    )}
                  </figcaption>
                  {image ? (
                    <Picture image={image} alt={`${row.name}, ${label.toLowerCase()}`} className={styles.picture} />
                  ) : (
                    <p className={styles.quiet}>No picture on this side.</p>
                  )}
                </figure>
              ))}
            </div>
          </td>
        </tr>
      )}
    </>
  );
}

export function Evidence({
  before,
  after,
  now,
  nowRunning,
}: {
  before: Answer<Playtests> | null;
  /** Recorded when the group ended; null when it runs to now. */
  after: Answer<Playtests> | null;
  /** The latest run of the playtests, the evidence for a group that runs to now. */
  now: Answer<Playtests> | null;
  nowRunning: boolean;
}) {
  const [showSame, setShowSame] = useState(false);
  const toNow = after === null;
  const afterLabel = toNow ? "Now" : "After";
  const left = side(before, "they were not recorded when this began");
  const right = toNow
    ? side(now, nowRunning ? "the playtests are running" : "the playtests have not run yet")
    : side(after, "they were not recorded when this ended");
  const rows = comparePlaytests(left.playtests, right.playtests);
  const changed = rows.filter((row) => row.changed);
  const same = rows.filter((row) => !row.changed);
  const bothKnown = left.playtests !== null && right.playtests !== null;

  return (
    <section className={styles.evidence} aria-label="Playtests before and after">
      <h3>Playtests</h3>
      {/* The verdict leads: the playtests as they are after it, with their sign; then before, and how many moved. */}
      <p className={styles.evidenceLine}>
        <span className={styles.verdictAfter}>
          <State state={right.playtests === null ? "not_yet" : right.playtests.failed > 0 ? "failed" : "passed"}>
            {afterLabel}
            {toNow && " (latest run)"}:
          </State>{" "}
          {right.words}
        </span>
        <span className={styles.quiet}>
          Before: {left.words}
          {bothKnown && <> · {changed.length === 0 ? "none changed" : `${count(changed.length, "playtest")} changed`}</>}
        </span>
      </p>
      {/* A playtest is called changed only when both sides are known. */}
      {bothKnown && (changed.length > 0 || showSame) && (
        <table className={styles.playtests}>
          <thead>
            <tr>
              <th scope="col">Playtest</th>
              <th scope="col">Before</th>
              <th scope="col">{afterLabel}</th>
              <th scope="col">
                <span className={styles.hidden}>Changed</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {changed.map((row) => (
              <Row key={row.path} row={row} afterLabel={afterLabel} />
            ))}
            {showSame && same.map((row) => <Row key={row.path} row={row} afterLabel={afterLabel} />)}
          </tbody>
        </table>
      )}
      {same.length > 0 && bothKnown && (
        <Button quiet onClick={() => setShowSame(!showSame)}>
          {showSame ? "Hide the ones that are the same" : `Show the ${count(same.length, "playtest")} that are the same`}
        </Button>
      )}
    </section>
  );
}
