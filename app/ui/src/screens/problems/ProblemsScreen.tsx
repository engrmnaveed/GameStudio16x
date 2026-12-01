// Problems: what is wrong with the project, and where. It shows what the engine
// reported, as reported, and follows the files: the answer it reads is replaced
// each time one of them changes.

import { useEffect, useMemo, useState } from "react";

import type { Problems } from "../../backend";
import { AnswerView, count, Empty, Mono, State, took } from "../../parts";
import { Screen } from "../../shell/Shell";
import { useStudio } from "../../state/studio";
import type { Targets } from "../../state/studio";
import { useExplanation, useFileText } from "./asks";
import { groupByFile } from "./model";
import { ProblemDetail } from "./ProblemDetail";
import { ProblemList } from "./ProblemList";
import styles from "./problems.module.css";

const NONE: ReadonlySet<string> = new Set();

/**
 * Targets already acted on. The studio keeps the last one, and coming back to
 * this screen by the rail must not select it again.
 */
const taken = new WeakSet<NonNullable<Targets["problems"]>>();

/** What is true: the errors first, then the warnings; nothing, said as such. */
function Claim({ problems }: { problems: Problems }) {
  const clean = problems.ok && problems.diagnostics.length === 0;
  if (clean) return <State state="passed">No problems</State>;
  if (problems.errors > 0) return <State state="failed">{count(problems.errors, "error")}</State>;
  if (problems.warnings > 0) return <State state="waiting">{count(problems.warnings, "warning")}</State>;
  return <State state="not_yet">{count(problems.diagnostics.length, "note")}</State>;
}

/** The proof beside it: what else was counted, and how long the check took. */
function Summary({ problems }: { problems: Problems }) {
  const notes = problems.diagnostics.filter(({ severity }) => severity !== "error" && severity !== "warning").length;
  const rest = [
    problems.errors > 0 ? count(problems.warnings, "warning") : null,
    notes > 0 && (problems.errors > 0 || problems.warnings > 0) ? count(notes, "note") : null,
  ].filter(Boolean);
  return (
    <>
      {rest.length > 0 && `${rest.join(", ")} · `}checked in <Mono>{took(problems.took_ms)}</Mono>
    </>
  );
}

/** Nothing is wrong: say so, with what was looked at. The groups and their names are the engine's. */
function Clean({ problems }: { problems: Problems }) {
  return (
    <div className={styles.clean}>
      <div className={styles.verdict}>
        <State state="passed">No problems</State>
      </div>
      {problems.contents.length === 0 ? (
        <p className={styles.quiet}>The check did not list what it looked at.</p>
      ) : (
        <>
          <p className={styles.quiet}>Checked:</p>
          <ul className={styles.contents}>
            {problems.contents.map((group) => (
              <li key={group.label}>
                <details>
                  <summary>
                    <span className={`${styles.mono} ${styles.contentCount}`}>{group.items.length}</span>{" "}
                    <span className={styles.mono}>{group.label}</span>
                  </summary>
                  <ul className={`${styles.mono} ${styles.items}`}>
                    {group.items.map((item) => (
                      <li key={item}>{item}</li>
                    ))}
                  </ul>
                </details>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

export function ProblemsScreen() {
  const studio = useStudio();
  const answer = studio.problems;
  const problems = answer?.status === "ok" ? answer.value : null;
  const groups = useMemo(() => groupByFile(problems?.diagnostics ?? []), [problems]);
  const entries = useMemo(() => groups.flatMap((group) => group.entries), [groups]);

  // The selection stays on the same problem across changes, and otherwise is the first.
  const [chosen, setChosen] = useState<string | null>(null);
  const selected = entries.find((entry) => entry.key === chosen) ?? entries[0] ?? null;
  if (problems && chosen !== (selected?.key ?? null)) setChosen(selected?.key ?? null);

  // Which problems arrived with the last change, so that each can mark itself once.
  const [seen, setSeen] = useState<{ of: Problems | null; keys: ReadonlySet<string> | null; fresh: ReadonlySet<string> }>({
    of: null,
    keys: null,
    fresh: NONE,
  });
  if (problems && problems !== seen.of) {
    const before = seen.keys;
    setSeen({
      of: problems,
      keys: new Set(entries.map((entry) => entry.key)),
      fresh: before ? new Set(entries.filter((entry) => !before.has(entry.key)).map((entry) => entry.key)) : NONE,
    });
  }

  const target = studio.targets.problems;
  useEffect(() => {
    // It waits for the first list, and is then used up whether or not the problem is in it.
    if (!target || taken.has(target) || !problems) return;
    taken.add(target);
    const wanted = entries.find((entry) => entry.index === target.index);
    if (wanted) setChosen(wanted.key);
  }, [target, problems, entries]);

  // The problem shown selected is part of what the producer is looking at, for an agent.
  const { selectProblem } = studio;
  const shown = selected?.diagnostic ?? null;
  useEffect(() => selectProblem(shown), [selectProblem, shown]);

  const explanation = useExplanation(selected?.diagnostic.code ?? null);
  const file = useFileText(selected?.diagnostic.file ?? null, answer);

  return (
    <Screen
      title="Problems"
      claim={problems && <Claim problems={problems} />}
      summary={problems && <Summary problems={problems} />}
    >
      <AnswerView answer={answer} waiting="Checking the project…">
        {(value) =>
          selected ? (
            <div className={styles.columns}>
              <ProblemList groups={groups} selected={selected.key} fresh={seen.fresh} onSelect={setChosen} />
              <ProblemDetail entry={selected} explanation={explanation} file={file} />
            </div>
          ) : value.ok ? (
            <Clean problems={value} />
          ) : (
            <Empty centered>
              <State state="failed">The check did not pass</State>
              <p>It listed no problem to show.</p>
            </Empty>
          )
        }
      </AnswerView>
    </Screen>
  );
}
