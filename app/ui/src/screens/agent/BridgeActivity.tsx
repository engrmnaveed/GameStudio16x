// What an agent working in its own app does through the bridge: each call, as a plain list.

import type { BridgeCall } from "../../backend";
import { Mono, State, took } from "../../parts";
import styles from "./agent.module.css";

function Call({ call }: { call: BridgeCall }) {
  return (
    <li className={styles.call}>
      <Mono>{call.tool}</Mono>
      {call.ok === null ? (
        <State state="not_yet">running</State>
      ) : call.ok ? (
        <State state="passed">done</State>
      ) : (
        <State state="failed">failed</State>
      )}
      {call.took_ms !== null && <Mono>{took(call.took_ms)}</Mono>}
      {call.client && (
        <span className={styles.callClient}>
          from <Mono>{call.client}</Mono>
        </span>
      )}
      {call.summary && <span className={styles.callSummary}>{call.summary}</span>}
    </li>
  );
}

export function BridgeActivity({ calls }: { calls: BridgeCall[] | null }) {
  return (
    <section className={styles.side} aria-label="Through the bridge">
      <h3>Through the bridge</h3>
      <p className={styles.quiet}>Calls from an agent working in its own app, connected to the studio's bridge.</p>
      {calls === null ? (
        <p className={styles.quiet}>
          <State state="not_yet">Asking…</State>
        </p>
      ) : calls.length === 0 ? (
        <p className={styles.quiet}>No agent has called the bridge since the project opened.</p>
      ) : (
        <ol className={styles.calls} aria-label="Calls through the bridge">
          {calls.map((call, index) => (
            <Call key={index} call={call} />
          ))}
        </ol>
      )}
    </section>
  );
}
