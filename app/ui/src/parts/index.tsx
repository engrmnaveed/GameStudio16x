// The few parts every screen uses. A screen builds from these and from the
// tokens, so that the studio reads as one thing.

import { useEffect, useId, useRef, useState } from "react";
import type { ButtonHTMLAttributes, KeyboardEvent, ReactNode } from "react";

import type { Answer, Failure, ImageRef } from "../backend";
import { useStudio } from "../state/studio";
import styles from "./parts.module.css";
import { TERMS } from "./terms";
import type { TermName } from "./terms";

import { Icon } from "./icons";
export { Icon } from "./icons";
export type { IconName } from "./icons";
export { TERMS } from "./terms";
export type { TermName } from "./terms";

/** Words the engine or an agent printed: a state hash, a code, a file name, a command, a number. */
export function Mono({ children, title }: { children: ReactNode; title?: string }) {
  return (
    <span className={styles.mono} title={title}>
      {children}
    </span>
  );
}

/**
 * passed or live, failed, waiting for the producer, not yet; and working: something is being
 * done now (aqua, as live is), told by a sign that steps.
 */
export type StateName = "passed" | "failed" | "waiting" | "not_yet" | "working";

const SIGNS: Record<StateName, ReactNode> = {
  passed: <path d="M2.5 6.4 5 8.9 9.6 3.4" fill="none" stroke="currentColor" strokeWidth="1.8" />,
  failed: <path d="M3 3 9 9 M9 3 3 9" fill="none" stroke="currentColor" strokeWidth="1.8" />,
  waiting: <path d="M3.4 2.6v6.8 M8.6 2.6v6.8" fill="none" stroke="currentColor" strokeWidth="1.8" />,
  not_yet: <circle cx="6" cy="6" r="3.6" fill="none" stroke="currentColor" strokeWidth="1.5" />,
  // Three blocks lit one after another, in steps. Still under reduced motion.
  working: (
    <>
      <rect className={styles.step} x="0.8" y="4.2" width="2.8" height="3.6" fill="currentColor" />
      <rect className={styles.step} x="4.6" y="4.2" width="2.8" height="3.6" fill="currentColor" />
      <rect className={styles.step} x="8.4" y="4.2" width="2.8" height="3.6" fill="currentColor" />
    </>
  ),
};

/**
 * A state, told by a sign and a word as well as by a colour: passed or live,
 * failed, waiting for the producer, not yet, working. The word is the children.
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

/**
 * How much a button asks to be pressed. One `primary` at most in sight: the first action of the
 * view. `secondary` is the rest; `quiet` is words only. `danger` undoes or stops something: it
 * has its own sign, is never primary and never the default focus. None wears a state's colour.
 */
export type Rank = "primary" | "secondary" | "quiet" | "danger";

const DANGER_SIGNS = {
  /** Puts files back as they were. */
  back: <path d="M4.2 2.6 1.8 5l2.4 2.4 M2 5h5.4a3 3 0 0 1 0 6H5" fill="none" stroke="currentColor" strokeWidth="1.5" />,
  /** Stops what runs. */
  stop: <rect x="2.6" y="2.6" width="6.8" height="6.8" rx="1" fill="currentColor" />,
};

/** A control. It never wears a state's colour. */
export function Button({
  quiet,
  rank,
  sign,
  large,
  className,
  children,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  /** The same as `rank="quiet"`. */
  quiet?: boolean;
  rank?: Rank;
  /** A dangerous button's sign: what it does to the project. */
  sign?: keyof typeof DANGER_SIGNS;
  /** The taller size, for a primary action that stands on its own. */
  large?: boolean;
}) {
  const shown = rank ?? (quiet ? "quiet" : "secondary");
  const classes = [styles.button, styles[shown], large ? styles.large : "", className ?? ""].join(" ").trim();
  return (
    <button type="button" className={classes} data-rank={shown} {...rest}>
      {sign && (
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true" className={styles.sign}>
          {DANGER_SIGNS[sign]}
        </svg>
      )}
      {children}
    </button>
  );
}

/**
 * A page or a panel with nothing to show, saying so in words: what the place is for or why it is
 * empty, and the one next step when there is one.
 */
export function Empty({
  title,
  children,
  centered,
  action,
}: {
  title?: string;
  children?: ReactNode;
  centered?: boolean;
  action?: ReactNode;
}) {
  return (
    <div className={`${styles.empty} ${centered ? styles.emptyCentered : ""}`}>
      {title && <h2>{title}</h2>}
      {children}
      {action && <div className={styles.emptyAction}>{action}</div>}
    </div>
  );
}

/** Why an answer could not be had, with what to do about it when the studio knows. */
export function FailureNote({ failure }: { failure: Failure }) {
  return (
    <Empty>
      <State state="failed">Failed</State>
      <p className={styles.lead}>{failure.message}</p>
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
        <State state="working">{waiting}</State>
      </Empty>
    );
  }
  if (answer.status === "unanswered") {
    // The reason is the message: it leads, under a word that says no answer came.
    return (
      <Empty>
        <State state="not_yet">Not answered</State>
        <p className={styles.lead}>{answer.reason}</p>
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
    const loading = url === null;
    return (
      <div
        className={`${loading ? styles.pictureLoading : styles.pictureMissing} ${className ?? ""}`}
        style={{ aspectRatio: ratio }}
        role="img"
        aria-label={alt}
        aria-busy={loading || undefined}
      >
        {loading ? <State state="working">Loading the picture…</State> : "No picture"}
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

/**
 * A word of the studio's own, with "what is this?" beside it: one plain sentence that opens in
 * place, by click or by keys, and closes with Escape or a second press. Nothing is only in a
 * tooltip. `children` is the word as the sentence around it needs it; `name` picks the meaning.
 */
export function Term({ name, children }: { name: TermName; children?: ReactNode }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const question = `What does “${name}” mean?`;
  return (
    <span className={styles.term}>
      <span className={styles.termWord}>{children ?? name}</span>
      <button
        type="button"
        className={styles.termAsk}
        aria-expanded={open}
        aria-controls={id}
        aria-label={question}
        title={question}
        onClick={() => setOpen(!open)}
        onKeyDown={(event) => {
          if (event.key === "Escape" && open) {
            event.stopPropagation();
            setOpen(false);
          }
        }}
      >
        ?
      </button>
      {open && (
        <span id={id} role="note" className={styles.termNote}>
          {TERMS[name]}
        </span>
      )}
    </span>
  );
}

/**
 * A dialog over the window: it keeps the focus until it is answered (Tab goes round inside it),
 * closes on Escape, and gives the focus back to what had it. `initial` picks what has the focus
 * first; the safe choice, never a dangerous one.
 */
export function Dialog({
  label,
  labelledBy,
  onClose,
  children,
  initial,
  className,
}: {
  label: string;
  /** The id of the dialog's own heading, which then names it instead of `label`. */
  labelledBy?: string;
  onClose: () => void;
  children: ReactNode;
  /** A selector inside the dialog for what has the focus first. Default: the first control. */
  initial?: string;
  className?: string;
}) {
  const box = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    const first = (initial && box.current?.querySelector<HTMLElement>(initial)) || focusables(box.current)[0];
    (first ?? box.current)?.focus();
    return () => before?.focus?.();
  }, [initial]);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.stopPropagation();
      close.current();
      return;
    }
    if (event.key !== "Tab") return;
    const all = focusables(box.current);
    if (all.length === 0) return;
    const at = all.indexOf(document.activeElement as HTMLElement);
    const next = event.shiftKey ? (at <= 0 ? all.length - 1 : at - 1) : at === all.length - 1 ? 0 : at + 1;
    event.preventDefault();
    all[next]?.focus();
  };

  return (
    <div className={styles.backdrop} onKeyDown={onKeyDown}>
      <div ref={box} role="dialog"
        aria-modal="true"
        aria-label={labelledBy ? undefined : label}
        aria-labelledby={labelledBy}
        tabIndex={-1} className={`${styles.dialog} ${className ?? ""}`}>
        {children}
      </div>
    </div>
  );
}

function focusables(root: HTMLElement | null): HTMLElement[] {
  if (!root) return [];
  return [
    ...root.querySelectorAll<HTMLElement>('button:not(:disabled), [href], input:not(:disabled), textarea:not(:disabled), select:not(:disabled), [tabindex]:not([tabindex="-1"])'),
  ];
}

/**
 * "Ask the agent about this": opens Agent with what is in view pointed at (the same record an
 * agent's `looking_at` gets), the request box ready. Nothing when the project has no Agent.
 */
export function AskAgent({ about, rank = "secondary" }: { about: string; rank?: Rank }) {
  const { askAgent, can } = useStudio();
  if (!can("agent")) return null;
  return (
    <Button rank={rank} onClick={askAgent}>
      <Icon name="roof" />
      Ask the agent about this {about}
    </Button>
  );
}
