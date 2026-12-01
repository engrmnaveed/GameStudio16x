// The agent part of the backend that answers from the recorded answers.
//
// The recorded answers of the agent are made up (fixtures/README.md): neither
// agent was installed where they were written. Four situations:
//
//   none     no agent installed
//   ready    Claude Code ready, Codex installed and not signed in; no conversation yet
//   waiting  a conversation with Claude Code that waits for the producer's permission
//   failed   a conversation with Codex that failed in the middle of a request
//
// A request sent here is added to the conversation and stays "working": the
// recorded answers have no agent to send it to. Stop and resume work as the
// core's do. `callBridge` adds a call through the bridge, as if an agent in its
// own app had made one.

import type { Backend } from "./backend";
import type { AgentInfo, Answer, BridgeCall, Conversation, LookingAt, Turn } from "./types";

export type AgentSituation = "none" | "ready" | "waiting" | "failed";

type AgentPart = Pick<
  Backend,
  | "agents"
  | "conversation"
  | "onConversation"
  | "startAgent"
  | "sendRequest"
  | "answerPermission"
  | "stopAgent"
  | "resumeAgent"
  | "bridgeCalls"
  | "onBridgeCall"
>;

export interface FixtureAgent extends AgentPart {
  /** A call reaches the bridge, as if an agent in its own app made it. */
  callBridge(call: BridgeCall): void;
  /** The conversation changes as if the agent did something. */
  agentDoes(change: (conversation: Conversation) => void): void;
}

export function fixtureAgent(
  situation: AgentSituation,
  recorded: <T>(name: string) => T,
  later: <T>(value: T) => Promise<T>,
): FixtureAgent {
  let conversation: Conversation | null =
    situation === "waiting"
      ? recorded<Conversation>("conversation.waiting")
      : situation === "failed"
        ? recorded<Conversation>("conversation.failed")
        : null;
  const calls: BridgeCall[] = recorded<BridgeCall[]>("bridge-calls");
  const conversationListeners = new Set<(conversation: Conversation) => void>();
  const callListeners = new Set<(call: BridgeCall) => void>();

  const agentsNow = (): AgentInfo[] =>
    recorded<AgentInfo[]>(situation === "none" ? "agents.none" : "agents");

  const refused = (message: string): Answer<Conversation> => ({
    status: "failed",
    error: { kind: "bad_request", message, hint: null },
  });

  const tell = (): Answer<Conversation> => {
    if (!conversation) return refused("No agent was started in this project.");
    const now = structuredClone(conversation);
    for (const listener of conversationListeners) listener(structuredClone(now));
    return { status: "ok", value: now };
  };

  const asks = (each: (turn: Extract<Turn, { kind: "asked" }>) => void) => {
    for (const request of conversation?.requests ?? []) {
      for (const turn of request.turns) if (turn.kind === "asked") each(turn);
    }
  };

  const waits = () => {
    let waiting = false;
    asks((turn) => {
      if (turn.ask.answer === null) waiting = true;
    });
    return waiting;
  };

  return {
    agents: () => later(agentsNow()),

    conversation: () => later(conversation ? structuredClone(conversation) : null),

    onConversation(listener) {
      conversationListeners.add(listener);
      return () => conversationListeners.delete(listener);
    },

    startAgent(agentId) {
      const agent = agentsNow().find((candidate) => candidate.id === agentId);
      if (!agent) return later(refused(`The studio knows no agent \`${agentId}\`.`));
      if (agent.state.state === "not_installed") {
        return later(refused(`${agent.name} is not installed. Install it from its maker's page; the studio never installs or signs in for you.`));
      }
      if (agent.state.state === "not_signed_in") {
        return later(refused(`${agent.name} is not signed in. Sign in with ${agent.name} itself; the studio never signs in for you.`));
      }
      conversation = {
        agent: agent.id,
        agent_name: agent.name,
        version: agent.version ?? "",
        state: { state: "ready" },
        requests: [],
        resumable: false,
        reported: [],
        notes: [],
      };
      return later(tell());
    },

    sendRequest(words: string, lookingAt: LookingAt | null) {
      if (!conversation) return later(refused("Start an agent first."));
      if (conversation.state.state !== "ready") {
        return later(refused(`${conversation.agent_name} is still working on the last request. Wait for it, or stop it.`));
      }
      conversation.requests.push({
        id: `r${conversation.requests.length + 1}`,
        words: words.trim(),
        looking_at: lookingAt,
        turns: [],
        outcome: null,
      });
      conversation.state = { state: "working" };
      return later(tell());
    },

    answerPermission(askId, allow) {
      let found = false;
      asks((turn) => {
        if (turn.ask.id === askId && turn.ask.answer === null) {
          turn.ask.answer = allow ? "allowed" : "denied";
          found = true;
        }
      });
      if (!found || !conversation) return later(refused("The agent is not asking that."));
      if (!waits()) conversation.state = { state: "working" };
      return later(tell());
    },

    stopAgent() {
      if (!conversation) return later(refused("No agent was started in this project."));
      const active = conversation.requests.at(-1);
      if (active && active.outcome === null) {
        active.outcome = { outcome: "stopped" };
        asks((turn) => {
          if (turn.ask.answer === null) turn.ask.answer = "withdrawn";
        });
      }
      conversation.state = { state: "stopped" };
      conversation.resumable = true;
      return later(tell());
    },

    resumeAgent() {
      if (!conversation) return later(refused("No agent was started in this project."));
      if (!conversation.resumable) return later(refused(`${conversation.agent_name} cannot be resumed. Start it again.`));
      conversation.state = { state: "ready" };
      conversation.resumable = false;
      return later(tell());
    },

    bridgeCalls: () => later(structuredClone(calls)),

    onBridgeCall(listener) {
      callListeners.add(listener);
      return () => callListeners.delete(listener);
    },

    callBridge(call) {
      calls.push(call);
      for (const listener of callListeners) listener(structuredClone(call));
    },

    agentDoes(change) {
      if (!conversation) return;
      change(conversation);
      tell();
    },
  };
}
