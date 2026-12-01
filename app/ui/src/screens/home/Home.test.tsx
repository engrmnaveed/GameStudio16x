import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { App } from "../../App";
import { fixtureBackend, recorded } from "../../backend/fixture";
import type { FixtureBackend } from "../../backend/fixture";
import type { Answer, EngineInfo, KnownProject, Studio } from "../../backend";

/** The studio as it answers when the engine of its one way to build is not set up. */
function withoutEngine(backend: FixtureBackend): FixtureBackend {
  const missing = recorded<Answer<EngineInfo>>("answer.failed");
  const studio = recorded<Studio>("studio");
  backend.studio = () => Promise.resolve({ ...studio, ways: studio.ways.map((way) => ({ ...way, engine: missing })) });
  return backend;
}

function withProjects(backend: FixtureBackend, projects: KnownProject[]): FixtureBackend {
  backend.knownProjects = () => Promise.resolve(projects);
  return backend;
}

describe("Home on a first run", () => {
  it("says the engine is a separate program, how to get going, and offers one first action", async () => {
    render(<App backend={withProjects(withoutEngine(fixtureBackend({ delay: 0 })), [])} />);
    const setup = await screen.findByRole("region", { name: "First, the engine" });
    expect(setup).toHaveTextContent("a separate program from its own makers");
    expect(setup).toHaveTextContent("does not include it");
    expect(setup).toHaveTextContent("release page has the engine for each system");
    expect(setup).toHaveTextContent("Unpack it");
    // The boundary's own words say why, beside the steps.
    const missing = recorded<Answer<EngineInfo>>("answer.failed");
    if (missing.status !== "failed") throw new Error("expected a recorded failure");
    expect(setup).toHaveTextContent(missing.error.message);
    const choose = within(setup).getByRole("button", { name: "Choose the engine's program…" });
    expect(choose).toHaveAttribute("data-rank", "primary");
    // Nothing else is primary while the engine is missing.
    expect(screen.getByRole("button", { name: "Open a project folder…" })).toHaveAttribute("data-rank", "secondary");
    expect(screen.getByText("No project yet.")).toBeInTheDocument();
  });

  it("opens the release page, where the engine is a download of its own, and the guide's Quick start", async () => {
    const backend = withoutEngine(fixtureBackend({ delay: 0 }));
    render(<App backend={backend} />);
    const setup = await screen.findByRole("region", { name: "First, the engine" });
    fireEvent.click(within(setup).getByRole("button", { name: "Open the release page" }));
    fireEvent.click(within(setup).getByRole("button", { name: "The guide's Quick start says how" }));
    await screen.findByRole("region", { name: "First, the engine" });
    expect(backend.pagesOpened()).toEqual(["releases", "quick_start"]);
  });

  it("explains the word engine in place, by keys as well", async () => {
    render(<App backend={withoutEngine(fixtureBackend({ delay: 0 }))} />);
    const ask = await screen.findByRole("button", { name: "What does “engine” mean?" });
    expect(ask).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(ask);
    expect(ask).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("note")).toHaveTextContent("The separate program that runs, checks and draws a game.");
    fireEvent.keyDown(ask, { key: "Escape" });
    expect(screen.queryByRole("note")).toBeNull();
  });

  it("makes opening a folder the first action once the engine is there and no project is", async () => {
    render(<App backend={withProjects(fixtureBackend({ delay: 0 }), [])} />);
    expect(await screen.findByRole("button", { name: "Open a project folder…" })).toHaveAttribute("data-rank", "primary");
    expect(screen.queryByRole("region", { name: "First, the engine" })).toBeNull();
    expect(screen.getByRole("region", { name: "Engine" })).toHaveTextContent("Ready");
  });
});

describe("Home with projects", () => {
  it("leads with the project opened last, and says what to do with one that is gone", async () => {
    render(<App backend={fixtureBackend({ delay: 0 })} />);
    const list = await screen.findByRole("list", { name: "Projects opened before" });
    const rows = within(list).getAllByRole("listitem");
    expect(rows[0]).toHaveTextContent("river-town");
    expect(rows[0]).toHaveTextContent("Opened last");
    expect(rows[1]).not.toHaveTextContent("Opened last");
    expect(rows[2]).toHaveTextContent("The folder is gone");
    expect(rows[2]).toHaveTextContent("open it from its new place");
    // With projects to open, no button pretends to be the first action.
    expect(screen.getByRole("button", { name: "Open a project folder…" })).toHaveAttribute("data-rank", "secondary");
  });

  it("says what a project that asks for another engine should do", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const known = recorded<KnownProject[]>("known-projects");
    known[1] = { ...known[1]!, engine_mismatch: "asks for engine 0.2; 0.1.0 is installed" };
    render(<App backend={withProjects(backend, known)} />);
    const list = await screen.findByRole("list", { name: "Projects opened before" });
    const row = within(list).getAllByRole("listitem")[1]!;
    expect(row).toHaveTextContent("asks for engine 0.2; 0.1.0 is installed");
    expect(row).toHaveTextContent("Engine page");
  });

  it("says what the studio is for, area by area", async () => {
    render(<App backend={fixtureBackend({ delay: 0 })} />);
    const jobs = await screen.findByRole("region", { name: "What you can do here" });
    for (const area of ["Live view", "Problems", "Playtests", "World", "Agent", "Changes"]) {
      expect(jobs).toHaveTextContent(area);
    }
  });

  it("says it is opening a project while it does", async () => {
    const backend = fixtureBackend({ delay: 0 });
    backend.openProject = () => new Promise(() => {});
    render(<App backend={backend} />);
    fireEvent.click(await screen.findByRole("button", { name: /river-town/ }));
    expect(await screen.findByText("Opening…")).toBeInTheDocument();
  });
});
