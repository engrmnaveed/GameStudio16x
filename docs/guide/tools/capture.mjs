// The guide's pictures and clips, taken by driving the real screens in a
// headless browser. Nothing here is drawn or retouched by hand.
//
//   cargo xtask guide pictures
//
// The screens run on the answers recorded from a real engine (fixtures/ipc/),
// in the situations clean, mistake, repaint and review. Live view plays a copy of
// River Town served by the engine named by GS16X_RWGPU. Needs Node, ffmpeg,
// the engine, and Chromium for Playwright. See README.md in this folder.
//
// `node capture.mjs --only NAME` takes one picture or clip while working on it,
// and leaves the manifest alone.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

import { chromium } from "playwright-core";

import { BAR, Clip, shrinkPng } from "./lib/clip.mjs";
import { buildScreens, engineProgram, ROOT, serveFolder, startGame } from "./lib/screens.mjs";
import { OUTPUTS, tooLarge, write } from "./manifest.mjs";

/** The window of a picture and of a clip: the size the app opens at. */
const WINDOW = { width: 1280, height: 800 };

/** The playtest the World and Live view pictures show, and the frame it ends at. */
const HAMLET = { path: "tests/hamlet.toml", frames: 71 };

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Wait until nothing on screen says it is still being fetched, and every picture has arrived. */
async function settle(page) {
  await pause(120);
  await page.waitForFunction(
    () => {
      const words = document.querySelector("#root")?.innerText ?? "";
      if (/Loading the picture|Asking…|Asking for|Running…|running again|Running the playtests|Checking the project|Looking…|Reading the file|Asking the engine/.test(words)) {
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
      // A replay of hamlet is stopped at its last frame, so that the picture is steady.
      await page.evaluate((hamlet) => {
        const live = window.gsFixture.live;
        window.gsFixture.live = (ask) => live(ask.playtest === hamlet.path ? { ...ask, pause_at: hamlet.frames } : ask);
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
    title: "Playing River Town in Live view.",
    note: "A running game · a copy of River Town",
    async play(p, page, clip) {
      await p.open();
      await p.playing();
      await clip.prepare(this.note);
      // The frame count and state hash move while the game runs; a frame a few times a second shows it.
      const run = async (ms) => {
        for (let held = 0; held < ms; held += 400) await clip.hold(400);
      };
      await clip.say("Live view runs your game in the window. You can play it.");
      await run(2000);
      await clip.say("Click the ground to lay a road: Road is chosen at the start.");
      for (const [x, y] of [
        [320, 222],
        [352, 238],
        [384, 254],
        [416, 270],
      ]) {
        await clip.click(await p.onGame(x, y));
        await run(400);
      }
      await clip.say("Pick House in the game's own toolbar, then click the ground.");
      await clip.click(await p.onGame(242, 471));
      await run(400);
      for (const [x, y] of [
        [384, 190],
        [448, 222],
      ]) {
        await clip.click(await p.onGame(x, y));
        await run(800);
      }
      await clip.say("The player's own buttons pause, step and restart the game.");
      await clip.click(await p.centre(page.frameLocator("iframe").locator("#play")));
      await run(2400);
      clip.markStill();
    },
  },
];

function need(program, how) {
  const found = spawnSync(program, ["-version"], { stdio: "ignore" });
  if (found.error || found.status !== 0) throw new Error(`${program} is missing. ${how}`);
}

async function launch() {
  try {
    return await chromium.launch();
  } catch (error) {
    if (String(error).includes("Executable doesn't exist")) {
      throw new Error("The browser is missing: run `npx playwright-core install chromium-headless-shell` in docs/guide/tools.");
    }
    throw error;
  }
}

async function main() {
  const [flag, only] = process.argv.slice(2);
  const names = [...PICTURES, ...CLIPS].map((item) => item.name);
  if (flag !== undefined && (flag !== "--only" || !names.includes(only))) {
    throw new Error(`usage: node capture.mjs [--only ${names.join("|")}]`);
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

    // A full run is made aside and moved into place only when every picture and clip came out, so that a
    // run that fails leaves the committed ones as they are.
    const places = OUTPUTS.map((folder) => path.join(ROOT, folder));
    const [images, clips] = only ? places : OUTPUTS.map((folder) => path.join(work, folder));
    for (const folder of [images, clips]) fs.mkdirSync(folder, { recursive: true });

    const visit = async (viewport, theme, job) => {
      const context = await browser.newContext({ viewport, colorScheme: theme, reducedMotion: "reduce", deviceScaleFactor: 1 });
      const page = await context.newPage();
      const errors = [];
      page.on("pageerror", (error) => errors.push(String(error)));
      try {
        await job(producer(page, site.url), page);
      } finally {
        await context.close();
      }
      if (errors.length > 0) throw new Error(`The screens threw:\n${errors.join("\n")}`);
    };

    for (const picture of PICTURES) {
      if (only && only !== picture.name) continue;
      await visit(WINDOW, picture.theme, async (p, page) => {
        await picture.steps(p, page);
        const file = path.join(images, `${picture.name}.png`);
        await page.screenshot({ path: file, caret: "hide" });
        shrinkPng(file);
        console.log(`guide: images/${picture.name}.png ${fs.statSync(file).size} bytes`);
      });
    }

    for (const clip of CLIPS) {
      if (only && only !== clip.name) continue;
      await visit({ width: WINDOW.width, height: WINDOW.height + BAR }, "dark", async (p, page) => {
        const frames = new Clip(page, path.join(work, "frames", clip.name));
        await clip.play(p, page, frames);
        const file = (ending) => path.join(clips, `${clip.name}.${ending}`);
        frames.encode(file("gif"), file("png"), file("txt"), `${clip.title}\n${clip.note}.`);
        console.log(
          `guide: clips/${clip.name}.gif ${fs.statSync(file("gif")).size} bytes, ${frames.seconds().toFixed(1)} s, ${frames.frames.length} frames`,
        );
      });
    }

    const sizes = Object.fromEntries(
      [images, clips].flatMap((folder) =>
        fs.readdirSync(folder).map((name) => [`${path.basename(folder)}/${name}`, { bytes: fs.statSync(path.join(folder, name)).size }]),
      ),
    );
    const large = tooLarge(sizes);
    if (large.length > 0) throw new Error(`Too large:\n  ${large.join("\n  ")}`);
    if (only) {
      console.log("guide: one was taken; the manifest is unchanged. Run without --only before a commit.");
    } else {
      [images, clips].forEach((made, index) => {
        // Nothing stays behind that this run did not make.
        fs.rmSync(places[index], { recursive: true, force: true });
        fs.cpSync(made, places[index], { recursive: true });
      });
      write(engine.version);
      console.log("guide: manifest written");
    }
  } finally {
    await close();
  }
}

main().catch((error) => {
  console.error(`guide: ${error.message}`);
  process.exit(1);
});
