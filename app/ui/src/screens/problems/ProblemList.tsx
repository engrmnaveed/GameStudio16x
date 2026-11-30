// The dense list on the left: every problem, under the file it is in.

import { useEffect, useRef } from "react";
import type { KeyboardEvent } from "react";

import { State } from "../../parts";
import { stateOf } from "./model";
import type { Entry, FileGroup } from "./model";
import styles from "./problems.module.css";

function Where({ line, column }: { line: number | null; column: number | null }) {
  if (line === null) return null;
  return (
    <span className={styles.rowAt}>
      {column === null ? (
        <>
          line <span className={styles.mono}>{line}</span>
        </>
      ) : (
        <span className={styles.mono}>
          {line}:{column}
        </span>
      )}
    </span>
  );
}

function Row({
  entry,
  selected,
  fresh,
  onSelect,
}: {
  entry: Entry;
  selected: boolean;
  fresh: boolean;
  onSelect: (key: string) => void;
}) {
  const { severity, code, message, line, column } = entry.diagnostic;
  return (
    <div
      role="option"
      aria-selected={selected}
      tabIndex={selected ? 0 : -1}
      className={fresh ? `${styles.row} ${styles.fresh}` : styles.row}
      data-new={fresh || undefined}
      onClick={() => onSelect(entry.key)}
    >
      <span className={styles.rowHead}>
        <State state={stateOf(severity)}>{severity}</State> <span className={`${styles.mono} ${styles.rowCode}`}>{code}</span>{" "}
        <Where line={line} column={column} />
      </span>{" "}
      <span className={`${styles.mono} ${styles.rowMessage}`}>{message}</span>
    </div>
  );
}

export function ProblemList({
  groups,
  selected,
  fresh,
  onSelect,
}: {
  groups: FileGroup[];
  /** The key of the selected problem. */
  selected: string;
  /** The keys of the problems that arrived with the last change. */
  fresh: ReadonlySet<string>;
  onSelect: (key: string) => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  const order = groups.flatMap((group) => group.entries);

  // A selection made elsewhere is brought into view.
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [selected]);

  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const at = order.findIndex((entry) => entry.key === selected);
    const wanted = { ArrowUp: at - 1, ArrowDown: at + 1, Home: 0, End: order.length - 1 }[event.key];
    if (wanted === undefined) return;
    event.preventDefault();
    const next = Math.min(Math.max(wanted, 0), order.length - 1);
    const entry = order[next];
    if (!entry) return;
    onSelect(entry.key);
    list.current?.querySelectorAll<HTMLElement>('[role="option"]')[next]?.focus();
  };

  return (
    <div ref={list} className={styles.list} role="listbox" aria-label="Problems by file" onKeyDown={move}>
      {groups.map((group) => (
        <div key={group.file ?? ""} role="group" aria-label={group.file ?? "The project"}>
          <div role="presentation" className={styles.groupHead}>
            {group.file === null ? (
              <span>The project</span>
            ) : (
              <span className={`${styles.mono} ${styles.groupFile}`}>{group.file}</span>
            )}{" "}
            <span className={styles.groupCount}>{group.entries.length}</span>
          </div>
          {group.entries.map((entry) => (
            <Row key={entry.key} entry={entry} selected={entry.key === selected} fresh={fresh.has(entry.key)} onSelect={onSelect} />
          ))}
        </div>
      ))}
    </div>
  );
}
