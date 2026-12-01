// The acceptance run, seen from the screens.
//
// `cargo xtask accept` starts the built app with a project to open and a file
// to write. This part then drives the window the way a person would and sends
// the shell a note for each thing the screens showed: the text a person could
// read, and whether the pictures and the game were there. The checks are made
// outside the app, from the notes. Nothing here runs in an ordinary start.
//
// The steps:
//   window     the first render of the window
//   opened     the project is open: every area visited, and what each showed
//   watching   the Problems screen is in view and changes are written down from now on
//   problems   the problems changed (the Problems screen is in view)
//   playtests  a run of the playtests on the files as they are has ended

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef } from "react";

import type { ImageRef, Playtests } from "../backend";
import type { AreaId } from "../shell/areas";
import { useStudio } from "../state/studio";

interface Run {
  key: string;
}

function note(step: string, more: Record<string, unknown> = {}): Promise<void> {
  return invoke("acceptance_note", { note: { step, ...more } });
}

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** What a person could read in the area in view. */
function shownText(): string {
  return document.querySelector("main")?.innerText ?? "";
}

/** Wait until the area in view says the same thing twice in a row, or a limit passes. */
async function settled(limit = 5000): Promise<string> {
  const start = Date.now();
  let before = "";
  let same = 0;
  while (Date.now() - start < limit) {
    await pause(60);
    const text = shownText();
    same = text !== "" && text === before ? same + 1 : 0;
    if (same >= 3) return text;
    before = text;
  }
  return shownText();
}

/** The pictures of the area in view that have arrived. */
function picturesShown(): number {
  return [...document.querySelectorAll<HTMLImageElement>("main img")].filter(
    (picture) => picture.complete && picture.naturalWidth > 0,
  ).length;
}

// Every frame that has finished loading, and every address the page's policy refused, seen from
// the start of the run. A frame can load before the walk comes to look for it, so its load is
// listened for on the whole document, from the first moment, and not on the frame once found.
const framesLoaded = new WeakSet<HTMLIFrameElement>();
const refused: string[] = [];
function listen() {
  document.addEventListener(
    "load",
    (event) => {
      if (event.target instanceof HTMLIFrameElement) framesLoaded.add(event.target);
    },
    true,
  );
  document.addEventListener("securitypolicyviolation", (event) => {
    const on = event.target instanceof Element ? ` on <${event.target.tagName.toLowerCase()}>` : "";
    refused.push(`${event.effectiveDirective} ${event.blockedURI}${on}`);
  });
}

/** Wait for the game's frame in Live view to load, and say where it points. */
async function liveShown(
  limit = 10000,
): Promise<{ address: string | null; loaded: boolean; refused: string[] }> {
  const start = Date.now();
  let frame: HTMLIFrameElement | null = null;
  while (Date.now() - start < limit) {
    frame = document.querySelector<HTMLIFrameElement>("main iframe");
    if (frame && framesLoaded.has(frame)) break;
    await pause(60);
  }
  return { address: frame?.src ?? null, loaded: frame !== null && framesLoaded.has(frame), refused };
}

function summary(playtests: Playtests) {
  return playtests.playtests.map(({ name, ok, state_hash }) => ({ name, ok, state_hash }));
}

export function Acceptance() {
  const studio = useStudio();
  const run = useRef<Run | null>(null);
  const stage = useRef<"start" | "opening" | "walking" | "watching">("start");
  const latest = useRef(studio);
  latest.current = studio;

  // The window is up: say so, and open the project.
  useEffect(() => {
    void (async () => {
      const found = await invoke<Run | null>("acceptance");
      if (!found) return;
      run.current = found;
      listen();
      await note("window");
      stage.current = "opening";
      await latest.current.open(found.key);
      if (!latest.current.project && latest.current.openAnswer) {
        await note("failed", { answer: latest.current.openAnswer });
      }
    })();
  }, []);

  const { project, problems, playtests, playtestsRunning, playtestsStale } = studio;
  const fresh = playtests !== null && !playtestsRunning && !playtestsStale;

  // The project is open and its first answers are in: visit every area and write down what it showed.
  useEffect(() => {
    if (stage.current !== "opening" || !project || !problems || !fresh) return;
    stage.current = "walking";
    void (async () => {
      const screens: Record<string, unknown> = {};
      const visit = async (area: AreaId) => {
        latest.current.go(area);
        return settled();
      };
      screens.problems = await visit("problems");
      screens.playtests = await visit("playtests");
      screens.world = await visit("world");
      screens.world_pictures = picturesShown();
      latest.current.go("live");
      const live = await liveShown();
      screens.live = await settled(1500);
      const status = document.querySelector('[role="status"]')?.textContent ?? "";
      await note("opened", {
        project: project.name,
        engine: project.engine.status === "ok" ? project.engine.value.version : null,
        problems: problems.status === "ok" ? { errors: problems.value.errors, warnings: problems.value.warnings } : problems,
        playtests: playtests?.status === "ok" ? summary(playtests.value) : playtests,
        live,
        status,
        screens,
      });
      // From here on the Problems screen is in view, so a change shows there. The run changes
      // the project's files only after this note, so that no change lands before it is watched.
      latest.current.go("problems");
      await settled(1500);
      stage.current = "watching";
      await note("watching");
    })();
  }, [project, problems, fresh, playtests]);

  // The problems changed: write down what the Problems screen shows now.
  useEffect(() => {
    if (stage.current !== "watching" || !problems) return;
    const value = problems.status === "ok" ? problems.value : null;
    void note("problems", {
      errors: value?.errors ?? null,
      warnings: value?.warnings ?? null,
      hints: value?.diagnostics.map((diagnostic) => diagnostic.hint) ?? [],
      status: problems.status,
      screen: shownText(),
    });
  }, [problems]);

  // A run of the playtests on the files as they are has ended: show the first failure, and its pictures.
  // Looking at a failure takes seconds, and the next result can arrive meanwhile. So results are
  // written down one at a time, in the order they arrived, each with the moment it arrived: a note
  // about an earlier result never comes after a note about a later one, or is taken for it.
  const queue = useRef<Promise<void>>(Promise.resolve());
  useEffect(() => {
    if (stage.current !== "watching" || !fresh || playtests?.status !== "ok") return;
    const result = playtests.value;
    const arrived = Date.now();
    queue.current = queue.current.then(async () => {
      const failed = result.playtests.find((playtest) => !playtest.ok);
      let screen = "";
      let shown = 0;
      const had: Record<string, boolean>[] = [];
      if (failed) {
        const has = async (ref: ImageRef | null) => {
          if (!ref) return false;
          const loaded = await latest.current.backend.image(ref);
          loaded?.release();
          return loaded !== null;
        };
        for (const picture of failed.pictures) {
          had.push({
            differs: picture.status === "mismatch",
            reference: await has(picture.reference),
            now: await has(picture.actual),
            difference: await has(picture.difference),
          });
        }
        latest.current.go("playtests", { name: failed.name });
        await settled();
        const start = Date.now();
        while (picturesShown() < 3 && Date.now() - start < 5000) await pause(60);
        screen = shownText();
        shown = picturesShown();
        latest.current.go("problems");
      }
      await note("playtests", {
        arrived_ms: arrived,
        passed: result.passed,
        failed: result.failed,
        playtests: summary(result),
        first_failed: failed?.name ?? null,
        pictures: had,
        pictures_shown: shown,
        screen,
      });
    });
  }, [fresh, playtests]);

  return null;
}
