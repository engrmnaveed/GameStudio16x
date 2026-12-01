// Which pictures and clips are older than what they are made from. Nothing
// here reads a file or runs a program: the files, their text and their hashes
// are given, so that each rule can be tested.

import crypto from "node:crypto";
import path from "node:path";

const SCREENS = "app/ui/src/screens/";

/** The files that put a screen in the window: that they import it does not mean they show it. */
const MOUNTS = new Set(["app/ui/src/App.tsx", "app/ui/src/shell/Shell.tsx"]);

/** The screen a file belongs to, or null for a file every picture may depend on. */
export function screenOf(file) {
  if (!file.startsWith(SCREENS)) return null;
  const rest = file.slice(SCREENS.length);
  return rest.includes("/") ? rest.split("/")[0] : null;
}

function importsOf(file, text) {
  return [...text.matchAll(/(?:\bfrom\s+|\bimport\s*\(\s*|\bimport\s+|@import\s+)["'](\.{1,2}\/[^"']+)["']/g)].map(
    (match) => path.posix.join(path.posix.dirname(file), match[1]),
  );
}

/** Does a style sheet have a rule that names no class? Such a rule styles every screen. */
export function stylesEverything(css) {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const open = [];
  let words = "";
  for (const character of text) {
    if (character === "{") {
      const selector = words.split(";").at(-1).trim();
      const nested = open.some((outer) => !outer.startsWith("@media") && !outer.startsWith("@container") && !outer.startsWith("@supports"));
      if (!nested && !selector.startsWith("@") && selector.split(",").some((one) => one.includes(":global") || !one.includes("."))) {
        return true;
      }
      open.push(selector);
      words = "";
    } else if (character === "}") {
      open.pop();
      words = "";
    } else {
      words += character;
    }
  }
  return false;
}

/**
 * How the screens' folders reach each other, from their sources (a map of file to text): which
 * folders each one imports, and which folders every picture depends on, because something that
 * is not a screen imports them or because their style sheets reach everywhere.
 */
export function reach(sources) {
  const needs = new Map();
  const everywhere = new Set();
  for (const [file, text] of Object.entries(sources)) {
    const own = screenOf(file);
    for (const target of importsOf(file, text)) {
      const other = screenOf(target);
      if (other === null || other === own) continue;
      if (own !== null) needs.set(own, (needs.get(own) ?? new Set()).add(other));
      else if (!(MOUNTS.has(file) && /(Screen|\/Home)$/.test(target))) everywhere.add(other);
    }
    if (own !== null && file.endsWith(".css") && stylesEverything(text)) everywhere.add(own);
  }
  return { needs, everywhere };
}

/** The files an item is made from, among all the files any item is made from. */
export function inputsOf(item, files, { needs, everywhere }) {
  const screens = new Set(item.screens);
  for (const screen of screens) for (const more of needs.get(screen) ?? []) screens.add(more);
  return files.filter((file) => {
    // The project the engine serves shows only where a running game does.
    if (file.startsWith("fixtures/projects/")) return item.game === true;
    const screen = screenOf(file);
    return screen === null || everywhere.has(screen) || screens.has(screen);
  });
}

/** One hash of what an item is made from: its files with their hashes, and the packages. */
export function hashOfInputs(files, hashes, packages) {
  const listed = [...files].sort().map((file) => [file, hashes[file]]);
  return crypto.createHash("sha256").update(JSON.stringify([listed, packages])).digest("hex").slice(0, 32);
}

/**
 * What is wrong with the pictures and clips.
 *
 * `names` are the items there are; `filesOf(name)` the files of one; `manifest` what the last takes
 * recorded; `inputs[name]` the hash of what the item is made from now; `onDisk` the hash of every
 * file in the guide's picture folders now.
 */
export function judge({ names, filesOf, manifest, inputs, onDisk }) {
  const older = [];
  const edited = [];
  const wanted = new Set();
  for (const name of names) {
    const entry = manifest.items?.[name];
    if (!entry || entry.inputs !== inputs[name]) older.push(name);
    for (const file of filesOf(name)) {
      wanted.add(file);
      if (entry && onDisk[file] !== entry.files?.[file]?.sha256) edited.push(file);
    }
  }
  const unknown = Object.keys(onDisk).filter((file) => !wanted.has(file));
  const retake = names.filter((name) => older.includes(name) || filesOf(name).some((file) => edited.includes(file)));
  return { older, edited, unknown, retake };
}
