// One request the producer sent, and what the agent said and did for it, in
// the studio's voice: "Claude Code ran the command npm test. It came back with
// an error." What the agent printed is set in the mono face. A request for
// permission is a button with the exact action; nothing is allowed until the
// producer clicks.

import { useState } from "react";
import type { ReactNode } from "react";

import type { AgentAction, AgentRequest, LookingAt, PermissionAsk, Turn } from "../../backend";
import { Button, Mono, State, Tree } from "../../parts";
import { useStudio } from "../../state/studio";
import styles from "./agent.module.css";
import { areaLabel, pointedParts } from "./words";

function isTree(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value) && Object.keys(value).length > 0;
}

/** "ran the command `npm test`", with the subject as the agent gave it. */
function Act({ action, verb }: { action: AgentAction; verb: string }) {
  return (
    <>
      {verb}
      {action.subject !== null && (
        <>
          {" "}
          <Mono>{action.subject}</Mono>
        </>
      )}
    </>
  );
}

function Outside({ action }: { action: AgentAction }) {
  if (!action.outside_project) return null;
  return <p className={styles.outside}>This is outside the project folder.</p>;
}

/** More, folded: what came back, everything the agent gave. */
function More({ label, children }: { label: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <div className={styles.more}>
      <Button quiet aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? "▾" : "▸"} {label}
      </Button>
      {open && <div className={styles.moreBody}>{children}</div>}
    </div>
  );
}

function Ran({ agent, turn }: { agent: string; turn: Extract<Turn, { kind: "ran" }> }) {
  const back = turn.came_back;
  return (
    <li className={styles.turn}>
      <p>
        {agent} <Act action={turn.action} verb={turn.action.did} />.{" "}
        {back === null ? (
          <State state="not_yet">Not back yet</State>
        ) : back.summary ? (
          back.ok ? (
            back.summary
          ) : (
            <State state="failed">{back.summary}</State>
          )
        ) : back.ok ? (
          "It came back."
        ) : (
          <State state="failed">It came back with an error.</State>
        )}
      </p>
      <Outside action={turn.action} />
      {back !== null && back.text !== "" && (
        <More label="What came back">
          <pre className={styles.printed}>{back.text}</pre>
        </More>
      )}
      {isTree(turn.input) && (
        <More label="What it was given">
          <Tree value={turn.input} />
        </More>
      )}
    </li>
  );
}

function Permission({
  agent,
  ask,
  onAnswer,
}: {
  agent: string;
  ask: PermissionAsk;
  onAnswer?: (allow: boolean) => void;
}) {
  const waiting = ask.answer === null;
  return (
    <li className={`${styles.turn} ${styles.ask}`} data-waiting={waiting ? "" : undefined} aria-label={`${agent} asks`}>
      <p className={styles.askWords}>
        {agent} asks to <Act action={ask.action} verb={ask.action.ask} />.
      </p>
      <Outside action={ask.action} />
      {ask.reason && (
        <p className={styles.quiet}>
          It says: <Mono>{ask.reason}</Mono>
        </p>
      )}
      {waiting ? (
        <div className={styles.askButtons}>
          <State state="waiting">Waiting for you</State>
          <Button rank="primary" onClick={() => onAnswer?.(true)} disabled={!onAnswer}>
            Allow
          </Button>
          <Button onClick={() => onAnswer?.(false)} disabled={!onAnswer}>
            Do not allow
          </Button>
        </div>
      ) : ask.answer === "allowed" ? (
        <State state="passed">You allowed it.</State>
      ) : ask.answer === "denied" ? (
        <State state="not_yet">You did not allow it.</State>
      ) : (
        <State state="not_yet">{agent} no longer asks.</State>
      )}
      {isTree(ask.input) && (
        <More label="Everything it gave">
          <Tree value={ask.input} />
        </More>
      )}
    </li>
  );
}

function TurnView({
  agent,
  turn,
  onAnswer,
}: {
  agent: string;
  turn: Turn;
  onAnswer?: (ask: string, allow: boolean) => void;
}) {
  switch (turn.kind) {
    case "said":
      return (
        <li className={styles.turn}>
          <p className={styles.who}>{agent} said</p>
          <pre className={styles.said}>{turn.text}</pre>
        </li>
      );
    case "ran":
      return <Ran agent={agent} turn={turn} />;
    case "changed":
      return (
        <li className={styles.turn}>
          <p>
            {agent} changed{" "}
            {turn.files.map((file, index) => (
              <span key={file}>
                {index > 0 && ", "}
                <ChangedFile file={file} />
              </span>
            ))}
            .
          </p>
        </li>
      );
    case "asked":
      return (
        <Permission
          agent={agent}
          ask={turn.ask}
          onAnswer={onAnswer ? (allow) => onAnswer(turn.ask.id, allow) : undefined}
        />
      );
    case "note":
      return (
        <li className={`${styles.turn} ${styles.note}`}>
          <p>{turn.text}</p>
        </li>
      );
  }
}

/** A file the agent changed: one step to its change, while it waits for review. */
function ChangedFile({ file }: { file: string }) {
  const { changes, go, can } = useStudio();
  const waiting =
    can("changes") && changes?.status === "ok" && changes.value.groups.some((group) => group.files.some((one) => one.path === file));
  if (!waiting) return <Mono>{file}</Mono>;
  return (
    <button
      type="button"
      className={styles.fileLink}
      title={`See the change to ${file} in Changes`}
      onClick={() => go("changes", { file })}
    >
      <Mono>{file}</Mono>
    </button>
  );
}

/** One step from a request to the changes made during it, while they wait for review. */
function ItsChanges({ request }: { request: AgentRequest }) {
  const { changes, go, can } = useStudio();
  if (!can("changes") || changes?.status !== "ok") return null;
  const group = changes.value.groups.find((candidate) => candidate.request?.id === request.id);
  if (!group) return null;
  const files = group.files.length;
  return (
    <Button onClick={() => go("changes", { request: request.id })}>
      See its changes: {files} {files === 1 ? "file" : "files"}
    </Button>
  );
}

/** What the producer pointed at, in a line: "Playtests · playtest tests/village.toml". */
export function Pointing({ look }: { look: LookingAt }) {
  const parts = pointedParts(look);
  return (
    <>
      {areaLabel(look.area)}
      {parts.map(([kind, value]) => (
        <span key={kind}>
          {" · "}
          {kind} <Mono>{value}</Mono>
        </span>
      ))}
    </>
  );
}

export function RequestView({
  agent,
  number,
  request,
  onAnswer,
}: {
  agent: string;
  /** Its place in the conversation, from 1. Its id is the studio's, unique in the project. */
  number: number;
  request: AgentRequest;
  /** Absent while the agent is not running: nothing can be answered then. */
  onAnswer?: (ask: string, allow: boolean) => void;
}) {
  const outcome = request.outcome;
  return (
    <article className={styles.request} aria-label={`Request ${number}`}>
      <header className={styles.asked}>
        <p className={styles.who}>Request {number} · you asked</p>
        <p className={styles.words}>{request.words}</p>
        {request.looking_at && (
          <p className={styles.pointed}>
            Looking at <Pointing look={request.looking_at} />
          </p>
        )}
      </header>
      {request.turns.length > 0 && (
        <ol className={styles.turns}>
          {request.turns.map((turn, index) => (
            <TurnView key={index} agent={agent} turn={turn} onAnswer={onAnswer} />
          ))}
        </ol>
      )}
      <footer className={styles.outcome}>
        <ItsChanges request={request} />
        {outcome === null ? (
          request.turns.length === 0 ? (
            <State state="passed">Sent to {agent}</State>
          ) : null
        ) : outcome.outcome === "done" ? (
          <State state="passed">{agent} finished this request.</State>
        ) : outcome.outcome === "stopped" ? (
          <State state="not_yet">You stopped {agent} during this request.</State>
        ) : (
          <>
            <State state="failed">It did not finish.</State> <span>{outcome.reason}</span>
          </>
        )}
      </footer>
    </article>
  );
}
