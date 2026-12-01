import { act, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { App } from "../App";
import { fixtureBackend } from "../backend/fixture";
import { AREAS, areaState } from "./areas";

async function openRiverTown(situation: "clean" | "mistake" | "repaint" = "clean") {
  const backend = fixtureBackend({ delay: 0, situation });
  render(<App backend={backend} />);
  (await screen.findByRole("button", { name: /river-town/ })).click();
  await screen.findByRole("navigation", { name: "Areas" });
  return backend;
}

describe("the areas of the layout", () => {
  it("each have their place, and only what a project can fill is ready", () => {
    const filled = ["live", "problems", "playtests", "world"];
    const states = Object.fromEntries(AREAS.map((area) => [area.id, areaState(area, filled)]));
    expect(states).toEqual({
      live: "ready",
      problems: "ready",
      playtests: "ready",
      world: "ready",
      agent: "hidden",
      changes: "not_yet",
      engine: "not_yet",
      timeline: "not_yet",
      templates: "hidden",
      budgets: "hidden",
      files: "hidden",
      map: "hidden",
      look: "hidden",
      code: "hidden",
    });
  });
});

describe("the window of an open project", () => {
  it("starts on Home with the projects opened before", async () => {
    render(<App backend={fixtureBackend({ delay: 0 })} />);
    expect(await screen.findByRole("button", { name: /river-town/ })).toBeEnabled();
    expect(screen.getByRole("button", { name: /old-maze/ })).toBeDisabled();
    expect(screen.getByText("The folder is gone")).toBeInTheDocument();
  });

  it("shows the areas the project fills, says 'not yet' for later ones and hides the rest", async () => {
    await openRiverTown();
    const rail = screen.getByRole("navigation", { name: "Areas" });
    for (const label of ["Live view", "Problems", "Playtests", "World", "Agent", "Changes", "Engine", "Timeline"]) {
      expect(rail).toHaveTextContent(label);
    }
    for (const label of ["Templates", "Budgets", "Files", "Map", "Look", "Code"]) {
      expect(rail).not.toHaveTextContent(label);
    }
    expect(screen.getByRole("button", { name: /Agent/ })).not.toHaveTextContent("not yet");
    expect(screen.getByRole("button", { name: /Changes/ })).not.toHaveTextContent("not yet");
    expect(screen.getByRole("button", { name: /Engine/ })).not.toHaveTextContent("not yet");
    expect(screen.getByRole("button", { name: /Timeline/ })).toHaveTextContent("not yet");
  });

  it("says what is true of the files, in words as well as colour", async () => {
    await openRiverTown();
    const status = screen.getByRole("status");
    await waitFor(() => expect(status).toHaveTextContent("7 playtests pass"));
    expect(status).toHaveTextContent("No problems");
  });

  it("shows fresh problems and runs the playtests again when a file changes", async () => {
    const backend = await openRiverTown();
    const status = screen.getByRole("status");
    await waitFor(() => expect(status).toHaveTextContent("7 playtests pass"));

    act(() => backend.change("mistake"));
    await waitFor(() => expect(status).toHaveTextContent("3 errors"));
    expect(status).toHaveTextContent("scenes/valley.toml");

    act(() => backend.change("repaint"));
    await waitFor(() => expect(status).toHaveTextContent("4 of 7 playtests fail"));
    expect(status).toHaveTextContent("No problems");
  });

  it("opens the page of a later area with what it will hold", async () => {
    await openRiverTown();
    act(() => screen.getByRole("button", { name: /Timeline/ }).click());
    expect(await screen.findByText(/arrives in a later version/)).toBeInTheDocument();
    expect(screen.getByText(/The frames of a run/)).toBeInTheDocument();
  });
});
