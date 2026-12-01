// The few parts every screen uses. A screen builds from these and from the
// tokens, so that the studio reads as one thing.

import { useEffect, useRef, useState } from "react";
import type { ButtonHTMLAttributes, ReactNode } from "react";

import type { Answer, Failure, ImageRef } from "../backend";
import { useStudio } from "../state/studio";
import styles from "./parts.module.css";

export { Icon } from "./icons";
export type { IconName } from "./icons";

/** Words the engine or an agent printed: a state hash, a code, a file name, a command, a number. */
export function Mono({ children, title }: { children: ReactNode; title?: string }) {
  return (
    <span className={styles.mono} title={title}>
      {children}
    </span>
  );
}

export type StateName = "passed" | "failed" | "waiting" | "not_yet";

const SIGNS: Record<StateName, ReactNode> = {
  passed: <path d="M2.5 6.4 5 8.9 9.6 3.4" fill="none" stroke="currentColor" strokeWidth="1.8" />,
  failed: <path d="M3 3 9 9 M9 3 3 9" fill="none" stroke="currentColor" strokeWidth="1.8" />,
  waiting: <path d="M3.4 2.6v6.8 M8.6 2.6v6.8" fill="none" stroke="currentColor" strokeWidth="1.8" />,
  not_yet: <circle cx="6" cy="6" r="3.6" fill="none" stroke="currentColor" strokeWidth="1.5" />,
};

/**
 * A state, told by a sign and a word as well as by a colour: passed or live,
 * failed, waiting for the producer, not yet. The word is the children.
 */
export function State({ state, children }: { state: StateName; children: ReactNode }) {
  return (
    <span className={`${styles.state} ${styles[state]}`} data-state={state}>
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
        {SIGNS[state]}
      </svg>
      {children}
    </span>
  );
}

/** A control. It never wears a state's colour. */
export function Button({
  quiet,
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { quiet?: boolean }) {
  const classes = [styles.button, quiet ? styles.quiet : "", className ?? ""].join(" ").trim();
  return <button type="button" className={classes} {...rest} />;
}

/** A page or a panel with nothing to show, saying so in words. */
export function Empty({ title, children, centered }: { title?: string; children?: ReactNode; centered?: boolean }) {
  return (
    <div className={`${styles.empty} ${centered ? styles.emptyCentered : ""}`}>
      {title && <h2>{title}</h2>}
      {children}
    </div>
  );
}

/** Why an answer could not be had, with what to do about it when the studio knows. */
export function FailureNote({ failure }: { failure: Failure }) {
  return (
    <Empty title="This could not be shown">
      <p>
        <State state="failed">Failed</State>
      </p>
      <p>{failure.message}</p>
      {failure.hint && <p className={styles.hint}>{failure.hint}</p>}
    </Empty>
  );
}

/**
 * Shows an answer in each of its states, the same way on every screen:
 * not known yet, unanswered (said in words, never an empty panel), failed, or the value.
 */
export function AnswerView<T>({
  answer,
  waiting = "Asking the engine…",
  children,
}: {
  answer: Answer<T> | null;
  waiting?: string;
  children: (value: T) => ReactNode;
}) {
  if (answer === null) {
    return (
      <Empty>
        <State state="not_yet">{waiting}</State>
      </Empty>
    );
  }
  if (answer.status === "unanswered") {
    return (
      <Empty title="Nothing to show here">
        <p>{answer.reason}</p>
      </Empty>
    );
  }
  if (answer.status === "failed") return <FailureNote failure={answer.error} />;
  return <>{children(answer.value)}</>;
}

/**
 * The address of a picture, asked of the core. Null while loading; false when it cannot be had.
 *
 * The same name can hold a new picture after a run of the playtests or a change of the files,
 * so the picture is asked for again then. The one before stays on screen until the new one is
 * here; a picture under another name does not.
 */
export function useImage(ref: ImageRef | null | undefined): string | null | false {
  const { backend, picturesEpoch } = useStudio();
  const [url, setUrl] = useState<string | null | false>(null);
  const held = useRef<{ name: string; release: () => void } | null>(null);
  const store = ref?.store;
  const path = ref?.path;

  useEffect(() => {
    const letGo = () => {
      held.current?.release();
      held.current = null;
    };
    if (!store || !path) {
      letGo();
      setUrl(false);
      return;
    }
    const name = `${store}/${path}`;
    if (held.current?.name !== name) {
      letGo();
      setUrl(null);
    }
    let gone = false;
    void backend.image({ store, path }).then((loaded) => {
      if (gone) {
        loaded?.release();
        return;
      }
      letGo();
      if (loaded) held.current = { name, release: loaded.release };
      setUrl(loaded ? loaded.url : false);
    });
    return () => {
      gone = true;
    };
  }, [backend, store, path, picturesEpoch]);

  // The last picture is let go when its place on screen is.
  useEffect(() => () => held.current?.release(), []);

  return url;
}

/** A picture from the game. `alt` says what it is a picture of. */
export function Picture({
  image,
  alt,
  width,
  height,
  className,
}: {
  image: ImageRef | null | undefined;
  alt: string;
  width?: number;
  height?: number;
  className?: string;
}) {
  const url = useImage(image);
  const ratio = width && height ? `${width} / ${height}` : undefined;
  if (!url) {
    return (
      <div className={`${styles.pictureMissing} ${className ?? ""}`} style={{ aspectRatio: ratio }} role="img" aria-label={alt}>
        {url === null ? "Loading the picture…" : "No picture"}
      </div>
    );
  }
  return <img className={`${styles.picture} ${className ?? ""}`} src={url} alt={alt} width={width} height={height} draggable={false} />;
}

function isBranch(value: unknown): value is Record<string, unknown> | unknown[] {
  return typeof value === "object" && value !== null;
}

function leaf(value: unknown): string {
  return typeof value === "string" ? JSON.stringify(value) : String(value);
}

/** A short value shown on one line: a number, a word, a small list of them. */
function isShort(value: unknown): boolean {
  if (!isBranch(value)) return true;
  if (!Array.isArray(value)) return Object.keys(value).length === 0;
  return value.length <= 8 && value.every((item) => !isBranch(item));
}

function TreeRow({ name, value, depth }: { name: string; value: unknown; depth: number }) {
  const [open, setOpen] = useState(depth < 1);
  if (isShort(value)) {
    const text = Array.isArray(value) ? `[${value.map(leaf).join(", ")}]` : isBranch(value) ? "{}" : leaf(value);
    return (
      <li>
        <span className={styles.treeKey}>{name}</span> {text}
      </li>
    );
  }
  const entries = Array.isArray(value) ? value.map((item, index) => [String(index), item] as const) : Object.entries(value as object);
  return (
    <li>
      <button type="button" className={styles.treeToggle} aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? "▾" : "▸"} <span className={styles.treeKey}>{name}</span>{" "}
        {!open && <span className={styles.treeCount}>{Array.isArray(value) ? `${entries.length} items` : `${entries.length} keys`}</span>}
      </button>
      {open && (
        <ul className={styles.tree}>
          {entries.map(([key, item]) => (
            <TreeRow key={key} name={key} value={item} depth={depth + 1} />
          ))}
        </ul>
      )}
    </li>
  );
}

/**
 * Whatever the engine gave, as a tree: every key and value as they are.
 * The screens assume nothing about its shape.
 */
export function Tree({ value }: { value: Record<string, unknown> }) {
  const entries = Object.entries(value);
  if (entries.length === 0) return <p className={styles.hint}>Nothing.</p>;
  return (
    <ul className={styles.tree}>
      {entries.map(([key, item]) => (
        <TreeRow key={key} name={key} value={item} depth={0} />
      ))}
    </ul>
  );
}

/** "1 playtest", "7 playtests". */
export function count(n: number, one: string, many = `${one}s`): string {
  return `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;
}

/** A time the engine took, as it is worth reading: "5.4 ms", "96 ms", "1.3 s". */
export function took(ms: number): string {
  if (ms < 10) return `${ms.toFixed(1)} ms`;
  if (ms < 1000) return `${Math.round(ms)} ms`;
  return `${(ms / 1000).toFixed(1)} s`;
}
