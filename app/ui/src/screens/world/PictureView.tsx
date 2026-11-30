// The picture of the moment, with what is drawn where laid over it.

import { useEffect, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";

import type { Answer, Diagnostic, Entity, Picture, Region } from "../../backend";
import { AnswerView, State } from "../../parts";
import { useStudio } from "../../state/studio";
import { pick } from "./pick";
import type { Asked } from "./useAsked";
import styles from "./world.module.css";

/**
 * The picture and its image, kept together: the regions on screen are always
 * the regions of the image under them. The earlier pair stays until the next
 * image has come, so that stepping through frames does not blink.
 */
function useShownPicture(answer: Answer<Picture> | null): { picture: Picture; url: string | false } | null {
  const { backend } = useStudio();
  const [shown, setShown] = useState<{ picture: Picture; url: string | false } | null>(null);
  const held = useRef<(() => void) | undefined>(undefined);

  useEffect(() => {
    if (answer?.status !== "ok") return;
    const picture = answer.value;
    let gone = false;
    // Asked of the core each time: the same name may hold a new picture.
    void backend
      .image(picture.image)
      .catch(() => null)
      .then((loaded) => {
        if (gone) {
          loaded?.release();
          return;
        }
        const earlier = held.current;
        held.current = loaded?.release;
        setShown({ picture, url: loaded ? loaded.url : false });
        earlier?.();
      });
    return () => {
      gone = true;
    };
  }, [backend, answer]);

  useEffect(
    () => () => {
      held.current?.();
      held.current = undefined;
    },
    [],
  );

  return answer?.status === "ok" ? shown : null;
}

function Outline({ region, kind }: { region: Region; kind: "hover" | "selected" }) {
  const [x, y, width, height] = region.rect;
  const box = { x, y, width, height, vectorEffect: "non-scaling-stroke" };
  // A dark line under a light one is seen on any colour the game draws.
  return (
    <g className={styles[kind]} data-outline={kind} data-entity={region.entity}>
      <rect {...box} className={styles.under} />
      <rect {...box} className={styles.over} />
    </g>
  );
}

/** Where the name of a region goes: above it, or inside it at the top edge, and never off the side. */
function tagPlace(region: Region, picture: Picture): CSSProperties {
  const [x, y, width] = region.rect;
  const percent = (value: number, of: number) => `${(Math.min(Math.max(value, 0), of) / of) * 100}%`;
  const leftward = x + width / 2 > picture.width * 0.6;
  const above = y > picture.height * 0.08;
  return {
    top: percent(y, picture.height),
    transform: above ? "translateY(calc(-100% - 4px))" : "translateY(4px)",
    ...(leftward ? { right: percent(picture.width - x - width, picture.width) } : { left: percent(x, picture.width) }),
  };
}

function Stage({
  picture,
  url,
  names,
  selected,
  onSelect,
}: {
  picture: Picture;
  url: string;
  names: ReadonlyMap<string, Entity>;
  selected: string | null;
  onSelect: (entity: string | null) => void;
}) {
  const [hovered, setHovered] = useState<Region | null>(null);
  // A hover is about one picture's regions: the next picture starts without one.
  const hover = hovered && picture.regions.includes(hovered) ? hovered : null;

  const under = (event: MouseEvent<HTMLDivElement>): Region | null => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) return null;
    const x = ((event.clientX - box.left) / box.width) * picture.width;
    const y = ((event.clientY - box.top) / box.height) * picture.height;
    return pick(picture.regions, x, y);
  };

  const label = (region: Region) => region.label ?? names.get(region.entity)?.name ?? `#${region.entity}`;

  return (
    <div className={styles.fit}>
      <div
        className={`${styles.stage} ${hover ? styles.pointing : ""}`}
        style={{ "--ratio": picture.width / picture.height } as CSSProperties}
        data-testid="stage"
        onPointerMove={(event) => setHovered(under(event))}
        onPointerLeave={() => setHovered(null)}
        onClick={(event) => onSelect(under(event)?.entity ?? null)}
      >
        <img className={styles.image} src={url} alt={`The game at frame ${picture.frame}`} draggable={false} />
        <svg
          className={styles.overlay}
          viewBox={`0 0 ${picture.width} ${picture.height}`}
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          {picture.regions
            .filter((region) => region.entity === selected)
            .map((region, index) => (
              <Outline key={index} region={region} kind="selected" />
            ))}
          {hover && hover.entity !== selected && <Outline region={hover} kind="hover" />}
        </svg>
        {hover && (
          <span className={styles.tag} style={tagPlace(hover, picture)}>
            {label(hover)}
          </span>
        )}
      </div>
    </div>
  );
}

const SEVERITY = { error: "failed", warning: "waiting", note: "not_yet" } as const;

/** What the engine said was wrong with this picture, as it wrote it. */
function Issues({ issues }: { issues: Diagnostic[] }) {
  return (
    <ul className={styles.issues} aria-label="Issues in this picture">
      {issues.map((issue, index) => (
        <li key={index}>
          <State state={SEVERITY[issue.severity]}>{issue.severity}</State>{" "}
          <span className={styles.printed}>
            {issue.code} {issue.message}
          </span>
          {issue.file && (
            <div className={`${styles.printed} ${styles.muted}`}>
              {[issue.file, issue.line, issue.column].filter((part) => part !== null).join(":")}
            </div>
          )}
          {issue.hint && <div className={`${styles.printed} ${styles.muted}`}>{issue.hint}</div>}
          {issue.notes.map((note, at) => (
            <div key={at} className={`${styles.printed} ${styles.muted}`}>
              {note}
            </div>
          ))}
        </li>
      ))}
    </ul>
  );
}

export function PictureView({
  asked,
  entities,
  selected,
  onSelect,
}: {
  asked: Asked<Picture>;
  entities: readonly Entity[];
  selected: string | null;
  onSelect: (entity: string | null) => void;
}) {
  const shown = useShownPicture(asked.answer);
  const names = new Map(entities.map((entity) => [entity.id, entity]));

  return (
    <section className={styles.pictureColumn} aria-label="Picture">
      <AnswerView answer={asked.answer} waiting="Asking for the picture…">
        {() =>
          !shown ? (
            <p className={styles.note}>
              <State state="not_yet">Loading the picture…</State>
            </p>
          ) : (
            <>
              {shown.url ? (
                <Stage picture={shown.picture} url={shown.url} names={names} selected={selected} onSelect={onSelect} />
              ) : (
                <p className={styles.note}>
                  <State state="failed">The picture could not be read</State>{" "}
                  <span className={styles.printed}>{shown.picture.image.path}</span>
                </p>
              )}
              {asked.asking && (
                <p className={styles.askingOver}>
                  <State state="not_yet">Asking for the picture…</State>
                </p>
              )}
              {shown.picture.issues.length > 0 && <Issues issues={shown.picture.issues} />}
            </>
          )
        }
      </AnswerView>
    </section>
  );
}
