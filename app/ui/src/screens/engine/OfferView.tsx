// A request the studio prepared for the agent: what it is for, who wrote which
// part, the exact words, and one button to send it to the agent running in this
// project. The studio never sends it alone. When no agent can take it, the view
// says so in words, and the request waits here.

import { useEffect, useState } from "react";

import type { AgentOffer, Answer, Conversation } from "../../backend";
import { Button, State } from "../../parts";
import { useStudio } from "../../state/studio";
import styles from "./engine.module.css";

/** Why the request cannot be sent now, in words, or null when it can. */
function notNow(conversation: Conversation | null): string | null {
  if (!conversation) return "No agent is running in this project. Start one on the Agent screen; the request waits here.";
  const name = conversation.agent_name;
  switch (conversation.state.state) {
    case "ready":
      return null;
    case "working":
    case "waiting_for_producer":
      return `${name} is still working on another request. Send this one when it is done.`;
    default:
      return `${name} is not running. Resume it or start it again on the Agent screen.`;
  }
}

export function PartsList({ parts }: { parts: { who: string; what: string }[] }) {
  return (
    <ul className={styles.list} aria-label="Who wrote which part">
      {parts.map((part) => (
        <li key={`${part.who}:${part.what}`}>
          <strong>{part.who}</strong>: {part.what}
        </li>
      ))}
    </ul>
  );
}

export function OfferView({ offer }: { offer: AgentOffer }) {
  const { backend, go } = useStudio();
  const [conversation, setConversation] = useState<Conversation | null | undefined>(undefined);
  const [sent, setSent] = useState<Answer<Conversation> | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let gone = false;
    void backend.conversation().then((now) => {
      if (!gone) setConversation(now);
    });
    return () => {
      gone = true;
    };
  }, [backend]);

  const reason = conversation === undefined ? null : notNow(conversation);
  const send = async () => {
    setBusy(true);
    const answer = await backend.sendRequest(offer.words, null);
    setBusy(false);
    setSent(answer);
    if (answer.status === "ok") go("agent");
  };

  return (
    <section className={styles.card} aria-label="A request for your agent">
      <p className={styles.offerTitle}>{offer.why}</p>
      <p className={styles.quiet}>
        The studio prepared this request. It is sent only if you send it, and then runs as any request does: what the
        agent changes waits in Changes.
      </p>
      <p className={styles.label}>Who wrote it</p>
      <PartsList parts={offer.parts} />
      <pre className={styles.body} tabIndex={0} aria-label="The request's exact words">
        {offer.words}
      </pre>
      {conversation === undefined ? (
        <State state="not_yet">Asking whether an agent is running…</State>
      ) : reason ? (
        <p>
          <State state="not_yet">Not sent</State> {reason}
        </p>
      ) : null}
      {sent?.status === "failed" && (
        <p>
          <State state="failed">Not sent</State> {sent.error.message}
        </p>
      )}
      <div className={styles.buttons}>
        {conversation && !reason ? (
          <Button rank="primary" onClick={() => void send()} disabled={busy}>
            Send to {conversation.agent_name}
          </Button>
        ) : (
          <Button quiet onClick={() => go("agent")}>
            Go to Agent
          </Button>
        )}
      </div>
    </section>
  );
}
