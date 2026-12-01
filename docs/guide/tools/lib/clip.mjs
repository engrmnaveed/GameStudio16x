// A short, silent clip of a job being done: still frames, each held for a chosen
// time, with a drawn pointer and a line of words under the window. It becomes a
// GIF, which GitHub shows inline in Markdown, with a still of one frame for the
// PDF and a caption file that says in words what happens.
//
// Frames are taken one by one, not recorded from the screen, so that a clip has
// only the changes that matter and stays small.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

/** The height of the line of words under the window, in pixels. */
export const BAR = 44;

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Run ffmpeg, or say why it could not. */
export function ffmpeg(args) {
  const done = spawnSync("ffmpeg", ["-y", "-hide_banner", "-loglevel", "error", "-nostdin", ...args], {
    encoding: "utf8",
  });
  if (done.error) throw new Error(`ffmpeg could not be started: ${done.error.message}`);
  if (done.status !== 0) throw new Error(`ffmpeg failed.\n${done.stderr}`);
}

/** Make a PNG smaller by giving it a palette of 256 colours, when that is smaller. */
export function shrinkPng(file) {
  const smaller = `${file}.small.png`;
  ffmpeg([
    "-i",
    file,
    "-filter_complex",
    "split[a][b];[a]palettegen=max_colors=256:stats_mode=full:reserve_transparent=0[p];[b][p]paletteuse=dither=none",
    "-frames:v",
    "1",
    "-compression_level",
    "9",
    "-pred",
    "mixed",
    smaller,
  ]);
  if (fs.statSync(smaller).size < fs.statSync(file).size) fs.renameSync(smaller, file);
  else fs.rmSync(smaller);
}

export class Clip {
  /** `page` shows the screens; frames are written into `folder`. */
  constructor(page, folder) {
    this.page = page;
    this.folder = folder;
    this.frames = [];
    this.words = [];
    this.still = null;
    this.pointer = { x: 1130, y: 720 };
    fs.mkdirSync(folder, { recursive: true });
  }

  /** Add the pointer and the line of words. The window is made shorter by the line's height. */
  async prepare(note) {
    await this.page.addStyleTag({
      content: `
        #root { height: calc(100% - ${BAR}px) !important; }
        #gs-bar {
          position: fixed; left: 0; right: 0; bottom: 0; height: ${BAR}px; box-sizing: border-box;
          display: flex; align-items: center; gap: 16px; padding: 0 16px;
          background: var(--gs-family-navy); color: var(--gs-family-light);
          border-top: 2px solid var(--gs-family-aqua); font: 500 15px/1.3 var(--gs-font-ui);
        }
        #gs-bar span:first-child { flex: 1; }
        #gs-bar span:last-child { color: var(--gs-family-aqua); font-size: 12px; white-space: nowrap; }
        #gs-pointer, #gs-ring { position: fixed; left: 0; top: 0; pointer-events: none; z-index: 2147483647; }
        #gs-ring {
          width: 28px; height: 28px; margin: -14px 0 0 -14px; border-radius: 50%; display: none;
          border: 3px solid var(--gs-family-aqua); box-shadow: 0 0 0 2px var(--gs-family-navy);
        }
      `,
    });
    await this.page.evaluate(
      ([words, x, y]) => {
        const add = (html) => document.body.insertAdjacentHTML("beforeend", html);
        add(`<div id="gs-bar"><span id="gs-words"></span><span>${words}</span></div>`);
        add('<div id="gs-ring"></div>');
        add(
          '<svg id="gs-pointer" width="22" height="26" viewBox="0 0 22 26">' +
            '<path d="M2 2 L2 20 L7 16 L11 24 L15 22 L11 14 L18 14 Z" fill="white" stroke="black" stroke-width="1.5"/></svg>',
        );
        document.getElementById("gs-pointer").style.transform = `translate(${x - 2}px, ${y - 2}px)`;
      },
      [note, this.pointer.x, this.pointer.y],
    );
  }

  /** Say what happens next. The words go under the window and into the caption file. */
  async say(text) {
    this.words.push(text);
    await this.page.evaluate((words) => {
      document.getElementById("gs-words").textContent = words;
    }, text);
  }

  /** Add a line to the caption file only: what is too long for the line under the window. */
  also(text) {
    this.words.push(text);
  }

  /** Take one frame and hold it for `ms` milliseconds (a multiple of 10). */
  async hold(ms) {
    const file = path.join(this.folder, `frame-${String(this.frames.length).padStart(4, "0")}.png`);
    await this.page.screenshot({ path: file, caret: "hide" });
    this.frames.push({ file, ms });
  }

  /** Move the pointer to a point, in steps, so the eye can follow it. With `mouse` false only the drawn one moves. */
  async moveTo({ x, y }, steps = 8, { mouse = true } = {}) {
    const from = { ...this.pointer };
    for (let step = 1; step <= steps; step += 1) {
      const t = step / steps;
      const eased = t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
      const at = { x: from.x + (x - from.x) * eased, y: from.y + (y - from.y) * eased };
      if (mouse) await this.page.mouse.move(at.x, at.y);
      await this.page.evaluate(([px, py]) => {
        document.getElementById("gs-pointer").style.transform = `translate(${px - 2}px, ${py - 2}px)`;
      }, [at.x, at.y]);
      await this.hold(40);
    }
    this.pointer = { x, y };
  }

  /** Move to a point and click it, showing a ring where. */
  async click(point) {
    await this.press(point, () => this.page.mouse.click(point.x, point.y));
  }

  /** Move to a point and show a ring there while `act` is done. */
  async press(point, act, { steps = 8, mouse = true } = {}) {
    await this.moveTo(point, steps, { mouse });
    await this.page.evaluate(([x, y]) => {
      const ring = document.getElementById("gs-ring");
      ring.style.transform = `translate(${x}px, ${y}px)`;
      ring.style.display = "block";
    }, [point.x, point.y]);
    await this.hold(160);
    await act();
    await this.page.evaluate(() => {
      document.getElementById("gs-ring").style.display = "none";
    });
    await pause(40);
  }

  /** The frame taken last is the still that stands for the clip where it cannot play. */
  markStill() {
    this.still = this.frames.length - 1;
  }

  /** How long the clip plays, in seconds. */
  seconds() {
    return this.frames.reduce((sum, frame) => sum + frame.ms, 0) / 1000;
  }

  /** Write the GIF, its still and its caption file. */
  encode(gif, still, caption, title) {
    const list = path.join(this.folder, "frames.txt");
    // ffmpeg ignores the last entry's duration, so the last frame is listed twice.
    const entries = this.frames.map((frame) => `file '${path.basename(frame.file)}'\nduration ${(frame.ms / 1000).toFixed(2)}`);
    entries.push(`file '${path.basename(this.frames.at(-1).file)}'`);
    fs.writeFileSync(list, `${entries.join("\n")}\n`);
    ffmpeg([
      "-f",
      "concat",
      "-safe",
      "0",
      "-i",
      list,
      "-filter_complex",
      "split[a][b];[a]palettegen=max_colors=192:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle",
      "-fps_mode",
      "vfr",
      "-final_delay",
      "100",
      "-loop",
      "0",
      gif,
    ]);
    fs.copyFileSync(this.frames[this.still ?? 0].file, still);
    shrinkPng(still);
    const steps = this.words.map((words, index) => `${index + 1}. ${words}`);
    fs.writeFileSync(caption, `${title}\n\n${steps.join("\n")}\n`);
  }
}
