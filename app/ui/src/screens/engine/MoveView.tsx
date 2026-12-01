// What a move to a newer engine did: each of the six steps with its state, the
// playtests before and after with their state hashes, and the workarounds
// removed or kept. A failed move says which step failed and that everything
// was put back.

import type { Answer, MoveOutcome, MoveStep } from "../../backend";
import { AnswerView, Button, Mono, State } from "../../parts";
import type { StateName } from "../../parts";
import styles from "./engine.module.css";

const SIGN: Record<MoveStep["state"], StateName> = { done: "passed", failed: "failed", not_reached: "not_yet" };
const WORD: Record<MoveStep["state"], string> = { done: "Done", failed: "Failed", not_reached: "Not reached" };

function Outcome({ outcome, onClose }: { outcome: MoveOutcome; onClose: () => void }) {
  return (
    <section className={styles.card} aria-label="The move">
      <h2 className={styles.cardTitle}>
        {outcome.ok ? "Moved" : "Not moved"} from <Mono>{outcome.from}</Mono> to <Mono>{outcome.to}</Mono>
      </h2>
      <p>
        <State state={outcome.ok ? "passed" : "failed"}>{outcome.ok ? "Moved" : `Step ${outcome.failed_at ?? "?"} failed`}</State> {outcome.said}
      </p>
      <ol className={styles.steps}>
        {outcome.steps.map((step) => (
          <li key={step.number}>
            <State state={SIGN[step.state]}>{WORD[step.state]}</State> <span>{step.title}</span>
            {step.said && step.state !== "not_reached" && <p className={styles.quiet}>{step.said}</p>}
          </li>
        ))}
      </ol>
      <table className={styles.table}>
        <caption className={styles.label}>Playtests before and after</caption>
        <thead>
          <tr>
            <th scope="col">Playtest</th>
            <th scope="col">
              With <Mono>{outcome.from}</Mono>
            </th>
            <th scope="col">
              With <Mono>{outcome.to}</Mono>
            </th>
          </tr>
        </thead>
        <tbody>
          {outcome.playtests.map((row) => (
            <tr key={row.path}>
              <th scope="row">
                <Mono>{row.name}</Mono>
              </th>
              {[row.before, row.after].map((run, index) => (
                <td key={index}>
                  {run ? (
                    <>
                      <State state={run.ok ? "passed" : "failed"}>{run.ok ? "passed" : "failed"}</State> <Mono>{run.state_hash ?? "no state"}</Mono>
                    </>
                  ) : (
                    <State state="not_yet">not run</State>
                  )}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      {outcome.removed.length > 0 && (
        <p>
          Workarounds removed: <Mono>{outcome.removed.join(", ")}</Mono>.
        </p>
      )}
      {outcome.kept.map((kept) => (
        <p key={kept.id}>
          <State state="waiting">Kept</State> <Mono>{kept.id}</Mono>: {kept.why}
        </p>
      ))}
      {outcome.regression && (
        <p>
          <State state="failed">A regression</State> The project passed on <Mono>{outcome.from}</Mono> and fails on{" "}
          <Mono>{outcome.to}</Mono> with no workaround touched: that is a report of its own, of kind <Mono>bug</Mono>.
        </p>
      )}
      <div className={styles.buttons}>
        <Button quiet onClick={onClose}>
          Close
        </Button>
      </div>
    </section>
  );
}

export function MoveView({ answer, onClose }: { answer: Answer<MoveOutcome>; onClose: () => void }) {
  return (
    <AnswerView answer={answer}>{(outcome) => <Outcome outcome={outcome} onClose={onClose} />}</AnswerView>
  );
}
