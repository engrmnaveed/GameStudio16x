// What the Changes screen derives from the core's answers: which playtests differ
// between the two sides, which lines of a text to show, and times in words.
// Nothing here judges a change: what changed, and passed or failed, are the core's
// and the engine's.

import type { ChangeGroup, Changes, DiffLine, FileChange, Pick, Playtest, Playtests, SnapshotInfo } from "../../backend";

/** Every file waiting for review. */
export function filesOf(changes: Changes): FileChange[] {
  return changes.groups.flatMap((group) => group.files);
}

export function picksOf(files: FileChange[]): Pick[] {
  return files.map((file) => ({ path: file.path, version: file.version }));
}

/** "14:02" today, "30 Nov, 14:02" another day. */
export function when(ms: number, now: number = Date.now()): string {
  const date = new Date(ms);
  const time = date.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  if (date.toDateString() === new Date(now).toDateString()) return time;
  return `${date.toLocaleDateString("en-GB", { day: "numeric", month: "short" })}, ${time}`;
}

/** Since when the changes are counted, in a sentence's words. */
export function sinceWords(accepted: SnapshotInfo): string {
  return accepted.kind === "first_open"
    ? `the studio first opened this project at ${when(accepted.at_ms)}`
    : `you accepted at ${when(accepted.at_ms)}`;
}

/** Who made a group's changes, in words: the request's own words are shown beside this. */
export function groupTitle(group: ChangeGroup): string {
  if (group.request?.by_studio) return "The studio's own change";
  if (group.request) return "You asked";
  if (!group.known) return "Changed at a time the studio no longer keeps";
  return "Changed by hand, or outside the studio";
}

/** When a group's changes were made. */
export function groupTime(group: ChangeGroup): string {
  const from = group.from_ms === null ? null : when(group.from_ms);
  const to = group.to_ms === null ? null : when(group.to_ms);
  if (group.request) {
    const asked = `${group.request.by_studio ? "On your click at" : "Asked at"} ${from ?? when(group.request.at_ms)}`;
    if (group.running) return `${asked}, still running: more may change`;
    return to ? `${asked}, ended at ${to}` : `${asked}, ended`;
  }
  if (from === null) return to ? `Before ${to}` : "Before the oldest snapshot the studio keeps";
  return `Between ${from} and ${to ?? "now"}`;
}

/** A short name for a group, for a note about another group. */
export function groupLabel(group: ChangeGroup | undefined): string {
  if (!group) return "an earlier group";
  if (group.request) return `during “${group.request.words}”`;
  return group.known ? "by hand" : "at a time the studio no longer keeps";
}

/** One playtest on both sides. */
export interface PlaytestRow {
  name: string;
  path: string;
  before: Playtest | null;
  after: Playtest | null;
  /** True when it is on one side only, or passed on one side and failed on the other, or ended in another state. */
  changed: boolean;
}

/** Every playtest of either side, the changed ones first, then by name. */
export function comparePlaytests(before: Playtests | null, after: Playtests | null): PlaytestRow[] {
  const rows = new Map<string, PlaytestRow>();
  for (const playtest of before?.playtests ?? []) {
    rows.set(playtest.path, { name: playtest.name, path: playtest.path, before: playtest, after: null, changed: true });
  }
  for (const playtest of after?.playtests ?? []) {
    const row = rows.get(playtest.path) ?? { name: playtest.name, path: playtest.path, before: null, after: null, changed: true };
    row.after = playtest;
    rows.set(playtest.path, row);
  }
  for (const row of rows.values()) {
    row.changed = !row.before || !row.after || row.before.ok !== row.after.ok || row.before.state_hash !== row.after.state_hash;
  }
  return [...rows.values()].sort((a, b) => Number(b.changed) - Number(a.changed) || a.name.localeCompare(b.name));
}

/** "7 of 7 pass", "4 of 6 pass, 2 fail". */
export function passWords(playtests: Playtests): string {
  const total = playtests.playtests.length;
  const failed = playtests.playtests.filter((playtest) => !playtest.ok).length;
  return failed === 0 ? `${total} of ${total} pass` : `${total - failed} of ${total} pass, ${failed} fail`;
}

/** The lines shown, and runs of unchanged lines folded away. */
export type Piece = { kind: "lines"; lines: DiffLine[] } | { kind: "folded"; lines: DiffLine[] };

/** Unchanged lines more than `context` away from a change are folded, in runs. */
export function fold(lines: DiffLine[], context = 3): Piece[] {
  const near = lines.map(() => false);
  lines.forEach((line, index) => {
    if (line.change === "same") return;
    for (let at = Math.max(0, index - context); at <= Math.min(lines.length - 1, index + context); at += 1) near[at] = true;
  });
  const pieces: Piece[] = [];
  let index = 0;
  while (index < lines.length) {
    const shown = near[index] === true;
    let end = index;
    while (end < lines.length && (near[end] === true) === shown) end += 1;
    const run = lines.slice(index, end);
    // A fold of one line hides nothing worth hiding.
    if (!shown && run.length === 1) {
      const last = pieces[pieces.length - 1];
      if (last?.kind === "lines") last.lines.push(...run);
      else pieces.push({ kind: "lines", lines: run });
    } else if (shown) {
      const last = pieces[pieces.length - 1];
      if (last?.kind === "lines") last.lines.push(...run);
      else pieces.push({ kind: "lines", lines: run });
    } else {
      pieces.push({ kind: "folded", lines: run });
    }
    index = end;
  }
  return pieces;
}

/** "464 bytes", "29.5 KiB", "1.2 MiB". */
export function size(bytes: number): string {
  if (bytes < 1024) return `${bytes.toLocaleString("en-US")} ${bytes === 1 ? "byte" : "bytes"}`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}
