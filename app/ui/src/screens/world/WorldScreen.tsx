// World: one moment of a run, and why it is as it is. A picture of it,
// everything that exists in it with its properties, and the log of what
// happened and what was refused, each with the engine's reason.
//
// Everything shown is what the engine gave. The screen assumes no grid and
// depends on no property being there.

import { useCallback, useState } from "react";
import type { KeyboardEvent } from "react";

import type { Moment, World } from "../../backend";
import { AnswerView, Mono, State, Term, took, Tree } from "../../parts";
import { Screen } from "../../shell/Shell";
import { useStudio } from "../../state/studio";
import { EntityList } from "./EntityList";
import { EventList, PAGE } from "./EventList";
import { MomentControls } from "./MomentControls";
import { PictureView } from "./PictureView";
import { useAsked } from "./useAsked";
import styles from "./world.module.css";

type Tab = "entities" | "events" | "more";

const TABS: { id: Tab; label: string; count: (world: World) => number }[] = [
  { id: "entities", label: "Entities", count: (world) => world.entities.length },
  { id: "events", label: "Events", count: (world) => world.events.length },
  { id: "more", label: "More", count: (world) => Object.keys(world.more).length },
];

/** Where we are, with the proof. */
function Summary({ world, asking }: { world: World; asking: boolean }) {
  const entities = world.entities.length;
  return (
    <span className={styles.summary}>
      {asking && <State state="working">Asking…</State>}{" "}
      <span>
        <Term name="frame">frame</Term> <Mono>{world.frame}</Mono> ·
      </span>{" "}
      <span>
        <Term name="state hash">state</Term> <Mono>{world.state_hash}</Mono> ·
      </span>{" "}
      <span>
        <Mono>{entities.toLocaleString("en-US")}</Mono> {entities === 1 ? "entity" : "entities"} ·
      </span>{" "}
      <span>
        asked in <Mono>{took(world.took_ms)}</Mono>
      </span>
    </span>
  );
}

function Beside({
  world,
  tab,
  onTab,
  selected,
  onSelect,
}: {
  world: World;
  tab: Tab;
  onTab: (tab: Tab) => void;
  selected: string | null;
  onSelect: (entity: string) => void;
}) {
  // What the producer filtered stays as they step through frames and tabs.
  const [filter, setFilter] = useState("");
  const [kind, setKind] = useState<string | null>(null);
  const [limit, setLimit] = useState(PAGE);

  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    const by = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (by === 0) return;
    event.preventDefault();
    const at = (TABS.findIndex((candidate) => candidate.id === tab) + by + TABS.length) % TABS.length;
    onTab(TABS[at]!.id);
    (event.currentTarget.children[at] as HTMLElement | undefined)?.focus();
  };

  return (
    <>
      <div className={styles.tabs} role="tablist" aria-label="What is in the world" onKeyDown={move}>
        {TABS.map(({ id, label, count }) => (
          <button
            key={id}
            type="button"
            role="tab"
            id={`world-tab-${id}`}
            aria-selected={tab === id}
            aria-controls="world-panel"
            tabIndex={tab === id ? 0 : -1}
            className={styles.tab}
            onClick={() => onTab(id)}
          >
            {label} <span className={styles.tabCount}>{count(world).toLocaleString("en-US")}</span>
          </button>
        ))}
      </div>
      <div className={styles.panel} role="tabpanel" id="world-panel" aria-labelledby={`world-tab-${tab}`}>
        {tab === "entities" && (
          <EntityList
            entities={world.entities}
            filter={filter}
            onFilter={setFilter}
            selected={selected}
            onSelect={onSelect}
          />
        )}
        {tab === "events" && (
          <EventList
            events={world.events}
            counts={world.event_counts}
            kind={kind}
            onKind={(next) => {
              setKind(next);
              setLimit(PAGE);
            }}
            limit={limit}
            onLimit={setLimit}
            selected={selected}
            onSelect={onSelect}
          />
        )}
        {tab === "more" && (
          <div className={`${styles.scroll} ${styles.tree}`}>
            <Tree value={world.more} />
          </div>
        )}
      </div>
    </>
  );
}

export function WorldScreen() {
  const studio = useStudio();
  const { backend, lastChange, go } = studio;
  const target = studio.targets.world;
  const playtest = target?.moment.playtest ?? null;
  const scene = target?.moment.scene ?? null;
  const frame = target?.moment.frame ?? null;
  const selected = target?.entity ?? null;
  const moment: Moment = { playtest, scene, frame };

  // Asked again when the moment changes, and when the files do: they are the truth.
  const askWorld = useCallback(
    () => backend.world({ playtest, scene, frame }),
    [backend, playtest, scene, frame, lastChange],
  );
  const askPicture = useCallback(
    () => backend.picture({ playtest, scene, frame }),
    [backend, playtest, scene, frame, lastChange],
  );
  const world = useAsked(askWorld);
  const picture = useAsked(askPicture);
  const value = world.answer?.status === "ok" ? world.answer.value : null;

  const [tab, setTab] = useState<Tab>("entities");

  // The moment and the selection are kept as the studio's target, so that coming
  // back to World shows the same thing.
  const show = (next: Moment, entity: string | null) => go("world", { moment: next, entity: entity ?? undefined });
  const select = (entity: string | null) => show(moment, entity);

  return (
    <Screen
      title="World"
      summary={
        value ? (
          <Summary world={value} asking={world.asking} />
        ) : world.asking ? (
          "Asking…"
        ) : undefined
      }
      tools={
        <MomentControls
          moment={moment}
          answered={value && !world.asking ? value.frame : null}
          // Another run has other things in it; another frame of the same run keeps the selection.
          onMoment={(next) => show(next, next.playtest === playtest && next.scene === scene ? selected : null)}
        />
      }
    >
      <div className={styles.world}>
        <PictureView
          asked={picture}
          entities={value?.entities ?? []}
          selected={selected}
          onSelect={(entity) => {
            select(entity);
            // A click on the picture asks "what is this": show its properties.
            if (entity !== null) setTab("entities");
          }}
        />
        <aside className={styles.side} aria-label="What exists">
          <AnswerView answer={world.answer} waiting="Asking what exists…">
            {(shown) => <Beside world={shown} tab={tab} onTab={setTab} selected={selected} onSelect={select} />}
          </AnswerView>
        </aside>
      </div>
    </Screen>
  );
}
