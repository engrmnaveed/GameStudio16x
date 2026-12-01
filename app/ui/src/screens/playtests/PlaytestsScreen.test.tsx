// The Playtests screen against the recorded answers: what it shows is what the
// engine said, and it never shows a pass it does not have.

import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { App } from "../../App";
import type { Answer, Diagnostic, Playtest, Playtests } from "../../backend";
import { fixtureBackend, recorded } from "../../backend/fixture";
import type { FixtureBackend, Situation } from "../../backend/fixture";

// The two screens this one leads to, standing in as what they were asked to show.
vi.mock("../live/LiveScreen", async () => {
  const { useStudio } = await import("../../state/studio");
  return { LiveScreen: () => <pre data-testid="live-target">{JSON.stringify(useStudio().targets.live)}</pre> };
});
vi.mock("../world/WorldScreen", async () => {
  const { useStudio } = await import("../../state/studio");
  return {
    WorldScreen: () => {
      const { targets, go } = useStudio();
      return (
        <>
          <pre data-testid="world-target">{JSON.stringify(targets.world)}</pre>
          <button type="button" onClick={() => go("playtests", { name: "village" })}>
            Elsewhere: the village playtest
          </button>
        </>
      );
    },
  };
});

function value<T>(answer: Answer<T>): T {
  if (answer.status !== "ok") throw new Error(`expected an answer, got ${answer.status}`);
  return answer.value;
}

const PASS = () => recorded<Answer<Playtests>>("playtests.pass");
const FAIL = () => recorded<Answer<Playtests>>("playtests.fail");

function playtestOf(answer: Answer<Playtests>, name: string): Playtest {
  const found = value(answer).playtests.find((playtest) => playtest.name === name);
  if (!found) throw new Error(`no playtest ${name}`);
  return found;
}

/** A run of these playtests alone, as "run this playtest" answers. */
function runOf(playtests: Playtest[], more: Partial<Playtests> = {}): Answer<Playtests> {
  const failed = playtests.filter((playtest) => !playtest.ok).length;
  return {
    status: "ok",
    value: {
      ok: failed === 0,
      passed: playtests.length - failed,
      failed,
      playtests,
      diagnostics: [],
      took_ms: 40,
      ...more,
    },
  };
}

function later<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

function backendIn(situation: Situation = "clean") {
  return fixtureBackend({ delay: 0, situation });
}

function nav(name: RegExp) {
  fireEvent.click(within(screen.getByRole("navigation", { name: "Areas" })).getByRole("button", { name }));
}

async function openPlaytests(backend: FixtureBackend = backendIn()) {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /river-town/ }));
  await screen.findByRole("navigation", { name: "Areas" });
  nav(/Playtests/);
  return backend;
}

const area = () => screen.getByRole("region", { name: "Playtests" });
const header = () => area().querySelector("header")!;
const runAll = () => within(header()).getByRole("button");

async function cards() {
  const list = await screen.findByRole("list", { name: "All playtests" });
  return within(list).getAllByRole("button");
}

const names = (shown: HTMLElement[]) => shown.map((card) => card.querySelector("[title]")?.textContent);

async function card(name: string) {
  const found = (await cards()).find((candidate) => candidate.querySelector("[title]")?.textContent === name);
  if (!found) throw new Error(`no card ${name}`);
  return found;
}

async function select(name: string) {
  fireEvent.click(await card(name));
  return screen.getByRole("region", { name: `Playtest ${name}` });
}

/** The labelled pictures of a block, with the file each one shows. */
function shownIn(block: HTMLElement) {
  return within(block)
    .queryAllByRole("figure")
    .map((figure) => [
      figure.querySelector("figcaption")?.textContent,
      figure.querySelector("img:not([aria-hidden])")?.getAttribute("src")?.match(/[^/]+\.png/)?.[0],
    ]);
}

describe("the grid of playtests", () => {
  it("shows a clean run as seven passed, each with the engine's state hash", async () => {
    await openPlaytests();
    const shown = await cards();
    expect(names(shown)).toEqual(["catalog", "charter", "hamlet", "needs", "town", "turn_and_clear", "village"]);
    for (const [index, playtest] of value(PASS()).playtests.entries()) {
      expect(playtest.state_hash).toMatch(/^[0-9a-f]{16}$/);
      expect(shown[index]).toHaveTextContent(playtest.state_hash ?? "");
      expect(shown[index]).toHaveTextContent("passed");
      expect(shown[index]!.querySelector('[data-state="passed"] svg')).not.toBeNull();
    }
    expect(header()).toHaveTextContent("7 of 7 passran in 96 ms");
    expect(await card("town")).toHaveTextContent("349 frames · 21 expected");
    expect(await card("charter")).toHaveTextContent("no pictures");
    // No details until one is chosen.
    expect(screen.queryByRole("region", { name: /^Playtest / })).toBeNull();
  });

  it("puts the failed ones first, and shows what the game draws now", async () => {
    await openPlaytests(backendIn("repaint"));
    const shown = await cards();
    expect(names(shown)).toEqual(["catalog", "hamlet", "town", "village", "charter", "needs", "turn_and_clear"]);
    expect(shown.map((one) => one.querySelector("[data-state]")?.getAttribute("data-state"))).toEqual([
      "failed",
      "failed",
      "failed",
      "failed",
      "passed",
      "passed",
      "passed",
    ]);
    expect(header()).toHaveTextContent("4 of 7 failran in 131 ms");
    await waitFor(() => expect(shown[2]!.querySelector("img")?.getAttribute("src")).toContain("town_f346.png"));
  });

  it("follows the files from one run to the next without a reload", async () => {
    const backend = await openPlaytests();
    await cards();
    act(() => backend.change("repaint"));
    await waitFor(() => expect(header()).toHaveTextContent("4 of 7 fail"));
    expect(await card("town")).toHaveTextContent("c59de2b5d5f5ad46");
    act(() => backend.change("clean"));
    await waitFor(() => expect(header()).toHaveTextContent("7 of 7 pass"));
    expect(await card("town")).toHaveTextContent("7641be113609588e");
  });
});

describe("the selected playtest", () => {
  it("shows what it is, and the engine's problems as the engine wrote them", async () => {
    await openPlaytests(backendIn("repaint"));
    const detail = await select("town");
    expect(await card("town")).toHaveAttribute("aria-current", "true");
    for (const fact of ["tests/town.toml", "scenes/valley.toml", "Seed?1", "Frames349", "21 things", "c59de2b5d5f5ad46"]) {
      expect(detail).toHaveTextContent(fact);
    }
    const problems = within(detail).getByRole("region", { name: "Problems of this playtest" });
    const { diagnostics } = playtestOf(FAIL(), "town");
    expect(within(problems).getAllByRole("listitem")).toHaveLength(2);
    for (const problem of diagnostics) {
      expect(problems).toHaveTextContent(problem.message);
      expect(problems).toHaveTextContent(problem.hint!);
      expect(problems).toHaveTextContent(problem.notes[0]!);
    }
    expect(problems).toHaveTextContent("tests/town.toml:488");
  });

  it("puts Reference, Now and Difference side by side for each picture that differs", async () => {
    await openPlaytests(backendIn("repaint"));
    const detail = await select("town");
    const first = within(detail).getByRole("region", { name: "Frame 346" });
    const second = within(detail).getByRole("region", { name: "Frame 348" });
    expect(first).toHaveTextContent("13,727 of 518,400 pixels differ (allowed: 0)");
    expect(second).toHaveTextContent("8,800 of 518,400 pixels differ (allowed: 0)");
    await waitFor(() =>
      expect(shownIn(first)).toEqual([
        ["Reference", "town_iso.png"],
        ["Now", "town_f346.png"],
        ["Difference", "town_f346.diff.png"],
      ]),
    );
    await waitFor(() =>
      expect(shownIn(second)).toEqual([
        ["Reference", "town_perspective.png"],
        ["Now", "town_f348.png"],
        ["Difference", "town_f348.diff.png"],
      ]),
    );
  });

  it("flips Now and Reference in place, each label staying with its picture", async () => {
    await openPlaytests(backendIn("repaint"));
    const detail = await select("hamlet");
    const block = within(detail).getByRole("region", { name: "Frame 71" });
    const flip = within(block).getByRole("button", { name: "Flip Reference and Now" });
    expect(flip).toHaveAttribute("aria-pressed", "false");

    fireEvent.click(flip);
    expect(flip).toHaveAttribute("aria-pressed", "true");
    await waitFor(() =>
      expect(shownIn(block)).toEqual([
        ["Now", "hamlet_f71.png"],
        ["Reference", "hamlet.png"],
        ["Difference", "hamlet_f71.diff.png"],
      ]),
    );

    fireEvent.click(flip);
    await waitFor(() => expect(shownIn(block)[0]).toEqual(["Reference", "hamlet.png"]));
  });

  it("shows the reference alone when the picture is the same", async () => {
    await openPlaytests();
    const detail = await select("hamlet");
    const block = within(detail).getByRole("region", { name: "Frame 71" });
    expect(block).toHaveTextContent("the same picture");
    await waitFor(() => expect(shownIn(block)).toEqual([["Reference", "hamlet.png"]]));
    expect(within(block).queryByRole("button")).toBeNull();
    expect(within(detail).queryByRole("region", { name: "Problems of this playtest" })).toBeNull();
  });

  it("says in words a picture that is neither the same nor different", async () => {
    const answer = FAIL();
    const hamlet = playtestOf(answer, "hamlet");
    const check = hamlet.pictures[0]!;
    hamlet.pictures = [
      { ...check, frame: 5, status: "missing", status_word: "missing", difference: null },
      { ...check, frame: 6, status: "other", status_word: "unreadable", actual: null, difference: null },
    ];
    const backend = backendIn();
    vi.spyOn(backend, "playtests").mockResolvedValue(answer);
    await openPlaytests(backend);
    const detail = await select("hamlet");
    const missing = within(detail).getByRole("region", { name: "Frame 5" });
    expect(missing).toHaveTextContent("there is no reference picture yet");
    await waitFor(() => expect(shownIn(missing)).toEqual([["Now", "hamlet_f71.png"]]));
    const other = within(detail).getByRole("region", { name: "Frame 6" });
    expect(other).toHaveTextContent("the engine says unreadable");
    await waitFor(() => expect(shownIn(other)).toEqual([["Reference", "hamlet.png"]]));
  });

  it("closes, and stays chosen while another area is in view", async () => {
    await openPlaytests();
    await select("needs");
    expect(screen.getByRole("region", { name: "Playtest needs" })).toHaveTextContent("This playtest has no pictures.");

    nav(/Problems/);
    nav(/Playtests/);
    const detail = screen.getByRole("region", { name: "Playtest needs" });

    fireEvent.keyDown(within(detail).getByRole("button", { name: "Close" }), { key: "Escape" });
    expect(screen.queryByRole("region", { name: "Playtest needs" })).toBeNull();
    expect(await card("needs")).toHaveFocus();

    fireEvent.click(within(await select("town")).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("region", { name: "Playtest town" })).toBeNull();
  });

  it("is the one asked for from elsewhere", async () => {
    await openPlaytests();
    await cards();
    nav(/World/);
    fireEvent.click(screen.getByRole("button", { name: "Elsewhere: the village playtest" }));
    expect(await screen.findByRole("region", { name: "Playtest village" })).toHaveTextContent("tests/village.toml");
    expect(await card("village")).toHaveAttribute("aria-current", "true");
  });

  it("leads to Live view replaying it, and to the world at its last frame", async () => {
    await openPlaytests();
    fireEvent.click(within(await select("town")).getByRole("button", { name: "Watch in Live view" }));
    expect(JSON.parse(screen.getByTestId("live-target").textContent!)).toEqual({
      ask: { playtest: "tests/town.toml", pause_at: null },
    });

    nav(/Playtests/);
    fireEvent.click(screen.getByRole("button", { name: "See the world at its last frame" }));
    expect(JSON.parse(screen.getByTestId("world-target").textContent!)).toEqual({
      moment: { playtest: "tests/town.toml", scene: null, frame: null },
    });
  });
});

describe("running", () => {
  it("runs one playtest by its name and leaves the others as they were, until the next full run", async () => {
    const backend = backendIn();
    const asked = vi.spyOn(backend, "playtests");
    await openPlaytests(backend);
    const detail = await select("town");
    asked.mockResolvedValueOnce(runOf([playtestOf(FAIL(), "town")]));
    fireEvent.click(within(detail).getByRole("button", { name: "Run this playtest" }));
    expect(asked).toHaveBeenLastCalledWith("town");

    await waitFor(() => expect(header()).toHaveTextContent("1 of 7 failran in 96 ms · 1 run again since"));
    expect(detail).toHaveTextContent("Run on its own in 40 ms.");
    expect(detail).toHaveTextContent("c59de2b5d5f5ad46");
    const shown = await cards();
    expect(names(shown)[0]).toBe("town");
    expect(shown[0]).toHaveTextContent("failed");
    for (const other of shown.slice(1)) expect(other).toHaveTextContent("passed");
    expect(await card("hamlet")).toHaveTextContent("182c90eca3fc7328");

    fireEvent.click(runAll());
    await waitFor(() => expect(header()).toHaveTextContent("7 of 7 passran in 96 ms"));
    expect(header()).not.toHaveTextContent("run again");
    expect(await card("town")).toHaveTextContent("7641be113609588e");
    expect(detail).not.toHaveTextContent("Run on its own");
  });

  it("says in words when a playtest run on its own gave no result", async () => {
    const backend = backendIn();
    const asked = vi.spyOn(backend, "playtests");
    await openPlaytests(backend);
    const detail = await select("town");
    const failure = recorded<Answer<Playtests>>("answer.failed");
    asked.mockResolvedValueOnce(failure);
    fireEvent.click(within(detail).getByRole("button", { name: "Run this playtest" }));

    await waitFor(() => expect(detail).toHaveTextContent("Running it on its own gave no result."));
    if (failure.status !== "failed") throw new Error("expected a recorded failure");
    expect(detail).toHaveTextContent(failure.error.message);
    expect(detail).toHaveTextContent(failure.error.hint!);
    expect(header()).toHaveTextContent("7 of 7 pass");
    expect(header()).not.toHaveTextContent("run again");
  });

  it("drops a single result that arrives after a newer full run", async () => {
    const backend = backendIn();
    const asked = vi.spyOn(backend, "playtests");
    await openPlaytests(backend);
    const detail = await select("town");
    const slow = later<Answer<Playtests>>();
    asked.mockReturnValueOnce(slow.promise);
    fireEvent.click(within(detail).getByRole("button", { name: "Run this playtest" }));
    expect(within(detail).getByRole("button", { name: "Running…" })).toBeDisabled();

    act(() => backend.change("clean"));
    await act(async () => slow.resolve(runOf([playtestOf(FAIL(), "town")])));

    expect(header()).toHaveTextContent("7 of 7 pass");
    expect(await card("town")).toHaveTextContent("7641be113609588e");
    expect(within(detail).getByRole("button", { name: "Run this playtest" })).toBeEnabled();
  });

  it("claims nothing while the first run is going", async () => {
    const backend = backendIn();
    vi.spyOn(backend, "playtests").mockReturnValue(later<Answer<Playtests>>().promise);
    await openPlaytests(backend);
    expect(area()).toHaveTextContent("Running the playtests…");
    expect(area()).not.toHaveTextContent("pass");
    expect(runAll()).toHaveTextContent("Running…");
    expect(runAll()).toBeDisabled();
  });

  it("says when the files changed since the run it shows", async () => {
    const backend = backendIn();
    const asked = vi.spyOn(backend, "playtests");
    await openPlaytests(backend);
    await cards();
    expect(runAll()).toHaveTextContent("Run all");
    const first = later<Answer<Playtests>>();
    asked.mockReturnValueOnce(first.promise);

    act(() => backend.change("repaint"));
    expect(header()).toHaveTextContent("files changed since this run, running again");
    expect(runAll()).toBeDisabled();

    // A second change while that run is going: its answer is about older files too.
    const second = later<Answer<Playtests>>();
    asked.mockReturnValueOnce(second.promise);
    act(() => backend.change("repaint"));
    expect(header()).toHaveTextContent("files changed since this run, running again");

    await act(async () => first.resolve(FAIL()));
    expect(header()).toHaveTextContent("running again");
    await act(async () => second.resolve(FAIL()));
    expect(header()).not.toHaveTextContent("running again");
    expect(header()).toHaveTextContent("4 of 7 fail");
  });
});

describe("a run that did not give seven results", () => {
  async function opened(answer: Answer<Playtests>) {
    const backend = backendIn();
    vi.spyOn(backend, "playtests").mockResolvedValue(answer);
    await openPlaytests(backend);
    await waitFor(() => expect(area()).not.toHaveTextContent("Running the playtests…"));
  }

  it("says why a run failed", async () => {
    const failure = recorded<Answer<Playtests>>("answer.failed");
    await opened(failure);
    if (failure.status !== "failed") throw new Error("expected a recorded failure");
    expect(area()).toHaveTextContent("Failed");
    expect(area()).toHaveTextContent(failure.error.message);
    expect(area()).toHaveTextContent(failure.error.hint!);
    expect(area()).not.toHaveTextContent("pass");
    expect(runAll()).toBeEnabled();
  });

  it("says why a run was left unanswered", async () => {
    const unanswered = recorded<Answer<Playtests>>("answer.unanswered");
    await opened(unanswered);
    if (unanswered.status !== "unanswered") throw new Error("expected a recorded unanswered");
    expect(area()).toHaveTextContent(unanswered.reason);
    expect(area()).not.toHaveTextContent("pass");
  });

  it("says when the project has no playtests", async () => {
    await opened(runOf([]));
    expect(area()).toHaveTextContent("This project has no playtests.");
    expect(header()).not.toHaveTextContent("pass");
  });

  it("shows the problems that belong to no playtest, and does not call that a pass", async () => {
    const problem: Diagnostic = {
      code: "E0001",
      severity: "error",
      message: "a made-up problem of the whole project",
      file: "scenes/valley.toml",
      line: 3,
      column: 7,
      hint: "a made-up hint",
      notes: [],
    };
    await opened(runOf([], { ok: false, diagnostics: [problem] }));
    const general = within(area()).getByRole("region", { name: "Problems of the run" });
    expect(general).toHaveTextContent("a made-up problem of the whole project");
    expect(general).toHaveTextContent("a made-up hint");
    expect(general).toHaveTextContent("scenes/valley.toml:3:7");
    expect(area()).toHaveTextContent("No playtest ran.");
    expect(area()).not.toHaveTextContent("This project has no playtests.");
  });

  it("does not call a run a pass when the engine says it did not pass", async () => {
    await opened(runOf(value(PASS()).playtests, { ok: false }));
    expect(header()).toHaveTextContent("7 of 7 passbut the run reported problems");
  });
});

describe("keys among the cards", () => {
  it("move with the arrows, Home and End", async () => {
    await openPlaytests();
    const shown = await cards();
    shown[0]!.focus();
    fireEvent.keyDown(shown[0]!, { key: "ArrowRight" });
    expect(shown[1]).toHaveFocus();
    fireEvent.keyDown(shown[1]!, { key: "End" });
    expect(shown[shown.length - 1]).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: "ArrowUp" });
    expect(shown[shown.length - 2]).toHaveFocus();
  });
});
