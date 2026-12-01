// The Changes screen against the recorded answers: what changed, by the request
// during which it changed, with the playtests on both sides; accept, and reject
// only after asking once, naming every file.

import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { App } from "../../App";
import type { Answer, Changes, Outcome } from "../../backend";
import { fixtureBackend, recorded } from "../../backend/fixture";
import type { FixtureBackend, Situation } from "../../backend/fixture";
import { comparePlaytests, fold, groupTime, groupTitle, when } from "./model";

function backendIn(situation: Situation = "review") {
  return fixtureBackend({ delay: 0, situation });
}

function rail() {
  return screen.getByRole("navigation", { name: "Areas" });
}

async function openChanges(backend: FixtureBackend = backendIn()) {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /river-town/ }));
  await screen.findByRole("navigation", { name: "Areas" });
  fireEvent.click(within(rail()).getByRole("button", { name: /Changes/ }));
  return backend;
}

const area = () => screen.getByRole("region", { name: "Changes" });
const groups = () => within(area()).queryAllByRole("article");

function group(name: RegExp) {
  const found = groups().find((article) => name.test(article.getAttribute("aria-label") ?? ""));
  if (!found) throw new Error(`no group ${name}`);
  return found;
}

function file(article: HTMLElement, path: string) {
  const item = within(article)
    .getAllByRole("listitem")
    .find((candidate) => candidate.querySelector("button[aria-expanded]")?.textContent?.includes(path));
  if (!item) throw new Error(`no file ${path}`);
  return item;
}

describe("the Changes screen", () => {
  it("says in words that nothing changed, and the rail shows no count", async () => {
    await openChanges(backendIn("clean"));
    expect(await within(area()).findByText(/^Nothing has changed since the studio first opened this project at /)).toBeInTheDocument();
    expect(within(area()).queryByRole("button", { name: "Accept all" })).toBeNull();
    const changes = within(rail()).getByRole("button", { name: /Changes/ });
    expect(changes.querySelector("[data-state]")).toBeNull();
    expect(changes).not.toHaveTextContent("not yet");
  });

  it("groups the files by the request during which they changed, with the words that were asked", async () => {
    await openChanges();
    await waitFor(() => expect(groups()).toHaveLength(2));
    expect(within(rail()).getByRole("button", { name: /Changes/ }).querySelector('[data-state="waiting"]')).toHaveTextContent("4");
    expect(area().querySelector("header")).toHaveTextContent("4 files wait for your reviewchanged since the studio first opened this project at");

    const asked = group(/^You asked/);
    expect(asked).toHaveTextContent("Paint the houses magenta, and make the playtests pass again.");
    // The recorded request is of the same day as the tests' clock (src/test/setup.ts): the time alone.
    expect(asked).toHaveTextContent("Asked at 03:04, ended at 03:04 · 3 files changed");
    const paths = within(within(asked).getByRole("region", { name: "Files" }))
      .getAllByRole("button", { expanded: false })
      .map((button) => button.textContent);
    expect(paths).toEqual([
      expect.stringContaining("changed prefabs/house.toml"),
      expect.stringContaining("removed tests/catalog.toml"),
      expect.stringContaining("changed tests/refs/hamlet.png"),
    ]);

    const byHand = group(/^Changed by hand/);
    expect(byHand).toHaveTextContent("Between 03:04 and now · 1 file changed");
    expect(byHand).toHaveTextContent("added notes.md");
  });

  it("shows the playtests on both sides, each state hash, and which ones changed", async () => {
    await openChanges();
    await waitFor(() => expect(groups()).toHaveLength(2));
    const asked = within(group(/^You asked/)).getByRole("region", { name: "Playtests before and after" });
    // The verdict leads, with its sign: after it, then before.
    expect(asked).toHaveTextContent("After: 4 of 6 pass, 2 failBefore: 7 of 7 pass · 7 playtests changed");
    expect(within(asked).getByText("After:").closest("[data-state]")).toHaveAttribute("data-state", "failed");
    const town = within(asked).getByRole("rowheader", { name: "town" }).closest("tr")!;
    expect(town).toHaveTextContent("passed7641be113609588e");
    expect(town).toHaveTextContent("failedc59de2b5d5f5ad46");
    expect(town).toHaveTextContent("changed");
    expect(town.querySelector('[data-state="failed"] svg')).not.toBeNull();
    const catalog = within(asked).getByRole("rowheader", { name: "catalog" }).closest("tr")!;
    expect(catalog).toHaveTextContent("not there");

    // A changed playtest's pictures, side by side, read from the snapshots.
    fireEvent.click(within(town).getByRole("button", { name: "Pictures" }));
    const figures = await within(asked).findAllByRole("figure");
    expect(figures.map((figure) => figure.querySelector("figcaption")?.textContent)).toEqual(["Before, frame 346", "After, frame 346"]);
    await waitFor(() => expect(figures.every((figure) => figure.querySelector("img"))).toBe(true));
    const sources = figures.map((figure) => figure.querySelector("img")!.getAttribute("src"));
    expect(sources[0]).not.toBe(sources[1]);

    // The group that runs to now compares with the latest run.
    const byHand = within(group(/^Changed by hand/)).getByRole("region", { name: "Playtests before and after" });
    await waitFor(() => expect(byHand).toHaveTextContent("Now (latest run): 4 of 6 pass, 2 failBefore: 4 of 6 pass, 2 fail · none changed"));
    expect(within(byHand).queryAllByRole("rowheader")).toHaveLength(0);
    fireEvent.click(within(byHand).getByRole("button", { name: "Show the 6 playtests that are the same" }));
    expect(within(byHand).getAllByRole("rowheader")).toHaveLength(6);
  });

  it("opens a text with its changed lines marked, and a picture as accepted and now", async () => {
    await openChanges();
    await waitFor(() => expect(groups()).toHaveLength(2));
    const asked = group(/^You asked/);

    const house = file(asked, "prefabs/house.toml");
    fireEvent.click(within(house).getByRole("button", { expanded: false }));
    const table = await within(house).findByRole("table", { name: "Lines as accepted and now" });
    const marked = within(table)
      .getAllByRole("row")
      .filter((row) => row.querySelector('[aria-label="removed"], [aria-label="added"]'));
    expect(marked.map((row) => row.textContent)).toEqual(['10−color = "#e8d8b0"', '10+color = "#ff00ff"']);
    expect(within(table).getAllByRole("button", { name: /Show \d+ lines that are the same/ }).length).toBeGreaterThan(0);

    const hamlet = file(asked, "tests/refs/hamlet.png");
    fireEvent.click(within(hamlet).getByRole("button", { expanded: false }));
    const figures = await within(hamlet).findAllByRole("figure");
    expect(figures.map((figure) => figure.querySelector("figcaption")?.textContent)).toEqual(["Accepted", "Now"]);
    await waitFor(() => expect(figures.every((figure) => figure.querySelector("img"))).toBe(true));
    const [before, now] = figures.map((figure) => figure.querySelector("img")!);
    expect(before!.getAttribute("alt")).toBe("tests/refs/hamlet.png, as you accepted it");
    expect(before!.getAttribute("src")).not.toBe(now!.getAttribute("src"));
  });

  it("asks once before rejecting, naming what is put back and what is removed", async () => {
    const backend = await openChanges();
    await waitFor(() => expect(groups()).toHaveLength(2));
    const reject = vi.spyOn(backend, "reject");

    fireEvent.click(screen.getByRole("button", { name: "Reject all…" }));
    let dialog = screen.getByRole("dialog");
    expect(dialog).toHaveTextContent("Put 4 files back as they were when the studio first opened this project at");
    expect(within(dialog).getAllByRole("listitem").map((item) => item.textContent)).toEqual([
      "prefabs/house.toml",
      "tests/catalog.toml",
      "tests/refs/hamlet.png",
      "notes.md",
    ]);
    expect(dialog).toHaveTextContent("Removed, because added since:notes.md");
    expect(document.activeElement).toBe(within(dialog).getByRole("button", { name: "Keep them" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Keep them" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Reject all…" }));
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(reject).not.toHaveBeenCalled();

    // One group, then put back.
    fireEvent.click(within(group(/^You asked/)).getByRole("button", { name: "Reject these 3 files…" }));
    dialog = screen.getByRole("dialog");
    expect(dialog).toHaveTextContent("Put 3 files back");
    fireEvent.click(within(dialog).getByRole("button", { name: "Put them back" }));
    await waitFor(() => expect(reject).toHaveBeenCalledTimes(1));
    expect(reject.mock.calls[0]![0].map((pick) => pick.path)).toEqual(["prefabs/house.toml", "tests/catalog.toml", "tests/refs/hamlet.png"]);
    expect(reject.mock.calls[0]![0].every((pick, index) => index === 1 ? pick.version === null : pick.version?.length === 64)).toBe(true);
    const done = await within(area()).findByRole("status");
    expect(done).toHaveTextContent("You put back 3 files as accepted: prefabs/house.toml, tests/catalog.toml, tests/refs/hamlet.png.");
    await waitFor(() => expect(groups()).toHaveLength(1));
  });

  it("rejects one file, asking about that file alone", async () => {
    const backend = await openChanges();
    await waitFor(() => expect(groups()).toHaveLength(2));
    const reject = vi.spyOn(backend, "reject");
    const notes = file(group(/^Changed by hand/), "notes.md");
    fireEvent.click(within(notes).getByRole("button", { name: /^Reject notes.md/ }));
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveTextContent("Put 1 file back as it was when");
    expect(within(dialog).getAllByRole("listitem")).toHaveLength(1);
    fireEvent.click(within(dialog).getByRole("button", { name: "Put it back" }));
    expect(await within(area()).findByRole("status")).toHaveTextContent("You removed 1 file added since: notes.md.");
    expect(reject.mock.calls[0]![0]).toHaveLength(1);
    await waitFor(() => expect(groups()).toHaveLength(1));
  });

  it("accepts a group without asking, and the others stay to review", async () => {
    const backend = await openChanges();
    await waitFor(() => expect(groups()).toHaveLength(2));
    const accept = vi.spyOn(backend, "accept");
    fireEvent.click(within(group(/^Changed by hand/)).getByRole("button", { name: "Accept this file" }));
    expect(await within(area()).findByRole("status")).toHaveTextContent("You accepted 1 file: notes.md.");
    expect(accept).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(groups()).toHaveLength(1));
    expect(within(rail()).getByRole("button", { name: /Changes/ }).querySelector('[data-state="waiting"]')).toHaveTextContent("3");
    fireEvent.click(screen.getByRole("button", { name: "Accept all" }));
    await waitFor(() => expect(groups()).toHaveLength(0));
    expect(within(area()).getByText(/^Nothing has changed since you accepted at /)).toBeInTheDocument();
  });

  it("names every file left as it is, and why", async () => {
    const backend = await openChanges();
    await waitFor(() => expect(groups()).toHaveLength(2));
    const left: Answer<Outcome> = {
      status: "ok",
      value: {
        snapshot: null,
        done: [],
        removed: [],
        left: [{ path: "notes.md", reason: "It changed again since you looked; look at it again first." }],
        took_ms: 1,
      },
    };
    vi.spyOn(backend, "reject").mockResolvedValue(left);
    fireEvent.click(within(file(group(/^Changed by hand/), "notes.md")).getByRole("button", { name: /^Reject notes.md/ }));
    fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Put it back" }));
    const done = await within(area()).findByRole("status");
    expect(done).toHaveTextContent("Nothing was put back.");
    expect(done).toHaveTextContent("left as it is notes.md: It changed again since you looked; look at it again first.");
    expect(done.querySelector('[data-state="waiting"] svg')).not.toBeNull();
  });

  it("says why changes cannot be shown, never an empty list", async () => {
    const backend = backendIn("clean");
    const reason = "This project's files are 600 MiB; the studio keeps snapshots of projects up to 512 MiB, so it cannot show what changed.";
    vi.spyOn(backend, "changes").mockResolvedValue({ status: "unanswered", reason });
    await openChanges(backend);
    expect(await within(area()).findByText(reason)).toBeInTheDocument();
    expect(within(area()).queryByText(/Nothing has changed/)).toBeNull();
  });

  it("follows a change of the files without being asked", async () => {
    const backend = await openChanges(backendIn("clean"));
    await within(area()).findByText(/^Nothing has changed/);
    act(() => backend.change("mistake"));
    await waitFor(() => expect(groups()).toHaveLength(1));
    expect(groups()[0]).toHaveTextContent("changed scenes/valley.toml");
  });
});

describe("what the screen derives", () => {
  it("folds long runs of lines that are the same, keeping three around each change", () => {
    const lines = Array.from({ length: 20 }, (_, index) => ({
      change: index === 10 ? ("added" as const) : ("same" as const),
      before: index === 10 ? null : index + 1,
      after: index + 1,
      text: `line ${index}`,
    }));
    const pieces = fold(lines);
    expect(pieces.map((piece) => `${piece.kind} ${piece.lines.length}`)).toEqual(["folded 7", "lines 7", "folded 6"]);
    expect(fold(lines.slice(6, 14)).map((piece) => piece.kind)).toEqual(["lines"]);
  });

  it("calls a playtest changed only when its result or state differs, or it is on one side only", () => {
    const review = recorded<Answer<Changes>>("changes.review");
    if (review.status !== "ok") throw new Error("ok");
    const [asked, byHand] = review.value.groups;
    const value = <T,>(answer: Answer<T> | null) => (answer?.status === "ok" ? answer.value : null);
    expect(comparePlaytests(value(asked!.before), value(asked!.after)).filter((row) => row.changed)).toHaveLength(7);
    expect(comparePlaytests(value(byHand!.before), value(byHand!.before)).some((row) => row.changed)).toBe(false);
  });

  it("says a time as a clock today and with its day otherwise", () => {
    const now = new Date(2026, 11, 1, 15, 0).getTime();
    expect(when(new Date(2026, 11, 1, 14, 2).getTime(), now)).toBe("14:02");
    expect(when(new Date(2026, 10, 30, 9, 5).getTime(), now)).toBe("30 Nov, 09:05");
  });
});

describe("the studio's own change", () => {
  it("is named as the studio's, with its words, and never as a request of yours", () => {
    const at = new Date(2026, 11, 1, 14, 2).getTime();
    const group = {
      id: "g",
      request: { id: "move-1", words: "Moved this project to engine 0.8.2.", at_ms: at, by_studio: true },
      known: true,
      running: false,
      from_ms: at,
      to_ms: at,
      before: null,
      after: null,
      files: [],
    };
    expect(groupTitle(group)).toBe("The studio's own change");
    expect(groupTime(group)).toMatch(/^On your click at /);
    expect(groupTitle({ ...group, request: { ...group.request, by_studio: undefined } })).toBe("You asked");
  });
});

describe("the day of a change", () => {
  it("shows the date of a request from another day, and the time alone for one of today", async () => {
    // The day after the recorded answers were made.
    vi.setSystemTime(Date.UTC(2026, 11, 2, 9, 0));
    await openChanges();
    await waitFor(() => expect(groups()).toHaveLength(2));
    expect(group(/^You asked/)).toHaveTextContent("Asked at 1 Dec, 03:04, ended at 1 Dec, 03:04 · 3 files changed");
    expect(group(/^Changed by hand/)).toHaveTextContent("Between 1 Dec, 03:04 and now · 1 file changed");
    expect(area().querySelector("header")).toHaveTextContent("since the studio first opened this project at 1 Dec, 03:04");
  });
});
