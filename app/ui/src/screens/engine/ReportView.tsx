// A report waiting for the producer: the exact text, as it will be sent, with
// what will happen in words, one button to send and one to cancel. The studio
// sends nothing that was not on this screen: Send hands back the very text shown.

import { useEffect, useState } from "react";

import type { Answer, ReportDraft, Sent } from "../../backend";
import { AnswerView, Button, Mono, State } from "../../parts";
import { Screen } from "../../shell/Shell";
import { useStudio } from "../../state/studio";
import styles from "./engine.module.css";
import { PartsList } from "./OfferView";

/** What pressing Send does, in words. */
function WhatHappens({ draft }: { draft: ReportDraft }) {
  return (
    <section aria-label="What will happen" className={styles.card}>
      <h2 className={styles.cardTitle}>What will happen</h2>
      <p>
        Send opens {draft.channel} in your browser with this exact text filled in. You submit it there. Nothing else leaves
        this computer, and nothing leaves before you press Send.
      </p>
      {!draft.fits_in_address && (
        <p>
          The text is too long for the page's address, so Send also copies it to the clipboard, and you paste it into the page.
        </p>
      )}
      <p className={styles.quiet}>
        It is not signed: the proof of the studio's channel waits for the engine's owner, so the engine's side treats it as
        anyone's report until it reproduces it.
      </p>
      <p>Cancel sends nothing. The workaround stays, and the studio does not ask about this fault again.</p>
      {draft.before?.state === "opened" && (
        <p>
          <State state="waiting">Opened before</State> You opened this report's page on {draft.before.on}. Send it again only
          if you did not submit it there.
        </p>
      )}
    </section>
  );
}

function Stops({ draft }: { draft: ReportDraft }) {
  if (draft.stops.length === 0 && draft.leaks.length === 0) return null;
  return (
    <section aria-label="Why it cannot be sent" className={styles.card}>
      <h2 className={styles.cardTitle}>Why it cannot be sent</h2>
      <ul className={styles.list}>
        {draft.stops.map((stop) => (
          <li key={stop}>
            <State state="failed">Stopped</State> {stop}
          </li>
        ))}
        {draft.leaks.map((leak) => (
          <li key={`${leak.line}-${leak.kind}-${leak.shown}`}>
            Line <Mono>{leak.line}</Mono>: {leak.what} (<Mono>{leak.shown}</Mono>)
          </li>
        ))}
      </ul>
    </section>
  );
}

function Draft({ draft, onDone }: { draft: ReportDraft; onDone: () => void }) {
  const { backend } = useStudio();
  const [busy, setBusy] = useState(false);
  const [sent, setSent] = useState<Answer<Sent> | null>(null);
  const [copied, setCopied] = useState<boolean | null>(null);
  const [declined, setDeclined] = useState<Answer<null> | null>(null);
  const blocked = draft.stops.length > 0 || draft.leaks.length > 0;

  const send = async () => {
    setBusy(true);
    if (!draft.fits_in_address) {
      // On the click itself, while the system allows a page to write the clipboard.
      try {
        await navigator.clipboard.writeText(draft.body);
        setCopied(true);
      } catch {
        setCopied(false);
      }
    }
    setSent(await backend.sendReport(draft.id, draft.body));
    setBusy(false);
  };
  const decline = async () => {
    setBusy(true);
    setDeclined(await backend.declineReport(draft.id));
    setBusy(false);
  };

  if (sent?.status === "ok" || declined?.status === "ok") {
    return (
      <div className={styles.page}>
        <section className={styles.card} aria-label="What happened">
          {sent?.status === "ok" ? (
            <>
              <State state="passed">{sent.value.how === "filed" ? "Filed" : "Opened in your browser"}</State>
              <p>{sent.value.said}</p>
              {sent.value.issue && <Mono>{sent.value.issue}</Mono>}
              {copied === false && <p>The text could not be put on the clipboard. Copy it from the text above by hand.</p>}
              <p className={styles.quiet}>
                When you have submitted it, give the issue's address on the Engine screen, so that a release that fixes it is
                matched to its workaround.
              </p>
            </>
          ) : (
            <>
              <State state="not_yet">Not sent</State>
              <p>Nothing was sent. The workaround stays, and the studio will not ask about this fault again.</p>
            </>
          )}
          <div className={styles.buttons}>
            <Button onClick={onDone}>Back to Engine</Button>
          </div>
        </section>
      </div>
    );
  }

  return (
    <div className={styles.page}>
      <WhatHappens draft={draft} />
      {draft.parts && draft.parts.length > 0 && (
        <section aria-label="Who wrote it" className={styles.section}>
          <h2 className={styles.sectionTitle}>Who wrote it</h2>
          <PartsList parts={draft.parts} />
        </section>
      )}
      <Stops draft={draft} />
      <section aria-label="The report's exact text" className={styles.section}>
        <h2 className={styles.sectionTitle}>The exact text</h2>
        <p className={styles.quiet}>
          <Mono>{draft.characters.toLocaleString("en-US")}</Mono> characters of <Mono>{draft.limit.toLocaleString("en-US")}</Mono>. Fingerprint <Mono>{draft.fingerprint}</Mono>.
        </p>
        <pre className={styles.body} tabIndex={0}>
          {draft.body}
        </pre>
      </section>
      {(sent?.status === "failed" || declined?.status === "failed") && (
        <p>
          <State state="failed">Failed</State> {sent?.status === "failed" ? sent.error.message : declined?.status === "failed" ? declined.error.message : ""}
        </p>
      )}
      <div className={`${styles.buttons} ${styles.actions}`}>
        <Button rank="primary" onClick={() => void send()} disabled={busy || blocked}>
          Send
        </Button>
        <Button quiet onClick={() => void decline()} disabled={busy}>
          Cancel
        </Button>
        <Button quiet onClick={onDone} disabled={busy}>
          Decide later
        </Button>
      </div>
    </div>
  );
}

export function ReportView({ id, onDone }: { id: string; onDone: () => void }) {
  const { backend } = useStudio();
  const [answer, setAnswer] = useState<Answer<ReportDraft> | null>(null);
  useEffect(() => {
    let gone = false;
    void backend.reportDraft(id).then((loaded) => {
      if (!gone) setAnswer(loaded);
    });
    return () => {
      gone = true;
    };
  }, [backend, id]);
  const draft = answer?.status === "ok" ? answer.value : null;
  return (
    <Screen
      title="A report to the engine"
      summary={
        draft && (
          <>
            {draft.title} · <Mono>{draft.kind}</Mono>
          </>
        )
      }
    >
      <AnswerView answer={answer} waiting="Reading the report…">
        {(loaded) => <Draft draft={loaded} onDone={onDone} />}
      </AnswerView>
    </Screen>
  );
}
