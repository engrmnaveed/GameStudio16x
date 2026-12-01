// Engine: the engine this project runs on, a newer version and what it fixes
// here, the workarounds in the project with the reports behind them, and the
// reports waiting for the producer. A report opens in its own view, with the
// exact text, Send and Cancel (ReportView). Moving to a newer engine happens
// only on the producer's click, and the outcome says every step (MoveView).

import { useCallback, useEffect, useState } from "react";

import type { Answer, EnginePage, MoveOutcome, ReportEntry, WorkaroundRow } from "../../backend";
import { AnswerView, Button, count, Empty, Mono, State, Term } from "../../parts";
import { Screen } from "../../shell/Shell";
import { useStudio } from "../../state/studio";
import styles from "./engine.module.css";
import { MoveView } from "./MoveView";
import { OfferView } from "./OfferView";
import { ReportView } from "./ReportView";

/** "on 2026-11-30": a day of the ledger. "10:00 UTC": when the studio last asked. */
function when(seconds: number): string {
  const at = new Date(seconds * 1000);
  return `${at.toISOString().slice(0, 10)} at ${at.toISOString().slice(11, 16)} UTC`;
}

/** What this installation did with a report, in words and a sign. */
export function ReportState({ entry }: { entry: ReportEntry | null }) {
  if (!entry) return <State state="not_yet">Not reported</State>;
  switch (entry.state) {
    case "filed":
      return <State state="passed">Filed on {entry.on}</State>;
    case "opened":
      return <State state="waiting">Opened in your browser on {entry.on}</State>;
    case "declined":
      return <State state="not_yet">You declined it on {entry.on}</State>;
  }
}

function Releases({ page }: { page: EnginePage }) {
  const { releases } = page;
  const sign = releases.state === "failed" ? "failed" : releases.state === "checked" ? "passed" : "not_yet";
  const word = { off: "Not checked", not_checked: "Not checked yet", checked: "Checked", failed: "Check failed" }[releases.state];
  return (
    <p className={styles.line}>
      <State state={sign}>{word}</State> <span>{releases.words}</span>
      {releases.checked_at !== null && <span className={styles.quiet}> Last asked {when(releases.checked_at)}.</span>}
    </p>
  );
}

/** Asking for the engine's releases over the network: off until the person turns it on (record 0009). */
function OverNetwork({ page, onChanged }: { page: EnginePage; onChanged: () => void }) {
  const { backend } = useStudio();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const on = page.releases_over_network;
  const turn = async () => {
    setBusy(true);
    const answer = await backend.setReleasesOverNetwork(!on);
    setBusy(false);
    if (answer.status === "ok") {
      setFailed(null);
      onChanged();
    } else {
      setFailed(answer.status === "failed" ? answer.error.message : answer.reason);
    }
  };
  return (
    <div role="group" aria-label="Asking for releases over the network">
      {on ? (
        <p>
          <State state="passed">On</State> The studio asks the engine's source of releases over the network for its latest one, at start
          and once an hour, and sends nothing else.
        </p>
      ) : (
        <p>
          <State state="not_yet">Off</State> The studio asks for the engine's releases only from a source on this computer, so nothing
          leaves it. Turn it on to let it ask the engine's source over the network, at start and once an hour.
        </p>
      )}
      {failed && (
        <p>
          <State state="failed">Not changed</State> {failed}
        </p>
      )}
      <div className={styles.buttons}>
        <Button quiet={on} onClick={() => void turn()} disabled={busy}>
          {on ? "Turn it off" : "Turn it on"}
        </Button>
      </div>
    </div>
  );
}

function Newer({ page, onMove, moving }: { page: EnginePage; onMove: () => void; moving: boolean }) {
  const newer = page.newer;
  if (!newer) return null;
  const { notes } = newer;
  return (
    <section className={styles.card} aria-label="A newer engine">
      <h2 className={styles.cardTitle}>
        Engine <Mono>{notes.version}</Mono> is out
      </h2>
      {notes.adds.length > 0 && (
        <>
          <h3 className={styles.label}>It adds</h3>
          <ul className={styles.list}>
            {notes.adds.map((add) => (
              <li key={add}>
                <Mono>{add}</Mono>
              </li>
            ))}
          </ul>
        </>
      )}
      <h3 className={styles.label}>It fixes</h3>
      <p>
        {notes.fixes.length === 0 ? "No issue." : `${count(notes.fixes.length, "issue")}: ${notes.fixes.join(", ")}.`}
        {newer.fixes_here.length > 0 ? (
          <>
            {" "}
            Here that is workaround <Mono>{newer.fixes_here.join(", ")}</Mono>.
          </>
        ) : (
          " Nothing this project works around."
        )}
      </p>
      <p className={styles.line}>
        <State state={notes.changes_state_hashes ? "waiting" : "passed"}>
          {notes.changes_state_hashes ? "State hashes may change" : "State hashes stay the same"}
        </State>
        <State state={notes.migrations.length > 0 ? "waiting" : "passed"}>
          {notes.migrations.length > 0 ? `${count(notes.migrations.length, "migration")} will change files` : "No files will be migrated"}
        </State>
      </p>
      <div className={styles.ask}>
        <State state="waiting">Waiting for you</State>
        <p className={styles.prompt}>{newer.prompt}</p>
        <p className={styles.quiet}>
          You choose the program of engine <Mono>{notes.version}</Mono>. Its playtests run with both engines; if
          any step fails, everything is put back. What the move changes then waits in Changes, for you to accept
          or put back.
        </p>
        <div className={styles.buttons}>
          <Button rank="primary" onClick={onMove} disabled={moving}>
            {moving ? "Moving…" : `Move this project to ${notes.version}…`}
          </Button>
        </div>
      </div>
    </section>
  );
}

function IssueAddress({ entry, onSaved }: { entry: ReportEntry; onSaved: () => void }) {
  const { backend } = useStudio();
  const [address, setAddress] = useState("");
  const [said, setSaid] = useState<Answer<string> | null>(null);
  return (
    <form
      className={styles.issueForm}
      onSubmit={(event) => {
        event.preventDefault();
        void backend.recordIssue(entry.fingerprint, address).then((answer) => {
          setSaid(answer);
          if (answer.status === "ok") onSaved();
        });
      }}
    >
      <label className={styles.quiet}>
        The issue you submitted, by its address{" "}
        <input className={styles.input} value={address} onChange={(event) => setAddress(event.target.value)} placeholder="https://github.com/…/issues/12" />
      </label>
      <Button type="submit" quiet disabled={address.trim() === ""}>
        Save
      </Button>
      {said?.status === "failed" && <State state="failed">{said.error.message}</State>}
    </form>
  );
}

/** A limit with no report yet: whether its small project is made, and what can be done next. */
function SmallProjectFacts({ row, onOpen }: { row: WorkaroundRow; onOpen: (id: string) => void }) {
  const { backend } = useStudio();
  const [answer, setAnswer] = useState<Answer<unknown> | null>(null);
  const small = row.small_project;
  if (!small) return null;
  const write = async () => {
    const drafted = await backend.draftFromLimit(row.workaround.id);
    setAnswer(drafted);
    if (drafted.status === "ok") onOpen(drafted.value.id);
  };
  return (
    <div className={styles.section}>
      {small.made ? (
        <p>
          <State state="passed">Made</State> Its small project is in <Mono>{small.folder}</Mono>.
        </p>
      ) : (
        <p>
          <State state="not_yet">Not made yet</State> A report needs a small project that shows the limit, in{" "}
          <Mono>{small.folder}</Mono>.
        </p>
      )}
      {small.made && (
        <div className={styles.buttons}>
          <Button onClick={() => void write()}>Write the report</Button>
        </div>
      )}
      {answer?.status === "unanswered" && (
        <p>
          <State state="not_yet">Not written</State> {answer.reason}
        </p>
      )}
      {answer?.status === "failed" && (
        <p>
          <State state="failed">Not written</State> {answer.error.message}
        </p>
      )}
      {small.request && <OfferView offer={small.request} />}
    </div>
  );
}

/** Its lines are gone: close it, after the studio runs the check and its proof. */
function Close({ row, onClosed }: { row: WorkaroundRow; onClosed: (words: string) => void }) {
  const { backend } = useStudio();
  const [answer, setAnswer] = useState<Answer<string> | null>(null);
  const [busy, setBusy] = useState(false);
  const close = async () => {
    setBusy(true);
    const closed = await backend.closeWorkaround(row.workaround.id);
    setBusy(false);
    setAnswer(closed);
    if (closed.status === "ok") onClosed(closed.value);
  };
  return (
    <div className={styles.section}>
      <p className={styles.line}>
        <State state="waiting">Its lines are gone</State> Close it: the studio runs the check and its proof first, then
        removes its entry.
      </p>
      <div className={styles.buttons}>
        <Button onClick={() => void close()} disabled={busy}>
          Run its proof and close it
        </Button>
      </div>
      {answer?.status === "failed" && (
        <p>
          <State state="failed">Kept</State> {answer.error.message}
        </p>
      )}
      {answer?.status === "unanswered" && (
        <p>
          <State state="not_yet">Kept</State> {answer.reason}
        </p>
      )}
    </div>
  );
}

function Workarounds({
  rows,
  onChanged,
  onOpen,
  onClosed,
}: {
  rows: WorkaroundRow[];
  onChanged: () => void;
  onOpen: (id: string) => void;
  onClosed: (words: string) => void;
}) {
  if (rows.length === 0) {
    return <p className={styles.quiet}>This project has no workaround of the engine.</p>;
  }
  return (
    <ul className={styles.rows}>
      {rows.map((row) => (
        <li key={row.workaround.id} className={styles.row} aria-label={`Workaround ${row.workaround.id}`}>
          <div className={styles.rowHead}>
            <Mono>{row.workaround.id}</Mono>
            <span>{row.workaround.what || "No way around was found."}</span>
          </div>
          <dl className={styles.facts}>
            {row.workaround.by && (
              <>
                <dt>Recorded by</dt>
                <dd>{row.workaround.by}</dd>
              </>
            )}
            {row.workaround.limit && (
              <>
                <dt>The limit</dt>
                <dd>{row.workaround.limit}</dd>
              </>
            )}
            {row.workaround.need && (
              <>
                <dt>The need</dt>
                <dd>{row.workaround.need}</dd>
              </>
            )}
            <dt>Its lines</dt>
            <dd>
              {row.problem ? (
                <State state="failed">{row.problem}</State>
              ) : row.closable ? (
                <State state="waiting">Gone</State>
              ) : row.places.length === 0 ? (
                <State state="not_yet">No marked lines</State>
              ) : (
                row.places.map((place) => (
                  <span key={`${place.file}:${place.begin}`}>
                    <Mono>{place.file}</Mono> lines <Mono>{place.begin}</Mono> to <Mono>{place.end}</Mono>
                  </span>
                ))
              )}
            </dd>
            {row.workaround.files.length > 0 && (
              <>
                <dt>Its proof</dt>
                <dd>
                  {row.workaround.proof ? (
                    <Mono>{row.workaround.proof}</Mono>
                  ) : (
                    <State state="failed">No proof: it cannot be removed safely</State>
                  )}
                </dd>
              </>
            )}
            <dt>Its report</dt>
            <dd className={styles.line}>
              <ReportState entry={row.report} />
              {row.issue_number !== null && <Mono>issue {row.issue_number}</Mono>}
            </dd>
            {row.fixed_by && (
              <>
                <dt>Fixed in</dt>
                <dd>
                  <State state="passed">
                    Engine <Mono>{row.fixed_by}</Mono>
                  </State>
                </dd>
              </>
            )}
          </dl>
          {row.report?.state === "opened" && !row.report.issue && <IssueAddress entry={row.report} onSaved={onChanged} />}
          {row.draft && (
            <p className={styles.line}>
              <State state="waiting">A report waits for you</State>
              <Button quiet onClick={() => onOpen(row.draft!)}>
                Read the report
              </Button>
            </p>
          )}
          <SmallProjectFacts row={row} onOpen={onOpen} />
          {row.closable && <Close row={row} onClosed={onClosed} />}
        </li>
      ))}
    </ul>
  );
}

function Body({ page, onOpen, onChanged }: { page: EnginePage; onOpen: (id: string) => void; onChanged: () => void }) {
  const { backend } = useStudio();
  const [move, setMove] = useState<Answer<MoveOutcome> | null>(null);
  const [moving, setMoving] = useState(false);
  const [closed, setClosed] = useState<string | null>(null);
  const startMove = useCallback(() => {
    setMoving(true);
    void backend.moveEngine().then((answer) => {
      setMoving(false);
      if (answer !== null) {
        setMove(answer);
        onChanged();
      }
    });
  }, [backend, onChanged]);
  const opened = page.reports.filter((entry) => !page.workarounds.some((row) => row.report?.fingerprint === entry.fingerprint));

  return (
    <div className={styles.page}>
      <section aria-label="This project's engine" className={styles.section}>
        <h2 className={styles.sectionTitle}>This project's engine</h2>
        <p>
          {page.engine.status === "ok" ? (
            <>
              <State state="passed">Runs on</State> {page.engine.value.way.name} <Mono>{page.engine.value.version}</Mono>, {page.engine.value.source}.
            </>
          ) : page.engine.status === "unanswered" ? (
            <State state="not_yet">{page.engine.reason}</State>
          ) : (
            <State state="failed">{page.engine.error.message}</State>
          )}
          {page.engine_wanted && (
            <span className={styles.quiet}>
              {" "}
              The project's files ask for <Mono>{page.engine_wanted}</Mono>.
            </span>
          )}
        </p>
        {page.mismatch && (
          <p>
            <State state="waiting">Another version</State> {page.mismatch}
          </p>
        )}
        <Releases page={page} />
        <OverNetwork page={page} onChanged={onChanged} />
      </section>

      {move ? <MoveView answer={move} onClose={() => setMove(null)} /> : <Newer page={page} onMove={startMove} moving={moving} />}

      {page.replace_offer && <OfferView offer={page.replace_offer} />}

      <section aria-label="Reports waiting for you" className={styles.section}>
        <h2 className={styles.sectionTitle}>Reports waiting for you</h2>
        {page.waiting.length === 0 ? (
          <p className={styles.quiet}>No report is waiting. When the engine cannot do what you need, your agent writes one here for you to read.</p>
        ) : (
          <ul className={styles.rows}>
            {page.waiting.map((draft) => (
              <li key={draft.id} className={styles.row}>
                <div className={styles.rowHead}>
                  <State state={draft.stops.length > 0 ? "failed" : "waiting"}>
                    {draft.stops.length > 0 ? "Cannot be sent" : "Waiting for you"}
                  </State>
                  <span className={styles.rowTitle}>{draft.title}</span>
                  <Mono>{draft.kind}</Mono>
                </div>
                <p className={styles.quiet}>
                  To {draft.channel}. <Mono>{draft.characters.toLocaleString("en-US")}</Mono> characters, codes{" "}
                  <Mono>{draft.codes.length > 0 ? draft.codes.join(", ") : "none"}</Mono>.
                </p>
                <div className={styles.buttons}>
                  <Button onClick={() => onOpen(draft.id)}>Read the report</Button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section aria-label="Workarounds in this project" className={styles.section}>
        <h2 className={styles.sectionTitle}>
          <Term name="workaround">Workarounds</Term> in this project
        </h2>
        {closed && (
          <p>
            <State state="passed">Closed</State> {closed}
          </p>
        )}
        <Workarounds
          rows={page.workarounds}
          onChanged={onChanged}
          onOpen={onOpen}
          onClosed={(words) => {
            setClosed(words);
            onChanged();
          }}
        />
      </section>

      {page.in_studio.length > 0 && (
        <section aria-label="Workarounds in the studio" className={styles.section}>
          <h2 className={styles.sectionTitle}>Workarounds in the studio</h2>
          <p className={styles.quiet}>The studio goes around these on its own side, for every project of this engine.</p>
          <ul className={styles.rows}>
            {page.in_studio.map((workaround) => (
              <li key={workaround.id} className={styles.row} aria-label={`Workaround ${workaround.id}`}>
                <div className={styles.rowHead}>
                  <Mono>{workaround.id}</Mono>
                  <span>{workaround.what}</span>
                </div>
                <dl className={styles.facts}>
                  {workaround.limit && (
                    <>
                      <dt>The limit</dt>
                      <dd>{workaround.limit}</dd>
                    </>
                  )}
                  <dt>Its place</dt>
                  <dd>
                    <Mono>{workaround.files.join(", ")}</Mono>
                  </dd>
                  <dt>Its proof</dt>
                  <dd>
                    <Mono>{workaround.proof}</Mono>
                  </dd>
                  <dt>Its report</dt>
                  <dd>{workaround.issue ? <Mono>{workaround.issue}</Mono> : <State state="not_yet">Not reported</State>}</dd>
                </dl>
              </li>
            ))}
          </ul>
        </section>
      )}

      {opened.length > 0 && (
        <section aria-label="Other reports from this project" className={styles.section}>
          <h2 className={styles.sectionTitle}>Other reports from this project</h2>
          <ul className={styles.rows}>
            {opened.map((entry) => (
              <li key={entry.fingerprint} className={styles.row}>
                <div className={styles.rowHead}>
                  <ReportState entry={entry} />
                  <span className={styles.rowTitle}>{entry.title}</span>
                </div>
                {entry.issue && <Mono>{entry.issue}</Mono>}
                {entry.state === "opened" && !entry.issue && <IssueAddress entry={entry} onSaved={onChanged} />}
              </li>
            ))}
          </ul>
        </section>
      )}

      <p className={styles.quiet}>{page.engine_states}</p>
    </div>
  );
}

export function EngineScreen() {
  const { backend } = useStudio();
  const [page, setPage] = useState<Answer<EnginePage> | null>(null);
  const [reading, setReading] = useState<string | null>(null);
  const refresh = useCallback(() => {
    void backend.engine().then(setPage);
  }, [backend]);
  useEffect(refresh, [refresh]);

  if (reading) {
    return (
      <ReportView
        id={reading}
        onDone={() => {
          setReading(null);
          refresh();
        }}
      />
    );
  }
  const value = page?.status === "ok" ? page.value : null;
  return (
    <Screen
      title="Engine"
      claim={
        value === null ? undefined : value.waiting.length > 0 ? (
          <State state="waiting">
            {count(value.waiting.length, "report")} {value.waiting.length === 1 ? "waits" : "wait"} for you
          </State>
        ) : value.newer ? (
          <State state="waiting">
            <Mono>{value.newer.notes.version}</Mono>&nbsp;is out
          </State>
        ) : value.engine.status === "ok" && value.releases.state === "checked" ? (
          // Only when the check ran and found nothing newer: an unchecked engine is not called up to date.
          <State state="passed">Up to date</State>
        ) : undefined
      }
      summary={
        value?.engine.status === "ok" ? (
          <>
            runs on {value.engine.value.way.name} <Mono>{value.engine.value.version}</Mono>
            {value.newer && value.waiting.length > 0 && (
              <>
                {" "}
                · <Mono>{value.newer.notes.version}</Mono> is out
              </>
            )}
          </>
        ) : undefined
      }
    >
      <AnswerView answer={page} waiting="Asking about the engine…">
        {(loaded) =>
          loaded.channel === null ? (
            <Empty centered>
              <State state="not_yet">No channel</State>
              <p>This way to build has no channel to its engine, so there is nothing to report or to move to.</p>
            </Empty>
          ) : (
            <Body page={loaded} onOpen={setReading} onChanged={refresh} />
          )
        }
      </AnswerView>
    </Screen>
  );
}
