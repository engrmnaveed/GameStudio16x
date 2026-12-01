// The Agent screen against the recorded answers (made up: no agent was installed where they were
// written). Each agent's state is said in words; a request carries what the producer looks at; a
// request for permission is a button with the exact action, and nothing is answered without the
// producer's click; what the agent ran and changed is said in the studio's voice.

import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { App } from "../../App";
import { fixtureBackend } from "../../backend/fixture";
import type { AgentSituation, FixtureBackend } from "../../backend/fixture";

function nav(name: RegExp) {
  fireEvent.click(within(screen.getByRole("navigation", { name: "Areas" })).getByRole("button", { name }));
}

async function openAgent(agent: AgentSituation = "ready"): Promise<FixtureBackend> {
  const backend = fixtureBackend({ delay: 0, agent });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /river-town/ }));
  await screen.findByRole("navigation", { name: "Areas" });
  nav(/Agent/);
  await screen.findByRole("region", { name: "Agent" });
  return backend;
}

const area = () => screen.getByRole("region", { name: "Agent" });
const header = () => area().querySelector("header")!;

describe("choosing the agent", () => {
  it("says what to install when none is, and that the studio never signs in", async () => {
    await openAgent("none");
    const chooser = await screen.findByRole("region", { name: "Choose an agent" });
    expect(chooser).toHaveTextContent("No agent is installed.");
    expect(chooser).toHaveTextContent("The studio never installs an agent and never signs in for you.");
    for (const name of ["Claude Code", "Codex"]) {
      const row = within(chooser).getByRole("listitem", { name });
      expect(row).toHaveTextContent("Not installed");
      expect(row.querySelector('[data-state="not_yet"] svg')).not.toBeNull();
    }
    expect(within(chooser).getByRole("listitem", { name: "Claude Code" })).toHaveTextContent(
      "https://code.claude.com/docs/en/setup",
    );
    expect(within(chooser).queryByRole("button", { name: /^Start/ })).toBeNull();
  });

  it("lets the producer choose the program of an agent the studio does not find", async () => {
    const backend = await openAgent("none");
    const chosen = vi.spyOn(backend, "chooseAgent");
    const chooser = await screen.findByRole("region", { name: "Choose an agent" });
    const codex = within(chooser).getByRole("listitem", { name: "Codex" });
    expect(codex).toHaveTextContent("If it is installed where the studio does not look, choose its program.");
    fireEvent.click(within(codex).getByRole("button", { name: "Choose its program…" }));
    await waitFor(() => expect(chosen).toHaveBeenCalledWith("codex"));
  });

  it("lists each agent with its state in words, and starts the one that is ready", async () => {
    const backend = await openAgent("ready");
    const chooser = await screen.findByRole("region", { name: "Choose an agent" });
    const claude = within(chooser).getByRole("listitem", { name: "Claude Code" });
    expect(claude).toHaveTextContent("2.1.330");
    expect(claude).toHaveTextContent("Ready");
    expect(claude).toHaveTextContent("Signed in with claude.ai");
    const codex = within(chooser).getByRole("listitem", { name: "Codex" });
    expect(codex).toHaveTextContent("Not signed in");
    expect(codex).toHaveTextContent("Sign in with Codex itself, then check again. The studio never signs in for you.");
    expect(within(codex).queryByRole("button", { name: /^Start/ })).toBeNull();

    const started = vi.spyOn(backend, "startAgent");
    fireEvent.click(within(claude).getByRole("button", { name: "Start Claude Code" }));
    expect(await screen.findByRole("log", { name: "Conversation with Claude Code" })).toHaveTextContent(
      "Write your first request below.",
    );
    expect(started).toHaveBeenCalledWith("claude-code");
    expect(header()).toHaveTextContent("Ready Claude Code 2.1.330 · 0 requests");
    // What closing the project does to the conversation is said in words.
    expect(screen.getByRole("log", { name: "Conversation with Claude Code" })).toHaveTextContent(
      "The studio keeps this conversation while the project is open. When you close the project it is gone from here; your requests' words and what the agent changed stay in Changes.",
    );
  });
});

describe("a request", () => {
  it("carries what the producer is looking at, and can leave it out", async () => {
    const backend = fixtureBackend({ delay: 0, agent: "ready" });
    render(<App backend={backend} />);
    fireEvent.click(await screen.findByRole("button", { name: /river-town/ }));
    await screen.findByRole("navigation", { name: "Areas" });
    nav(/Playtests/);
    fireEvent.click(await screen.findByRole("button", { name: /village/ }));
    nav(/Agent/);
    fireEvent.click(await screen.findByRole("button", { name: "Start Claude Code" }));
    const box = await screen.findByRole("form", { name: "Your next request" });
    expect(box).toHaveTextContent("Pointing at Playtests · playtest tests/village.toml");

    const sent = vi.spyOn(backend, "sendRequest");
    const send = within(box).getByRole("button", { name: "Send to Claude Code" });
    expect(send).toBeDisabled();
    fireEvent.change(within(box).getByRole("textbox"), { target: { value: "Why does this one fail?" } });
    fireEvent.click(send);
    await waitFor(() =>
      expect(sent).toHaveBeenCalledWith("Why does this one fail?", {
        area: "playtests",
        problem: null,
        playtest: "tests/village.toml",
        moment: null,
        entity: null,
      }),
    );
    const request = await screen.findByRole("article", { name: "Request 1" });
    expect(request).toHaveTextContent("Request 1 · you asked");
    expect(request).toHaveTextContent("Why does this one fail?");
    expect(request).toHaveTextContent("Looking at Playtests · playtest tests/village.toml");
    expect(header()).toHaveTextContent("Working");
    expect(box).toHaveTextContent("Claude Code is working on the last request. Wait for it, or stop it.");

    // Stopped, resumed, and the next request points at nothing.
    fireEvent.click(within(header()).getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(header()).toHaveTextContent("Stopped"));
    expect(request).toHaveTextContent("You stopped Claude Code during this request.");
    fireEvent.click(within(header()).getByRole("button", { name: "Resume" }));
    await waitFor(() => expect(header()).toHaveTextContent("Ready"));
    fireEvent.click(within(box).getByRole("button", { name: "Leave it out" }));
    expect(box).toHaveTextContent("Not pointing at anything.");
    fireEvent.change(within(box).getByRole("textbox"), { target: { value: "Then make it pass." } });
    fireEvent.click(within(box).getByRole("button", { name: "Send to Claude Code" }));
    await waitFor(() => expect(sent).toHaveBeenLastCalledWith("Then make it pass.", null));
  });
});

describe("what the agent did", () => {
  it("is said in the studio's voice, with what the agent printed in the mono face", async () => {
    await openAgent("waiting");
    const first = await screen.findByRole("article", { name: "Request 1" });
    expect(first).toHaveTextContent("Claude Code used the studio's tool test. 1 of 7 playtests failed.");
    expect(first).toHaveTextContent("Claude Code read the file scenes/valley.toml. It came back.");
    expect(first).toHaveTextContent("Claude Code changed scenes/valley.toml.");
    expect(first).toHaveTextContent("Claude Code used the studio's tool test. 7 of 7 playtests pass.");
    expect(first).toHaveTextContent("Claude Code finished this request.");
    expect(first).toHaveTextContent("You allowed it.");
    expect(within(first).getAllByText("scenes/valley.toml")[0]).toHaveClass(/mono/);
    expect(within(first).getByText("The name is fixed. All seven playtests pass.").tagName).toBe("PRE");
    expect(area()).not.toHaveTextContent(/thinking/i);

    fireEvent.click(within(first).getAllByRole("button", { name: /What came back/ })[0]!);
    expect(first).toHaveTextContent('"passed": 6');
  });

  it("shows only what the agent reported about costs", async () => {
    await openAgent("waiting");
    const reported = await screen.findByRole("region", { name: "What the agent reported" });
    expect(reported).toHaveTextContent("total_cost_usd0.0421");
    expect(reported).toHaveTextContent("This is what it reported, and nothing else.");
  });
});

describe("a request for permission", () => {
  it("is a button with the exact action, and nothing is answered without the producer", async () => {
    const backend = await openAgent("waiting");
    const answered = vi.spyOn(backend, "answerPermission");
    const asks = await screen.findAllByRole("listitem", { name: "Claude Code asks" });
    expect(asks).toHaveLength(2);
    const waiting = asks.find((item) => item.hasAttribute("data-waiting"))!;
    expect(waiting).toHaveTextContent("Claude Code asks to run the command rm -rf build.");
    expect(within(waiting).getByText("rm -rf build")).toHaveClass(/mono/);
    expect(waiting).toHaveTextContent("It says: This needs your approval.");
    expect(waiting).toHaveTextContent("Waiting for you");
    expect(waiting.querySelector('[data-state="waiting"] svg')).not.toBeNull();
    expect(header()).toHaveTextContent("Waiting for you");
    expect(within(screen.getByRole("navigation", { name: "Areas" })).getByRole("button", { name: /Agent/ })).toHaveTextContent(
      "asks",
    );
    expect(answered).not.toHaveBeenCalled();
    expect(within(area()).getByRole("form", { name: "Your next request" })).toHaveTextContent(
      "Claude Code waits for your answer above.",
    );

    fireEvent.click(within(waiting).getByRole("button", { name: /Everything it gave/ }));
    expect(waiting).toHaveTextContent('description "Remove the build folder"');

    fireEvent.click(within(waiting).getByRole("button", { name: "Do not allow" }));
    await waitFor(() => expect(answered).toHaveBeenCalledWith("req_9_3f2a9c01", false));
    await waitFor(() => expect(waiting).toHaveTextContent("You did not allow it."));
    expect(within(waiting).queryByRole("button", { name: "Allow" })).toBeNull();
    expect(header()).toHaveTextContent("Working");
  });

  it("says when a file is outside the project folder", async () => {
    const backend = await openAgent("waiting");
    act(() =>
      backend.agentDoes((conversation) => {
        conversation.requests[1]!.turns.push({
          kind: "asked",
          ask: {
            id: "req_10",
            action: { tool: "Write", ask: "write the file", did: "wrote the file", subject: "/etc/hosts", outside_project: true },
            reason: null,
            input: { file_path: "/etc/hosts" },
            answer: null,
          },
        });
      }),
    );
    await waitFor(() => expect(area()).toHaveTextContent("Claude Code asks to write the file /etc/hosts."));
    expect(area()).toHaveTextContent("This is outside the project folder.");
  });

  it("cannot be answered once the agent is stopped", async () => {
    await openAgent("waiting");
    fireEvent.click(within(header()).getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(header()).toHaveTextContent("Stopped"));
    expect(within(area()).queryByRole("button", { name: "Allow" })).toBeNull();
    expect(area()).toHaveTextContent("Claude Code no longer asks.");
  });
});

describe("a failed agent", () => {
  it("says why, in words, and can be resumed", async () => {
    await openAgent("failed");
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "Failed Codex stopped with exit code 1. It last wrote: error: stream disconnected before completion. Resume it to take the conversation up where it was.",
    );
    const request = screen.getByRole("article", { name: "Request 1" });
    expect(request).toHaveTextContent("It did not finish.");
    expect(request).toHaveTextContent("Looking at World · playtest tests/hamlet.toml · frame 71 · entity 12");
    expect(within(screen.getByRole("navigation", { name: "Areas" })).getByRole("button", { name: /Agent/ })).toHaveTextContent(
      "failed",
    );
    fireEvent.click(within(header()).getByRole("button", { name: "Resume" }));
    await waitFor(() => expect(header()).toHaveTextContent("Ready Codex 0.162.1"));
  });
});

describe("the calls through the bridge", () => {
  it("are listed as they arrive, with who made them and whether they worked", async () => {
    const backend = await openAgent("ready");
    expect(await screen.findByRole("region", { name: "Through the bridge" })).toHaveTextContent(
      "No agent has called the bridge since the project opened.",
    );
    const call = {
      id: 1,
      at: "2026-12-01T03:06:27Z",
      by: "claude-ai 0.0.1",
      tool: "test",
      input: {},
      worked: true,
      message: null,
      took_ms: 98.2,
      engine_ms: 96.4,
      pictures: [],
    };
    act(() => backend.callBridge(call));
    act(() => backend.callBridge({ ...call, id: 2, tool: "inspect", worked: false, message: "`../x` may not hold `..`.", took_ms: 0.4 }));
    const calls = await screen.findByRole("list", { name: "Calls through the bridge" });
    const items = within(calls).getAllByRole("listitem");
    expect(items).toHaveLength(2);
    for (const words of ["test", "worked", "98 ms", "by claude-ai 0.0.1"]) expect(items[0]).toHaveTextContent(words);
    expect(items[1]).toHaveTextContent("did not work");
    expect(items[1]).toHaveTextContent("`../x` may not hold `..`.");
    expect(items[1]!.querySelector('[data-state="failed"] svg')).not.toBeNull();
  });
});
