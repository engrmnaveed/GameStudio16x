// Every picture and clip of the guide, and the screens each one shows.
//
// A change to a screen's folder (app/ui/src/screens/<name>/) makes stale only
// the items that name it here; a change to anything else they are made from
// makes all of them stale. `capture.mjs` says how each is taken, and stops when
// a take shows a screen its item does not name.
//
// This file imports nothing, so that the gate can read it with nothing installed.

/** `game` marks the items that show the running game of fixtures/projects/. */
export const ITEMS = {
  home: { kind: "image", screens: ["home"] },
  "home-light": { kind: "image", screens: ["home"] },
  // Live view is reached from Playtests, whose button says what to replay.
  live: { kind: "image", screens: ["live", "playtests"], game: true },
  "problems-clean": { kind: "image", screens: ["problems"] },
  problems: { kind: "image", screens: ["problems"] },
  "problems-light": { kind: "image", screens: ["problems"] },
  playtests: { kind: "image", screens: ["playtests"] },
  "playtests-failed": { kind: "image", screens: ["playtests"] },
  "playtests-compare": { kind: "image", screens: ["playtests"] },
  world: { kind: "image", screens: ["world"] },
  "world-events": { kind: "image", screens: ["world"] },
  changes: { kind: "image", screens: ["changes"] },
  "changes-file": { kind: "image", screens: ["changes"] },
  "agent-choose": { kind: "image", screens: ["agent"] },
  agent: { kind: "image", screens: ["agent"] },
  engine: { kind: "image", screens: ["engine"] },
  "engine-workarounds": { kind: "image", screens: ["engine"] },
  "engine-request": { kind: "image", screens: ["engine"] },
  "engine-report": { kind: "image", screens: ["engine"] },
  "mistake-in-problems": { kind: "clip", screens: ["problems"] },
  "playtest-fails": { kind: "clip", screens: ["playtests"] },
  "pick-in-world": { kind: "clip", screens: ["world"] },
  "play-in-live-view": { kind: "clip", screens: ["live"], game: true },
};

/** The committed files of an item. */
export function filesOf(name) {
  if (ITEMS[name].kind === "image") return [`docs/guide/images/${name}.png`];
  return ["gif", "png", "txt"].map((ending) => `docs/guide/clips/${name}.${ending}`);
}
