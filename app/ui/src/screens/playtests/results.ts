// What the screen derives from the core's answers: the order of the cards and
// the place of playtests run on their own. Nothing here judges a playtest:
// passed and failed are the engine's.

import type { Answer, Playtest, Playtests } from "../../backend";

/** Playtests run on their own on top of the full run `base`, by the path asked for. */
export interface Singles {
  base: Answer<Playtests> | null;
  answers: ReadonlyMap<string, Answer<Playtests>>;
}

export const NO_SINGLES: Singles = { base: null, answers: new Map() };

/** Keep one more answer. Answers on top of an older full run are dropped. */
export function addSingle(
  singles: Singles,
  base: Answer<Playtests> | null,
  path: string,
  answer: Answer<Playtests>,
): Singles {
  const answers = new Map(singles.base === base ? singles.answers : []);
  // The newest run wins when two of them ran the same playtest.
  answers.delete(path);
  answers.set(path, answer);
  return { base, answers };
}

/**
 * The full run's playtests, with those run since in their place, failed first
 * and then by name. `again` counts the ones that were run since.
 */
export function merge(
  run: Playtests,
  singles: ReadonlyMap<string, Answer<Playtests>>,
): { playtests: Playtest[]; again: number } {
  const newer = new Map<string, Playtest>();
  for (const answer of singles.values()) {
    if (answer.status !== "ok") continue;
    for (const playtest of answer.value.playtests) newer.set(playtest.path, playtest);
  }
  const playtests = run.playtests.map((playtest) => newer.get(playtest.path) ?? playtest);
  playtests.sort((a, b) => Number(a.ok) - Number(b.ok) || a.name.localeCompare(b.name));
  return { playtests, again: run.playtests.filter((playtest) => newer.has(playtest.path)).length };
}

const runs = new WeakMap<Playtest, number>();
let latest = 0;

/**
 * A different number for each result received. A new run writes new pictures
 * under the same names, so the screen asks for them again when this changes.
 */
export function runKey(result: Playtest): number {
  let key = runs.get(result);
  if (key === undefined) {
    latest += 1;
    key = latest;
    runs.set(result, key);
  }
  return key;
}

/** A count of pixels or frames, as it is worth reading: "518,400". */
export function number(n: number): string {
  return n.toLocaleString("en-US");
}
