// World against the recorded moment: the playtest "hamlet" at its last frame,
// with 33 entities, 310 events and 28 regions on a 960 x 540 picture. The
// recorded answers hold that moment only and leave any other unanswered, so a
// change of moment is checked by what the screen asks.

import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { App } from "../../App";
import type { Answer, Picture, Region, World } from "../../backend";
import { fixtureBackend, recorded } from "../../backend/fixture";
import type { FixtureBackend } from "../../backend/fixture";
import { Shell } from "../../shell/Shell";
import { StudioProvider, useStudio } from "../../state/studio";
import type { StudioState } from "../../state/studio";
import { pick } from "./pick";

function value<T>(answer: Answer<T>): T {
  if (answer.status !== "ok") throw new Error("expected an answer");
  return answer.value;
}

const world = () => value(recorded<Answer<World>>("world.hamlet"));
const picture = () => value(recorded<Answer<Picture>>("picture.hamlet"));
const HAMLET = { playtest: "tests/hamlet.toml", scene: null, frame: null };
const START = { playtest: null, scene: null, frame: null };

/** World as it opens: at the start of the main scene. */
async function openStart(backend: FixtureBackend) {
  render(<App backend={backend} />);
  (await screen.findByRole("button", { name: /river-town/ })).click();
  const areas = await screen.findByRole("navigation", { name: "Areas" });
  act(() => within(areas).getByRole("button", { name: /World/ }).click());
}

/** World at the recorded moment: the playtest is chosen, as a producer would. */
async function openWorld(backend: FixtureBackend = fixtureBackend({ delay: 0 })) {
  await openStart(backend);
  const playtest = screen.getByRole("combobox", { name: "Playtest" });
  await waitFor(() => expect(within(playtest).getByRole("option", { name: "hamlet" })).toBeInTheDocument());
  fireEvent.change(playtest, { target: { value: HAMLET.playtest } });
  return backend;
}

const region = () => screen.getByRole("region", { name: "World" });
const entities = () => within(screen.getByRole("listbox", { name: "Entities" })).queryAllByRole("option");
const properties = () => screen.getByRole("region", { name: "Properties" });
const option = (name: RegExp) => within(screen.getByRole("listbox", { name: "Entities" })).getByRole("option", { name });
const openTab = (name: RegExp) => fireEvent.click(screen.getByRole("tab", { name }));
const outlined = (kind: "hover" | "selected") =>
  [...document.querySelectorAll(`[data-outline="${kind}"]`)].map((outline) => outline.getAttribute("data-entity"));

/** The picture on screen at half its size, since a test page has no layout of its own. */
async function stage() {
  const element = await screen.findByTestId("stage");
  vi.spyOn(element, "getBoundingClientRect").mockReturnValue({
    left: 100,
    top: 50,
    width: 480,
    height: 270,
  } as DOMRect);
  return element;
}

/**
 * The world and its picture are two answers, and the picture needs its bytes as well: the list of entities
 * can be shown well before the picture. An outline is drawn on the picture, so a test that looks for one
 * waits for both.
 */
async function worldAndPicture() {
  await screen.findByRole("listbox", { name: "Entities" });
  await screen.findByTestId("stage");
}

/** Where on the page a point of the picture is, at the size `stage` gives it. */
const at = (x: number, y: number) => ({ clientX: 100 + x / 2, clientY: 50 + y / 2 });

const rectOf = (entity: string): Region["rect"] => picture().regions.find((candidate) => candidate.entity === entity)!.rect;

describe("the World screen", () => {
  it("says where we are, with the proof", async () => {
    await openWorld();
    await waitFor(() =>
      expect(region()).toHaveTextContent("frame 71 · state 182c90eca3fc7328 · 33 entities · asked in 8.3 ms"),
    );
    expect(screen.getByRole("tab", { name: /Entities/ })).toHaveTextContent("33");
    expect(screen.getByRole("tab", { name: /Events/ })).toHaveTextContent("310");
    expect(screen.getByRole("tab", { name: /More/ })).toHaveTextContent(String(Object.keys(world().more).length));
  });

  it("asks for the world and the picture of the start of the main scene first", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const askedWorld = vi.spyOn(backend, "world");
    const askedPicture = vi.spyOn(backend, "picture");
    await openStart(backend);
    // The recorded answers do not hold that moment: the screen says why, for both.
    expect(await screen.findAllByText(/The recorded answers hold one moment only/)).toHaveLength(2);
    expect(screen.queryByRole("listbox", { name: "Entities" })).not.toBeInTheDocument();
    expect(screen.queryByTestId("stage")).not.toBeInTheDocument();
    expect(askedWorld.mock.calls).toEqual([[START]]);
    expect(askedPicture.mock.calls).toEqual([[START]]);
  });

  it("lists every entity and filters the list", async () => {
    await openWorld();
    await screen.findByRole("listbox", { name: "Entities" });
    expect(entities()).toHaveLength(33);
    // A name when it has one, its number when it has none, and "off" when it is not enabled.
    expect(option(/card_hamlet/)).toHaveTextContent("off");
    expect(option(/#19/)).toHaveTextContent("road");
    expect(option(/#19/)).toHaveTextContent("cell (14, 12)");
    expect(option(/banner/)).not.toHaveTextContent("off");

    const filter = screen.getByRole("searchbox", { name: "Filter entities" });
    // Four of the kind "house", and the button that is named after it.
    fireEvent.change(filter, { target: { value: "HOUSE" } });
    expect(entities()).toHaveLength(5);
    fireEvent.change(filter, { target: { value: "no such thing" } });
    expect(entities()).toHaveLength(0);
    expect(screen.getByText("No entity matches the filter.")).toBeInTheDocument();
  });

  it("shows the properties of the entity selected, as the engine gave them", async () => {
    await openWorld();
    await worldAndPicture();
    fireEvent.click(option(/banner/));
    expect(option(/banner/)).toHaveAttribute("aria-selected", "true");
    expect(properties()).toHaveTextContent("banner #5");
    expect(properties()).toHaveTextContent("screen_pos [20, 418]");
    expect(properties()).toHaveTextContent('shown "The hamlet is ready!"');
    expect(outlined("selected")).toEqual(["5"]);
  });

  it("shows an entity with no properties without assuming any", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const answer = recorded<Answer<World>>("world.hamlet");
    value(answer).entities = [{ id: "7", name: null, kind: null, enabled: true, place: null, properties: {} }];
    vi.spyOn(backend, "world").mockResolvedValue(answer);
    await openWorld(backend);
    await screen.findByRole("listbox", { name: "Entities" });
    fireEvent.click(option(/#7/));
    expect(properties()).toHaveTextContent("Nothing.");
  });

  it("moves through the list with the arrow keys", async () => {
    await openWorld();
    await screen.findByRole("listbox", { name: "Entities" });
    fireEvent.keyDown(entities()[0]!, { key: "ArrowDown" });
    expect(entities()[1]).toHaveAttribute("aria-selected", "true");
    expect(entities()[1]).toHaveFocus();
    fireEvent.keyDown(entities()[1]!, { key: "End" });
    expect(entities()[32]).toHaveAttribute("aria-selected", "true");
  });

  it("outlines and names what is under the pointer, and selects it on a click", async () => {
    await openWorld();
    const view = await stage();
    const [left, top, width, height] = rectOf("5");
    const middle = at(left + width / 2, top + height / 2);

    fireEvent.pointerMove(view, middle);
    expect(outlined("hover")).toEqual(["5"]);
    expect(within(view).getByText("banner")).toBeInTheDocument();
    fireEvent.pointerLeave(view);
    expect(outlined("hover")).toEqual([]);

    openTab(/Events/);
    fireEvent.click(view, middle);
    // A click asks what the thing is: the list opens with it selected.
    expect(option(/banner/)).toHaveAttribute("aria-selected", "true");
    expect(properties()).toHaveTextContent("The hamlet is ready!");
    expect(outlined("selected")).toEqual(["5"]);

    fireEvent.click(view, at(2, 300));
    expect(outlined("selected")).toEqual([]);
    expect(screen.queryByRole("region", { name: "Properties" })).not.toBeInTheDocument();
  });

  it("picks the smallest region under the point, what can be seen before what is hidden", async () => {
    await openWorld();
    const view = await stage();
    // A button of the toolbar lies inside the toolbar's own region.
    const [left, top, width, height] = rectOf("7");
    fireEvent.click(view, at(left + width / 2, top + height / 2));
    expect(option(/btn_road/)).toHaveAttribute("aria-selected", "true");
    // Beside the buttons only the toolbar is there.
    fireEvent.click(view, at(4, 537));
    expect(option(/toolbar/)).toHaveAttribute("aria-selected", "true");

    const { regions } = picture();
    const inside = (x: number, y: number) =>
      regions.filter(({ rect: [l, t, w, h] }) => x >= l && y >= t && x < l + w && y < t + h);
    // A road almost wholly hidden under a house: the road's region is the smaller one, but
    // the house is what can be seen there, so the house is picked.
    const under = inside(300, 215);
    expect(under.length).toBeGreaterThan(1);
    const road = under.find((region) => region.entity === "19")!;
    expect(road.visible).toBeLessThan(0.5);
    expect(pick(regions, 300, 215)?.entity).toBe("30");
    // With nothing there that can mostly be seen, the smallest still wins.
    expect(pick([road], 300, 215)?.entity).toBe("19");
    expect(pick(regions, 959, 5)).toBeNull();
  });

  it("lists what happened with the engine's reason, and narrows it by kind", async () => {
    await openWorld();
    await screen.findByRole("listbox", { name: "Entities" });
    openTab(/Events/);
    const events = () => within(screen.getByRole("list", { name: /Events/ })).getAllByRole("listitem");
    expect(events()).toHaveLength(300);
    expect(events()[0]).toHaveTextContent("tap at (320, 222) hit ground cell (14, 12) (grass)");
    expect(screen.getByText(/Showing the first 300 events of 310/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Show 10 more" }));
    expect(events()).toHaveLength(310);

    const kinds = screen.getByRole("group", { name: "Kinds of event" });
    for (const [kind, number] of Object.entries(world().event_counts)) {
      expect(within(kinds).getByRole("button", { name: `${kind} ${number}` })).toBeInTheDocument();
    }
    fireEvent.click(within(kinds).getByRole("button", { name: "spawned 14" }));
    expect(events()).toHaveLength(14);
    expect(events()[0]).toHaveTextContent("#19 (road) was spawned at (14, 12)");
    fireEvent.click(within(kinds).getByRole("button", { name: "spawned 14" }));
    expect(events()).toHaveLength(300);

    fireEvent.click(within(kinds).getByRole("button", { name: "skipped 204" }));
    expect(events()).toHaveLength(204);
    expect(events()[0]).toHaveTextContent(`'town'.tool == "house" does not hold (tool is "road")`);
    // Narrowing and widening again starts from the first few hundred.
    fireEvent.click(within(kinds).getByRole("button", { name: "All 310" }));
    expect(events()).toHaveLength(300);
  });

  it("offers the rest of a very long log a part at a time", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const answer = recorded<Answer<World>>("world.hamlet");
    const one = value(answer).events[0]!;
    value(answer).events = Array.from({ length: 3000 }, (_, frame) => ({ ...one, frame }));
    value(answer).event_counts = { [one.kind]: 3000 };
    vi.spyOn(backend, "world").mockResolvedValue(answer);
    await openWorld(backend);
    await screen.findByRole("listbox", { name: "Entities" });
    openTab(/Events/);
    const events = () => within(screen.getByRole("list", { name: /Events/ })).getAllByRole("listitem");
    expect(events()).toHaveLength(300);
    fireEvent.click(screen.getByRole("button", { name: "Show 300 more" }));
    expect(events()).toHaveLength(600);
    fireEvent.click(screen.getByRole("button", { name: "Show all" }));
    expect(events()).toHaveLength(3000);
  });

  it("selects the entity an event is about", async () => {
    await openWorld();
    await worldAndPicture();
    openTab(/Events/);
    const first = screen.getAllByRole("button", { name: /was spawned at \(14, 12\)/ })[0]!;
    fireEvent.click(first);
    expect(first).toHaveAttribute("aria-current", "true");
    expect(outlined("selected")).toEqual(["19"]);
    // An event about no entity is not a control.
    expect(screen.queryByRole("button", { name: /tap at \(320, 222\)/ })).not.toBeInTheDocument();
    openTab(/Entities/);
    expect(option(/#19/)).toHaveAttribute("aria-selected", "true");
    expect(properties()).toBeInTheDocument();
  });

  it("shows everything else the engine says as a tree", async () => {
    await openWorld();
    await screen.findByRole("listbox", { name: "Entities" });
    openTab(/More/);
    const panel = screen.getByRole("tabpanel");
    for (const key of Object.keys(world().more)) expect(panel).toHaveTextContent(key);
    expect(panel).toHaveTextContent('view "iso"');
  });

  it("asks for the moment of the playtest and the frame chosen", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const askedWorld = vi.spyOn(backend, "world");
    const askedPicture = vi.spyOn(backend, "picture");
    await openWorld(backend);
    const expectAsked = async (moment: object) => {
      await waitFor(() => expect(askedWorld).toHaveBeenLastCalledWith(moment));
      expect(askedPicture).toHaveBeenLastCalledWith(moment);
    };
    const playtest = screen.getByRole("combobox", { name: "Playtest" });
    await waitFor(() => expect(within(playtest).getByRole("option", { name: "hamlet" })).toBeInTheDocument());
    fireEvent.change(playtest, { target: { value: "tests/hamlet.toml" } });
    await expectAsked(HAMLET);

    // An empty field is the last frame: a step starts from the frame the engine answered.
    await waitFor(() => expect(screen.getByRole("button", { name: "Step back one frame" })).toBeEnabled());
    const field = screen.getByRole("textbox", { name: "Frame" });
    expect(field).toHaveValue("");
    fireEvent.click(screen.getByRole("button", { name: "Step back one frame" }));
    await expectAsked({ ...HAMLET, frame: 70 });
    expect(field).toHaveValue("70");
    fireEvent.click(screen.getByRole("button", { name: "Step forward one frame" }));
    await expectAsked({ ...HAMLET, frame: 71 });

    fireEvent.change(field, { target: { value: "12" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await expectAsked({ ...HAMLET, frame: 12 });

    // Typing is applied once the producer stops.
    const before = askedWorld.mock.calls.length;
    fireEvent.change(field, { target: { value: "4" } });
    fireEvent.change(field, { target: { value: "40" } });
    expect(askedWorld.mock.calls).toHaveLength(before);
    await expectAsked({ ...HAMLET, frame: 40 });
    expect(askedWorld.mock.calls).toHaveLength(before + 1);

    // Something that is not a frame is said, and not asked.
    fireEvent.change(field, { target: { value: "4.5" } });
    fireEvent.keyDown(field, { key: "Enter" });
    expect(screen.getByText("A whole number")).toBeInTheDocument();
    expect(askedWorld.mock.calls).toHaveLength(before + 1);

    // Another run starts at its own last frame.
    fireEvent.change(playtest, { target: { value: "" } });
    await expectAsked(START);
    expect(screen.getByRole("textbox", { name: "Frame" })).toHaveValue("");
  });

  it("asks again when the project's files change", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const askedWorld = vi.spyOn(backend, "world");
    await openWorld(backend);
    await screen.findByRole("listbox", { name: "Entities" });
    askedWorld.mockClear();
    act(() => backend.change("repaint"));
    await waitFor(() => expect(askedWorld.mock.calls).toEqual([[HAMLET]]));
  });

  it("opens at the moment and the entity asked for from elsewhere, and keeps them", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const askedWorld = vi.spyOn(backend, "world");
    let studio!: StudioState;
    function Probe() {
      studio = useStudio();
      return studio.project ? <Shell /> : null;
    }
    render(
      <StudioProvider backend={backend}>
        <Probe />
      </StudioProvider>,
    );
    await act(() => studio.open("k1"));
    const moment = { ...HAMLET, frame: 71 };
    act(() => studio.go("world", { moment, entity: "5" }));

    await screen.findByRole("listbox", { name: "Entities" });
    expect(askedWorld).toHaveBeenLastCalledWith(moment);
    expect(screen.getByRole("textbox", { name: "Frame" })).toHaveValue("71");
    expect(screen.getByRole("combobox", { name: "Playtest" })).toHaveValue("tests/hamlet.toml");
    expect(option(/banner/)).toHaveAttribute("aria-selected", "true");

    fireEvent.click(option(/toolbar/));
    act(() => studio.go("problems"));
    act(() => studio.go("world"));
    await screen.findByRole("listbox", { name: "Entities" });
    expect(screen.getByRole("textbox", { name: "Frame" })).toHaveValue("71");
    expect(option(/toolbar/)).toHaveAttribute("aria-selected", "true");
  });

  it("says when the selected entity is not there at this frame", async () => {
    const backend = fixtureBackend({ delay: 0 });
    let studio!: StudioState;
    function Probe() {
      studio = useStudio();
      return studio.project ? <Shell /> : null;
    }
    render(
      <StudioProvider backend={backend}>
        <Probe />
      </StudioProvider>,
    );
    await act(() => studio.open("k1"));
    act(() => studio.go("world", { moment: HAMLET, entity: "999" }));
    await screen.findByRole("listbox", { name: "Entities" });
    expect(properties()).toHaveTextContent("There is no entity #999 at this frame.");
  });

  it("says it is asking while no answer has come", async () => {
    const backend = fixtureBackend({ delay: 0 });
    vi.spyOn(backend, "world").mockReturnValue(new Promise(() => {}));
    vi.spyOn(backend, "picture").mockReturnValue(new Promise(() => {}));
    await openWorld(backend);
    expect(screen.getByText("Asking what exists…")).toBeInTheDocument();
    expect(screen.getByText("Asking for the picture…")).toBeInTheDocument();
  });

  it("says in words why the world could not be had, and still shows the picture", async () => {
    const backend = fixtureBackend({ delay: 0 });
    vi.spyOn(backend, "world").mockResolvedValue(recorded<Answer<World>>("answer.failed"));
    await openWorld(backend);
    expect(await screen.findByText("Choose the engine's program in Settings.")).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: "What exists" })).toHaveTextContent("Failed");
    expect(await screen.findByTestId("stage")).toBeInTheDocument();
  });

  it("says in words why there is no picture, and still lists the world", async () => {
    const backend = fixtureBackend({ delay: 0 });
    vi.spyOn(backend, "picture").mockResolvedValue(recorded<Answer<Picture>>("answer.unanswered"));
    await openWorld(backend);
    await screen.findByRole("listbox", { name: "Entities" });
    expect(screen.getByRole("region", { name: "Picture" })).toHaveTextContent(
      "This way to build cannot show a game running.",
    );
    expect(entities()).toHaveLength(33);
  });

  it("says when a request itself breaks, and when a picture cannot be read", async () => {
    const backend = fixtureBackend({ delay: 0 });
    vi.spyOn(backend, "world").mockRejectedValue(new Error("the shell did not answer"));
    vi.spyOn(backend, "image").mockResolvedValue(null);
    await openWorld(backend);
    expect(await screen.findByText(/the shell did not answer/)).toBeInTheDocument();
    expect(await screen.findByText("The picture could not be read")).toBeInTheDocument();
  });

  it("shows the picture's issues as the engine wrote them", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const answer = recorded<Answer<Picture>>("picture.hamlet");
    value(answer).issues = [
      {
        code: "X0001",
        severity: "warning",
        message: "a texture is missing",
        file: "prefabs/house.toml",
        line: 4,
        column: null,
        hint: "add the file",
        notes: [],
      },
    ];
    vi.spyOn(backend, "picture").mockResolvedValue(answer);
    await openWorld(backend);
    const issues = await screen.findByRole("list", { name: "Issues in this picture" });
    expect(issues).toHaveTextContent("warning");
    expect(issues).toHaveTextContent("X0001 a texture is missing");
    expect(issues).toHaveTextContent("prefabs/house.toml:4");
    expect(issues).toHaveTextContent("add the file");
  });
});
