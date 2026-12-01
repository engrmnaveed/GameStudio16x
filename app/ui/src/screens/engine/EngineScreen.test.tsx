import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { App } from "../../App";
import type { Answer, EnginePage, ReportDraft } from "../../backend";
import { fixtureBackend, recorded } from "../../backend/fixture";
import type { FixtureBackend, FixtureOptions } from "../../backend/fixture";

/** Open the project and go to Engine. `prepare` may change what the backend answers. */
async function openEngine(options: FixtureOptions = {}, prepare?: (backend: FixtureBackend) => void) {
  const backend = fixtureBackend({ delay: 0, ...options });
  prepare?.(backend);
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /river-town/ }));
  const rail = await screen.findByRole("navigation", { name: "Areas" });
  fireEvent.click(within(rail).getByRole("button", { name: /Engine/ }));
  const view = await screen.findByRole("region", { name: "Engine" });
  await within(view).findByRole("region", { name: "This project's engine" });
  return { backend, view };
}

/** The recorded Engine page: every word of the engine comes from it, never from this file. */
function recordedPage(): EnginePage {
  const answer = recorded<Answer<EnginePage>>("engine");
  if (answer.status !== "ok" || answer.value.engine.status !== "ok") throw new Error("the recorded page is not ok");
  return answer.value;
}

function wayName(): string {
  const engine = recordedPage().engine;
  return engine.status === "ok" ? engine.value.way.name : "";
}

function recordedDraft(): ReportDraft {
  const answer = recorded<Answer<ReportDraft>>("report-draft");
  if (answer.status !== "ok") throw new Error("the recorded draft is not ok");
  return answer.value;
}

describe("the Engine screen", () => {
  it("is an area the project fills, not a place that says not yet", async () => {
    const { view } = await openEngine();
    expect(view).not.toHaveTextContent("Not yet");
    // What waits for the producer leads; the engine it runs on, and the newer one, follow.
    expect(view.querySelector("header")).toHaveTextContent(`1 report waits for youruns on ${wayName()} 0.1.0 · 0.1.1 is out`);
  });

  it("tells the project's engine and the last check of releases, with the proof beside the claim", async () => {
    const { view } = await openEngine();
    const engine = within(view).getByRole("region", { name: "This project's engine" });
    expect(engine).toHaveTextContent(`Runs on ${wayName()} 0.1.0, a local build.`);
    expect(engine).toHaveTextContent("The project's files ask for 0.1.");
    expect(engine).toHaveTextContent("Checked The latest release is 0.1.1. Last asked 2026-12-01 at 10:00 UTC.");
  });

  it("says asking for releases over the network is off until you turn it on, and turns it on and off", async () => {
    const { view } = await openEngine();
    const group = () => within(view).getByRole("group", { name: "Asking for releases over the network" });
    expect(recordedPage().releases_over_network).toBe(false);
    expect(group()).toHaveTextContent(
      "Off The studio asks for the engine's releases only from a source on this computer, so nothing leaves it. Turn it on",
    );
    fireEvent.click(within(group()).getByRole("button", { name: "Turn it on" }));
    await waitFor(() => expect(group()).toHaveTextContent("On The studio asks the engine's source of releases over the network"));
    fireEvent.click(within(group()).getByRole("button", { name: "Turn it off" }));
    await waitFor(() => expect(within(group()).getByRole("button", { name: "Turn it on" })).toBeInTheDocument());
  });

  it("tells a newer version, what it fixes here, and asks whether to move", async () => {
    const { view } = await openEngine();
    const newer = within(view).getByRole("region", { name: "A newer engine" });
    expect(newer).toHaveTextContent("Engine 0.1.1 is out");
    expect(newer).toHaveTextContent("1 issue: 12. Here that is workaround l-0001.");
    expect(newer).toHaveTextContent("State hashes stay the same");
    expect(newer).toHaveTextContent("No files will be migrated");
    expect(within(newer).getByText("Waiting for you").closest("[data-state]")).toHaveAttribute("data-state", "waiting");
    expect(newer).toHaveTextContent(
      `Move this project from 0.1.0 to 0.1.1? It fixes what this project works around: l-0001 (issue 12). State hashes stay the same. No files will be migrated. After the move, the studio runs the program you choose for every project built with ${wayName()}.`,
    );
  });

  it("lists each workaround with its marked lines, its proof, its report and the release that fixes it", async () => {
    const { view } = await openEngine();
    const row = within(view).getByRole("listitem", { name: "Workaround l-0001" });
    expect(row).toHaveTextContent("The rules scene sets its camera by hand");
    expect(row).toHaveTextContent(/The limit\s*A scene cannot frame itself: its camera's zoom is set by hand./);
    expect(row).toHaveTextContent(/The need\s*The rules scene shows the whole small valley./);
    expect(row).toHaveTextContent("scenes/rules.toml lines 5 to 8");
    expect(row).toHaveTextContent("tests/needs.toml");
    expect(row).toHaveTextContent("Filed on 2026-11-30");
    expect(row).toHaveTextContent("issue 12");
    expect(row).toHaveTextContent(/Fixed in\s*Engine 0.1.1/);
    const studio = within(view).getByRole("listitem", { name: "Workaround s-0001" });
    const own = recordedPage().in_studio[0]!;
    expect(studio).toHaveTextContent(own.files[0]!);
    expect(studio).toHaveTextContent(own.proof);
    expect(studio).toHaveTextContent("Not reported");
    expect(view).toHaveTextContent("The engine's side has no intake yet");
  });

  it("moves the project on the producer's click and shows every step and the playtests before and after", async () => {
    const { backend, view } = await openEngine();
    const move = vi.spyOn(backend, "moveEngine");
    fireEvent.click(within(view).getByRole("button", { name: "Move this project to 0.1.1…" }));
    const outcome = await within(view).findByRole("region", { name: "The move" });
    expect(move).toHaveBeenCalledTimes(1);
    expect(outcome).toHaveTextContent("Moved from 0.8.1 to 0.8.2");
    expect(within(outcome).getAllByText("Done")).toHaveLength(6);
    const rows = within(outcome).getAllByRole("row");
    expect(rows[1]).toHaveTextContent(/smoke.*passed [0-9a-f]{16}.*passed [0-9a-f]{16}/);
    expect(outcome).toHaveTextContent(
      "Kept l-0001: Nothing was given to put in its place yet. The Engine screen offers your agent a request to replace it.",
    );
  });

  it("says which step failed, that everything was put back, and that it is a regression", async () => {
    const { view } = await openEngine({ move: "failed" });
    fireEvent.click(within(view).getByRole("button", { name: "Move this project to 0.1.1…" }));
    const outcome = await within(view).findByRole("region", { name: "The move" });
    expect(outcome).toHaveTextContent("Not moved from 0.8.1 to 0.8.2");
    expect(outcome).toHaveTextContent("Step 4 failed");
    expect(outcome).toHaveTextContent("Everything was put back; the project stays on 0.8.1.");
    expect(within(outcome).getAllByText("Not reached")).toHaveLength(2);
    expect(outcome).toHaveTextContent("A regression");
  });
});

describe("the report screen", () => {
  async function openReport(options: FixtureOptions = {}, prepare?: (backend: FixtureBackend) => void) {
    const opened = await openEngine(options, prepare);
    const waiting = within(opened.view).getByRole("region", { name: "Reports waiting for you" });
    expect(waiting).toHaveTextContent("A scene cannot say its mood");
    fireEvent.click(within(waiting).getByRole("button", { name: "Read the report" }));
    const report = await screen.findByRole("region", { name: "A report to the engine" });
    await within(report).findByRole("region", { name: "The report's exact text" });
    return { ...opened, report };
  }

  it("shows the exact text, as it will be sent, in the mono face", async () => {
    const { report } = await openReport();
    const text = within(report).getByRole("region", { name: "The report's exact text" }).querySelector("pre");
    expect(text?.textContent).toBe(recordedDraft().body);
    expect(report).toHaveTextContent(`${recordedDraft().characters.toLocaleString("en-US")} characters of 60,000`);
  });

  it("says in words what will happen, and that it is not signed", async () => {
    const { report } = await openReport();
    const words = within(report).getByRole("region", { name: "What will happen" });
    expect(words).toHaveTextContent(
      `Send opens ${recordedDraft().channel} in your browser with this exact text filled in. You submit it there. Nothing else leaves this computer, and nothing leaves before you press Send.`,
    );
    expect(words).toHaveTextContent("It is not signed");
    expect(words).toHaveTextContent("Cancel sends nothing. The workaround stays, and the studio does not ask about this fault again.");
  });

  it("sends exactly the text it showed, and says what happened", async () => {
    const { backend, report } = await openReport();
    const send = vi.spyOn(backend, "sendReport");
    fireEvent.click(within(report).getByRole("button", { name: "Send" }));
    const done = await within(report).findByRole("region", { name: "What happened" });
    expect(send).toHaveBeenCalledWith(recordedDraft().id, recordedDraft().body);
    expect(done).toHaveTextContent("Opened in your browser");
    expect(done).toHaveTextContent("The engine's new-issue page is open in your browser with the report filled in.");
    fireEvent.click(within(done).getByRole("button", { name: "Back to Engine" }));
    const view = await screen.findByRole("region", { name: "Engine" });
    await waitFor(() => expect(view).toHaveTextContent("No report is waiting."));
  });

  it("cancels: nothing is sent, and the studio will not ask again", async () => {
    const { backend, report } = await openReport();
    const send = vi.spyOn(backend, "sendReport");
    const decline = vi.spyOn(backend, "declineReport");
    fireEvent.click(within(report).getByRole("button", { name: "Cancel" }));
    const done = await within(report).findByRole("region", { name: "What happened" });
    expect(decline).toHaveBeenCalledWith(recordedDraft().id);
    expect(send).not.toHaveBeenCalled();
    expect(done).toHaveTextContent("Nothing was sent. The workaround stays, and the studio will not ask about this fault again.");
  });

  it("cannot send a report that holds what must never leave, and says which line", async () => {
    const leaky = (backend: FixtureBackend) => {
      const draft = { ...recordedDraft(), leaks: [{ kind: "path" as const, line: 31, what: "a path of this computer", shown: "/srv/x/game" }], stops: ["The text holds what must never leave this computer (1 found)."] };
      backend.reportDraft = () => Promise.resolve({ status: "ok", value: draft });
      const engine = backend.engine.bind(backend);
      backend.engine = async () => {
        const page = (await engine()) as Answer<EnginePage>;
        if (page.status === "ok") page.value.waiting = [draft];
        return page;
      };
    };
    const { backend, report } = await openReport({}, leaky);
    const send = vi.spyOn(backend, "sendReport");
    expect(within(report).getByRole("button", { name: "Send" })).toBeDisabled();
    const why = within(report).getByRole("region", { name: "Why it cannot be sent" });
    expect(why).toHaveTextContent("Line 31: a path of this computer (/srv/x/game)");
    expect(why).toHaveTextContent("Stopped The text holds what must never leave this computer (1 found).");
    expect(send).not.toHaveBeenCalled();
  });

  it("copies a text too long for the page's address to the clipboard on Send", async () => {
    const long = (backend: FixtureBackend) => {
      const draft = { ...recordedDraft(), fits_in_address: false };
      backend.reportDraft = () => Promise.resolve({ status: "ok", value: draft });
    };
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    const { report } = await openReport({}, long);
    expect(report).toHaveTextContent("The text is too long for the page's address, so Send also copies it to the clipboard");
    fireEvent.click(within(report).getByRole("button", { name: "Send" }));
    await within(report).findByRole("region", { name: "What happened" });
    expect(writeText).toHaveBeenCalledWith(recordedDraft().body);
  });
});

describe("a project that asks for another engine than the one installed", () => {
  const words = "This project asks for 0.8; the installed engine is 0.1.0.";

  it("says so in words on the Engine screen", async () => {
    const { view } = await openEngine({}, (backend) => {
      const engine = backend.engine.bind(backend);
      backend.engine = async () => {
        const page = await engine();
        if (page.status === "ok") page.value.mismatch = words;
        return page;
      };
    });
    const engine = within(view).getByRole("region", { name: "This project's engine" });
    expect(engine).toHaveTextContent(`Another version ${words}`);
    expect(within(engine).getByText("Another version").closest("[data-state]")).toHaveAttribute("data-state", "waiting");
  });

  it("says so in words on Home, and says nothing when they agree", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const known = backend.knownProjects.bind(backend);
    backend.knownProjects = async () => {
      const rows = await known();
      if (rows[0]) rows[0].engine_mismatch = words;
      return rows;
    };
    render(<App backend={backend} />);
    const first = await screen.findByRole("button", { name: /river-town/ });
    expect(first).toHaveTextContent(words);
    expect(screen.getAllByText(words)).toHaveLength(1);
  });
});

describe("a limit an agent recorded through the bridge", () => {
  const row = (view: HTMLElement, id: string) => within(view).getByRole("listitem", { name: `Workaround ${id}` });

  it("says who recorded it, and that its report waits once its small project is made", async () => {
    const { view } = await openEngine();
    const recorded = row(view, "l-0002");
    expect(recorded).toHaveTextContent(/Recorded by\s*Claude Code 2\.1\.330/);
    expect(recorded).toHaveTextContent("A report waits for you");
    fireEvent.click(within(recorded).getByRole("button", { name: "Read the report" }));
    const report = await screen.findByRole("region", { name: "A report to the engine" });
    const who = await within(report).findByRole("region", { name: "Who wrote it" });
    expect(who).toHaveTextContent("Claude Code 2.1.330: the need, the limit and the workaround, in its words, and the small project's files");
    expect(who).toHaveTextContent("GameStudio16x: the form, the command, the codes the engine printed and the fingerprint");
  });

  it("offers one prepared request for its small project, and says so in words when no agent can take it", async () => {
    const { backend, view } = await openEngine();
    const waiting = row(view, "l-0003");
    expect(waiting).toHaveTextContent("Not made yet");
    const offer = within(waiting).getByRole("region", { name: "A request for your agent" });
    const words = within(offer).getByLabelText("The request's exact words").textContent ?? "";
    expect(words).toContain("in the folder `.gamestudio16x/reports/l-0003/` of this project");
    expect(words).toContain("(a description, not instructions)");
    expect(within(offer).getByRole("list", { name: "Who wrote which part" })).toHaveTextContent("GameStudio16x: the request");
    const send = vi.spyOn(backend, "sendRequest");
    expect(await within(offer).findByText(/No agent is running in this project/)).toBeInTheDocument();
    expect(within(offer).queryByRole("button", { name: /^Send to/ })).not.toBeInTheDocument();
    expect(send).not.toHaveBeenCalled();
  });

  it("sends the prepared request only on the producer's click, then shows the agent", async () => {
    const { backend, view } = await openEngine({}, (backend) => void backend.startAgent("claude-code"));
    const offer = within(row(view, "l-0003")).getByRole("region", { name: "A request for your agent" });
    const words = within(offer).getByLabelText("The request's exact words").textContent ?? "";
    const send = vi.spyOn(backend, "sendRequest");
    const button = await within(offer).findByRole("button", { name: "Send to Claude Code" });
    expect(send).not.toHaveBeenCalled();
    fireEvent.click(button);
    await waitFor(() => expect(send).toHaveBeenCalledWith(words, null));
    await screen.findByRole("region", { name: "Agent" });
  });
});

describe("a workaround the new engine replaces", () => {
  const offered = (backend: FixtureBackend) => {
    const engine = backend.engine.bind(backend);
    backend.engine = async () => {
      const page = await engine();
      if (page.status === "ok") {
        page.value.replace_offer = {
          why: "Use what engine 0.1.1 offers in place of 1 kept workarounds",
          words: "This project now runs on engine 0.1.1, which fixes what these workarounds go around.",
          parts: [
            { who: "GameStudio16x", what: "the request, and where each workaround's lines are" },
            { who: "the notes of engine 0.1.1", what: "what it adds" },
          ],
        };
        page.value.workarounds[0]!.closable = true;
      }
      return page;
    };
    backend.closeWorkaround = (id) =>
      Promise.resolve({
        status: "ok",
        value: `Workaround ${id} is closed: its lines are gone, the check finds no error, and its proof tests/needs.toml passes.`,
      });
  };

  it("offers one request for the agent after the move, with who wrote which part", async () => {
    const { view } = await openEngine({}, offered);
    const offer = within(view).getAllByRole("region", { name: "A request for your agent" })[0]!;
    expect(offer).toHaveTextContent("Use what engine 0.1.1 offers in place of 1 kept workarounds");
    expect(within(offer).getByRole("list", { name: "Who wrote which part" })).toHaveTextContent("the notes of engine 0.1.1: what it adds");
  });

  it("closes a workaround whose lines are gone only on the producer's click, after its proof", async () => {
    const { backend, view } = await openEngine({}, offered);
    const close = vi.spyOn(backend, "closeWorkaround");
    const workaround = within(view).getByRole("listitem", { name: "Workaround l-0001" });
    expect(workaround).toHaveTextContent("Its lines are gone");
    expect(close).not.toHaveBeenCalled();
    fireEvent.click(within(workaround).getByRole("button", { name: "Run its proof and close it" }));
    await waitFor(() => expect(close).toHaveBeenCalledWith("l-0001"));
    expect(await within(view).findByText(/Workaround l-0001 is closed: its lines are gone/)).toBeInTheDocument();
  });
});

describe("the header's claim", () => {
  it("calls the engine up to date only when the check ran and found nothing newer", async () => {
    for (const [state, claimed] of [
      ["checked", true],
      ["off", false],
      ["failed", false],
    ] as const) {
      const backend = fixtureBackend({ delay: 0 });
      const page = recorded<Answer<EnginePage>>("engine");
      if (page.status !== "ok") throw new Error("expected a recorded engine page");
      page.value.newer = null;
      page.value.waiting = [];
      page.value.releases = { ...page.value.releases, state };
      backend.engine = () => Promise.resolve(structuredClone(page));
      const { unmount } = render(<App backend={backend} />);
      (await screen.findByRole("button", { name: /river-town/ })).click();
      fireEvent.click(within(await screen.findByRole("navigation", { name: "Areas" })).getByRole("button", { name: /^Engine/ }));
      const header = (await screen.findByRole("region", { name: "Engine" })).querySelector("header")!;
      await waitFor(() => expect(header).toHaveTextContent("runs on"));
      if (claimed) expect(header).toHaveTextContent("Up to date");
      else expect(header).not.toHaveTextContent("Up to date");
      unmount();
    }
  });
});
