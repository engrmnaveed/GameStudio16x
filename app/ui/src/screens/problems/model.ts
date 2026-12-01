// The problems as the list shows them: in the order the engine gave them,
// gathered by file. Nothing is reworded, added or left out.

import type { Diagnostic } from "../../backend";
import type { StateName } from "../../parts";

export interface Entry {
  /** The same problem has the same key in the next answer: same code, file, line and message. */
  key: string;
  /** Its place in the engine's list. Other screens point at a problem by this. */
  index: number;
  diagnostic: Diagnostic;
}

export interface FileGroup {
  /** Null for problems that name no file. */
  file: string | null;
  entries: Entry[];
}

/** One group a file, in the order each file first appears. */
export function groupByFile(diagnostics: readonly Diagnostic[]): FileGroup[] {
  const groups = new Map<string | null, Entry[]>();
  const seen = new Map<string, number>();
  diagnostics.forEach((diagnostic, index) => {
    const same = JSON.stringify([diagnostic.code, diagnostic.file, diagnostic.line, diagnostic.message]);
    // Two problems can be alike in all four. The count tells them apart.
    const nth = seen.get(same) ?? 0;
    seen.set(same, nth + 1);
    const entry = { key: `${same}#${nth}`, index, diagnostic };
    const group = groups.get(diagnostic.file);
    if (group) group.push(entry);
    else groups.set(diagnostic.file, [entry]);
  });
  return [...groups].map(([file, entries]) => ({ file, entries }));
}

export function stateOf(severity: string): StateName {
  if (severity === "error") return "failed";
  if (severity === "warning") return "waiting";
  return "not_yet";
}

/** "file:line:column", with only as much as the engine gave. Null when it gave no file. */
export function placeOf({ file, line, column }: Diagnostic): string | null {
  if (file === null) return null;
  if (line === null) return file;
  return column === null ? `${file}:${line}` : `${file}:${line}:${column}`;
}

/** The lines of a file's text. A last newline does not make one more line. */
export function linesOf(text: string): string[] {
  const lines = text.split(/\r?\n/);
  if (lines.length > 1 && lines[lines.length - 1] === "") lines.pop();
  return lines;
}

/**
 * The engine's text as paragraphs for a column of any width: a line break inside a paragraph, made
 * by the engine to fit its own width, becomes a space, so that a narrow column does not break each
 * line a second time. Every word stays, in its order. Kept as they are: blank lines between
 * paragraphs, and any line that starts with a space, a tab, a list's mark or a number and a point.
 */
export function paragraphs(text: string): string {
  const lines = text.split(/\r?\n/);
  const kept = (line: string) => line.trim() === "" || /^(\s|[-*•>]\s|\d+[.)]\s)/.test(line);
  let out = "";
  lines.forEach((line, index) => {
    if (index === 0) out = line;
    else if (kept(line) || kept(lines[index - 1]!)) out += `\n${line}`;
    else out += ` ${line}`;
  });
  return out;
}

/** How many lines are shown on each side of the problem's line. */
export const AROUND = 8;

/** The first and last line (from 1) to show around `line`, or from the top when there is none. */
export function around(line: number | null, total: number): [number, number] {
  if (line === null) return [1, Math.min(total, 2 * AROUND + 1)];
  const at = Math.min(Math.max(line, 1), total);
  return [Math.max(1, at - AROUND), Math.min(total, at + AROUND)];
}

/** What stands before the caret so that it falls under `column` (from 1, in characters). Tabs stay tabs. */
export function caretPad(text: string, column: number): string {
  const before = Array.from(text).slice(0, column - 1);
  const pad = before.map((character) => (character === "\t" ? "\t" : " ")).join("");
  return pad + " ".repeat(Math.max(0, column - 1 - before.length));
}
