// What the producer is looking at, as the core keeps it for an agent's `looking_at`: the
// area in view and what is selected there, from what the window already knows.

import type { Answer, Diagnostic, LookingAt, Playtests } from "../backend";
import type { AreaId } from "../shell/areas";
import type { Targets } from "./studio";

export function lookingAt(
  area: AreaId,
  targets: Targets,
  problem: Diagnostic | null,
  playtests: Answer<Playtests> | null,
): LookingAt {
  const none: LookingAt = { area, problem: null, playtest: null, moment: null, entity: null };
  switch (area) {
    case "problems":
      return { ...none, problem };
    case "playtests": {
      const name = targets.playtests?.name;
      const found = playtests?.status === "ok" ? playtests.value.playtests.find((playtest) => playtest.name === name) : undefined;
      return { ...none, playtest: found?.path ?? null };
    }
    case "world": {
      // Without a target, World shows the engine's own default moment.
      const moment = targets.world?.moment ?? { playtest: null, scene: null, frame: null };
      return { ...none, playtest: moment.playtest, moment, entity: targets.world?.entity ?? null };
    }
    case "live": {
      const ask = targets.live?.ask;
      if (!ask?.playtest) return none;
      return { ...none, playtest: ask.playtest, moment: { playtest: ask.playtest, scene: null, frame: ask.pause_at } };
    }
    default:
      return none;
  }
}
