// Live view without a running game: what the screen asks for, and what it
// does with each kind of answer.

import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { App } from "../../App";
import type { Answer, LiveView } from "../../backend";
import { fixtureBackend, recorded } from "../../backend/fixture";
import type { FixtureBackend } from "../../backend/fixture";
import { Shell } from "../../shell/Shell";
import { StudioProvider, useStudio } from "../../state/studio";
import type { StudioState } from "../../state/studio";

const ADDRESS = "http://127.0.0.1:4517/";
const running = () => fixtureBackend({ delay: 0, liveUrl: ADDRESS });

/** Live view is the area an open project starts in. */
async function openLive(backend: FixtureBackend) {
  render(<App backend={backend} />);
  (await screen.findByRole("button", { name: /river-town/ })).click();
  await screen.findByRole("navigation", { name: "Areas" });
  return backend;
}

const game = () => screen.findByTitle("The game: river-town");
const choice = () => screen.getByRole("combobox", { name: "What to play" });

describe("the Live view screen", () => {
  it("shows the address the core gave, in a frame with a title", async () => {
    const backend = running();
    const asked = vi.spyOn(backend, "live");
    await openLive(backend);
    const frame = await game();
    expect(frame.tagName).toBe("IFRAME");
    expect(frame).toHaveAttribute("src", ADDRESS);
    expect(frame).toHaveAttribute("sandbox", "allow-scripts allow-same-origin");
    expect(frame).toHaveAttribute("allow", "");
    expect(asked.mock.calls).toEqual([[{ playtest: null, pause_at: null }]]);
  });

  it("says it is asking while the address has not come", async () => {
    const backend = running();
    vi.spyOn(backend, "live").mockReturnValue(new Promise(() => {}));
    await openLive(backend);
    expect(screen.getByText("Starting the game…")).toBeInTheDocument();
    expect(document.querySelector("iframe")).toBeNull();
    expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
  });

  it("says the game is starting until its page has loaded", async () => {
    await openLive(running());
    const frame = await game();
    const region = screen.getByRole("region", { name: "Live view" });
    expect(region).toHaveTextContent("Starting the game…");
    fireEvent.load(frame);
    expect(region).not.toHaveTextContent("Starting the game…");
  });

  it("says in words why the game cannot be shown, and tries again", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const asked = vi.spyOn(backend, "live");
    await openLive(backend);
    expect(await screen.findByText(/The recorded answers have no running game/)).toBeInTheDocument();
    expect(document.querySelector("iframe")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(asked).toHaveBeenCalledTimes(2));
  });

  it("says why it failed, with what to do about it", async () => {
    const backend = running();
    vi.spyOn(backend, "live").mockResolvedValueOnce(recorded<Answer<LiveView>>("answer.failed"));
    await openLive(backend);
    expect(await screen.findByText("Choose the engine's program in Settings.")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Live view" })).toHaveTextContent("Failed");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await game()).toHaveAttribute("src", ADDRESS);
  });

  it("says when the request itself breaks", async () => {
    const backend = running();
    vi.spyOn(backend, "live").mockRejectedValue(new Error("the shell did not answer"));
    await openLive(backend);
    expect(await screen.findByText(/the shell did not answer/)).toBeInTheDocument();
  });

  it("offers each playtest as a replay and asks for the one chosen", async () => {
    const backend = running();
    const asked = vi.spyOn(backend, "live");
    await openLive(backend);
    await waitFor(() =>
      expect(within(choice()).getByRole("option", { name: "Replay: hamlet" })).toBeInTheDocument(),
    );
    expect(within(choice()).getAllByRole("option")).toHaveLength(8);
    expect(choice()).toHaveValue("");

    fireEvent.change(choice(), { target: { value: "tests/hamlet.toml" } });
    await waitFor(() => expect(asked).toHaveBeenLastCalledWith({ playtest: "tests/hamlet.toml", pause_at: null }));
    expect(await game()).toHaveAttribute("src", `${ADDRESS}?input=tests%2Fhamlet.toml`);
    expect(choice()).toHaveValue("tests/hamlet.toml");

    fireEvent.change(choice(), { target: { value: "" } });
    await waitFor(() => expect(asked).toHaveBeenLastCalledWith({ playtest: null, pause_at: null }));
  });

  it("asks for the address again and loads it afresh on Restart", async () => {
    const backend = running();
    const asked = vi.spyOn(backend, "live");
    await openLive(backend);
    const first = await game();
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    await waitFor(() => expect(asked).toHaveBeenCalledTimes(2));
    const second = await game();
    expect(second).toHaveAttribute("src", ADDRESS);
    expect(second).not.toBe(first);
  });

  it("plays what was asked for from elsewhere, and keeps it", async () => {
    const backend = running();
    const asked = vi.spyOn(backend, "live");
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
    act(() => studio.go("problems"));
    const ask = { playtest: "tests/village.toml", pause_at: 12 };
    act(() => studio.go("live", { ask }));

    expect(await game()).toHaveAttribute("src", `${ADDRESS}?input=tests%2Fvillage.toml&frames=12`);
    expect(asked).toHaveBeenLastCalledWith(ask);
    expect(choice()).toHaveValue("tests/village.toml");

    act(() => studio.go("problems"));
    act(() => studio.go("live"));
    await game();
    expect(asked).toHaveBeenLastCalledWith(ask);
  });

  it("leaves a running game alone when files change, and asks again for one it could not show", async () => {
    const backend = running();
    const asked = vi.spyOn(backend, "live");
    asked.mockResolvedValueOnce(recorded<Answer<LiveView>>("answer.failed"));
    await openLive(backend);
    await screen.findByRole("button", { name: "Try again" });

    act(() => backend.change("mistake"));
    const frame = await game();
    expect(asked).toHaveBeenCalledTimes(2);

    act(() => backend.change("clean"));
    expect(await game()).toBe(frame);
    expect(asked).toHaveBeenCalledTimes(2);
  });
});
