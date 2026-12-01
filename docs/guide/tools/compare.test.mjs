// A file is replaced only when what a person would see changed. These need
// ffmpeg; without it they are skipped and say so.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { after, test } from "node:test";

import { hashFile, replaceIfSeen, seen } from "./compare.mjs";

const missing = spawnSync("ffmpeg", ["-version"], { stdio: "ignore" }).status !== 0;
const skip = missing ? "ffmpeg is not installed" : false;

const folder = fs.mkdtempSync(path.join(os.tmpdir(), "gs16x-compare-"));
after(() => fs.rmSync(folder, { recursive: true, force: true }));
const at = (name) => path.join(folder, name);

function ffmpeg(...args) {
  const done = spawnSync("ffmpeg", ["-y", "-hide_banner", "-loglevel", "error", ...args], { encoding: "utf8" });
  assert.equal(done.status, 0, done.stderr);
}

/** A 64 x 48 navy picture, with a block of `size` pixels in one corner. */
function picture(name, size, options = []) {
  ffmpeg("-f", "lavfi", "-i", "color=c=0x102238:s=64x48", "-vf", `drawbox=x=0:y=0:w=${size}:h=${size}:color=0x4DF2CF:t=fill,format=rgb24`,
    "-frames:v", "1", ...options, at(name));
  return at(name);
}

/** A clip of two frames, the second held for `seconds`, written by ffmpeg with `options`. */
function clip(name, seconds, options = []) {
  const first = picture(`${name}-1.png`, 8);
  const second = picture(`${name}-2.png`, 16);
  const list = at(`${name}.txt`);
  fs.writeFileSync(list, `file '${path.basename(first)}'\nduration 0.50\nfile '${path.basename(second)}'\nduration ${seconds}\nfile '${path.basename(second)}'\n`);
  ffmpeg("-f", "concat", "-safe", "0", "-i", list, ...options, "-fps_mode", "vfr", at(name));
  return at(name);
}

const differentBytes = (a, b) => assert.notEqual(hashFile(a), hashFile(b), "the two files should differ in their bytes");

test("the same picture written in other bytes is the same to a person", { skip }, () => {
  const one = picture("a.png", 8, ["-compression_level", "0"]);
  const other = picture("b.png", 8, ["-compression_level", "9"]);
  differentBytes(one, other);
  assert.equal(seen(one), seen(other));
  assert.notEqual(seen(one), seen(picture("c.png", 9)), "one more row and column of the block is seen");
});

test("a clip is the same only with the same pixels at the same times", { skip }, () => {
  const one = clip("a.gif", "0.50");
  const other = clip("b.gif", "0.50", ["-gifflags", "-offsetting-transdiff"]);
  differentBytes(one, other);
  assert.equal(seen(one), seen(other));
  assert.notEqual(seen(one), seen(clip("c.gif", "0.60")), "a frame held a tenth of a second longer is seen");
});

test("a new take replaces a stored file only when it looks different", { skip }, () => {
  const stored = picture("stored.png", 8, ["-compression_level", "0"]);
  const bytes = fs.readFileSync(stored);
  const entry = { sha256: hashFile(stored), frames: seen(stored) };

  const same = replaceIfSeen(picture("take-1.png", 8, ["-compression_level", "9"]), stored, entry);
  assert.equal(same.wrote, false);
  assert.deepEqual(fs.readFileSync(stored), bytes, "the stored file is untouched");
  assert.deepEqual(same.record, entry);

  const other = replaceIfSeen(picture("take-2.png", 12), stored, same.record);
  assert.equal(other.wrote, true);
  assert.notDeepEqual(fs.readFileSync(stored), bytes);
  assert.equal(other.record.frames, seen(stored));

  // A file changed by hand since: what was recorded for it no longer counts.
  fs.copyFileSync(picture("edited.png", 20), stored);
  assert.equal(replaceIfSeen(picture("take-3.png", 12), stored, other.record).wrote, true);
  assert.equal(replaceIfSeen(picture("take-4.png", 12), at("new/there.png"), undefined).wrote, true);
});

test("a caption is the same with other line endings, and not with other words", () => {
  fs.writeFileSync(at("a.txt"), "One.\nTwo.\n");
  fs.writeFileSync(at("b.txt"), "One.\r\nTwo.\r\n");
  fs.writeFileSync(at("c.txt"), "One.\nThree.\n");
  assert.equal(seen(at("a.txt")), seen(at("b.txt")));
  assert.notEqual(seen(at("a.txt")), seen(at("c.txt")));
});
