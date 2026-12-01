// The log up to this moment: what happened and what was refused, each with the
// engine's reason. The message is the point, so it is shown in full.

import type { WorldEvent } from "../../backend";
import { Button, count } from "../../parts";
import styles from "./world.module.css";

/** How many events are shown at first, and how many more each time. */
export const PAGE = 300;

function Row({ event }: { event: WorldEvent }) {
  return (
    <>
      <span className={styles.eventFrame}>{event.frame}</span>
      <span className={styles.eventWords}>
        <span className={styles.eventKind}>{event.kind}</span> {event.message}
      </span>
    </>
  );
}

export function EventList({
  events,
  counts,
  kind,
  onKind,
  limit,
  onLimit,
  selected,
  onSelect,
}: {
  events: readonly WorldEvent[];
  counts: Record<string, number>;
  kind: string | null;
  onKind: (kind: string | null) => void;
  limit: number;
  onLimit: (limit: number) => void;
  selected: string | null;
  onSelect: (entity: string) => void;
}) {
  // A kind chosen at another moment may not occur at this one.
  const chosen = kind !== null && Object.hasOwn(counts, kind) ? kind : null;
  const matching = chosen === null ? events : events.filter((event) => event.kind === chosen);
  const shown = matching.slice(0, limit);
  const rest = matching.length - shown.length;

  return (
    <>
      <div className={styles.kinds} role="group" aria-label="Kinds of event">
        <button type="button" className={styles.kind} aria-pressed={chosen === null} onClick={() => onKind(null)}>
          All <span className={styles.printed}>{events.length.toLocaleString("en-US")}</span>
        </button>
        {Object.entries(counts).map(([name, number]) => (
          <button
            key={name}
            type="button"
            className={`${styles.kind} ${styles.printed}`}
            aria-pressed={chosen === name}
            onClick={() => onKind(chosen === name ? null : name)}
          >
            {name} <span className={styles.muted}>{number.toLocaleString("en-US")}</span>
          </button>
        ))}
      </div>
      <div className={styles.scroll}>
        {events.length === 0 && <p className={styles.note}>The engine listed no events up to this frame.</p>}
        <ol className={styles.events} aria-label="Events, oldest first">
          {shown.map((event, index) => {
            const about = event.entity;
            return (
              <li key={index}>
                {about === null ? (
                  <div className={styles.event}>
                    <Row event={event} />
                  </div>
                ) : (
                  <button
                    type="button"
                    className={`${styles.event} ${styles.about}`}
                    aria-current={about === selected ? "true" : undefined}
                    title="Select the entity this is about"
                    onClick={() => onSelect(about)}
                  >
                    <Row event={event} />
                  </button>
                )}
              </li>
            );
          })}
        </ol>
        {rest > 0 && (
          <div className={styles.more}>
            <span className={styles.muted}>
              Showing the first {count(shown.length, "event")} of {matching.length.toLocaleString("en-US")}.
            </span>
            <Button onClick={() => onLimit(limit + PAGE)}>Show {Math.min(rest, PAGE).toLocaleString("en-US")} more</Button>
            {rest > PAGE && <Button onClick={() => onLimit(matching.length)}>Show all</Button>}
          </div>
        )}
      </div>
    </>
  );
}
