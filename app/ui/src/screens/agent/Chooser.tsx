// Choose the agent: each with where it stands, in words. The studio never
// installs an agent and never signs in for anyone; it says what to do instead.

import { useState } from "react";

import type { AgentInfo, Failure } from "../../backend";
import { Button, Mono, State } from "../../parts";
import styles from "./agent.module.css";
import { stateOf } from "./words";

function Row({
  agent,
  onStart,
  onChoose,
  starting,
}: {
  agent: AgentInfo;
  onStart: () => void;
  onChoose: () => void;
  starting: boolean;
}) {
  const { sign, word } = stateOf(agent.state);
  return (
    <li className={styles.agent} aria-label={agent.name}>
      <div className={styles.agentHead}>
        <span className={styles.agentName}>{agent.name}</span>
        {agent.version && <Mono>{agent.version}</Mono>}
        <State state={sign}>{word}</State>
      </div>
      <div className={styles.agentBody}>
        {agent.state.state === "ready" && (
          <>
            <p>
              Signed in{agent.signed_in_with && <> with <Mono>{agent.signed_in_with}</Mono></>}. The studio starts it in this
              project, with the studio's bridge as its one tool server.
            </p>
            <Button rank="primary" onClick={onStart} disabled={starting}>
              {starting ? "Starting…" : `Start ${agent.name}`}
            </Button>
          </>
        )}
        {agent.state.state === "not_signed_in" && (
          <p>
            Sign in with {agent.name} itself, then check again. The studio never signs in for you.
          </p>
        )}
        {agent.state.state === "not_installed" && (
          <p>
            Install it from its maker's page, <Mono>{agent.install_page}</Mono>, and sign in with it there. If it is
            installed where the studio does not look, choose its program.
          </p>
        )}
        {agent.state.state === "failed" && <p>{agent.state.reason}</p>}
        {(agent.state.state === "not_installed" || agent.state.state === "failed") && (
          <Button quiet onClick={onChoose}>
            Choose its program…
          </Button>
        )}
      </div>
    </li>
  );
}

export function Chooser({
  agents,
  onStart,
  onCheck,
  onChoose,
}: {
  agents: AgentInfo[] | null;
  onStart: (agentId: string) => Promise<Failure | null>;
  onCheck: () => void;
  /** Ask the person for an agent's program. */
  onChoose: (agentId: string) => void;
}) {
  const [starting, setStarting] = useState<string | null>(null);
  const [failure, setFailure] = useState<Failure | null>(null);

  if (agents === null) {
    return (
      <p className={styles.quiet}>
        <State state="not_yet">Asking each agent whether it is installed…</State>
      </p>
    );
  }

  const start = async (agentId: string) => {
    setStarting(agentId);
    setFailure(null);
    setFailure(await onStart(agentId));
    setStarting(null);
  };

  const none = agents.every((agent) => agent.state.state === "not_installed");

  return (
    <section className={styles.chooser} aria-label="Choose an agent">
      <h2>Choose an agent</h2>
      {none ? (
        <p>
          No agent is installed. Install Claude Code or Codex from its maker's page and sign in with it there, then check
          again. The studio never installs an agent and never signs in for you.
        </p>
      ) : (
        <p>Your own agent does the work, on your own plan with its maker. The studio starts it and shows what it does.</p>
      )}
      <ul className={styles.agents}>
        {agents.map((agent) => (
          <Row
            key={agent.id}
            agent={agent}
            starting={starting === agent.id}
            onStart={() => void start(agent.id)}
            onChoose={() => onChoose(agent.id)}
          />
        ))}
      </ul>
      {failure && (
        <p className={styles.failure} role="alert">
          <State state="failed">Not started</State> {failure.message}
        </p>
      )}
      <Button quiet onClick={onCheck}>
        Check again
      </Button>
    </section>
  );
}
