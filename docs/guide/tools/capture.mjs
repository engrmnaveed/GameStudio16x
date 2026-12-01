// The guide's pictures and clips, taken by driving the real screens in a
// headless browser. Nothing here is drawn or retouched by hand.
//
//   cargo xtask guide pictures            takes what is older than what it is made from
//   cargo xtask guide pictures --all      takes everything
//   cargo xtask guide pictures NAME...    takes these (the names are in items.mjs)
//
// A take replaces a stored file only when it looks different (compare.mjs), so a
// run that changes nothing a person would see changes no picture in the history.
//
// The screens run on the answers recorded from a real engine (fixtures/ipc/),
// in the situations clean, mistake, repaint and review. Live view plays a copy of
// River Town served by the engine named by GS16X_RWGPU. Needs Node, ffmpeg,
// the engine, and Chromium for Playwright. See README.md in this folder.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

import { chromium } from "playwright-core";

import { replaceIfSeen } from "./compare.mjs";
import { filesOf, ITEMS } from "./items.mjs";
import { BAR, Clip, shrinkPng } from "./lib/clip.mjs";
import { buildScreens, engineProgram, ROOT, serveFolder, startGame } from "./lib/screens.mjs";
import { record, recorded, standing, tooLarge } from "./manifest.mjs";

/** The window of a picture and of a clip: the size the app opens at. */
const WINDOW = { width: 1280, height: 800 };

/**
 * The day the recorded answers were made, at noon UTC, and the zone their times are read in. The screens'
 * page sees this clock, so that a picture taken on any day, anywhere, shows what one taken on that day
 * does ("Asked at 03:04", not "1 Dec, 03:04"). The screens' tests use the same (app/ui/src/test/setup.ts).
 */
const RECORDED_DAY = Date.UTC(2026, 11, 1, 12, 0);
const ZONE = "UTC";

/** Fix the date in the screens' page. The game's own page, in a frame, keeps its clock: its play runs on it. */
function recordedClock(day) {
  if (window.top !== window) return;
  const Real = Date;
  class Recorded extends Real {
    constructor(...args) {
      if (args.length === 0) super(day);
      else super(...args);
    }
    static now() {
      return day;
    }
  }
  window.Date = Recorded;
}

/**
 * How the browser is started so that it draws the same screen the same way twice. Redrawing only
 * part of a window, which it does by default, left a pixel at a rounded corner a level off now and then.
 */
const STEADY = ["--disable-partial-raster"];

/** The screens by the titles they show, to check what a take really holds. */
const TITLED = {
  "Live view": "live",
  Problems: "problems",
  Playtests: "playtests",
  World: "world",
  Changes: "changes",
  Agent: "agent",
  Engine: "engine",
  "A report to the engine": "engine",
};

/** The screen in the window now. */
async function shownScreen(page) {
  const title = await page.evaluate(() =>
    document.querySelector("main") ? (document.querySelector("main > section")?.getAttribute("aria-label") ?? "") : null,
  );
  if (title === null) return "home";
  if (!TITLED[title]) throw new Error(`capture.mjs knows no screen titled "${title}": name it in TITLED.`);
  return TITLED[title];
}

/** The playtest the World and Live view pictures show, and the frame it ends at. */
const HAMLET = { path: "tests/hamlet.toml", frames: 71 };

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** The taps a playtest of River Town records, in order, in the game's own picture. */
function tapsOf(playtest) {
  const text = fs.readFileSync(path.join(ROOT, "fixtures/projects/river_town", playtest), "utf8");
  const taps = [...text.matchAll(/\[\[input\]\]\s+frame\s*=\s*(\d+)\s+tap\s*=\s*\[\s*(\d+)\s*,\s*(\d+)\s*\]/g)].map(
    (found) => ({ frame: Number(found[1]), x: Number(found[2]), y: Number(found[3]) }),
  );
  if (taps.length === 0) throw new Error(`${playtest} records no tap to show.`);
  return taps;
}

/** Wait until nothing on screen says it is still being fetched, and every picture has arrived. */
async function settle(page) {
  await pause(120);
  await page.waitForFunction(
    () => {
      const words = document.querySelector("#root")?.innerText ?? "";
      if (/Loading the picture|Asking…|Asking for|Running…|running again|Running the playtests|Checking the project|Looking…|Looking for|Opening…|Starting the|Reading the file|Asking the engine/.test(words)) {
        return false;
      }
      return [...document.images].every((image) => image.complete && image.naturalWidth > 0);
    },
    null,
    { timeout: 15_000 },
  );
  await page.evaluate(() => document.fonts.ready.then(() => true));
  await pause(300);
}

/** The ways a producer moves about, as the pictures and clips use them. */
function producer(page, site) {
  const rail = page.getByRole("navigation", { name: "Areas" });
  return {
    /** Home. `query` picks recorded situations, such as the agent's (`?agent=waiting`). */
    async home(query = "") {
      await page.goto(`${site}${query}`);
      await page.waitForFunction(() => window.gsFixture);
      // A replay of hamlet is stopped at a set frame, so that a take is steady: at its last frame, or
      // where a clip that steps through it asks (`window.gsStopAt`).
      await page.evaluate((hamlet) => {
        const live = window.gsFixture.live;
        window.gsFixture.live = (ask) =>
          live(ask.playtest === hamlet.path ? { ...ask, pause_at: window.gsStopAt ?? hamlet.frames } : ask);
      }, HAMLET);
      await page.getByRole("button", { name: /river-town/ }).waitFor();
      await settle(page);
    },
    /** Open River Town. Live view comes first. */
    async open(query = "") {
      await this.home(query);
      await page.getByRole("button", { name: /river-town/ }).click();
      await rail.waitFor();
      await settle(page);
    },
    areaButton: (name) => rail.getByRole("button", { name: new RegExp(`^${name}`) }),
    async area(name) {
      await this.areaButton(name).click();
      await settle(page);
    },
    /** A file of the project changes: the recorded answers of that situation arrive. */
    async change(situation) {
      await page.evaluate((next) => window.gsFixture.change(next), situation);
      await settle(page);
    },
    playtest: (name) => page.getByRole("list", { name: "All playtests" }).getByRole("button", { name: new RegExp(`^${name}`) }),
    /** The point of World's picture at (x, y) of the game's own 960 x 540 frame. */
    async onPicture(x, y) {
      const box = await page.getByTestId("stage").boundingBox();
      return { x: box.x + (x / 960) * box.width, y: box.y + (y / 540) * box.height };
    },
    /** The same for the running game in Live view. */
    async onGame(x, y) {
      const box = await page.frameLocator("iframe").locator("#screen").boundingBox();
      return { x: box.x + (x / 960) * box.width, y: box.y + (y / 540) * box.height };
    },
    /** Wait for the player to draw. With `frame`, for it to stop there. */
    async playing(frame) {
      const player = page.frameLocator("iframe");
      await player.locator("#renderer").filter({ hasText: /renderer/ }).waitFor();
      const shown = frame === undefined ? /^[1-9]\d*$/ : new RegExp(`^${frame}$`);
      await player.locator("#frame").filter({ hasText: shown }).waitFor({ timeout: 30_000 });
      await pause(700);
    },
    async centre(locator) {
      const box = await locator.boundingBox();
      return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    },
  };
}

/** Each picture: its name, its theme, and the steps to what it shows. */
const PICTURES = [
  { name: "home", theme: "dark", steps: (p) => p.home() },
  { name: "home-light", theme: "light", steps: (p) => p.home() },
  {
    name: "live",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.area("Playtests");
      await p.playtest("hamlet").click();
      await page.getByRole("button", { name: "Watch in Live view" }).click();
      await p.playing(HAMLET.frames);
    },
  },
  {
    name: "problems-clean",
    theme: "dark",
    async steps(p) {
      await p.open();
      await p.area("Problems");
    },
  },
  ...["dark", "light"].map((theme) => ({
    name: theme === "dark" ? "problems" : "problems-light",
    theme,
    async steps(p) {
      await p.open();
      await p.area("Problems");
      await p.change("mistake");
    },
  })),
  {
    name: "playtests",
    theme: "dark",
    async steps(p) {
      await p.open();
      await p.area("Playtests");
    },
  },
  {
    name: "playtests-failed",
    theme: "dark",
    async steps(p) {
      await p.open();
      await p.area("Playtests");
      await p.change("repaint");
    },
  },
  {
    name: "playtests-compare",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.area("Playtests");
      await p.change("repaint");
      await p.playtest("hamlet").click();
      await settle(page);
    },
  },
  {
    name: "world",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.area("World");
      await page.getByRole("combobox", { name: "Playtest" }).selectOption(HAMLET.path);
      await settle(page);
      const house = await p.onPicture(370, 165);
      await page.mouse.click(house.x, house.y);
      await page.getByRole("region", { name: "Properties" }).waitFor();
      await settle(page);
    },
  },
  {
    name: "world-events",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.area("World");
      await page.getByRole("combobox", { name: "Playtest" }).selectOption(HAMLET.path);
      await page.getByRole("tab", { name: /^Events/ }).click();
      await page.getByRole("button", { name: /^skipped/ }).click();
      await settle(page);
    },
  },
  {
    name: "changes",
    theme: "dark",
    async steps(p) {
      await p.open();
      await p.change("review");
      await p.area("Changes");
    },
  },
  {
    name: "agent-choose",
    theme: "dark",
    async steps(p, page) {
      await p.open("?agent=ready");
      await p.area("Agent");
      await page.getByRole("region", { name: "Choose an agent" }).waitFor();
      await settle(page);
    },
  },
  {
    name: "agent",
    theme: "dark",
    async steps(p, page) {
      // The recorded conversation with Claude Code: a request done, and one that waits for the producer.
      await p.open("?agent=waiting");
      await p.area("Agent");
      const asks = page.locator('[data-waiting]');
      await asks.waitFor();
      await asks.evaluate((element) => element.scrollIntoView({ block: "center" }));
      await settle(page);
    },
  },
  {
    name: "changes-file",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.change("review");
      await p.area("Changes");
      const file = page.getByRole("button", { name: /changed\s*prefabs\/house\.toml/ });
      await file.click();
      await page.getByRole("table", { name: "Lines as accepted and now" }).waitFor();
      await file.evaluate((element) => element.scrollIntoView({ block: "start" }));
      await settle(page);
    },
  },
  {
    name: "engine",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.area("Engine");
      await page.getByRole("region", { name: "A newer engine" }).waitFor();
      await settle(page);
    },
  },
  {
    name: "engine-workarounds",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.area("Engine");
      const reports = page.getByRole("region", { name: "Reports waiting for you" });
      await reports.evaluate((element) => element.scrollIntoView({ block: "start" }));
      await settle(page);
    },
  },
  {
    name: "engine-request",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.area("Engine");
      const limit = page.getByRole("listitem", { name: "Workaround l-0003" });
      await limit.getByText(/No agent is running in this project/).waitFor();
      await limit.evaluate((element) => element.scrollIntoView({ block: "start" }));
      await settle(page);
    },
  },
  {
    name: "engine-report",
    theme: "dark",
    async steps(p, page) {
      await p.open();
      await p.area("Engine");
      await page.getByRole("region", { name: "Reports waiting for you" }).getByRole("button", { name: "Read the report" }).click();
      await page.getByRole("region", { name: "The report's exact text" }).waitFor();
      await settle(page);
    },
  },
];

/** Each clip: its name, what it shows, the note under its window, and the job done. */
const CLIPS = [
  {
    name: "mistake-in-problems",
    title: "A mistake appears in Problems and is cleared when it is fixed.",
    note: "Recorded answers · River Town",
    async play(p, page, clip) {
      await p.open();
      await p.area("Problems");
      await clip.prepare(this.note);
      await clip.say("River Town has no problems. The studio checks again whenever a file changes.");
      await clip.hold(2400);
      await clip.say("Someone saves a wrong name, hause, in scenes/valley.toml.");
      await clip.hold(900);
      await p.change("mistake");
      await clip.hold(2600);
      await clip.say("Each problem has its file, its line and the engine's own hint.");
      await clip.click(await p.centre(page.getByRole("option").nth(1)));
      await settle(page);
      await clip.hold(3200);
      clip.markStill();
      await clip.say("The name is fixed and saved. The list empties by itself.");
      await clip.hold(900);
      await p.change("clean");
      await clip.hold(2600);
    },
  },
  {
    name: "playtest-fails",
    title: "A playtest fails, and its pictures show what changed.",
    note: "Recorded answers · River Town",
    async play(p, page, clip) {
      await p.open();
      await p.area("Playtests");
      await clip.prepare(this.note);
      await clip.say("All 7 playtests pass. Each shows its state hash.");
      await clip.hold(2400);
      await clip.say("A colour changes in prefabs/house.toml. The playtests run again: 4 fail.");
      await clip.hold(900);
      await p.change("repaint");
      await clip.hold(2600);
      await clip.say("Open hamlet: the reference picture, what the game draws now, the difference.");
      await clip.click(await p.centre(p.playtest("hamlet")));
      await settle(page);
      // Out of the way of the pictures and the buttons.
      await clip.moveTo({ x: 1100, y: 720 });
      await clip.hold(3000);
      clip.markStill();
      await clip.say("Flip Reference and Now to see the change in place.");
      const flip = page.getByRole("button", { name: /Flip Reference and Now|Flipped/ });
      for (const wait of [1100, 1100, 1100, 1800]) {
        await clip.click(await p.centre(flip));
        await settle(page);
        await clip.hold(wait);
      }
    },
  },
  {
    name: "pick-in-world",
    title: "Picking a house in World, then reading what was refused and why.",
    note: "Recorded answers · River Town",
    async play(p, page, clip) {
      await p.open();
      await p.area("World");
      await page.getByRole("combobox", { name: "Playtest" }).selectOption(HAMLET.path);
      await settle(page);
      await clip.prepare(this.note);
      await clip.say("World shows one moment: here, the last frame of the playtest hamlet.");
      await clip.hold(2400);
      await clip.say("Point at a house on the picture, and click it.");
      const house = await p.onPicture(370, 165);
      await clip.moveTo(house, 12);
      await clip.hold(700);
      await clip.click(house);
      await settle(page);
      await clip.say("Its properties appear, as the engine gave them.");
      await clip.hold(2800);
      clip.markStill();
      await clip.say("The Events tab lists what happened. Pick skipped: what was refused, and why.");
      await clip.click(await p.centre(page.getByRole("tab", { name: /^Events/ })));
      await settle(page);
      await clip.hold(1400);
      await clip.click(await p.centre(page.getByRole("button", { name: /^skipped/ })));
      await settle(page);
      await clip.hold(4000);
    },
  },
  {
    name: "play-in-live-view",
    title: "River Town played in Live view, from the taps a playtest recorded.",
    note: "A replay of recorded taps · River Town",
    // A replay stepped by the script, not live play: the same frames every take.
    async play(p, page, clip) {
      await p.open();
      // Stopped at frame 1: the player does not take 0 here. Its Restart then goes back to the start, still paused.
      await page.evaluate(() => {
        window.gsStopAt = 1;
      });
      await page.getByRole("combobox", { name: "What to play" }).selectOption(HAMLET.path);
      await p.playing(1);
      const player = page.frameLocator("iframe");
      await player.locator("#restart").evaluate((button) => button.click());
      // A paused player draws again only when something moves. Without this the picture would still be
      // frame 1's under "frame 0": a move of the pointer off the picture makes it draw the start.
      await player.locator("#screen").evaluate((canvas) => {
        canvas.dispatchEvent(new PointerEvent("pointermove", { clientX: -1, clientY: -1, bubbles: true }));
      });
      await p.playing(0);
      await clip.prepare(this.note);

      let frame = 0;
      /** Step the paused game on to a frame, with the player's own Step button, and wait for it to be drawn. */
      const stepTo = async (to) => {
        await player.locator("#step").evaluate((button, count) => {
          for (let i = 0; i < count; i += 1) button.click();
        }, to - frame);
        frame = to;
        await player.locator("body").evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      };

      await clip.say("Live view runs the game in the window. Here it replays the playtest hamlet, tap by tap.");
      await clip.hold(2400);
      await clip.say("A tap on the ground lays a road: Road is chosen at the start.");
      const toolbar = [
        "A tap on House in the game's toolbar, then on the ground, builds houses.",
        "A well and a farm follow, each picked in the toolbar first.",
      ];
      for (const tap of tapsOf(HAMLET.path)) {
        await stepTo(tap.frame);
        // The game's toolbar is below this line of its 960 x 540 picture: a tap there picks what to build.
        const picks = tap.y > 446;
        if (picks && toolbar.length > 0) await clip.say(toolbar.shift());
        const point = await p.onGame(tap.x, tap.y);
        // The pointer is only drawn: the playtest's recorded tap does the tapping, at the step.
        await clip.press(point, () => stepTo(tap.frame + 1), { steps: 4, mouse: false });
        await clip.hold(picks ? 500 : 200);
      }
      await stepTo(HAMLET.frames);
      await clip.say("The hamlet is complete, and the game says so.");
      await clip.hold(3200);
      clip.markStill();
      clip.also(
        "Different from playing by hand: the list at the top says Replay: hamlet, the game moves only as it is stepped, " +
          "so its button reads Play, and the pointer is drawn where each recorded tap lands.",
      );

      // The replay is the playtest's own run only if it ends in the state the playtest ends in.
      const ended = await player.locator("#hash").innerText();
      const passed = JSON.parse(fs.readFileSync(path.join(ROOT, "fixtures/ipc/playtests.pass.json"), "utf8")).value.playtests;
      const wanted = passed.find((playtest) => playtest.path === HAMLET.path).state_hash;
      if (ended !== wanted) throw new Error(`The replay ended in state ${ended}; the playtest ends in ${wanted}.`);
    },
  },
];

function need(program, how) {
  const found = spawnSync(program, ["-version"], { stdio: "ignore" });
  if (found.error || found.status !== 0) throw new Error(`${program} is missing. ${how}`);
}

async function launch() {
  try {
    return await chromium.launch({ args: STEADY });
  } catch (error) {
    if (String(error).includes("Executable doesn't exist")) {
      throw new Error("The browser is missing: run `npx playwright-core install chromium-headless-shell` in docs/guide/tools.");
    }
    throw error;
  }
}

/** What to take: what was asked for, or else what is older than what it is made from. */
function wanted(args, stale) {
  const names = Object.keys(ITEMS);
  const taken = [...PICTURES, ...CLIPS].map((item) => item.name);
  const unmatched = [...names.filter((name) => !taken.includes(name)), ...taken.filter((name) => !names.includes(name))];
  if (unmatched.length > 0) throw new Error(`items.mjs and capture.mjs do not name the same items: ${unmatched.join(", ")}`);
  if (args.length === 0) return stale;
  if (args.length === 1 && args[0] === "--all") return names;
  if (args.every((name) => names.includes(name))) return args;
  throw new Error(`usage: node capture.mjs [--all | ${names.join(" | ")}]`);
}

/** Take the items in `chosen` into `work`, under the paths they have in the repository. */
async function take(chosen, work, engine, closers) {
  const game = await startGame(engine.program, work);
  closers.push(game.close);
  const dist = path.join(work, "screens");
  console.log("guide: building the screens on the recorded answers");
  // The headless browser has no WebGPU: the player is told to draw with its CPU renderer.
  buildScreens(dist, `${game.url}?renderer=cpu`);
  const site = await serveFolder(fs.realpathSync(dist));
  closers.push(site.close);
  const browser = await launch();
  closers.push(() => browser.close());

  /** One visit to the screens. `look` notes the screen in the window; they must all be the item's. */
  const visit = async (name, viewport, theme, job) => {
    const context = await browser.newContext({
      viewport,
      colorScheme: theme,
      reducedMotion: "reduce",
      deviceScaleFactor: 1,
      timezoneId: ZONE,
    });
    await context.addInitScript(recordedClock, RECORDED_DAY);
    const page = await context.newPage();
    const errors = [];
    const shown = new Set();
    page.on("pageerror", (error) => errors.push(String(error)));
    try {
      await job(producer(page, site.url), page, async () => shown.add(await shownScreen(page)));
    } finally {
      await context.close();
    }
    if (errors.length > 0) throw new Error(`The screens threw:\n${errors.join("\n")}`);
    const unnamed = [...shown].filter((screen) => !ITEMS[name].screens.includes(screen));
    if (unnamed.length > 0) throw new Error(`${name} shows the screen ${unnamed.join(", ")}: name it in items.mjs.`);
  };
  const place = (file) => {
    const at = path.join(work, "new", file);
    fs.mkdirSync(path.dirname(at), { recursive: true });
    return at;
  };

  for (const picture of PICTURES.filter(({ name }) => chosen.includes(name))) {
    await visit(picture.name, WINDOW, picture.theme, async (p, page, look) => {
      await picture.steps(p, page);
      await look();
      const file = place(filesOf(picture.name)[0]);
      await page.screenshot({ path: file, caret: "hide" });
      shrinkPng(file);
    });
  }

  for (const clip of CLIPS.filter(({ name }) => chosen.includes(name))) {
    await visit(clip.name, { width: WINDOW.width, height: WINDOW.height + BAR }, "dark", async (p, page, look) => {
      const frames = new Clip(page, path.join(work, "frames", clip.name));
      const hold = frames.hold.bind(frames);
      frames.hold = async (ms) => {
        await look();
        await hold(ms);
      };
      await clip.play(p, page, frames);
      const [gif, still, caption] = filesOf(clip.name).map(place);
      frames.encode(gif, still, caption, `${clip.title}\n${clip.note}.`);
      console.log(`guide: ${clip.name} plays ${frames.seconds().toFixed(1)} s in ${frames.frames.length} frames`);
    });
  }
}

async function main() {
  const before = standing();
  const chosen = wanted(process.argv.slice(2), before.retake);
  // A file of an item there is no more goes with it.
  const leftovers = before.unknown.map((file) => path.join(ROOT, file));
  if (chosen.length === 0) {
    for (const file of leftovers) fs.rmSync(file);
    if (leftovers.length > 0) record(undefined, {});
    console.log("guide: nothing is older than what it is made from; nothing was taken (--all takes everything).");
    return;
  }

  need("ffmpeg", "Install it: `brew install ffmpeg`, `apt install ffmpeg` or `winget install Gyan.FFmpeg`.");
  const engine = engineProgram();
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "gs16x-guide-"));
  const closers = [() => fs.rmSync(work, { recursive: true, force: true })];
  const close = async () => {
    for (const closer of closers.splice(0).reverse()) await closer();
  };
  for (const signal of ["SIGINT", "SIGTERM"]) process.once(signal, () => close().finally(() => process.exit(1)));

  try {
    console.log(`guide: taking ${chosen.length} of ${Object.keys(ITEMS).length}: ${chosen.join(", ")}`);
    await take(chosen, work, engine, closers);

    // Nothing is put in place until every take came out and fits.
    const sizes = Object.fromEntries(
      chosen.flatMap(filesOf).map((file) => [file, fs.statSync(path.join(work, "new", file)).size]),
    );
    const large = tooLarge(sizes);
    if (large.length > 0) throw new Error(`Too large:\n  ${large.join("\n  ")}`);

    const manifest = recorded();
    const records = {};
    let written = 0;
    for (const name of chosen) {
      const rewritten = [];
      records[name] = {};
      for (const file of filesOf(name)) {
        const entry = manifest?.items?.[name]?.files?.[file];
        const done = replaceIfSeen(path.join(work, "new", file), path.join(ROOT, file), entry);
        records[name][file] = done.record;
        if (done.wrote) rewritten.push(`${file.replace("docs/guide/", "")} (${sizes[file]} bytes)`);
      }
      written += rewritten.length;
      console.log(`guide: ${name}: ${rewritten.length > 0 ? `rewritten: ${rewritten.join(", ")}` : "looks as it did; kept"}`);
    }
    for (const file of leftovers) fs.rmSync(file);
    record(engine.version, records);
    console.log(`guide: ${chosen.length} taken, ${written} files rewritten; manifest written`);
  } finally {
    await close();
  }
}

main().catch((error) => {
  console.error(`guide: ${error.message}`);
  process.exit(1);
});
