// The loop, linked: from what is wrong to the agent, from the agent to what it changed, from a
// change to its playtests, and from a failed playtest to the changes that wait.

import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { App } from "../App";
import type { Answer, Changes } from "../backend";
import { fixtureBackend, recorded } from "../backend/fixture";
import type { FixtureBackend, Situation } from "../backend/fixture";

/**
 * Open River Town with the project's files already in `situation`. The situation is set before the
 * project opens, not changed after the rail appears: the studio listens for changes from an effect
 * that a slow machine can run after a change made that early, and the change would then be missed.
 */
async function open(situation: Situation = "clean", given?: FixtureBackend) {
  const backend = given ?? fixtureBackend({ delay: 0, agent: "waiting", situation });
  render(<App backend={backend} />);
  (await screen.findByRole("button", { name: /river-town/ })).click();
  const rail = await screen.findByRole("navigation", { name: "Areas" });
  return { backend, area: (name: string) => fireEvent.click(within(rail).getByRole("button", { name: new RegExp(`^${name}`) })) };
}

const box = () => screen.findByRole("textbox", { name: /Your next request/ });
const pointing = () => screen.getByRole("form", { name: "Your next request" });

describe("asking the agent about what is in view", () => {
  it("from a problem: Agent opens with the problem pointed at and the box ready", async () => {
    const { area } = await open("mistake");
    area("Problems");
    fireEvent.click(await screen.findByRole("button", { name: "Ask the agent about this problem" }));
    expect(await box()).toHaveFocus();
    expect(pointing()).toHaveTextContent("Pointing at Problems · problem E0201 scenes/valley.toml:313");
  });

  it("from a failed playtest, and from its picture's difference", async () => {
    const { area } = await open("repaint");
    area("Playtests");
    fireEvent.click(await within(screen.getByRole("list", { name: "All playtests" })).findByRole("button", { name: /^catalog/ }));
    const detail = await screen.findByRole("region", { name: "Playtest catalog" });
    expect(within(detail).getAllByRole("button", { name: "Ask the agent about this difference" }).length).toBeGreaterThan(0);
    fireEvent.click(within(detail).getByRole("button", { name: "Ask the agent about this playtest" }));
    expect(await box()).toHaveFocus();
    expect(pointing()).toHaveTextContent("Pointing at Playtests · playtest tests/catalog.toml");
  });

  it("from an entity in World", async () => {
    const { area } = await open();
    area("World");
    fireEvent.change(await screen.findByRole("combobox", { name: "Playtest" }), { target: { value: "tests/hamlet.toml" } });
    const entities = await screen.findByRole("listbox", { name: "Entities" });
    fireEvent.click(within(entities).getAllByRole("option")[0]!);
    fireEvent.click(await screen.findByRole("button", { name: "Ask the agent about this entity" }));
    expect(await box()).toHaveFocus();
    expect(pointing()).toHaveTextContent(/Pointing at World · playtest tests\/hamlet\.toml · entity/);
  });
});

describe("from the agent to what it changed", () => {
  it("a finished request offers its changes, and Changes brings its group into view", async () => {
    const backend = fixtureBackend({ delay: 0, agent: "waiting" });
    const conversation = await backend.conversation();
    const request = conversation!.requests[0]!;
    const changes = recorded<Answer<Changes>>("changes.review");
    if (changes.status !== "ok") throw new Error("expected recorded changes");
    changes.value.groups[0]!.request!.id = request.id;
    backend.changes = () => Promise.resolve(changes);
    const { area } = await open("clean", backend);
    area("Agent");
    const first = await screen.findByRole("article", { name: "Request 1" });
    fireEvent.click(await within(first).findByRole("button", { name: "See its changes: 3 files" }));
    const group = await screen.findByRole("article", { name: /Paint the houses magenta/ });
    expect(group).toHaveAttribute("data-wanted");
  });

  it("a file the agent changed opens its change while it waits for review", async () => {
    const { area } = await open("mistake");
    area("Agent");
    const first = await screen.findByRole("article", { name: "Request 1" });
    fireEvent.click(await within(first).findByRole("button", { name: "scenes/valley.toml" }));
    const file = (await screen.findByRole("button", { name: /changed scenes\/valley\.toml/ })).closest("li")!;
    expect(file).toHaveAttribute("data-wanted");
    expect(within(file).getByRole("button", { name: /changed scenes\/valley\.toml/ })).toHaveAttribute("aria-expanded", "true");
  });
});

describe("from a change to its playtests, and back", () => {
  it("a playtest of a group opens in Playtests", async () => {
    const { area } = await open("review");
    area("Changes");
    const group = await screen.findByRole("article", { name: /Paint the houses magenta/ });
    fireEvent.click(within(group).getByRole("button", { name: "town" }));
    expect(await screen.findByRole("region", { name: "Playtest town" })).toBeInTheDocument();
  });

  it("a failed playtest says changes wait for review, and the status line does too", async () => {
    const { area } = await open("repaint");
    const foot = screen.getByRole("contentinfo", { name: "The project now" });
    await waitFor(() => expect(foot).toHaveTextContent("1 changed file waits for your review"));
    area("Playtests");
    fireEvent.click(await within(screen.getByRole("list", { name: "All playtests" })).findByRole("button", { name: /^town/ }));
    const detail = await screen.findByRole("region", { name: "Playtest town" });
    fireEvent.click(await within(detail).findByRole("button", { name: "Review the changes" }));
    expect(await screen.findByRole("region", { name: "Changes" })).toBeInTheDocument();
  });
});

describe("the ranks of the actions", () => {
  it("one primary action, and the dangerous ones told apart", async () => {
    const { area } = await open("review");
    area("Changes");
    const header = (await screen.findByRole("region", { name: "Changes" })).querySelector("header")!;
    expect(within(header).getByRole("button", { name: "Accept all" })).toHaveAttribute("data-rank", "primary");
    expect(within(header).getByRole("button", { name: "Reject all…" })).toHaveAttribute("data-rank", "danger");
    fireEvent.click(within(header).getByRole("button", { name: "Reject all…" }));
    const dialog = screen.getByRole("dialog", { name: /Put 4 files back/ });
    expect(within(dialog).getByRole("button", { name: "Put them back" })).toHaveAttribute("data-rank", "danger");
    expect(within(dialog).getByRole("button", { name: "Keep them" })).toHaveFocus();

    area("Agent");
    expect(await screen.findByRole("button", { name: "Stop" })).toHaveAttribute("data-rank", "danger");
    expect(screen.getByRole("button", { name: "Allow" })).toHaveAttribute("data-rank", "primary");
    expect(screen.getByRole("button", { name: "Do not allow" })).toHaveAttribute("data-rank", "secondary");
  });
});
