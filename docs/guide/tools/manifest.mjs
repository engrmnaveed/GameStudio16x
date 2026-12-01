// Is the guide as new as the screens?
//
// Pictures differ from one system to another, so they are not compared. What
// each was made from is: the manifest holds, for every picture and clip, one
// hash of the files it depends on, and a hash of each of its files. This script
// compares them with the files as they are now. It needs Node and git, and
// installs nothing.
//
//   node docs/guide/tools/manifest.mjs --check     what `cargo xtask guide` runs
//
// `capture.mjs` records an item after it takes it.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { hashFile } from "./compare.mjs";
import { filesOf, ITEMS } from "./items.mjs";
import { hashOfInputs, inputsOf, judge, reach, screenOf } from "./stale.mjs";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
const MANIFEST = "docs/guide/manifest.json";
const COMMAND = "cargo xtask guide pictures";

/** The folders the pictures and clips live in. Nothing else may be put there. */
export const OUTPUTS = ["docs/guide/images", "docs/guide/clips"];

/** The size each committed file may have, in bytes. The pictures are in the repository's history for good. */
export const LIMITS = { ".png": 300_000, ".gif": 900_000, ".txt": 2_000 };

/**
 * What a picture may depend on: the screens, the recorded answers and the game
 * Live view plays, and the script that takes it. Left out are parts of the
 * screens that never reach a browser: tests, the acceptance run and the calls
 * of the desktop shell.
 */
const isInput = (name) => {
  if (/\.test\.tsx?$/.test(name)) return false;
  if (name.startsWith("app/ui/src/test/") || name.startsWith("app/ui/src/accept/")) return false;
  if (name === "app/ui/src/backend/tauri.ts") return false;
  return (
    name.startsWith("app/ui/src/") ||
    name === "app/ui/index.html" ||
    name === "app/ui/vite.config.ts" ||
    name.startsWith("fixtures/ipc/") ||
    name.startsWith("fixtures/projects/") ||
    name.startsWith("docs/guide/tools/lib/") ||
    name === "docs/guide/tools/capture.mjs"
  );
};

/** Every file git knows or would add, relative to the root. */
function files() {
  const listed = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"], {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 1 << 26,
  });
  return listed.split("\0").filter((name) => name !== "" && fs.existsSync(path.join(ROOT, name)));
}

const full = (name) => path.join(ROOT, name);
const read = (name) => JSON.parse(fs.readFileSync(full(name), "utf8"));

/** The packages that change how a picture looks, at the versions the lock files resolve. */
function versions() {
  const found = {};
  const screens = read("app/ui/package-lock.json").packages;
  for (const name of Object.keys(read("app/ui/package.json").dependencies)) {
    found[name] = screens[`node_modules/${name}`].version;
  }
  found["playwright-core"] = read("docs/guide/tools/package-lock.json").packages["node_modules/playwright-core"].version;
  return found;
}

/** What every item is made from, as it is now. */
function now() {
  const sources = Object.fromEntries(
    files()
      .filter(isInput)
      .sort()
      .map((name) => [name, hashFile(full(name))]),
  );
  const packages = versions();
  const screens = Object.keys(sources).filter((name) => name.startsWith("app/ui/src/"));
  const graph = reach(Object.fromEntries(screens.map((name) => [name, fs.readFileSync(full(name), "utf8")])));
  const used = {};
  const inputs = {};
  for (const [name, item] of Object.entries(ITEMS)) {
    used[name] = inputsOf(item, Object.keys(sources), graph);
    inputs[name] = hashOfInputs(used[name], sources, packages);
  }
  return { sources, packages, used, inputs };
}

/** Every file of the picture folders, with its hash. */
function onDisk() {
  const found = {};
  for (const folder of OUTPUTS) {
    if (!fs.existsSync(full(folder))) continue;
    for (const entry of fs.readdirSync(full(folder)).sort()) {
      if (!entry.startsWith(".")) found[`${folder}/${entry}`] = hashFile(full(`${folder}/${entry}`));
    }
  }
  return found;
}

export function recorded() {
  try {
    return read(MANIFEST);
  } catch {
    return null;
  }
}

/** How things stand: which items are older than their inputs, which files were edited or added. */
export function standing(manifest = recorded() ?? {}) {
  const state = now();
  const judged = judge({ names: Object.keys(ITEMS), filesOf, manifest, inputs: state.inputs, onDisk: onDisk() });
  return { ...judged, ...state };
}

/**
 * Record what takes gave: `taken[name]` holds the record of each of the item's files. An item
 * recorded is as new as its inputs are now. Entries of items there are no more are dropped.
 */
export function record(engine, taken) {
  const state = now();
  const manifest = recorded() ?? {};
  const items = {};
  for (const name of Object.keys(ITEMS)) {
    const entry = taken[name] ? { inputs: state.inputs[name], files: taken[name] } : manifest.items?.[name];
    if (entry) items[name] = entry;
  }
  // The files and versions are kept to say what changed since. They move on only when nothing
  // is left older than them.
  const current = Object.keys(ITEMS).every((name) => items[name]?.inputs === state.inputs[name]);
  const written = {
    about: `Written by ${COMMAND}. Do not edit. The gate compares it with the files as they are.`,
    engine: engine ?? manifest.engine,
    packages: current ? state.packages : manifest.packages,
    sources: current ? state.sources : manifest.sources,
    items,
  };
  fs.writeFileSync(full(MANIFEST), `${JSON.stringify(written, null, 2)}\n`);
}

/** The files that are larger than their kind may be. */
export function tooLarge(sizes) {
  const found = sizes ?? Object.fromEntries(Object.keys(onDisk()).map((name) => [name, fs.statSync(full(name)).size]));
  return Object.entries(found)
    .filter(([name, bytes]) => bytes > (LIMITS[path.extname(name)] ?? 0))
    .map(([name, bytes]) => `${name} is ${bytes} bytes; at most ${LIMITS[path.extname(name)] ?? 0} are allowed`);
}

/** What differs between two lists of names with a value each. */
function differences(before, after) {
  const found = [];
  for (const name of Object.keys(after)) {
    if (!(name in before)) found.push(`new: ${name}`);
    else if (before[name] !== after[name]) found.push(`changed: ${name}`);
  }
  for (const name of Object.keys(before)) if (!(name in after)) found.push(`gone: ${name}`);
  return found;
}

/** Links of the guide and the README that point to a file that is not there. */
function brokenLinks() {
  const broken = [];
  const pages = files().filter((name) => name === "README.md" || (name.startsWith("docs/guide/") && name.endsWith(".md")));
  for (const page of pages) {
    // Code is not a link, whatever brackets it holds.
    const text = fs
      .readFileSync(full(page), "utf8")
      .replace(/```[\s\S]*?```/g, "")
      .replace(/`[^`\n]*`/g, "");
    const targets = [
      ...text.matchAll(/\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)/g),
      ...text.matchAll(/\b(?:src|href)="([^"]+)"/g),
    ].map((match) => match[1]);
    for (const target of targets) {
      if (/^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith("#")) continue;
      const file = path.join(path.dirname(page), decodeURIComponent(target.split("#")[0]));
      if (!fs.existsSync(full(file))) broken.push(`${page}: ${target}`);
    }
  }
  return broken;
}

const listed = (lines, most = 12) => {
  const shown = lines.slice(0, most).map((line) => `  ${line}`);
  if (lines.length > shown.length) shown.push(`  and ${lines.length - shown.length} more`);
  return shown;
};

/** Everything that is wrong, as lines to print. None when the guide is current. */
export function check() {
  const manifest = recorded();
  if (!manifest?.items) return [`${MANIFEST} is missing or of an older form. Take the pictures: ${COMMAND}`];
  const wrong = [];
  const { older, edited, unknown, used, sources, packages } = standing(manifest);
  if (older.length > 0) {
    const theirs = new Set(older.flatMap((name) => used[name]));
    const pick = (from) => Object.fromEntries(Object.entries(from ?? {}).filter(([name]) => theirs.has(name) || !(name in sources)));
    wrong.push(`These pictures and clips are older than what they are made from: ${older.join(", ")}`);
    wrong.push(...listed([...differences(pick(manifest.sources), pick(sources)), ...differences(manifest.packages ?? {}, packages)]));
  }
  if (edited.length + unknown.length > 0) {
    wrong.push("Pictures and clips are made by the script, never by hand. These are not as it left them:");
    wrong.push(...listed([...edited.map((name) => `changed: ${name}`), ...unknown.map((name) => `new: ${name}`)]));
  }
  wrong.push(...tooLarge());
  if (wrong.length > 0) wrong.push(`Take them again, then commit them with the change: ${COMMAND}`);
  const links = brokenLinks();
  if (links.length > 0) wrong.push("These links of the guide or the README lead nowhere:", ...links.map((line) => `  ${line}`));
  return wrong;
}

/** Is every screen an item names really there? A name that is not would let a change go unseen. */
export function missingScreens() {
  const there = new Set(files().map(screenOf));
  return Object.entries(ITEMS).flatMap(([name, item]) => item.screens.filter((screen) => !there.has(screen)).map((screen) => `${name}: ${screen}`));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const wrong = [...missingScreens().map((line) => `items.mjs names a screen that is not there: ${line}`), ...check()];
  if (wrong.length === 0) {
    console.log("guide: the pictures and clips are current, and every link of the guide leads somewhere.");
  } else {
    console.error(wrong.join("\n"));
    process.exit(1);
  }
}
