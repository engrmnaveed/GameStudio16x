// The Agent screen's words: where an agent stands, and what the producer points at. What is
// pointed at is the bridge's record (state/looking.ts), the same an agent's `looking_at` gets.
//
// A state is told by a word and a sign as well as a colour. Aqua is live or
// passed, amber waits for the producer, coral failed, slate not yet.

import type { AgentState, LookingAt } from "../../backend";
import type { StateName } from "../../parts";
import { AREAS } from "../../shell/areas";

export function stateOf(state: AgentState): { sign: StateName; word: string } {
  switch (state.state) {
    case "not_installed":
      return { sign: "not_yet", word: "Not installed" };
    case "not_signed_in":
      return { sign: "waiting", word: "Not signed in" };
    case "ready":
      return { sign: "passed", word: "Ready" };
    case "working":
      return { sign: "working", word: "Working" };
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

/** What is pointed at, as pairs of the studio's word and the value as the studio knows it. */
export function pointedParts(look: LookingAt): [string, string][] {
  const parts: [string, string][] = [];
  if (look.problem) {
    const place = look.problem.file ? ` ${look.problem.file}${look.problem.line !== null ? `:${look.problem.line}` : ""}` : "";
    parts.push(["problem", `${look.problem.code}${place}`]);
  }
  if (look.playtest) parts.push(["playtest", look.playtest]);
  if (look.moment?.scene) parts.push(["scene", look.moment.scene]);
  if (look.moment && look.moment.frame !== null) parts.push(["frame", String(look.moment.frame)]);
  if (look.entity) parts.push(["entity", look.entity]);
  return parts;
}

/** The area's name as the rail shows it. */
export function areaLabel(area: string | null): string {
  if (area === null) return "the studio";
  return AREAS.find((candidate) => candidate.id === area)?.label ?? area;
}
