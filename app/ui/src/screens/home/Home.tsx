// Home: the projects on this machine, a way in to each, and the engine that will run them.

import { useState } from "react";
import type { FormEvent } from "react";

import { Button, Mono, State } from "../../parts";
import { useStudio } from "../../state/studio";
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
    <form className={styles.newProject} onSubmit={submit}>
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
        />
        <Button type="submit" disabled={!usable}>
          Choose where to create it…
        </Button>
        <Button quiet onClick={onDone}>
          Cancel
        </Button>
      </div>
      <span className={styles.engineHint}>Letters, digits, spaces, hyphens and underscores. It becomes a new folder.</span>
    </form>
  );
}

export function Home() {
  const studio = useStudio();
  const [creating, setCreating] = useState(false);
  const failure = studio.openAnswer;

  return (
    <div className={styles.home}>
      <div className={styles.column}>
        <header className={styles.title}>
          <Mark />
          <div>
            <div className={styles.name}>{studio.studio?.name ?? "GameStudio16x"}</div>
            <div className={styles.credit}>
              by 16X Brains{studio.studio && <> · version <Mono>{studio.studio.version}</Mono></>}
            </div>
          </div>
        </header>

        <p className={styles.lead}>See your game run. Steer the agent. Review what changed.</p>

        {creating ? (
          <NewProject onDone={() => setCreating(false)} />
        ) : (
          <div className={styles.actions}>
            <Button onClick={() => void studio.openFolder()} disabled={studio.opening}>
              Open a project folder…
            </Button>
            <Button onClick={() => setCreating(true)} disabled={studio.opening}>
              New project…
            </Button>
          </div>
        )}

        {failure && failure.status !== "ok" && (
          <div className={styles.failure} role="alert">
            <State state="failed">The project was not opened</State>
            <span>{failure.status === "failed" ? failure.error.message : failure.reason}</span>
            {failure.status === "failed" && failure.error.hint && <span className={styles.engineHint}>{failure.error.hint}</span>}
          </div>
        )}

        <section className={styles.panel} aria-label="Projects">
          <div className={styles.panelHead}>
            <h3>Projects opened before</h3>
          </div>
          {studio.known === null ? (
            <p className={styles.none}>Looking…</p>
          ) : studio.known.length === 0 ? (
            <p className={styles.none}>None yet. Open a project folder, or start a new project.</p>
          ) : (
            <ul className={styles.list}>
              {studio.known.map((project) => (
                <li key={project.key}>
                  <button
                    type="button"
                    className={styles.row}
                    disabled={!project.present || studio.opening}
                    onClick={() => void studio.open(project.key)}
                  >
                    <span className={styles.rowName}>{project.name}</span>
                    <span className={styles.rowPlace}>
                      <Mono>{project.place}</Mono>
                    </span>
                    <span className={styles.rowWay}>
                      {project.present ? (
                        <>
                          {project.way?.name ?? "unknown way to build"}
                          {project.engine_wanted && (
                            <>
                              {" "}
                              <Mono>{project.engine_wanted}</Mono>
                            </>
                          )}
                          {project.engine_mismatch && (
                            <>
                              {" "}
                              <State state="waiting">{project.engine_mismatch}</State>
                            </>
                          )}
                        </>
                      ) : (
                        <State state="not_yet">The folder is gone</State>
                      )}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className={styles.panel} aria-label="Engines">
          <div className={styles.panelHead}>
            <h3>Ways to build, and their engines</h3>
          </div>
          {(studio.studio?.ways ?? []).map(({ way, engine }) => (
            <div className={styles.engineRow} key={way.id}>
              <div className={styles.engineWords}>
                <div>
                  <strong>{way.name}</strong>{" "}
                  {engine.status === "ok" ? (
                    <>
                      <Mono>{engine.value.version}</Mono> · {engine.value.source}
                    </>
                  ) : (
                    <State state="waiting">No engine is set up</State>
                  )}
                </div>
                {engine.status !== "ok" && (
                  <div className={styles.engineHint}>
                    {engine.status === "failed" ? engine.error.message : engine.reason}
                    {engine.status === "failed" && engine.error.hint ? ` ${engine.error.hint}` : ""}
                  </div>
                )}
              </div>
              <Button onClick={() => void studio.chooseEngine(way.id)}>
                {engine.status === "ok" ? "Change…" : "Choose the engine's program…"}
              </Button>
            </div>
          ))}
        </section>
      </div>
    </div>
  );
}
