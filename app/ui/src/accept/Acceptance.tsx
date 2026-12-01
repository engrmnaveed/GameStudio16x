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
//
// The run of 0.2 starts when the run cues it ("agent"), after 0.1's steps or
// alone. The walk then uses the Agent and Changes screens by their own
// controls, as a person would, with the made-up agent the run gave the app:
//   agent-started   the Agent screen started the agent
//   agent-asks      a request asks permission: the card as shown, before Allow is clicked
//   agent-done      a request ended: what the conversation and the bridge's calls show
//   changes-shown   Changes shows the request's group, with the playtests before and after
//   rejected        the group was rejected, through the screen's question
//   accepted        the group was accepted
//   limit-recorded  a request had the agent record a limit through the bridge (F4's join)
//   engine-limit    the Engine screen shows the limit, and who recorded it
//   offer-shown     the request the studio prepared for its small project, before it is sent
//   report-drafted  Write the report gave a report: who wrote which part, its fingerprint and text
//   reports-walked  the Engine screen's reports waiting, after the same limit was recorded twice
//   agent-walked    the walk of 0.2 is over
//   agent-failed    a step could not be done: why, and what the screen showed

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef } from "react";

import type { ImageRef, Playtests } from "../backend";
import type { AreaId } from "../shell/areas";
import { useStudio } from "../state/studio";

interface Run {
  key: string;
  /** The run gave an agent's program: it can walk 0.2. */
  agent: boolean;
}

function note(step: string, more: Record<string, unknown> = {}): Promise<void> {
  return invoke("acceptance_note", { note: { step, ...more } });
}

// The walk's waits sleep on the shell's side: the page's own timers can be slowed or stopped while
// the window cannot be seen (a locked screen), which stalled the run.
const pause = (ms: number) => invoke<void>("acceptance_pause", { ms });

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

/** An enabled button in `within` whose words are `words`, or match them. */
function button(words: string | RegExp, within: ParentNode = document): HTMLButtonElement | null {
  return (
    [...within.querySelectorAll<HTMLButtonElement>("button")].find((candidate) => {
      const text = candidate.textContent?.trim() ?? "";
      return !candidate.disabled && (typeof words === "string" ? text === words : words.test(text));
    }) ?? null
  );
}

/** Wait for `find` to find something, at most `limit`. */
async function until<T>(find: () => T | null | undefined | false, limit = 30000): Promise<T | null> {
  const start = Date.now();
  while (Date.now() - start < limit) {
    const found = find();
    if (found) return found;
    await pause(100);
  }
  return null;
}

/** Write into a box as keys do: the screens hear the same input event. */
function type(box: HTMLTextAreaElement, text: string) {
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(box, text);
  box.dispatchEvent(new Event("input", { bubbles: true }));
}

/** The two requests of 0.2's walk: the first is rejected, the second accepted. */
const REQUESTS = [
  { file: "scenes/valley.toml", then: "reject" },
  { file: "prefabs/house.toml", then: "accept" },
] as const;

/** The group of Changes made during the request of these words, once the request has ended. */
function groupOf(words: string): HTMLElement | null {
  return (
    [...document.querySelectorAll<HTMLElement>("main article[aria-label]")].find(
      (group) => group.getAttribute("aria-label")?.includes(words) && / ended/.test(group.innerText),
    ) ?? null
  );
}

/** How many requests the conversation shows. */
function requests(): number {
  return document.querySelectorAll('main article[aria-label^="Request "]').length;
}

function requestArticle(n: number): HTMLElement | null {
  return document.querySelector<HTMLElement>(`main article[aria-label="Request ${n}"]`);
}

/** Write `words` in the Agent screen's box and send them. The request's number, or why not. */
async function ask(studio: () => ReturnType<typeof useStudio>, words: string): Promise<number | string> {
  studio().go("agent");
  const box = await until(() => document.querySelector<HTMLTextAreaElement>("#agent-request"), 10000);
  if (!box) return "The Agent screen has no box for a request.";
  await settled(800);
  const n = requests() + 1;
  type(box, words);
  const send = await until(() => button("Send to Claude Code"), 15000);
  if (!send) return `Request ${n} could not be sent.`;
  send.click();
  return (await until(() => requestArticle(n), 10000)) ? n : `Request ${n} did not appear.`;
}

/** Allow what request `n` asks, when it asks, and wait for it to end. Why not, or null. */
async function finish(n: number, allows: boolean): Promise<string | null> {
  if (allows) {
    const card = await until(() => requestArticle(n)?.querySelector<HTMLElement>("[data-waiting]"), 30000);
    if (!card) return `Request ${n} asked no permission.`;
    await note("agent-asks", { request: n, card: card.innerText });
    const allow = button("Allow", card);
    if (!allow) return `The card of request ${n} has no Allow.`;
    allow.click();
  }
  const ended = await until(() => /finished this request|did not finish|You stopped/.test(requestArticle(n)?.innerText ?? ""), 30000);
  if (!ended) return `Request ${n} did not end.`;
  await settled(800);
  await note("agent-done", { request: n, request_text: requestArticle(n)?.innerText ?? "" });
  return null;
}

/** The Engine screen opened afresh (it reads its page when it opens), with the row of limit `id`. */
async function engineRow(studio: () => ReturnType<typeof useStudio>, id: string, wanted: RegExp): Promise<HTMLElement | null> {
  const row = () => document.querySelector<HTMLElement>(`main li[aria-label="Workaround ${id}"]`);
  const start = Date.now();
  while (Date.now() - start < 30000) {
    studio().go("problems");
    await pause(150);
    studio().go("engine");
    if (await until(() => wanted.test(row()?.innerText ?? ""), 3000)) {
      await settled(800);
      return row();
    }
  }
  return null;
}

/** F4's first join, twice for the same limit: recorded by the agent, its small project made on the
 *  studio's prepared request, the report written. Nothing is sent. Why not, or null. */
async function walkReports(studio: () => ReturnType<typeof useStudio>): Promise<string | null> {
  for (const round of [1, 2]) {
    const id = `l-000${round}`;
    const asked = await ask(studio, "The scenes need a mood for the music. play:report-limit");
    if (typeof asked === "string") return asked;
    const unfinished = await finish(asked, false);
    if (unfinished) return unfinished;
    await note("limit-recorded", { request: asked, id, request_text: requestArticle(asked)?.innerText ?? "" });

    let row = await engineRow(studio, id, /Recorded by/);
    if (!row) return `The Engine screen shows no limit ${id}.`;
    await note("engine-limit", { id, row: row.innerText });
    const offer = row.querySelector<HTMLElement>('[aria-label="A request for your agent"]');
    const send = offer ? button("Send to Claude Code", offer) : null;
    if (!offer || !send) return `The row of ${id} offers no request to send to the agent.`;
    await note("offer-shown", { id, offer: offer.innerText });
    // It is the next request after the one that recorded the limit.
    const n = asked + 1;
    send.click();
    studio().go("agent");
    if (!(await until(() => requestArticle(n), 15000))) {
      return `The request for ${id}'s small project did not reach the conversation as request ${n}.`;
    }
    const unmade = await finish(n, true);
    if (unmade) return unmade;

    row = await engineRow(studio, id, /Write the report/);
    const write = row ? button("Write the report", row) : null;
    if (!write) return `The row of ${id} offers no Write the report once its small project is made.`;
    write.click();
    const text = await until(() => document.querySelector<HTMLElement>(`main [aria-label="The report's exact text"]`), 30000);
    if (!text) return `Write the report gave no report for ${id}.`;
    await settled(800);
    await note("report-drafted", {
      id,
      who: document.querySelector<HTMLElement>('main [aria-label="Who wrote it"]')?.innerText ?? "",
      text: text.innerText,
    });
    const later = button("Decide later");
    if (!later) return "The report offers no Decide later.";
    later.click();
  }
  studio().go("problems");
  await pause(150);
  studio().go("engine");
  const waiting = await until(() => document.querySelector<HTMLElement>('main [aria-label="Reports waiting for you"]'), 10000);
  await settled(800);
  await note("reports-walked", { waiting: waiting?.innerText ?? "", count: waiting?.querySelectorAll("li").length ?? 0 });
  return null;
}

/** 0.2: start the agent, ask it twice, allow what it asks, reject the first change and accept the second. */
async function walkAgent(studio: () => ReturnType<typeof useStudio>) {
  const failed = (why: string) => note("agent-failed", { why, screen: shownText() });
  studio().go("agent");
  const start = await until(() => button("Start Claude Code"), 20000);
  if (!start) return failed("The Agent screen offered no Start Claude Code.");
  start.click();
  if (!(await until(() => document.querySelector('[role="log"]'), 20000))) {
    return failed("Starting Claude Code gave no conversation.");
  }
  await note("agent-started", { screen: await settled() });

  for (const [index, { file, then }] of REQUESTS.entries()) {
    const n = index + 1;
    studio().go("agent");
    const box = await until(() => document.querySelector<HTMLTextAreaElement>("#agent-request"), 10000);
    if (!box) return failed("The Agent screen has no box for a request.");
    const words = `Add a note to ${file}. play:studio-edit file=${file}`;
    type(box, words);
    const send = await until(() => button("Send to Claude Code"), 15000);
    if (!send) return failed(`Request ${n} could not be sent: ${shownText()}`);
    send.click();

    const card = await until(() => document.querySelector<HTMLElement>("main [data-waiting]"), 30000);
    if (!card) return failed(`Request ${n} asked no permission.`);
    await note("agent-asks", { request: n, card: card.innerText });
    const allow = button("Allow", card);
    if (!allow) return failed(`The card of request ${n} has no Allow.`);
    allow.click();

    const article = () => document.querySelector<HTMLElement>(`main article[aria-label="Request ${n}"]`);
    const ended = await until(() => /finished this request|did not finish|You stopped/.test(article()?.innerText ?? ""), 30000);
    if (!ended) return failed(`Request ${n} did not end.`);
    await settled(1500);
    await note("agent-done", {
      request: n,
      words,
      file,
      request_text: article()?.innerText ?? "",
      bridge: document.querySelector('[aria-label="Through the bridge"]')?.textContent ?? "",
    });

    // Changes, asked again until the request's group is there and ended.
    studio().go("changes");
    let group: HTMLElement | null = null;
    const looking = Date.now();
    while (!group && Date.now() - looking < 30000) {
      await studio().refreshChanges();
      await pause(300);
      group = groupOf(words);
    }
    if (!group) return failed(`Changes shows no group for request ${n}.`);
    await settled(1500);
    group = groupOf(words) ?? group;
    await note("changes-shown", { request: n, words, group: group.innerText, screen: shownText() });

    if (then === "reject") {
      const reject = button(/^Reject (this file|these .*)…$/, group);
      if (!reject) return failed(`The group of request ${n} has no Reject.`);
      reject.click();
      const dialog = await until(() => document.querySelector<HTMLElement>('[role="dialog"]'), 10000);
      const confirm = dialog ? button(/^Put (it|them) back$/, dialog) : null;
      if (!dialog || !confirm) return failed("Reject asked nothing, or offered no way to put the files back.");
      const asked = dialog.innerText;
      confirm.click();
      const gone = await until(() => !groupOf(words) && !document.querySelector('[role="dialog"]'), 20000);
      if (!gone) return failed(`The group of request ${n} is still there after Reject.`);
      await note("rejected", { request: n, file, dialog: asked, screen: await settled() });
    } else {
      const accept = button(/^Accept (this file|these .*)$/, group);
      if (!accept) return failed(`The group of request ${n} has no Accept.`);
      accept.click();
      const clean = await until(() => /Nothing changed since/.test(shownText()), 20000);
      if (!clean) return failed(`Changes still shows changes after accepting request ${n}.`);
      await note("accepted", { request: n, file, screen: await settled() });
    }
  }
  const reports = await walkReports(studio);
  if (reports) return failed(reports);
  await note("agent-walked");
}

function summary(playtests: Playtests) {
  return playtests.playtests.map(({ name, ok, state_hash }) => ({ name, ok, state_hash }));
}

export function Acceptance() {
  const studio = useStudio();
  const run = useRef<Run | null>(null);
  const stage = useRef<"start" | "opening" | "walking" | "watching" | "agent">("start");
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
      // 0.2 waits for its cue, after 0.1's steps or in place of them. From then on 0.1's notes
      // stop, so that they never move the window away from the screens 0.2 walks.
      if (!run.current?.agent) return;
      while ((await invoke<string | null>("acceptance_cue")) !== "agent") await pause(200);
      stage.current = "agent";
      await note("agent-cued");
      await walkAgent(() => latest.current);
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
