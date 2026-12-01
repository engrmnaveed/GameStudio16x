import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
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

  it("shows the areas the project fills, puts later ones under Later and hides the rest", async () => {
    await openRiverTown();
    const rail = screen.getByRole("navigation", { name: "Areas" });
    for (const label of ["Live view", "Problems", "Playtests", "World", "Agent", "Changes", "Engine", "Timeline"]) {
      expect(rail).toHaveTextContent(label);
    }
    for (const label of ["Templates", "Budgets", "Files", "Map", "Look", "Code"]) {
      expect(rail).not.toHaveTextContent(label);
    }
    const later = within(rail).getByRole("region", { name: "Later" });
    expect(within(later).getByRole("button", { name: /Timeline/ })).toBeInTheDocument();
    expect(within(later).queryByRole("button", { name: /Engine/ })).toBeNull();
    // A later area is not told as a state: no sign, no "not yet" beside it.
    expect(within(later).getByRole("button", { name: /Timeline/ }).querySelector("[data-state]")).toBeNull();
    expect(screen.getByRole("button", { name: /Timeline/ })).toHaveAccessibleDescription(/Comes in a later version/);
  });

  it("says what each area holds, and the keys that show it", async () => {
    await openRiverTown();
    const problems = screen.getByRole("button", { name: /^Problems/ });
    expect(problems).toHaveAccessibleDescription(/Every problem in the project/);
    expect(problems).toHaveAttribute("aria-keyshortcuts", "Control+2");
  });

  it("moves between areas with the arrows, and shows one with Ctrl and its number", async () => {
    await openRiverTown();
    const live = screen.getByRole("button", { name: /^Live view/ });
    // One area is reached with Tab: the one in view.
    expect(live).toHaveAttribute("tabindex", "0");
    expect(screen.getByRole("button", { name: /^Problems/ })).toHaveAttribute("tabindex", "-1");
    live.focus();
    fireEvent.keyDown(live, { key: "ArrowDown" });
    expect(screen.getByRole("button", { name: /^Problems/ })).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: "End" });
    expect(screen.getByRole("button", { name: /^Timeline/ })).toHaveFocus();

    fireEvent.keyDown(window, { key: "3", ctrlKey: true });
    expect(await screen.findByRole("region", { name: "Playtests" })).toBeInTheDocument();
    // The screen that opened has the focus, from its title.
    expect(screen.getByRole("heading", { level: 1, name: "Playtests" })).toHaveFocus();
  });

  it("says what is true of the files, in words as well as colour", async () => {
    await openRiverTown();
    const foot = screen.getByRole("contentinfo", { name: "The project now" });
    await waitFor(() => expect(foot).toHaveTextContent("7 playtests pass"));
    expect(foot).toHaveTextContent("No problems");
    // Only the claims are read out when they change, not the buttons that hold them.
    expect(screen.getByRole("status")).toHaveTextContent("7 playtests pass. No problems.");
    expect(within(screen.getByRole("status")).queryByRole("button")).toBeNull();
  });

  it("shows fresh problems and runs the playtests again when a file changes", async () => {
    const backend = await openRiverTown();
    const status = screen.getByRole("contentinfo", { name: "The project now" });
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
    expect(await screen.findByText("Comes in a later version")).toBeInTheDocument();
    expect(screen.getByText(/the frames of a run/)).toBeInTheDocument();
  });
});
