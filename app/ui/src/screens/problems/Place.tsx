// The place: the file's own text around the problem, to read. Nothing is edited here.

import { useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";

import type { Answer, Diagnostic, FileText } from "../../backend";
import { Button, State } from "../../parts";
import { around, caretPad, linesOf, stateOf } from "./model";
import styles from "./problems.module.css";

function Lines({ lines, first, last, problem }: { lines: string[]; first: number; last: number; problem: Diagnostic }) {
  const { line, column, severity } = problem;
  return (
    <div className={styles.lines} data-state={stateOf(severity)} style={{ "--digits": String(lines.length).length } as CSSProperties}>
      {lines.slice(first - 1, last).map((text, offset) => {
        const number = first + offset;
        const marked = number === line;
        return (
          <div key={number}>
            <div className={styles.line} data-line={number} data-marked={marked || undefined}>
              <span className={styles.gutter}>
                <span className={styles.sign} aria-hidden="true">
                  {marked ? "▸" : ""}
                </span>
                <span className={styles.number}>{number}</span>
              </span>
              {marked && <span className={styles.forReaders}>marked line: </span>}
              <span className={styles.text}>{text}</span>
            </div>
            {marked && column !== null && (
              <div className={styles.caretLine} aria-hidden="true">
                <span className={styles.gutter}>
                  <span className={styles.sign} />
                  <span className={styles.number} />
                </span>
                <span className={styles.text}>
                  {caretPad(text, column)}
                  <span className={styles.caret} data-caret="">
                    ^
                  </span>
                </span>
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}

/** Give this a `key` for the problem, so that each one starts with the lines around it. */
export function Place({ problem, file }: { problem: Diagnostic; file: Answer<FileText> | null }) {
  const [whole, setWhole] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const lines = file?.status === "ok" ? linesOf(file.value.text) : null;
  const ready = lines !== null;
  const { line, column } = problem;

  // Bring the marked line and its column into the box, without moving the page around it.
  useLayoutEffect(() => {
    const view = box.current;
    if (!view) return;
    const marked = view.querySelector<HTMLElement>("[data-marked]");
    view.scrollTop = marked ? Math.max(0, marked.offsetTop - view.clientHeight / 2) : 0;
    const caret = view.querySelector<HTMLElement>("[data-caret]");
    // Only a column that would be out of sight moves the box, and no further than leaves some text after it.
    view.scrollLeft = caret && caret.offsetLeft > view.clientWidth - 48 ? caret.offsetLeft - view.clientWidth * 0.7 : 0;
  }, [whole, ready, line, column]);

  const [first, last] = lines ? around(line, lines.length) : [1, 1];
  const more = lines !== null && (first > 1 || last < lines.length);

  return (
    <section className={styles.section} aria-label="The place">
      <div className={styles.placeHead}>
        <h3>The place</h3>
        <span className={`${styles.mono} ${styles.placeFile}`}>{problem.file}</span>
        {more && (
          <Button quiet onClick={() => setWhole(!whole)}>
            {whole ? "Show less of the file" : "Show the whole file"}
          </Button>
        )}
      </div>
      {file === null ? (
        <p className={styles.quiet}>Reading the file…</p>
      ) : file.status === "unanswered" ? (
        <p className={styles.quiet}>{file.reason}</p>
      ) : file.status === "failed" ? (
        <p className={styles.quiet}>
          <State state="failed">The file was not read</State> {file.error.message}
          {file.error.hint && ` ${file.error.hint}`}
        </p>
      ) : (
        lines && (
          <>
            {line !== null && line > lines.length && (
              <p className={styles.quiet}>
                Line <span className={styles.mono}>{line}</span> is past the end of the file as it is now.
              </p>
            )}
            <div ref={box} className={styles.code} role="group" aria-label="The file's text" tabIndex={0}>
              <Lines lines={lines} first={whole ? 1 : first} last={whole ? lines.length : last} problem={problem} />
            </div>
          </>
        )
      )}
    </section>
  );
}
