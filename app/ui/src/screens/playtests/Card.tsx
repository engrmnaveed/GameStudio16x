// One playtest in the grid: its name, passed or failed, its state hash and a picture.

import { Mono, Picture, State } from "../../parts";
import type { Playtest } from "../../backend";
import styles from "./playtests.module.css";
import { number, runKey } from "./results";

export function Card({ playtest, selected, onSelect }: { playtest: Playtest; selected: boolean; onSelect: () => void }) {
  const first = playtest.pictures[0];

  return (
    <button type="button" className={styles.card} aria-current={selected ? "true" : undefined} onClick={onSelect}>
      {/* The words come first for a reader; the style puts the picture above or beside them. */}
      <span className={styles.cardWords}>
        <span className={styles.cardHead}>
          <span className={styles.cardName}>
            <Mono title={playtest.name}>{playtest.name}</Mono>
          </span>
          <State state={playtest.ok ? "passed" : "failed"}>{playtest.ok ? "passed" : "failed"}</State>
        </span>
        <span className={styles.cardHash}>
          {playtest.state_hash === null ? "did not load" : <Mono>{playtest.state_hash}</Mono>}
        </span>
        {playtest.loaded && (
          <span className={styles.cardFacts}>
            <Mono>{number(playtest.frames)}</Mono> {playtest.frames === 1 ? "frame" : "frames"} ·{" "}
            <Mono>{number(playtest.expects)}</Mono> expected
          </span>
        )}
      </span>
      <span className={styles.thumb}>
        {first ? (
          // What the game draws now when that differs, else the reference.
          <Picture key={runKey(playtest)} image={first.actual ?? first.reference} alt="" className={styles.thumbPicture} />
        ) : (
          <span className={styles.noPictures}>no pictures</span>
        )}
      </span>
    </button>
  );
}
