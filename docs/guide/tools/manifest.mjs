// Is the guide as new as the screens?
//
// Pictures differ from one system to another, so they are not compared. What
// they were made from is: the manifest holds a hash of every file a picture
// depends on and of every picture and clip. This script compares them with the
// files as they are now. It needs Node and git, and installs nothing.
//
//   node docs/guide/tools/manifest.mjs --check     what `cargo xtask guide` runs
//
// `capture.mjs` writes the manifest after it takes the pictures.

import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
const MANIFEST = "docs/guide/manifest.json";
const COMMAND = "cargo xtask guide pictures";

/** The folders the pictures and clips live in. Nothing else may be put there. */
export const OUTPUTS = ["docs/guide/images", "docs/guide/clips"];

/** The size each committed file may have, in bytes. The pictures are in the repository's history for good. */
export const LIMITS = { ".png": 300_000, ".gif": 900_000, ".txt": 2_000 };

/**
 * What a picture depends on: the screens, the recorded answers and the game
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
    name === "docs/guide/tools/capture.mjs" ||
    name === "docs/guide/tools/manifest.mjs"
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

/** A text file's line endings do not count: Git on Windows may have written them differently. */
function hashOf(name) {
  let bytes = fs.readFileSync(path.join(ROOT, name));
  if (!bytes.includes(0)) bytes = Buffer.from(bytes.toString("utf8").replaceAll("\r\n", "\n"), "utf8");
  return crypto.createHash("sha256").update(bytes).digest("hex").slice(0, 16);
}

const read = (name) => JSON.parse(fs.readFileSync(path.join(ROOT, name), "utf8"));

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

/** What the pictures are made from, as it is now. */
export function inputs() {
  const sources = Object.fromEntries(
    files()
      .filter(isInput)
      .sort()
      .map((name) => [name, hashOf(name)]),
  );
  const packages = versions();
  const combined = crypto.createHash("sha256").update(JSON.stringify([sources, packages])).digest("hex");
  return { combined, packages, sources };
}

/** The pictures and clips as they are now. */
function outputs() {
  const found = {};
  for (const folder of OUTPUTS) {
    const full = path.join(ROOT, folder);
    if (!fs.existsSync(full)) continue;
    for (const entry of fs.readdirSync(full).sort()) {
      if (entry.startsWith(".")) continue;
      const name = `${folder}/${entry}`;
      found[name] = { bytes: fs.statSync(path.join(ROOT, name)).size, sha256: hashOf(name) };
    }
  }
  return found;
}

/** The files that are larger than their kind may be. */
export function tooLarge(made = outputs()) {
  return Object.entries(made)
    .filter(([name, { bytes }]) => bytes > (LIMITS[path.extname(name)] ?? 0))
    .map(([name, { bytes }]) => `${name} is ${bytes} bytes; at most ${LIMITS[path.extname(name)] ?? 0} are allowed`);
}

export function write(engine) {
  const manifest = {
    about: `Written by ${COMMAND}. Do not edit. The gate compares it with the files as they are.`,
    engine,
    inputs: inputs(),
    outputs: outputs(),
  };
  fs.writeFileSync(path.join(ROOT, MANIFEST), `${JSON.stringify(manifest, null, 2)}\n`);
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
      .readFileSync(path.join(ROOT, page), "utf8")
      .replace(/```[\s\S]*?```/g, "")
      .replace(/`[^`\n]*`/g, "");
    const targets = [
      ...text.matchAll(/\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)/g),
      ...text.matchAll(/\b(?:src|href)="([^"]+)"/g),
    ].map((match) => match[1]);
    for (const target of targets) {
      if (/^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith("#")) continue;
      const file = path.join(path.dirname(page), decodeURIComponent(target.split("#")[0]));
      if (!fs.existsSync(path.join(ROOT, file))) broken.push(`${page}: ${target}`);
    }
  }
  return broken;
}

/** Everything that is wrong, as lines to print. None when the guide is current. */
export function check() {
  const wrong = [];
  let manifest;
  try {
    manifest = read(MANIFEST);
  } catch {
    return [`${MANIFEST} is missing or is not JSON. Take the pictures: ${COMMAND}`];
  }
  const now = inputs();
  if (manifest.inputs.combined !== now.combined) {
    const changed = [
      ...differences(manifest.inputs.sources, now.sources),
      ...differences(manifest.inputs.packages, now.packages),
    ];
    const shown = changed.slice(0, 12).map((line) => `  ${line}`);
    if (changed.length > shown.length) shown.push(`  and ${changed.length - shown.length} more`);
    wrong.push(`The pictures and clips of the guide are older than what they are made from:`, ...shown);
  }
  const made = outputs();
  const recorded = Object.fromEntries(Object.entries(manifest.outputs).map(([name, { sha256 }]) => [name, sha256]));
  const present = Object.fromEntries(Object.entries(made).map(([name, { sha256 }]) => [name, sha256]));
  const edited = differences(recorded, present);
  if (edited.length > 0) {
    wrong.push("Pictures and clips are made by the script, never by hand. These are not as it left them:");
    wrong.push(...edited.map((line) => `  ${line}`));
  }
  wrong.push(...tooLarge(made));
  if (wrong.length > 0) wrong.push(`Take them again, then commit them with the change: ${COMMAND}`);
  const links = brokenLinks();
  if (links.length > 0) wrong.push("These links of the guide or the README lead nowhere:", ...links.map((line) => `  ${line}`));
  return wrong;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const wrong = check();
  if (wrong.length === 0) {
    console.log("guide: the pictures and clips are current, and every link of the guide leads somewhere.");
  } else {
    console.error(wrong.join("\n"));
    process.exit(1);
  }
}
