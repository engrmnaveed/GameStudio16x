// The engine's problems, in the engine's words. Nothing is reworded.

import { Mono, State } from "../../parts";
import type { StateName } from "../../parts";
import type { Diagnostic, Severity } from "../../backend";
import styles from "./playtests.module.css";

const STATES: Record<Severity, StateName> = { error: "failed", warning: "waiting", note: "not_yet" };

function place({ file, line, column }: Diagnostic): string | null {
  if (!file) return null;
  if (line === null) return file;
  return column === null ? `${file}:${line}` : `${file}:${line}:${column}`;
}

export function ProblemList({ diagnostics }: { diagnostics: Diagnostic[] }) {
  return (
    <ul className={styles.problems}>
      {diagnostics.map((problem, index) => (
        <li key={index} className={styles.problem}>
          <div className={styles.problemHead}>
            <State state={STATES[problem.severity]}>{problem.severity}</State>
            <Mono>{problem.code}</Mono>
            {place(problem) && (
              <span className={styles.problemPlace}>
                <Mono>{place(problem)}</Mono>
              </span>
            )}
          </div>
          <p>
            <Mono>{problem.message}</Mono>
          </p>
          {problem.hint && (
            <p className={styles.problemMore}>
              <span>Hint</span>
              <Mono>{problem.hint}</Mono>
            </p>
          )}
          {problem.notes.map((note, at) => (
            <p key={at} className={styles.problemMore}>
              <span>Note</span>
              <Mono>{note}</Mono>
            </p>
          ))}
        </li>
      ))}
    </ul>
  );
}
