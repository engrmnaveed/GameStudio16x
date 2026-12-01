// One reference picture of a playtest beside what the game draws now.
//
// When they differ: Reference, Now and Difference, in that order, at one size.
// The eye compares them side by side, or by flipping the first two in place.

import { useEffect, useState } from "react";
import type { ReactNode } from "react";

import { AskAgent, Button, Mono, Picture, State, useImage } from "../../parts";
import type { StateName } from "../../parts";
import type { ImageRef, PictureCheck } from "../../backend";
import styles from "./playtests.module.css";
import { number } from "./results";

function pixels(check: PictureCheck): ReactNode {
  return (
    <>
      <Mono>{number(check.diff_pixels)}</Mono> of <Mono>{number(check.total_pixels)}</Mono> pixels differ (allowed:{" "}
      <Mono>{number(check.allowed_diff_pixels)}</Mono>)
    </>
  );
}

function verdict(check: PictureCheck): { state: StateName; words: ReactNode } {
  switch (check.status) {
    case "match":
      return {
        state: "passed",
        words: check.diff_pixels === 0 ? "the same picture" : <>within what is allowed: {pixels(check)}</>,
      };
    case "mismatch":
      return { state: "failed", words: pixels(check) };
    case "missing":
      return { state: "waiting", words: "there is no reference picture yet" };
    default:
      return {
        state: "not_yet",
        words: (
          <>
            the engine says <Mono>{check.status_word}</Mono>
          </>
        ),
      };
  }
}

interface Shown {
  label: string;
  image: ImageRef | null;
}

/** The pictures worth showing for this check, in their order. */
function shown(check: PictureCheck, flipped: boolean): Shown[] {
  const reference = { label: "Reference", image: check.reference };
  const now = { label: "Now", image: check.actual };
  const difference = { label: "Difference", image: check.difference };
  if (check.status === "match") return [reference];
  if (check.status === "mismatch") return [...(flipped ? [now, reference] : [reference, now]), difference];
  // Neither the same nor different: whatever pictures there are.
  const there = check.status === "missing" ? [now, difference] : [reference, now, difference];
  return there.filter((picture) => picture.image !== null);
}

const ALT: Record<string, string> = {
  Reference: "the reference picture",
  Now: "what the game draws now",
  Difference: "the difference, marked",
};

/** How long the flash lasts: the longer of the motion tokens. */
const FLASH_MS = 180;

/**
 * The difference, shown once over Now when the block first appears, and not at
 * all under reduced motion (the style hides it). A timer takes it away, not an
 * animation: a window that is not drawing runs no animation, and Now must never
 * be left showing the difference.
 */
function Flash({ image }: { image: ImageRef }) {
  const url = useImage(image);
  const [done, setDone] = useState(false);

  useEffect(() => {
    if (!url) return;
    const timer = setTimeout(() => setDone(true), FLASH_MS);
    return () => clearTimeout(timer);
  }, [url]);

  if (!url || done) return null;
  return <img className={styles.flash} src={url} alt="" aria-hidden="true" />;
}

export function PictureBlock({ playtest, run, check }: { playtest: string; run: number; check: PictureCheck }) {
  const [flipped, setFlipped] = useState(false);
  const { state, words } = verdict(check);
  const pictures = shown(check, flipped);
  const canFlip = check.status === "mismatch" && check.actual !== null;

  return (
    <section className={styles.block} aria-label={`Frame ${check.frame}`}>
      <header className={styles.blockHead}>
        <h4>
          Frame <Mono>{check.frame}</Mono>
        </h4>
        <State state={state}>
          <span>{words}</span>
        </State>
        {canFlip && (
          <Button className={styles.flip} aria-pressed={flipped} onClick={() => setFlipped(!flipped)}>
            {flipped ? "Flipped: put them back" : "Flip Reference and Now"}
          </Button>
        )}
        {check.status === "mismatch" && <AskAgent about="difference" rank="quiet" />}
      </header>
      {pictures.length > 0 && (
        <div className={pictures.length === 1 ? styles.alone : styles.sideBySide}>
          {pictures.map(({ label, image }) => (
            <figure key={label} className={styles.figure}>
              <figcaption>{label}</figcaption>
              <div className={styles.frame}>
                <Picture
                  key={`${run}:${image?.path ?? ""}`}
                  image={image}
                  alt={`${playtest}, frame ${check.frame}: ${ALT[label]}`}
                  className={styles.framePicture}
                />
                {label === "Now" && !flipped && check.status === "mismatch" && check.difference && (
                  <Flash image={check.difference} />
                )}
              </div>
            </figure>
          ))}
        </div>
      )}
    </section>
  );
}
