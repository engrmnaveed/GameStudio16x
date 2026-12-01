// The rules that say which pictures and clips are older than their screens.

import assert from "node:assert/strict";
import fs from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { filesOf, ITEMS } from "./items.mjs";
import { hashOfInputs, inputsOf, judge, reach, screenOf, stylesEverything } from "./stale.mjs";

const SRC = "app/ui/src";
const SOURCES = {
  [`${SRC}/shell/Shell.tsx`]: `import { ProblemsScreen } from "../screens/problems/ProblemsScreen";
import { WorldScreen } from "../screens/world/WorldScreen";`,
  [`${SRC}/parts/index.tsx`]: "",
  [`${SRC}/screens/NotYet.tsx`]: "",
  [`${SRC}/screens/problems/ProblemsScreen.tsx`]: `import { Place } from "./Place";`,
  [`${SRC}/screens/problems/Place.tsx`]: "",
  [`${SRC}/screens/world/WorldScreen.tsx`]: "",
  [`${SRC}/screens/world/world.module.css`]: ".world { color: red; }",
};
const FILES = [...Object.keys(SOURCES), "fixtures/ipc/world.json", "fixtures/projects/river_town/rwgpu.toml"];
const THREE = {
  problems: { kind: "image", screens: ["problems"] },
  world: { kind: "image", screens: ["world"] },
  playing: { kind: "clip", screens: ["live"], game: true },
};

/** The names of the items whose inputs hash differs after `changed` got another content. */
function changedItems(changed, sources = SOURCES, files = FILES) {
  const hashAll = (other) => {
    const hashes = Object.fromEntries(files.map((file) => [file, file === other ? "new" : "old"]));
    const graph = reach(sources);
    return Object.entries(THREE).map(([name, item]) => [name, hashOfInputs(inputsOf(item, files, graph), hashes, {})]);
  };
  const before = Object.fromEntries(hashAll(null));
  return hashAll(changed)
    .filter(([name, hash]) => before[name] !== hash)
    .map(([name]) => name);
}

test("a screen is the folder under screens/; a file beside them belongs to every picture", () => {
  assert.equal(screenOf(`${SRC}/screens/world/WorldScreen.tsx`), "world");
  assert.equal(screenOf(`${SRC}/screens/NotYet.tsx`), null);
  assert.equal(screenOf(`${SRC}/parts/index.tsx`), null);
});

test("a change in one screen touches only the items that show it", () => {
  assert.deepEqual(changedItems(`${SRC}/screens/world/WorldScreen.tsx`), ["world"]);
  assert.deepEqual(changedItems(`${SRC}/screens/problems/Place.tsx`), ["problems"]);
});

test("a change to what every screen stands on touches every item", () => {
  for (const file of [`${SRC}/shell/Shell.tsx`, `${SRC}/parts/index.tsx`, `${SRC}/screens/NotYet.tsx`, "fixtures/ipc/world.json"]) {
    assert.deepEqual(changedItems(file), ["problems", "world", "playing"], file);
  }
});

test("the project the engine serves touches only the items that show the running game", () => {
  assert.deepEqual(changedItems("fixtures/projects/river_town/rwgpu.toml"), ["playing"]);
});

test("a screen that imports another screen is touched by it", () => {
  const sources = { ...SOURCES, [`${SRC}/screens/world/WorldScreen.tsx`]: `import { Place } from "../problems/Place";` };
  assert.deepEqual(changedItems(`${SRC}/screens/problems/Place.tsx`, sources), ["problems", "world"]);
});

test("what the shell takes from a screen, other than to show it, touches every item", () => {
  const sources = {
    ...SOURCES,
    [`${SRC}/shell/Shell.tsx`]: `import { counted } from "../screens/problems/model";`,
  };
  assert.deepEqual(changedItems(`${SRC}/screens/problems/Place.tsx`, sources), ["problems", "world", "playing"]);
});

test("a style sheet with a rule that names no class reaches every screen", () => {
  assert.equal(stylesEverything(".a { x: 1; } .b:hover, .c > li { y: 2; }"), false);
  assert.equal(stylesEverything("@container list (min-width: 1px) { .a { x: 1; } }"), false);
  assert.equal(stylesEverything("@keyframes in { from { opacity: 0; } to { opacity: 1; } } .a { x: 1; }"), false);
  assert.equal(stylesEverything("/* h1 { } */ .a { x: 1; }"), false);
  assert.equal(stylesEverything(".a { x: 1; } h2 { y: 2; }"), true);
  assert.equal(stylesEverything(":global(.x) { y: 2; }"), true);
  const sources = { ...SOURCES, [`${SRC}/screens/world/world.module.css`]: "body { color: red; }" };
  assert.deepEqual(changedItems(`${SRC}/screens/world/world.module.css`, sources), ["problems", "world", "playing"]);
});

test("the check finds a picture older than its screen, and one changed by hand or added", () => {
  const files = (name) => [`images/${name}.png`];
  const manifest = {
    items: {
      problems: { inputs: "1", files: { "images/problems.png": { sha256: "a" } } },
      world: { inputs: "2", files: { "images/world.png": { sha256: "b" } } },
    },
  };
  const ask = (inputs, onDisk, names = ["problems", "world"]) => judge({ names, filesOf: files, manifest, inputs, onDisk });
  const there = { "images/problems.png": "a", "images/world.png": "b" };

  assert.deepEqual(ask({ problems: "1", world: "2" }, there), { older: [], edited: [], unknown: [], retake: [] });
  assert.deepEqual(ask({ problems: "1", world: "changed" }, there).older, ["world"]);
  assert.deepEqual(ask({ problems: "1", world: "changed" }, there).retake, ["world"]);

  const edited = ask({ problems: "1", world: "2" }, { ...there, "images/world.png": "z" });
  assert.deepEqual([edited.older, edited.edited, edited.retake], [[], ["images/world.png"], ["world"]]);
  assert.deepEqual(ask({ problems: "1", world: "2" }, { "images/problems.png": "a" }).retake, ["world"]);
  assert.deepEqual(ask({ problems: "1", world: "2" }, { ...there, "images/extra.png": "x" }).unknown, ["images/extra.png"]);
  assert.deepEqual(ask({ problems: "1", world: "2", agent: "3" }, there, ["problems", "world", "agent"]).retake, ["agent"]);
});

test("every item names screens there are, and files of its own", () => {
  const screens = fileURLToPath(new URL("../../../app/ui/src/screens/", import.meta.url));
  const files = [];
  for (const [name, item] of Object.entries(ITEMS)) {
    assert.ok(item.screens.length > 0, name);
    for (const screen of item.screens) assert.ok(fs.statSync(screens + screen).isDirectory(), `${name}: ${screen}`);
    files.push(...filesOf(name));
  }
  assert.equal(new Set(files).size, files.length);
});
