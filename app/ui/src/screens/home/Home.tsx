// Home: the projects on this machine, a way in to each, and the engine that will run them. On a
// first run, when the engine is not set up, it says what the engine is and how to get going.

import { useState } from "react";
import type { FormEvent } from "react";

import type { EngineInfo, Answer, KnownProject, WayInfo } from "../../backend";
import { Button, Icon, Mono, State, Term } from "../../parts";
import type { IconName } from "../../parts";
import { useStudio } from "../../state/studio";
import { AboutButton, usePage } from "../about/About";
import styles from "./home.module.css";

/** The mark: a block just placed, its top face lit. Its tones are the palette's. */
function Mark() {
  return (
    <svg className={styles.mark} viewBox="0 0 240 240" role="img" aria-label="GameStudio16x">
      <rect width="240" height="240" rx="52" fill="var(--gs-mark-ground)" />
      <polygon points="120,150 184,186 120,222 56,186" fill="none" stroke="var(--gs-mark-top)" strokeOpacity="0.35" strokeWidth="3" />
      <polygon points="120,42 184,78 120,114 56,78" fill="var(--gs-mark-top)" />
      <polygon points="56,78 120,114 120,186 56,150" fill="var(--gs-mark-left)" />
      <polygon points="184,78 120,114 120,186 184,150" fill="var(--gs-mark-right)" />
    </svg>
  );
}

/** What a producer does here, in the order the studio serves them, with the area that does it. */
const JOBS: { icon: IconName; area: string; words: string }[] = [
  { icon: "wedge", area: "Live view", words: "See the game run, and play it." },
  { icon: "cone", area: "Problems", words: "See what is wrong, with the engine's hint." },
  { icon: "cylinder", area: "Playtests", words: "Check that it still works, picture by picture." },
  { icon: "box", area: "World", words: "Find out why the game did what it did." },
  { icon: "roof", area: "Agent", words: "Ask your own agent for the next change." },
  { icon: "halves", area: "Changes", words: "Review what changed, and keep it or put it back." },
];

function NewProject({ onDone }: { onDone: () => void }) {
  const studio = useStudio();
  const [name, setName] = useState("");
  const usable = /^[A-Za-z0-9][A-Za-z0-9 _-]*$/.test(name.trim());

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!usable) return;
    void studio.createProject(name.trim()).then(onDone);
  };

  return (
    <form className={styles.newProject} onSubmit={submit} aria-label="A new project">
      <label htmlFor="new-project-name">Name of the new project</label>
      <div className={styles.actions}>
        <input
          id="new-project-name"
          className={styles.input}
          value={name}
          onChange={(event) => setName(event.target.value)}
          placeholder="my-game"
          autoFocus
          spellCheck={false}
          aria-describedby="new-project-rule"
        />
        <Button type="submit" rank="primary" disabled={!usable}>
          Choose where to create it…
        </Button>
        <Button quiet onClick={onDone}>
          Cancel
        </Button>
      </div>
      <span id="new-project-rule" className={styles.quiet}>
        Letters, digits, spaces, hyphens and underscores. It becomes a new folder, made from the engine's starter game.
      </span>
    </form>
  );
}

/**
 * A first run: the engine of a way to build is missing. What it is, where it is got (each release
 * of the studio carries the engine's own build per system as a download of its own), and the one
 * step to take.
 */
function Setup({ way, engine, onChoose }: { way: WayInfo; engine: Answer<EngineInfo>; onChoose: () => void }) {
  const why = engine.status === "failed" ? engine.error.message : engine.status === "unanswered" ? engine.reason : "";
  const hint = engine.status === "failed" ? engine.error.hint : null;
  const page = usePage();
  return (
    <section className={styles.setup} aria-labelledby={`setup-${way.id}`}>
      <State state="waiting">Before you start</State>
      <h2 id={`setup-${way.id}`} className={styles.setupTitle}>
        First, the engine
      </h2>
      <p className={styles.setupLead}>
        Games here are made with {way.name}, an <Term name="engine">engine</Term>: a separate program from its own
        makers. GameStudio16x does not include it, and asks it everything it shows.
      </p>
      <ol className={styles.steps}>
        <li>
          <strong>Get it.</strong> Each release of GameStudio16x on its release page has the engine for each system as a
          download of its own. Take the one for this computer.{" "}
          <Button quiet className={styles.inline} onClick={() => page.open("releases")}>
            Open the release page
          </Button>
        </li>
        <li>
          <strong>Unpack it</strong> into a folder of your own, and keep it there.
        </li>
        <li>
          <strong>Choose its program here.</strong> The studio remembers where it is.
        </li>
        <li>
          <strong>Open a project</strong>, or start a new one.
        </li>
      </ol>
      <div className={styles.setupAction}>
        <Button rank="primary" large onClick={onChoose}>
          Choose the engine's program…
        </Button>
        <span className={styles.quiet}>
          Building the engine yourself?{" "}
          <Button quiet className={styles.inline} onClick={() => page.open("quick_start")}>
            The guide's Quick start says how
          </Button>
        </span>
      </div>
      {page.failure && (
        <p role="alert">
          <State state="failed">Not opened</State> {page.failure}
        </p>
      )}
      {(why || hint) && (
        <p className={styles.quiet}>
          Now: {why}
          {hint ? ` ${hint}` : ""}
        </p>
      )}
    </section>
  );
}

function Row({
  project,
  last,
  opening,
  disabled,
  onOpen,
}: {
  project: KnownProject;
  /** The project opened most recently. */
  last: boolean;
  /** This row is being opened now. */
  opening: boolean;
  disabled: boolean;
  onOpen: () => void;
}) {
  return (
    <li>
      <button
        type="button"
        className={styles.row}
        disabled={!project.present || disabled}
        aria-busy={opening || undefined}
        onClick={onOpen}
      >
        <span className={styles.rowIcon}>
          <Icon name="box" size={20} />
        </span>
        <span className={styles.rowWords}>
          <span className={styles.rowName}>
            {project.name}
            {last && project.present && <span className={styles.rowLast}>Opened last</span>}
          </span>
          <span className={styles.rowPlace}>
            <Mono>{project.place}</Mono>
          </span>
        </span>
        <span className={styles.rowWay}>
          {opening ? (
            <State state="working">Opening…</State>
          ) : project.present ? (
            <>
              <span>
                {project.way?.name ?? "unknown way to build"}
                {project.engine_wanted && (
                  <>
                    {" "}
                    <Mono>{project.engine_wanted}</Mono>
                  </>
                )}
              </span>
              {project.engine_mismatch && <State state="waiting">{project.engine_mismatch}</State>}
            </>
          ) : (
            <State state="not_yet">The folder is gone</State>
          )}
        </span>
      </button>
      {!project.present && (
        <p className={styles.rowNote}>
          It was moved or deleted. If it was moved, open it from its new place: Open a project folder…
        </p>
      )}
      {project.present && project.engine_mismatch && (
        <p className={styles.rowNote}>Open it to see on its Engine page what that means for it.</p>
      )}
    </li>
  );
}

export function Home() {
  const studio = useStudio();
  const [creating, setCreating] = useState(false);
  const [openingKey, setOpeningKey] = useState<string | null>(null);
  const failure = studio.openAnswer;
  const ways = studio.studio?.ways ?? [];
  const missing = ways.filter(({ engine }) => engine.status !== "ok");
  const ready = studio.studio !== null && missing.length === 0;
  const known = studio.known;
  const firstPresent = known?.find((project) => project.present)?.key;

  const open = (key: string) => {
    setOpeningKey(key);
    void studio.open(key).finally(() => setOpeningKey(null));
  };

  return (
    <div className={styles.home}>
      <div className={styles.page}>
        <header className={styles.masthead}>
          <Mark />
          <div>
            <h1 className={styles.name}>{studio.studio?.name ?? "GameStudio16x"}</h1>
            <div className={styles.credit}>
              by 16X Brains{studio.studio && <> · version <Mono>{studio.studio.version}</Mono></>}
            </div>
          </div>
          <AboutButton className={styles.about} />
        </header>
        <p className={styles.lead}>See your game run. Steer your agent. Review what changed.</p>

        {missing.map(({ way, engine }) => (
          <Setup key={way.id} way={way} engine={engine} onChoose={() => void studio.chooseEngine(way.id)} />
        ))}

        <div className={styles.columns}>
          <section className={styles.projects} aria-labelledby="home-projects">
            <div className={styles.sectionHead}>
              <h2 id="home-projects">Your projects</h2>
              {!creating && (
                <div className={styles.actions}>
                  <Button
                    rank={ready && known?.length === 0 ? "primary" : "secondary"}
                    onClick={() => void studio.openFolder()}
                    disabled={studio.opening}
                  >
                    Open a project folder…
                  </Button>
                  <Button onClick={() => setCreating(true)} disabled={studio.opening}>
                    New project…
                  </Button>
                </div>
              )}
            </div>

            {creating && <NewProject onDone={() => setCreating(false)} />}

            {failure && failure.status !== "ok" && (
              <div className={styles.failure} role="alert">
                <State state="failed">The project was not opened</State>
                <span>{failure.status === "failed" ? failure.error.message : failure.reason}</span>
                {failure.status === "failed" && failure.error.hint && <span className={styles.quiet}>{failure.error.hint}</span>}
              </div>
            )}

            {known === null ? (
              <p className={styles.none}>
                <State state="working">Looking for the projects you opened before…</State>
              </p>
            ) : known.length === 0 ? (
              <div className={styles.none}>
                <p>No project yet.</p>
                <p className={styles.quiet}>
                  A project is a folder that holds a game's files. Open one you have, or start a new one from the engine's
                  starter game.
                </p>
              </div>
            ) : (
              <ul className={styles.list} aria-label="Projects opened before">
                {known.map((project) => (
                  <Row
                    key={project.key}
                    project={project}
                    last={project.key === firstPresent}
                    opening={openingKey === project.key}
                    disabled={studio.opening}
                    onOpen={() => open(project.key)}
                  />
                ))}
              </ul>
            )}
          </section>

          <aside className={styles.side}>
            <section aria-labelledby="home-jobs">
              <h2 id="home-jobs" className={styles.sideTitle}>
                What you can do here
              </h2>
              <ul className={styles.jobs}>
                {JOBS.map((job) => (
                  <li key={job.area}>
                    <Icon name={job.icon} />
                    <span>
                      <strong>{job.area}</strong> {job.words}
                    </span>
                  </li>
                ))}
              </ul>
            </section>

            {ways.some(({ engine }) => engine.status === "ok") && (
              <section aria-labelledby="home-engines">
                <h2 id="home-engines" className={styles.sideTitle}>
                  Engine
                </h2>
                {ways
                  .filter(({ engine }) => engine.status === "ok")
                  .map(({ way, engine }) => (
                    <div className={styles.engineRow} key={way.id}>
                      <span className={styles.engineWords}>
                        <span>
                          <State state="passed">Ready</State> {way.name}
                          {engine.status === "ok" && (
                            <>
                              {" "}
                              <Mono>{engine.value.version}</Mono>
                            </>
                          )}
                        </span>
                        {engine.status === "ok" && <span className={styles.quiet}>{engine.value.source}</span>}
                      </span>
                      <Button quiet onClick={() => void studio.chooseEngine(way.id)}>
                        Change…
                      </Button>
                    </div>
                  ))}
              </section>
            )}
          </aside>
        </div>
      </div>
    </div>
  );
}
