// The selected problem, where the producer reads: what is wrong, where, what the
// engine suggests, what the code means, and the place in the file.

import { useLayoutEffect, useRef } from "react";

import type { Answer, Explanation, FileText } from "../../backend";
import { AskAgent, State } from "../../parts";
import { paragraphs, placeOf, stateOf } from "./model";
import type { Entry } from "./model";
import { Place } from "./Place";
import styles from "./problems.module.css";

function Meaning({ code, answer }: { code: string; answer: Answer<Explanation> | null }) {
  return (
    <section className={styles.section} aria-label="What the code means">
      <h3>
        What <span className={`${styles.mono} ${styles.asPrinted}`}>{code}</span> means
      </h3>
      {answer === null ? (
        <p className={styles.quiet}>Asking the engine…</p>
      ) : answer.status === "unanswered" ? (
        <p className={styles.quiet}>No explanation. {answer.reason}</p>
      ) : answer.status === "failed" ? (
        <p className={styles.quiet}>
          The explanation could not be had. {answer.error.message}
          {answer.error.hint && ` ${answer.error.hint}`}
        </p>
      ) : (
        <>
          {answer.value.title && <p className={`${styles.mono} ${styles.meaningTitle}`}>{answer.value.title}</p>}
          <p className={`${styles.mono} ${styles.meaningText}`}>{paragraphs(answer.value.text)}</p>
        </>
      )}
    </section>
  );
}

export function ProblemDetail({
  entry,
  explanation,
  file,
}: {
  entry: Entry;
  explanation: Answer<Explanation> | null;
  file: Answer<FileText> | null;
}) {
  const view = useRef<HTMLDivElement>(null);
  const problem = entry.diagnostic;
  const place = placeOf(problem);

  // Another problem is read from its start.
  useLayoutEffect(() => {
    if (view.current) view.current.scrollTop = 0;
  }, [entry.key]);

  return (
    <div ref={view} className={styles.detail} role="region" aria-label="The selected problem" tabIndex={0}>
      <header className={styles.section}>
        <div className={styles.kind}>
          <State state={stateOf(problem.severity)}>{problem.severity}</State> <span className={styles.mono}>{problem.code}</span>
        </div>
        <h2 className={`${styles.mono} ${styles.message}`}>{problem.message}</h2>
        {place === null ? (
          <p className={styles.quiet}>This problem names no file. It is about the project.</p>
        ) : (
          <p className={`${styles.mono} ${styles.where}`}>{place}</p>
        )}
        <div className={styles.asks}>
          <AskAgent about="problem" />
        </div>
      </header>

      {problem.hint && (
        <section className={`${styles.section} ${styles.hint}`} aria-label="Hint from the engine">
          <h3>Hint from the engine</h3>
          <p className={`${styles.mono} ${styles.hintText}`}>{problem.hint}</p>
        </section>
      )}

      {problem.notes.length > 0 && (
        <section className={styles.section} aria-label="Notes">
          <h3>Notes</h3>
          <ul className={styles.notes}>
            {problem.notes.map((note, index) => (
              <li key={index} className={styles.mono}>
                {note}
              </li>
            ))}
          </ul>
        </section>
      )}

      <Meaning code={problem.code} answer={explanation} />

      {problem.file !== null && <Place key={entry.key} problem={problem} file={file} />}
    </div>
  );
}
