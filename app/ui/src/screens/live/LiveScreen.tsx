// Live view: the game running, now.
//
// The core starts the game and gives a local address; the screen shows the page
// there in a frame. That page is the game's own player, with its own controls
// (pause, step, restart, the camera). The studio adds none of its own and builds
// no address itself. It only says what to play, and asks again when told to.

import { useCallback, useEffect, useRef, useState } from "react";

import type { Answer, LiveRequest, LiveView } from "../../backend";
import { AnswerView, Button, State } from "../../parts";
import { Screen } from "../../shell/Shell";
import { useStudio } from "../../state/studio";
import styles from "./live.module.css";

// What the frame may do. Each word is there for a reason, and nothing else is.
//
// allow-scripts      the player is a program in the page; without it nothing runs.
// allow-same-origin  the page keeps its own origin, so it can ask its own server
//                    for the game's files. Without it those requests are refused.
//                    It cannot reach the studio's window: the game is served from
//                    a local address of its own, which is another origin.
//
// Not given: forms, new windows, dialogs, downloads, pointer lock, or moving the
// studio's window to another address.
const SANDBOX = "allow-scripts allow-same-origin";

// Features passed on to the page: none. The player uses no camera, microphone,
// clipboard, gamepad or full screen. Keys and the pointer need no permission:
// they reach the game once it is clicked or reached with Tab.
const ALLOW = "";

export function LiveScreen() {
  const studio = useStudio();
  const { backend, project, playtests, lastChange, go } = studio;
  const target = studio.targets.live?.ask;
  const playtest = target?.playtest ?? null;
  const pauseAt = target?.pause_at ?? null;

  // Raised to ask for the address again and load it afresh.
  const [load, setLoad] = useState(0);
  const restart = useCallback(() => setLoad((n) => n + 1), []);
  const request = JSON.stringify([playtest, pauseAt, load]);
  const [got, setGot] = useState<{ request: string; answer: Answer<LiveView> } | null>(null);
  const answer = got?.request === request ? got.answer : null;
  // The page of the game has loaded for this request: until then the screen says it is starting.
  const [shown, setShown] = useState<string | null>(null);

  useEffect(() => {
    let gone = false;
    const keep = (next: Answer<LiveView>) => {
      if (!gone) setGot({ request, answer: next });
    };
    backend.live({ playtest, pause_at: pauseAt }).then(keep, (error: unknown) =>
      keep({ status: "failed", error: { kind: "io", message: String(error), hint: null } }),
    );
    return () => {
      gone = true;
    };
  }, [backend, playtest, pauseAt, request]);

  // A running game reloads itself when its files change. A game that could not
  // be shown is asked for again, because the reason may be gone.
  const seen = useRef(lastChange);
  useEffect(() => {
    if (lastChange === seen.current) return;
    seen.current = lastChange;
    if (answer && answer.status !== "ok") restart();
  }, [lastChange, answer, restart]);

  // Kept as the studio's target, so that coming back plays the same thing.
  const play = (ask: LiveRequest) => go("live", { ask });

  const known = playtests?.status === "ok" ? playtests.value.playtests : [];
  const unlisted = playtest !== null && !known.some((candidate) => candidate.path === playtest);

  return (
    <Screen
      title="Live view"
      summary={answer?.status === "ok" ? "Click the game to give it the keyboard." : undefined}
      tools={
        <>
          <select
            className={styles.select}
            aria-label="What to play"
            value={playtest ?? ""}
            onChange={(event) => play({ playtest: event.target.value || null, pause_at: null })}
          >
            <option value="">Play live</option>
            {known.map((candidate) => (
              <option key={candidate.path} value={candidate.path}>
                Replay: {candidate.name}
              </option>
            ))}
            {unlisted && <option value={playtest}>Replay: {playtest}</option>}
            {playtests?.status !== "ok" && (
              <option disabled>{playtests === null ? "Playtests are not known yet" : "No list of playtests"}</option>
            )}
          </select>
          <Button onClick={restart}>Restart</Button>
        </>
      }
    >
      {answer?.status === "ok" ? (
        <div className={styles.stage} aria-busy={shown !== request || undefined}>
          <iframe
            // A new frame for each answer, so that the page is loaded from the start.
            key={request}
            className={styles.game}
            src={answer.value.url}
            title={`The game: ${project?.name ?? ""}`}
            sandbox={SANDBOX}
            allow={ALLOW}
            referrerPolicy="no-referrer"
            onLoad={() => setShown(request)}
          />
          {shown !== request && (
            <div className={styles.starting}>
              <State state="working">{playtest ? "Starting the replay…" : "Starting the game…"}</State>
            </div>
          )}
        </div>
      ) : (
        <div>
          <AnswerView answer={answer} waiting="Starting the game…">
            {() => null}
          </AnswerView>
          {answer && (
            <Button className={styles.retry} onClick={restart}>
              Try again
            </Button>
          )}
        </div>
      )}
    </Screen>
  );
}
