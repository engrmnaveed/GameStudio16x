// Changes: what changed in the project since the producer last accepted it, by
// the request during which it changed, with the evidence on both sides, and the
// choice to accept or reject. Rejecting is the one time the studio writes a
// project's own files, and it asks first.

import { useEffect, useState } from "react";

import { AnswerView, Button, Empty, FailureNote, Mono, State, count } from "../../parts";
import type { Answer, Changes, FileChange, Outcome } from "../../backend";
import { Screen } from "../../shell/Shell";
import { useStudio } from "../../state/studio";
import styles from "./changes.module.css";
import { Confirm } from "./Confirm";
import { Group } from "./Group";
import type { Wanted } from "./Group";
import { filesOf, picksOf, sinceWords } from "./model";

interface Done {
  verb: "accept" | "reject";
  answer: Answer<Outcome>;
}

function Paths({ paths }: { paths: string[] }) {
  return (
    <>
      {paths.map((path, index) => (
        <span key={path}>
          {index > 0 && ", "}
          <Mono>{path}</Mono>
        </span>
      ))}
    </>
  );
}

/** What the last accept or reject did, said plainly, with every file named. */
function DoneNote({ done }: { done: Done }) {
  if (done.answer.status === "failed") return <FailureNote failure={done.answer.error} />;
  if (done.answer.status === "unanswered") return <p className={styles.done}>{done.answer.reason}</p>;
  const { done: files, removed, left } = done.answer.value;
  return (
    <div className={styles.done} role="status">
      {done.verb === "accept" && files.length > 0 && (
        <p>
          You accepted {count(files.length, "file")}: <Paths paths={files} />.
        </p>
      )}
      {done.verb === "reject" && files.length > 0 && (
        <p>
          You put back {count(files.length, "file")} as accepted: <Paths paths={files} />.
        </p>
      )}
      {removed.length > 0 && (
        <p>
          You removed {count(removed.length, "file")} added since: <Paths paths={removed} />.
        </p>
      )}
      {files.length === 0 && removed.length === 0 && <p>Nothing was {done.verb === "accept" ? "accepted" : "put back"}.</p>}
      {left.length > 0 && (
        <ul className={styles.left}>
          {left.map((note) => (
            <li key={note.path}>
              <State state="waiting">left as it is</State> <Mono>{note.path}</Mono>: {note.reason}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function List({
  changes,
  busy,
  onAccept,
  onReject,
  wanted,
}: {
  changes: Changes;
  /** What another screen asked to bring into view. */
  wanted: Wanted;
  busy: boolean;
  onAccept: (files: FileChange[]) => void;
  onReject: (files: FileChange[]) => void;
}) {
  if (changes.groups.length === 0) {
    return (
      <Empty centered>
        <p>Nothing has changed since {sinceWords(changes.accepted)}.</p>
      </Empty>
    );
  }
  return (
    <>
      {changes.groups.map((group) => (
        <Group
          key={group.id}
          group={group}
          groups={changes.groups}
          busy={busy}
          onAccept={onAccept}
          onReject={onReject}
          wanted={wanted}
        />
      ))}
      {changes.not_kept.length > 0 && (
        <section className={styles.notKept} aria-label="Files the studio does not keep">
          <h3>Files the studio does not keep</h3>
          <ul>
            {changes.not_kept.map((note) => (
              <li key={note.path}>
                <Mono>{note.path}</Mono>: {note.reason}
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

export function ChangesScreen() {
  const { backend, changes, refreshChanges, targets } = useStudio();
  const wanted = targets.changes ?? {};
  const [busy, setBusy] = useState(false);
  const [asking, setAsking] = useState<FileChange[] | null>(null);
  const [done, setDone] = useState<Done | null>(null);

  // The list may be older than the files when the screen opens: ask once more.
  useEffect(() => {
    void refreshChanges();
  }, [refreshChanges]);

  const value = changes?.status === "ok" ? changes.value : null;
  const files = value ? filesOf(value) : [];

  const act = async (verb: Done["verb"], chosen: FileChange[]) => {
    setBusy(true);
    setAsking(null);
    const picks = picksOf(chosen);
    const answer = await (verb === "accept" ? backend.accept(picks) : backend.reject(picks));
    setDone({ verb, answer });
    await refreshChanges();
    setBusy(false);
  };

  const claim = value ? (
    files.length === 0 ? (
      <State state="passed">Nothing to review</State>
    ) : (
      <State state="waiting">
        {files.length} {files.length === 1 ? "file waits" : "files wait"} for your review
      </State>
    )
  ) : null;
  const summary = value ? (
    files.length === 0 ? (
      <>Nothing changed since {sinceWords(value.accepted)}</>
    ) : (
      <>changed since {sinceWords(value.accepted)}</>
    )
  ) : null;

  return (
    <Screen
      title="Changes"
      claim={claim}
      summary={summary}
      tools={
        files.length > 0 && (
          <>
            <Button rank="primary" disabled={busy} onClick={() => void act("accept", files)}>
              Accept all
            </Button>
            <Button rank="danger" sign="back" className={styles.apart} disabled={busy} onClick={() => setAsking(files)}>
              Reject all…
            </Button>
          </>
        )
      }
    >
      <div className={styles.root}>
        {done && <DoneNote done={done} />}
        <AnswerView answer={changes} waiting="Comparing the files with what you accepted…">
          {(changes) => (
            <List
              changes={changes}
              busy={busy}
              onAccept={(chosen) => void act("accept", chosen)}
              onReject={setAsking}
              wanted={wanted}
            />
          )}
        </AnswerView>
      </div>
      {asking && value && (
        <Confirm
          files={asking}
          since={sinceWords(value.accepted)}
          onConfirm={() => void act("reject", asking)}
          onCancel={() => setAsking(null)}
        />
      )}
    </Screen>
  );
}
