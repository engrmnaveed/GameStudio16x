import { describe, expect, it } from "vitest";

import type { Answer, Diagnostic, Playtests, Problems } from "../backend";
import { recorded } from "../backend/fixture";
import { lookingAt } from "./looking";

const problem = (): Diagnostic => {
  const answer = recorded<Answer<Problems>>("problems.mistake");
  if (answer.status !== "ok") throw new Error("the recorded problems are an answer");
  return answer.value.diagnostics[0]!;
};
const playtests = () => recorded<Answer<Playtests>>("playtests.pass");

describe("what the producer is looking at", () => {
  it("is the area in view and what is selected there, nothing else", () => {
    const targets = {
      world: { moment: { playtest: "tests/hamlet.toml", scene: null, frame: 71 }, entity: "17" },
      playtests: { name: "hamlet" },
    };
    expect(lookingAt("world", targets, problem(), playtests())).toEqual({
      area: "world",
      problem: null,
      playtest: "tests/hamlet.toml",
      moment: { playtest: "tests/hamlet.toml", scene: null, frame: 71 },
      entity: "17",
    });
    expect(lookingAt("problems", targets, problem(), playtests())).toEqual({
      area: "problems",
      problem: problem(),
      playtest: null,
      moment: null,
      entity: null,
    });
    expect(lookingAt("playtests", targets, null, playtests()).playtest).toBe("tests/hamlet.toml");
    expect(lookingAt("agent", targets, problem(), playtests())).toEqual({
      area: "agent",
      problem: null,
      playtest: null,
      moment: null,
      entity: null,
    });
  });

  it("says no more than the window knows", () => {
    // Playtests not yet run: the name has no file to name.
    expect(lookingAt("playtests", { playtests: { name: "hamlet" } }, null, null).playtest).toBeNull();
    // World with no target shows the engine's default moment.
    expect(lookingAt("world", {}, null, null).moment).toEqual({ playtest: null, scene: null, frame: null });
    // Live view playing live, then replaying a playtest to a frame.
    expect(lookingAt("live", {}, null, null).moment).toBeNull();
    const replay = { live: { ask: { playtest: "tests/hamlet.toml", pause_at: 40 } } };
    expect(lookingAt("live", replay, null, null).moment).toEqual({ playtest: "tests/hamlet.toml", scene: null, frame: 40 });
  });
});
