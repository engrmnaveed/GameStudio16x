// The areas of the layout. Every area has its place from the first version.
//
// - A project lists the areas it can fill (`Project.areas`). Those are shown and work.
// - An area the studio fills itself in a later release is shown as "not yet",
//   with one line that says what it will hold. Agent is filled by the studio in
//   every project: the core lists it among the project's areas.
// - An area the engine's plan will fill is not shown until a project lists it.
//
// The ids match crates/studio_core/src/areas.rs.

import type { IconName } from "../parts/icons";

export type AreaId =
  | "live"
  | "problems"
  | "playtests"
  | "world"
  | "timeline"
  | "agent"
  | "changes"
  | "engine"
  | "templates"
  | "budgets"
  | "files"
  | "map"
  | "look"
  | "code";

export type AreaGroup = "game" | "work" | "project";

export interface Area {
  id: AreaId;
  label: string;
  group: AreaGroup;
  icon: IconName;
  /** What the area holds, in one line. Shown on its page while it is "not yet". */
  holds: string;
  /** For an area the studio fills itself later: the release that brings it. */
  arrives?: string;
}

export const AREAS: readonly Area[] = [
  { id: "live", icon: "wedge", label: "Live view", group: "game", holds: "The game, playable. Pause, step, restart, the camera. A replay of any playtest." },
  { id: "problems", icon: "cone", label: "Problems", group: "game", holds: "Every problem in the project, with its file, line, hint and explanation." },
  { id: "playtests", icon: "cylinder", label: "Playtests", group: "game", holds: "Each playtest: passed or failed, its state hash, its pictures beside the new ones with the difference marked." },
  { id: "world", icon: "box", label: "World", group: "game", holds: "What exists at a frame, where it is, its properties, and the reason for everything that happened or was refused." },

  { id: "agent", icon: "roof", label: "Agent", group: "work", holds: "The conversation with your agent, what it ran, what it changed, and what it is waiting for." },
  { id: "changes", icon: "halves", label: "Changes", group: "work", arrives: "0.2", holds: "What changed since the last approved state, with playtests before and after. Accept or reject." },
  { id: "engine", icon: "core", label: "Engine", group: "work", arrives: "0.2", holds: "The engine version of this project, a newer version and what it fixes, workarounds and the reports behind them." },
  { id: "timeline", icon: "row", label: "Timeline", group: "work", arrives: "a later version", holds: "The frames of a run, to scrub, with the state hash and the picture at each." },

  { id: "templates", icon: "box", label: "Templates", group: "project", holds: "The kinds of game a new project can start from." },
  { id: "budgets", icon: "cylinder", label: "Budgets", group: "project", holds: "What the game downloads, how long a frame and a step take, against their limits." },
  { id: "files", icon: "box", label: "Files", group: "project", holds: "Models, textures and sounds, with their sizes and licences." },
  { id: "map", icon: "box", label: "Map", group: "project", holds: "A large world from above." },
  { id: "look", icon: "box", label: "Look", group: "project", holds: "The picture of a frame: the two renderers, the time of day, the frame time." },
  { id: "code", icon: "box", label: "Code", group: "project", holds: "Game code, its builds and its build problems." },
];

export type AreaState = "ready" | "not_yet" | "hidden";

/** How an area appears for a project that can fill `filled`. */
export function areaState(area: Area, filled: readonly string[]): AreaState {
  if (filled.includes(area.id)) return "ready";
  return area.arrives ? "not_yet" : "hidden";
}
