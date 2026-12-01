// One group of changes: who made them and when, the playtests on both sides, and
// the files with both sides. Accept or reject the group, or reject one file.

import { useEffect, useRef, useState } from "react";

import { Button, Mono, count } from "../../parts";
import type { ChangeGroup, FileChange } from "../../backend";
import { useStudio } from "../../state/studio";
import styles from "./changes.module.css";
import { Evidence } from "./Evidence";
import { groupLabel, groupTime, groupTitle, size } from "./model";
import { Sides } from "./Sides";

const CHANGE_SIGN = { added: "+", removed: "−", changed: "~" } as const;

function sizes(file: FileChange): string {
  if (file.size_before === null) return file.size_after === null ? "" : size(file.size_after);
  if (file.size_after === null) return size(file.size_before);
  return file.size_before === file.size_after ? size(file.size_after) : `${size(file.size_before)} → ${size(file.size_after)}`;
}

/** What another screen asked Changes to bring into view: a request's group, or one file, opened. */
export interface Wanted {
  request?: string;
  file?: string;
}

function FileRow({
  file,
  groups,
  busy,
  onReject,
  wanted,
}: {
  file: FileChange;
  groups: ChangeGroup[];
  busy: boolean;
  onReject: (files: FileChange[]) => void;
  /** Opened and brought into view: another screen asked for this file. */
  wanted: boolean;
}) {
  const [open, setOpen] = useState(wanted);
  const row = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (wanted) row.current?.scrollIntoView?.({ block: "nearest" });
  }, [wanted]);
  return (
    <li ref={row} className={styles.file} data-wanted={wanted || undefined}>
      <div className={styles.fileHead}>
        <button type="button" className={styles.fileToggle} aria-expanded={open} onClick={() => setOpen(!open)}>
          <span className={styles.caret} aria-hidden="true">
            {open ? "▾" : "▸"}
          </span>
          <span className={styles.changeWord}>
            <span aria-hidden="true">{CHANGE_SIGN[file.change]}</span> {file.change}
          </span>{" "}
          <Mono>{file.path}</Mono> <span className={styles.size}>{sizes(file)}</span>
        </button>
        <Button
          rank="danger"
          sign="back"
          className={styles.fileReject}
          aria-label={`Reject ${file.path}…`}
          disabled={busy || !file.can_put_back}
          onClick={() => onReject([file])}
        >
          Reject…
        </Button>
      </div>
      {file.earlier.length > 0 && (
        <p className={styles.note}>
          Also changed {file.earlier.map((id) => groupLabel(groups.find((group) => group.id === id))).join(", then ")}.
          Putting it back undoes that too.
        </p>
      )}
      {!file.can_put_back && (
        <p className={styles.note}>The studio did not keep the accepted version: it was too large, so it cannot be put back.</p>
      )}
      {open && <Sides file={file} />}
    </li>
  );
}

export function Group({
  group,
  groups,
  busy,
  onAccept,
  onReject,
  wanted,
}: {
  group: ChangeGroup;
  wanted: Wanted;
  /** Every group, to name the ones a file was changed in before. */
  groups: ChangeGroup[];
  busy: boolean;
  onAccept: (files: FileChange[]) => void;
  onReject: (files: FileChange[]) => void;
}) {
  const { playtests, playtestsRunning } = useStudio();
  const files = group.files;
  const here = wanted.request !== undefined && group.request?.id === wanted.request;
  const box = useRef<HTMLElement>(null);
  useEffect(() => {
    if (here) box.current?.scrollIntoView?.({ block: "start" });
  }, [here]);
  return (
    <article
      ref={box}
      data-wanted={here || undefined}
      className={styles.group} aria-label={group.request ? `${groupTitle(group)}: ${group.request.words}` : groupTitle(group)}>
      <header className={styles.groupHead}>
        <div className={styles.groupWho}>
          <h2>{groupTitle(group)}</h2>
          {group.request && <blockquote className={styles.words}>{group.request.words}</blockquote>}
          <p className={styles.groupTime}>
            {groupTime(group)} · {count(files.length, "file")} changed
          </p>
        </div>
        <div className={styles.groupTools}>
          <Button disabled={busy} onClick={() => onAccept(files)}>
            {files.length === 1 ? "Accept this file" : `Accept these ${count(files.length, "file")}`}
          </Button>
          <Button rank="danger" sign="back" className={styles.apart} disabled={busy} onClick={() => onReject(files)}>
            {files.length === 1 ? "Reject this file…" : `Reject these ${count(files.length, "file")}…`}
          </Button>
        </div>
      </header>
      <Evidence before={group.before} after={group.after} now={playtests} nowRunning={playtestsRunning} />
      <section aria-label="Files">
        <h3>Files</h3>
        <ul className={styles.files}>
          {files.map((file) => (
            <FileRow
              key={file.path}
              file={file}
              groups={groups}
              busy={busy}
              onReject={onReject}
              wanted={wanted.file === file.path}
            />
          ))}
        </ul>
      </section>
    </article>
  );
}
