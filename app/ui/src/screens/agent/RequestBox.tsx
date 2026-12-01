// The box for the next request. It carries what the producer is looking at,
// so they can point and ask; they can leave that out.

import { useState } from "react";
import type { KeyboardEvent } from "react";

import type { Failure, LookingAt } from "../../backend";
import { Button, State, Term } from "../../parts";
import styles from "./agent.module.css";
import { Pointing } from "./RequestView";

export function RequestBox({
  agent,
  blocked,
  pointing,
  onSend,
}: {
  agent: string;
  /** Why a request cannot be sent now, in words; null when it can. */
  blocked: string | null;
  pointing: LookingAt;
  onSend: (words: string, lookingAt: LookingAt | null) => Promise<Failure | null>;
}) {
  const [words, setWords] = useState("");
  const [withPointing, setWithPointing] = useState(true);
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);
  const canSend = blocked === null && !sending && words.trim() !== "";

  const send = async () => {
    if (!canSend) return;
    setSending(true);
    setFailure(null);
    const failed = await onSend(words, withPointing ? pointing : null);
    setSending(false);
    if (failed) setFailure(failed);
    else setWords("");
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      void send();
    }
  };

  return (
    <form
      className={styles.box}
      aria-label="Your next request"
      onSubmit={(event) => {
        event.preventDefault();
        void send();
      }}
    >
      <label className={styles.boxLabel} htmlFor="agent-request">
        Your next request to {agent}
      </label>
      <textarea
        id="agent-request"
        className={styles.boxText}
        value={words}
        rows={3}
        placeholder="Say what you want changed, as you would to a person."
        onChange={(event) => setWords(event.target.value)}
        onKeyDown={onKeyDown}
      />
      <div className={styles.boxFoot}>
        <p className={styles.pointing}>
          {withPointing ? (
            <>
              <Term name="pointing at">Pointing at</Term> <Pointing look={pointing} />{" "}
              <Button quiet onClick={() => setWithPointing(false)}>
                Leave it out
              </Button>
            </>
          ) : (
            <>
              Not pointing at anything.{" "}
              <Button quiet onClick={() => setWithPointing(true)}>
                Point at what is in view
              </Button>
            </>
          )}
        </p>
        <Button type="submit" rank="primary" disabled={!canSend}>
          {sending ? "Sending…" : `Send to ${agent}`}
        </Button>
      </div>
      {blocked && <p className={styles.quiet}>{blocked}</p>}
      {failure && (
        <p className={styles.failure} role="alert">
          <State state="failed">Not sent</State> {failure.message}
        </p>
      )}
    </form>
  );
}
