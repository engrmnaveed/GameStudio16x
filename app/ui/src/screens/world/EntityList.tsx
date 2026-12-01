// Everything that exists at the moment, and the properties of the one selected.

import { useEffect, useRef } from "react";
import type { KeyboardEvent } from "react";

import type { Entity } from "../../backend";
import { AskAgent, Tree } from "../../parts";
import styles from "./world.module.css";

const title = (entity: Entity) => entity.name ?? `#${entity.id}`;

function matches(entity: Entity, filter: string): boolean {
  const words = [entity.name, `#${entity.id}`, entity.kind, entity.place].filter(Boolean).join(" ");
  return words.toLowerCase().includes(filter.trim().toLowerCase());
}

function Properties({ entities, selected }: { entities: readonly Entity[]; selected: string }) {
  const entity = entities.find((candidate) => candidate.id === selected);
  return (
    <section className={styles.properties} aria-label="Properties">
      {entity ? (
        <>
          <header className={styles.propertiesHead}>
            <h3>Properties</h3>
            <span className={styles.printed}>
              {title(entity)}
              {entity.name !== null && <span className={styles.muted}> #{entity.id}</span>}
            </span>
            {!entity.enabled && <span className={styles.off}>off</span>}
            <span className={styles.askEntity}>
              <AskAgent about="entity" rank="quiet" />
            </span>
          </header>
          {(entity.kind || entity.place) && (
            <p className={`${styles.printed} ${styles.muted}`}>{[entity.kind, entity.place].filter(Boolean).join(" · ")}</p>
          )}
          {/* Keyed by entity: what was opened stays open while the frame changes. */}
          <Tree key={entity.id} value={entity.properties} />
        </>
      ) : (
        <p className={styles.muted}>
          There is no entity <span className={styles.printed}>#{selected}</span> at this frame.
        </p>
      )}
    </section>
  );
}

export function EntityList({
  entities,
  filter,
  onFilter,
  selected,
  onSelect,
}: {
  entities: readonly Entity[];
  filter: string;
  onFilter: (filter: string) => void;
  selected: string | null;
  onSelect: (entity: string) => void;
}) {
  const list = useRef<HTMLUListElement>(null);
  const shown = entities.filter((entity) => matches(entity, filter));
  const at = shown.findIndex((entity) => entity.id === selected);

  // A selection made on the picture or in the log is brought into view.
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [selected]);

  const move = (event: KeyboardEvent, index: number) => {
    const next = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: shown.length - 1, Enter: index, " ": index }[
      event.key
    ];
    if (next === undefined) return;
    event.preventDefault();
    const entity = shown[next];
    if (!entity) return;
    onSelect(entity.id);
    (list.current?.children[next] as HTMLElement | undefined)?.focus();
  };

  return (
    <>
      <input
        type="search"
        className={styles.filter}
        aria-label="Filter entities"
        placeholder="Filter by name, kind or place"
        spellCheck={false}
        value={filter}
        onChange={(event) => onFilter(event.target.value)}
      />
      {entities.length === 0 ? (
        <p className={styles.note}>The engine listed no entities at this frame.</p>
      ) : shown.length === 0 ? (
        <p className={styles.note}>No entity matches the filter.</p>
      ) : null}
      <ul className={styles.entities} role="listbox" aria-label="Entities" ref={list}>
        {shown.map((entity, index) => (
          <li
            key={entity.id}
            role="option"
            aria-selected={entity.id === selected}
            // One row is reached with Tab; the arrows move among them.
            tabIndex={index === Math.max(at, 0) ? 0 : -1}
            className={`${styles.entity} ${entity.enabled ? "" : styles.disabled}`}
            onClick={() => onSelect(entity.id)}
            onKeyDown={(event) => move(event, index)}
          >
            <span className={styles.entityName}>
              <span className={styles.clip} title={title(entity)}>
                {title(entity)}
              </span>
              {!entity.enabled && <span className={styles.off}> off</span>}
            </span>
            <span className={styles.clip} title={entity.kind ?? undefined}>
              {entity.kind}
            </span>
            <span className={styles.clip} title={entity.place ?? undefined}>
              {entity.place}
            </span>
          </li>
        ))}
      </ul>
      {selected !== null ? (
        <Properties entities={entities} selected={selected} />
      ) : (
        <p className={styles.pickHint}>Select an entity here or on the picture to see its properties.</p>
      )}
    </>
  );
}
