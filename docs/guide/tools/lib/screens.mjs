// What the pictures are taken of: the screens built on the recorded answers,
// served on this machine only, and the engine running a copy of River Town for
// Live view.

import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import net from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** The repository's folder: four steps up from this file. */
export const ROOT = fileURLToPath(new URL("../../../../", import.meta.url));

/** The variable that names the engine's program (CONTRIBUTING.md). */
const ENGINE = "GS16X_RWGPU";

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export function freePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

/** Build the screens into `outDir`, answering from fixtures/ipc/ and playing the game at `liveUrl`. */
export function buildScreens(outDir, liveUrl) {
  const ui = path.join(ROOT, "app/ui");
  const vite = path.join(ui, "node_modules/vite/bin/vite.js");
  if (!fs.existsSync(vite)) throw new Error("The screens' dependencies are missing: run `npm ci` in app/ui.");
  const built = spawnSync(process.execPath, [vite, "build", "--outDir", outDir, "--emptyOutDir", "--logLevel", "warn"], {
    cwd: ui,
    env: { ...process.env, VITE_FIXTURES: "1", VITE_LIVE_URL: liveUrl },
    encoding: "utf8",
  });
  if (built.status !== 0) throw new Error(`The screens did not build.\n${built.stdout}${built.stderr}`);
}

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".png": "image/png",
  ".woff2": "font/woff2",
};

/** Serve a folder on 127.0.0.1, on a port the system picks. */
export function serveFolder(folder) {
  const server = http.createServer((request, response) => {
    const wanted = decodeURIComponent(new URL(request.url, "http://local").pathname);
    const file = path.join(folder, wanted === "/" ? "index.html" : wanted);
    if (!file.startsWith(folder + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "content-type": TYPES[path.extname(file)] ?? "application/octet-stream" });
    fs.createReadStream(file).pipe(response);
  });
  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => {
      resolve({
        url: `http://127.0.0.1:${server.address().port}/`,
        close: () => {
          server.closeAllConnections();
          server.close();
        },
      });
    });
  });
}

/** The engine's program, or one clear line saying what is missing. */
export function engineProgram() {
  const program = process.env[ENGINE];
  if (!program) {
    throw new Error(
      `Set ${ENGINE} to the engine's program: Live view's pictures need a running game (CONTRIBUTING.md says how to build it).`,
    );
  }
  if (!fs.existsSync(program)) throw new Error(`${ENGINE} names no file.`);
  const asked = spawnSync(program, ["version", "--json"], { encoding: "utf8" });
  let version = null;
  try {
    version = JSON.parse(asked.stdout).version;
  } catch {
    // The line below says it.
  }
  if (asked.status !== 0 || !version) throw new Error(`The program ${ENGINE} names did not say its version.`);
  return { program, version };
}

/**
 * Serve a copy of River Town with the engine, so that Live view has a game to show.
 * The copy is made because the engine may write into the project it is given.
 */
export async function startGame(program, work) {
  const project = path.join(work, "river_town");
  fs.cpSync(path.join(ROOT, "fixtures/projects/river_town"), project, { recursive: true });
  const port = await freePort();
  const child = spawn(program, ["serve", ".", "--port", String(port)], { cwd: project, stdio: "ignore" });
  const url = `http://127.0.0.1:${port}/`;
  const close = () => child.kill();
  for (let tries = 0; tries < 200; tries += 1) {
    if (child.exitCode !== null) break;
    try {
      const answer = await fetch(url);
      if (answer.ok) return { url, close };
    } catch {
      // Not listening yet.
    }
    await pause(50);
  }
  close();
  throw new Error("The engine's `serve` did not answer within 10 s.");
}
