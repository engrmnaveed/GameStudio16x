// What a person sees of a picture, a clip or a caption, as one hash, so that a
// new take replaces a stored file only when it looks different. An encoder may
// write the same picture in other bytes; the hash is of the decoded frames.
//
// Needs ffmpeg for pictures and clips. Nothing else here runs a program.

import { spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const sha = (data) => crypto.createHash("sha256").update(data).digest("hex").slice(0, 16);

/** A text's line endings do not count: Git on Windows may have written them differently. */
const words = (bytes) => bytes.toString("utf8").replaceAll("\r\n", "\n");

/** The hash of a file's bytes, as the manifest records it. */
export function hashFile(file) {
  const bytes = fs.readFileSync(file);
  return sha(bytes.includes(0) ? bytes : words(bytes));
}

/**
 * The hash of what is seen: for a picture or a clip its size, and for each frame when it shows
 * (in the file's own time base), for how long, and its pixels; for a caption, its words.
 */
export function seen(file) {
  if (file.endsWith(".txt")) return sha(words(fs.readFileSync(file)));
  const decoded = spawnSync(
    "ffmpeg",
    // The times are kept in the file's own base: a GIF's delays are hundredths of a second.
    ["-hide_banner", "-loglevel", "error", "-nostdin", "-i", file, "-map", "0:v:0", "-pix_fmt", "rgba",
      "-fps_mode", "passthrough", "-enc_time_base", "demux", "-f", "framemd5", "-"],
    { encoding: "utf8", maxBuffer: 1 << 26 },
  );
  if (decoded.error) throw new Error(`ffmpeg could not be started: ${decoded.error.message}`);
  if (decoded.status !== 0) throw new Error(`ffmpeg could not read ${file}.\n${decoded.stderr}`);
  // Of the heading, the time base and the size count; the lines that name ffmpeg's version do not.
  const lines = decoded.stdout.split(/\r?\n/).filter((line) => line !== "" && (!line.startsWith("#") || /^#(tb|dimensions) /.test(line)));
  return sha(lines.map((line) => line.replaceAll(" ", "")).join("\n"));
}

/**
 * Put a new take where the stored file is, only if it looks different. `entry` is what the manifest
 * recorded for the stored file. Returns whether the file was written, and what to record for it.
 */
export function replaceIfSeen(taken, stored, entry) {
  const now = seen(taken);
  if (fs.existsSync(stored)) {
    // The frames recorded for a file count only while it is the file that was recorded.
    const before = entry?.frames && entry.sha256 === hashFile(stored) ? entry.frames : seen(stored);
    if (before === now) return { wrote: false, record: { sha256: hashFile(stored), frames: now } };
  }
  fs.mkdirSync(path.dirname(stored), { recursive: true });
  fs.copyFileSync(taken, stored);
  return { wrote: true, record: { sha256: hashFile(stored), frames: now } };
}
