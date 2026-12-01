// The Agent screen's words: where an agent stands, and what the producer points at.
//
// A state is told by a word and a sign as well as a colour. Aqua is live or
// passed, amber waits for the producer, coral failed, slate not yet.

import type { AgentState, Answer, LookingAt, Playtests, Problems } from "../../backend";
import type { StateName } from "../../parts";
import { AREAS } from "../../shell/areas";
import type { AreaId } from "../../shell/areas";
import type { Targets } from "../../state/studio";

export function stateOf(state: AgentState): { sign: StateName; word: string } {
  switch (state.state) {
    case "not_installed":
      return { sign: "not_yet", word: "Not installed" };
    case "not_signed_in":
      return { sign: "waiting", word: "Not signed in" };
    case "ready":
      return { sign: "passed", word: "Ready" };
    case "working":
      return { sign: "passed", word: "Working" };
    case "waiting_for_producer":
      return { sign: "waiting", word: "Waiting for you" };
    case "stopped":
      return { sign: "not_yet", word: "Stopped" };
    case "failed":
      return { sign: "failed", word: "Failed" };
  }
}

/** The agent is running: it can take a request, or works on one. */
export function running(state: AgentState): boolean {
  return state.state === "ready" || state.state === "working" || state.state === "waiting_for_producer";
}

/** What the producer is looking at in `area`, from what the screens already hold. */
export function pointingFrom(
  area: AreaId,
  targets: Targets,
  playtests: Answer<Playtests> | null,
  problems: Answer<Problems> | null,
): LookingAt {
  const selected: Record<string, string> = {};
  if (area === "playtests" && targets.playtests?.name) {
    const name = targets.playtests.name;
    const found = playtests?.status === "ok" ? playtests.value.playtests.find((playtest) => playtest.name === name) : undefined;
    selected.playtest = found?.path ?? name;
  }
  if (area === "world" && targets.world) {
    const { moment, entity } = targets.world;
    if (moment.playtest) selected.playtest = moment.playtest;
    if (moment.scene) selected.scene = moment.scene;
    if (moment.frame !== null) selected.frame = String(moment.frame);
    if (entity) selected.entity = entity;
  }
  if (area === "problems" && targets.problems && problems?.status === "ok") {
    const problem = problems.value.diagnostics[targets.problems.index];
    if (problem) {
      const place = problem.file ? ` ${problem.file}${problem.line !== null ? `:${problem.line}` : ""}` : "";
      selected.problem = `${problem.code}${place}`;
    }
  }
  if (area === "live" && targets.live?.ask.playtest) selected.replay = targets.live.ask.playtest;
  return { area, selected };
}

/** The area's name as the rail shows it. */
export function areaLabel(area: string): string {
  return AREAS.find((candidate) => candidate.id === area)?.label ?? area;
}
