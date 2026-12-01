// Agent: the conversation with the producer's own agent, started by the
// studio in this project; what it ran, what came back, what it changed and
// what it waits for; and the calls of an agent working in its own app through
// the bridge.

import { useCallback, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";

import type { AgentInfo, Answer, BridgeCall, Conversation, Failure, LookingAt } from "../../backend";
import { Button, count, Mono, State } from "../../parts";
import { Screen } from "../../shell/Shell";
import { lookingAt } from "../../state/looking";
import { useStudio } from "../../state/studio";
import styles from "./agent.module.css";
import { BridgeActivity } from "./BridgeActivity";
import { Chooser } from "./Chooser";
import { RequestBox } from "./RequestBox";
import { RequestView } from "./RequestView";
import { running, stateOf } from "./words";

/** The failure of an answer, or null when it is a conversation. */
function failureOf(answer: Answer<Conversation>): Failure | null {
  if (answer.status === "ok") return null;
  if (answer.status === "failed") return answer.error;
  return { kind: "bad_request", message: answer.reason, hint: null };
}

/** A line the agent printed, ended as a sentence so the studio's next words do not run into it. */
function sentence(text: string): string {
  return /[.!?]$/.test(text.trim()) ? text : `${text.trim()}.`;
}

/** Why no request can be sent now, in words; null when one can. */
function blocked(conversation: Conversation): string | null {
  const name = conversation.agent_name;
  switch (conversation.state.state) {
    case "ready":
      return null;
    case "working":
      return `${name} is working on the last request. Wait for it, or stop it.`;
    case "waiting_for_producer":
      return `${name} waits for your answer above.`;
    case "stopped":
      return conversation.resumable ? `${name} is stopped. Resume it to send a request.` : `${name} is stopped.`;
    default:
      return conversation.resumable ? `${name} is not running. Resume it to send a request.` : `${name} is not running.`;
  }
}

function Reported({ conversation }: { conversation: Conversation }) {
  if (conversation.reported.length === 0) return null;
  return (
    <section className={styles.side} aria-label="What the agent reported">
      <h3>What {conversation.agent_name} reported</h3>
      <p className={styles.quiet}>
        Costs and limits belong to your own plan with its maker. This is what it reported, and nothing else.
      </p>
      <dl className={styles.reported}>
        {conversation.reported.map((item) => (
          <div key={item.name}>
            <dt>
              <Mono>{item.name}</Mono>
            </dt>
            <dd>
              <Mono>{item.value}</Mono>
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

export function AgentScreen() {
  const studio = useStudio();
  const { backend, conversation, lastSeen, targets, playtests, selectedProblem } = studio;
  const [agents, setAgents] = useState<AgentInfo[] | null>(null);
  const [calls, setCalls] = useState<Answer<BridgeCall[]> | null>(null);
  const [choosing, setChoosing] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);
  const endRef = useRef<HTMLDivElement>(null);

  const check = useCallback(() => {
    setAgents(null);
    void backend.agents().then(setAgents);
  }, [backend]);

  useEffect(() => check(), [check]);

  // The calls through the bridge: those so far, then each as it arrives.
  useEffect(() => {
    let gone = false;
    const stop = backend.onBridgeCall((call) => {
      if (gone) return;
      setCalls((held) => ({ status: "ok", value: [...(held?.status === "ok" ? held.value : []), call] }));
    });
    void backend.bridgeCalls().then((now) => {
      if (!gone) setCalls(now);
    });
    return () => {
      gone = true;
      stop();
    };
  }, [backend]);

  // Opened to ask about what was in view: the box takes the focus, once for each ask.
  const ask = targets.agent?.ask;
  const asked = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (ask === undefined || asked.current === ask) return;
    const box = document.getElementById("agent-request");
    if (!box) return;
    asked.current = ask;
    box.focus();
    box.scrollIntoView?.({ block: "nearest" });
  });

  // The newest turn stays in view.
  const turns = conversation?.requests.reduce((sum, request) => sum + request.turns.length + 1, 0) ?? 0;
  useEffect(() => {
    endRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [turns]);

  const act = async (asked: Promise<Answer<Conversation>>): Promise<Failure | null> => {
    const answer = await asked;
    const failed = failureOf(answer);
    setFailure(failed);
    return failed;
  };

  const start = async (agentId: string) => {
    const failed = failureOf(await backend.startAgent(agentId));
    if (!failed) setChoosing(false);
    else check();
    return failed;
  };

  // What was in view before Agent: the same record an agent's `looking_at` gets from the bridge.
  const pointing: LookingAt = lookingAt(lastSeen, targets, lastSeen === "problems" ? selectedProblem : null, playtests);
  const showChooser = conversation === null || choosing;
  const live = conversation !== null && running(conversation.state);

  let claim: ReactNode = null;
  let summary: ReactNode = "Choose an agent to start in this project.";
  let tools: ReactNode = null;
  if (conversation && !showChooser) {
    const { sign, word } = stateOf(conversation.state);
    claim = <State state={sign}>{word}</State>;
    summary = (
      <>
        {conversation.agent_name} <Mono>{conversation.version}</Mono> · {count(conversation.requests.length, "request")}
      </>
    );
    tools = live ? (
      <Button rank="danger" sign="stop" onClick={() => void act(backend.stopAgent())}>
        Stop
      </Button>
    ) : (
      <>
        {conversation.resumable && (
          <Button rank="primary" onClick={() => void act(backend.resumeAgent())}>
            Resume
          </Button>
        )}
        <Button quiet onClick={() => setChoosing(true)}>
          Choose an agent
        </Button>
      </>
    );
  }

  return (
    <Screen title="Agent" claim={claim} summary={summary} tools={tools}>
      <div className={styles.root}>
        <div className={styles.layout}>
          <div className={styles.main}>
            {showChooser ? (
              <>
                <Chooser
                agents={agents}
                onStart={start}
                onCheck={check}
                onChoose={(agentId) =>
                  void backend.chooseAgent(agentId).then((chosen) => {
                    if (chosen) setAgents(chosen);
                  })
                }
              />
                {choosing && (
                  <Button quiet onClick={() => setChoosing(false)}>
                    Back to the conversation
                  </Button>
                )}
              </>
            ) : (
              conversation && (
                <>
                  <div className={styles.conversation} aria-label={`Conversation with ${conversation.agent_name}`} role="log">
                    {conversation.state.state === "failed" && (
                      <p className={styles.failure} role="alert">
                        <State state="failed">Failed</State> {sentence(conversation.state.reason)}
                        {conversation.resumable && " Resume it to take the conversation up where it was."}
                      </p>
                    )}
                    {conversation.notes.map((note, index) => (
                      <p key={index} className={styles.note}>
                        {note}
                      </p>
                    ))}
                    <p className={styles.quiet}>
                      The studio keeps this conversation while the project is open. When you close the project it is
                      gone from here; your requests' words and what the agent changed stay in Changes.
                    </p>
                    {conversation.requests.length === 0 && (
                      <p className={styles.quiet}>
                        {conversation.agent_name} is started in this project. Write your first request below.
                      </p>
                    )}
                    {conversation.requests.map((request, index) => (
                      <RequestView
                        key={request.id}
                        number={index + 1}
                        agent={conversation.agent_name}
                        request={request}
                        onAnswer={live ? (ask, allow) => void act(backend.answerPermission(ask, allow)) : undefined}
                      />
                    ))}
                    <div ref={endRef} />
                  </div>
                  {failure && (
                    <p className={styles.failure} role="alert">
                      <State state="failed">Not done</State> {failure.message}
                    </p>
                  )}
                  <RequestBox
                    agent={conversation.agent_name}
                    blocked={blocked(conversation)}
                    pointing={pointing}
                    onSend={(words, lookingAt) => act(backend.sendRequest(words, lookingAt))}
                  />
                </>
              )
            )}
          </div>
          <aside className={styles.aside}>
            {conversation && !showChooser && <Reported conversation={conversation} />}
            <BridgeActivity calls={calls} />
          </aside>
        </div>
      </div>
    </Screen>
  );
}
