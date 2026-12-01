// Reject asks once, naming exactly what will be put back and what will be removed.

import { useEffect, useRef } from "react";
import type { KeyboardEvent } from "react";

import { Button, Mono, count } from "../../parts";
import type { FileChange } from "../../backend";
import styles from "./changes.module.css";

export function Confirm({
  files,
  since,
  onConfirm,
  onCancel,
}: {
  files: FileChange[];
  /** "you accepted at 14:02": since when the accepted state is. */
  since: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const dialog = useRef<HTMLDivElement>(null);
  // The safe choice has the focus.
  useEffect(() => dialog.current?.querySelector<HTMLButtonElement>("[data-keep]")?.focus(), []);

  const writeBack = files.filter((file) => file.change !== "added" && file.can_put_back);
  const remove = files.filter((file) => file.change === "added");
  const cannot = files.filter((file) => !file.can_put_back);
  const touched = writeBack.length + remove.length;

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") onCancel();
  };

  return (
    <div className={styles.backdrop} onKeyDown={onKeyDown}>
      <div ref={dialog} role="dialog" aria-modal="true" aria-labelledby="reject-title" className={styles.dialog}>
        <h2 id="reject-title">
          Put {count(touched, "file")} back as {touched === 1 ? "it was" : "they were"} when {since}?
        </h2>
        {writeBack.length > 0 && (
          <>
            <p>Written back:</p>
            <ul className={styles.paths}>
              {writeBack.map((file) => (
                <li key={file.path}>
                  <Mono>{file.path}</Mono>
                </li>
              ))}
            </ul>
          </>
        )}
        {remove.length > 0 && (
          <>
            <p>Removed, because added since:</p>
            <ul className={styles.paths}>
              {remove.map((file) => (
                <li key={file.path}>
                  <Mono>{file.path}</Mono>
                </li>
              ))}
            </ul>
          </>
        )}
        {cannot.length > 0 && (
          <p className={styles.note}>
            Left as {cannot.length === 1 ? "it is" : "they are"}, as the studio did not keep the accepted version:{" "}
            {cannot.map((file) => (
              <Mono key={file.path}>{file.path} </Mono>
            ))}
          </p>
        )}
        <p className={styles.note}>Nothing else in the project is touched.</p>
        <div className={styles.dialogTools}>
          <Button data-keep onClick={onCancel}>
            Keep them
          </Button>
          <Button onClick={onConfirm} disabled={touched === 0}>
            Put {touched === 1 ? "it" : "them"} back
          </Button>
        </div>
      </div>
    </div>
  );
}
