// Which moment to show: the playtest that drives the run, and the frame.

import { useEffect, useRef, useState } from "react";

import type { Moment } from "../../backend";
import { Button } from "../../parts";
import { useStudio } from "../../state/studio";
import styles from "./world.module.css";

/** How long a pause in typing means "that is the frame". */
const PAUSE = 400;

/** The frame a text says: null for the last one, undefined when it says none. */
function parseFrame(text: string): number | null | undefined {
  const trimmed = text.trim();
  if (trimmed === "") return null;
  const frame = Number(trimmed);
  return /^\d+$/.test(trimmed) && Number.isSafeInteger(frame) ? frame : undefined;
}

const written = (frame: number | null) => (frame === null ? "" : String(frame));

function FrameField({
  frame,
  answered,
  emptyMeans,
  onFrame,
}: {
  /** The frame asked for; null for the last one. */
  frame: number | null;
  /** The frame the engine answered with, when it has answered this moment. */
  answered: number | null;
  emptyMeans: string;
  onFrame: (frame: number | null) => void;
}) {
  const [text, setText] = useState(written(frame));
  const pending = useRef<ReturnType<typeof setTimeout>>(undefined);
  const apply = useRef(onFrame);
  useEffect(() => {
    apply.current = onFrame;
  });
  const cancel = () => clearTimeout(pending.current);
  useEffect(() => cancel, []);
  useEffect(() => {
    setText((old) => (parseFrame(old) === frame ? old : written(frame)));
  }, [frame]);

  const commit = (value: string) => {
    cancel();
    const next = parseFrame(value);
    if (next !== undefined && next !== frame) apply.current(next);
  };
  const type = (value: string) => {
    setText(value);
    cancel();
    pending.current = setTimeout(() => commit(value), PAUSE);
  };
  const base = frame ?? answered;
  const step = (by: number) => {
    if (base === null) return;
    cancel();
    const next = Math.max(0, base + by);
    setText(String(next));
    apply.current(next);
  };
  const wrong = parseFrame(text) === undefined;

  return (
    <div className={styles.frame}>
      <label className={styles.frameLabel}>
        Frame
        <input
          className={styles.frameInput}
          inputMode="numeric"
          autoComplete="off"
          spellCheck={false}
          placeholder={emptyMeans}
          aria-invalid={wrong}
          title={`A whole number. Empty means ${emptyMeans === "last" ? "the playtest's last frame" : "the start"}.`}
          value={text}
          onChange={(event) => type(event.target.value)}
          onKeyDown={(event) => event.key === "Enter" && commit(text)}
          onBlur={() => commit(text)}
        />
      </label>
      <Button aria-label="Step back one frame" title="Step back one frame" disabled={base === null || base === 0} onClick={() => step(-1)}>
        ‹
      </Button>
      <Button aria-label="Step forward one frame" title="Step forward one frame" disabled={base === null} onClick={() => step(1)}>
        ›
      </Button>
      <span className={styles.wrong} role="alert">
        {wrong ? "A whole number" : ""}
      </span>
    </div>
  );
}

export function MomentControls({
  moment,
  answered,
  onMoment,
}: {
  moment: Moment;
  answered: number | null;
  onMoment: (moment: Moment) => void;
}) {
  const { playtests } = useStudio();
  const known = playtests?.status === "ok" ? playtests.value.playtests : [];
  const { playtest, scene } = moment;
  const unlisted = playtest !== null && !known.some((candidate) => candidate.path === playtest);
  // Opened from elsewhere at the start of a scene that is not the main one.
  const otherScene = playtest === null && scene !== null;

  return (
    <>
      <select
        className={`${styles.select} ${playtest === null ? "" : styles.printed}`}
        aria-label="Playtest"
        value={playtest ?? (otherScene ? "@scene" : "")}
        onChange={(event) => onMoment({ playtest: event.target.value || null, scene: null, frame: null })}
      >
        <option value="">The start of the main scene</option>
        {otherScene && <option value="@scene">The start of {scene}</option>}
        {known.map((candidate) => (
          <option key={candidate.path} value={candidate.path}>
            {candidate.name}
          </option>
        ))}
        {unlisted && <option value={playtest}>{playtest}</option>}
        {playtests?.status !== "ok" && (
          <option disabled>{playtests === null ? "Playtests are not known yet" : "No list of playtests"}</option>
        )}
      </select>
      <FrameField
        // Another run starts with an empty field and nothing half typed.
        key={JSON.stringify([playtest, scene])}
        frame={moment.frame}
        answered={answered}
        emptyMeans={playtest === null ? "start" : "last"}
        onFrame={(frame) => onMoment({ ...moment, frame })}
      />
    </>
  );
}
