// About: the studio as built (its version and the commit beside it, so that a tester's report
// names the build), its guide and releases, and the notices of other people's work it carries.

import { useEffect, useState } from "react";

import type { About as AboutAnswer, Answer, StudioPage } from "../../backend";
import { Button, Dialog, Mono, State } from "../../parts";
import { useStudio } from "../../state/studio";
import styles from "./about.module.css";

/** Open a page of the studio's own, and say in words when it could not be opened. */
export function usePage(): { open: (page: StudioPage) => void; failure: string | null } {
  const { backend } = useStudio();
  const [failure, setFailure] = useState<string | null>(null);
  const open = (page: StudioPage) => {
    setFailure(null);
    void backend.openPage(page).then((answer) => {
      if (answer.status === "failed") setFailure(`${answer.error.message}${answer.error.hint ? ` ${answer.error.hint}` : ""}`);
      else if (answer.status === "unanswered") setFailure(answer.reason);
    });
  };
  return { open, failure };
}

function AboutDialog({ onClose }: { onClose: () => void }) {
  const { backend, studio } = useStudio();
  const [about, setAbout] = useState<AboutAnswer | null>(null);
  const [notices, setNotices] = useState<Answer<string> | "closed" | "asking">("closed");
  const page = usePage();

  useEffect(() => {
    let gone = false;
    void backend.about().then((answer) => {
      if (!gone) setAbout(answer);
    });
    return () => {
      gone = true;
    };
  }, [backend]);

  const showNotices = () => {
    setNotices("asking");
    void backend.notices().then(setNotices);
  };

  return (
    <Dialog label="About GameStudio16x" onClose={onClose} className={styles.dialog}>
      <h2>About {studio?.name ?? "GameStudio16x"}</h2>
      <p>by 16X Brains. Free software under the Apache-2.0 licence.</p>
      <dl className={styles.facts}>
        <div>
          <dt>Version</dt>
          <dd>{about ? <Mono>{about.version}</Mono> : <State state="working">Asking…</State>}</dd>
        </div>
        <div>
          <dt>Built from commit</dt>
          <dd>{about ? about.commit ? <Mono>{about.commit}</Mono> : "not known for this build" : null}</dd>
        </div>
      </dl>
      <p className={styles.quiet}>Name both when you report a problem, so that the build can be found.</p>

      <div className={styles.buttons}>
        <Button onClick={() => page.open("guide")}>Open the guide</Button>
        <Button onClick={() => page.open("releases")}>Open the releases</Button>
      </div>
      {page.failure && (
        <p role="alert">
          <State state="failed">Not opened</State> {page.failure}
        </p>
      )}

      <section aria-labelledby="about-notices" className={styles.notices}>
        <h3 id="about-notices">Other people's work in this app</h3>
        <p className={styles.quiet}>
          The app is built with code and fonts from others, under their own licences. Their notices travel with it.
        </p>
        {notices === "closed" ? (
          <div>
            <Button quiet onClick={showNotices}>
              Show the notices
            </Button>
          </div>
        ) : notices === "asking" ? (
          <State state="working">Reading the notices…</State>
        ) : notices.status === "ok" ? (
          <pre className={styles.text} tabIndex={0} aria-label="Third-party notices">
            {notices.value}
          </pre>
        ) : notices.status === "unanswered" ? (
          <p>
            <State state="not_yet">Not there yet</State> {notices.reason}
          </p>
        ) : (
          <p>
            <State state="failed">Failed</State> {notices.error.message}
          </p>
        )}
      </section>

      <div className={styles.foot}>
        <Button rank="primary" onClick={onClose}>
          Close
        </Button>
      </div>
    </Dialog>
  );
}

/** "About", where the studio shows it: Home's masthead and the foot of the rail. */
export function AboutButton({ className }: { className?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button quiet className={className} onClick={() => setOpen(true)}>
        About
      </Button>
      {open && <AboutDialog onClose={() => setOpen(false)} />}
    </>
  );
}
