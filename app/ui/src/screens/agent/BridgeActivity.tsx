// What agents do through the bridge, the one started here or one working in its own app: each
// tool call as the bridge saw it, as a plain list.

import type { Answer, BridgeCall } from "../../backend";
import { Mono, State, Term, took } from "../../parts";
import styles from "./agent.module.css";

function Call({ call }: { call: BridgeCall }) {
  return (
    <li className={styles.call}>
      <Mono>{call.tool}</Mono>
      {call.worked ? <State state="passed">worked</State> : <State state="failed">did not work</State>}
      <Mono>{took(call.took_ms)}</Mono>
      {call.by && (
        <span className={styles.callClient}>
          by <Mono>{call.by}</Mono>
        </span>
      )}
      {call.message && <span className={styles.callSummary}>{call.message}</span>}
    </li>
  );
}

export function BridgeActivity({ calls }: { calls: Answer<BridgeCall[]> | null }) {
  return (
    <section className={styles.side} aria-label="Through the bridge">
      <h3>
        Through the <Term name="bridge">bridge</Term>
      </h3>
      <p className={styles.quiet}>Each tool an agent called through the studio's bridge, here or in its own app.</p>
      {calls === null ? (
        <p className={styles.quiet}>
          <State state="not_yet">Asking…</State>
        </p>
      ) : calls.status !== "ok" ? (
        <p className={styles.quiet}>
          <State state="failed">Not running</State> {calls.status === "failed" ? calls.error.message : calls.reason}
        </p>
      ) : calls.value.length === 0 ? (
        <p className={styles.quiet}>No agent has called the bridge since the project opened.</p>
      ) : (
        <ol className={styles.calls} aria-label="Calls through the bridge">
          {calls.value.map((call) => (
            <Call key={call.id} call={call} />
          ))}
        </ol>
      )}
    </section>
  );
}
