# The guide's pipeline

The guide's words are the Markdown in `docs/guide/`, written by people. Everything else is made from them
and from the app by script: nothing here is drawn, retouched or edited by hand.

| command, from the repository's folder | what it does | needs |
| --- | --- | --- |
| `cargo xtask guide` | Runs the pipeline's tests, then checks that the pictures and clips are as new as what they were made from, and that the guide's and the README's links lead somewhere. The gate (`cargo xtask ci`) runs it. | Node, git (ffmpeg for two of the tests, which are skipped without it) |
| `cargo xtask guide pictures` | Takes the pictures and clips that are older than what they are made from, and records them in `manifest.json`. `--all` takes every one; names (as in `items.mjs`) take those. | Node, ffmpeg, the engine, Chromium |
| `cargo xtask guide build` | Builds `target/guide/index.html` and `target/guide/GameStudio16x-guide.pdf`. | Node, Chromium |

When a screen, the recorded answers or these scripts change, take the pictures again, look at each one the
run says it rewrote, and commit them with the change.

## What the machine needs

- **Node.js** 22 or later.
- **The screens' packages**: `npm ci` in `app/ui`. The command does it when they are missing.
- **This folder's packages**: `npm ci` here. The command does it when they are missing.
- **Chromium for Playwright**, the browser that is driven. If it is missing the script says so; install it
  from this folder with `npx playwright-core install chromium-headless-shell`.
- **ffmpeg**, to make the clips and shrink the pictures (`brew install ffmpeg`, `apt install ffmpeg` or
  `winget install Gyan.FFmpeg`).
- **The engine's program**, named by the environment variable `GS16X_RWGPU`, for Live view's picture and
  clip ([CONTRIBUTING.md](../../../CONTRIBUTING.md) says how to build it).

A tool that is missing stops the script with one line that says which.

## How the pictures are taken

`capture.mjs` builds the screens with the answers recorded from a real engine (`fixtures/ipc/`), serves
them on this machine only, and drives them in a headless browser at 1280 x 800, the size the app opens at.
It moves between the situations (clean, mistake, repaint) as the files of a project would. Live view plays
a copy of `fixtures/projects/river_town`, served by the engine, drawn by its CPU renderer.

- Pictures are PNGs in `docs/guide/images/`, dark, with the light theme too for Home and Problems.
- Clips are GIFs in `docs/guide/clips/`, which GitHub shows inline. Each frame is a screenshot held for a
  chosen time, with a drawn pointer and a line of words under the window. Beside each clip are its caption
  file (`.txt`) and a still (`.png`) for the PDF.

`items.mjs` lists every picture and clip with the screens it shows; a take that shows another stops.

## How stale pictures are found

Pixels differ from one system to another, so they are not compared with the screens. `manifest.json` records,
for each picture and clip, one hash of what it is made from:

- the screens' source that every screen stands on, and the folders `app/ui/src/screens/<name>/` of the
  screens the item shows (and of any they import), without tests, the acceptance run and the desktop
  shell's calls, which never reach a browser; `index.html` and the Vite settings;
- the recorded answers, and for Live view's items the project the engine plays;
- `capture.mjs` and `lib/`, and the versions of the screens' packages and of Playwright.

So a change to one screen makes only that screen's items old, and a change to the shell, the shared parts or
the recorded answers makes them all old. The manifest also records a hash of each file, so that one changed by
hand is found. The check fails when anything differs and says which items, which files changed and which
command to run.

## Why a retake rewrites only what changed

The pictures stay in the repository's history. The browser draws without redrawing only part of the window,
so that two takes of the same screen are the same pixel for pixel (`STEADY` in `capture.mjs`). The manifest
keeps beside each file a hash of what is seen in it: the decoded frames and their times (`compare.mjs`). A
new take replaces a file only when that hash differs; otherwise the file stays and only the record of what it
was made from moves on.

`play-in-live-view` is not live play, which counts its frames in real time and so never looks the same twice.
It replays the taps the playtest `hamlet` records (the player's `?input=`), stepped frame by frame with the
player's Step button, and stops with an error if the replay does not end in the playtest's state hash.

## Size limits

The pictures and clips stay in the repository's history, so they are kept small: a picture at most
300,000 bytes, a clip at most 900,000 bytes. The script and the check fail over these (`manifest.mjs`).

## HTML and PDF

`build.mjs` turns the pages, in the order it names them, into one HTML file that holds everything and works
offline, in the colours of `Branding/palette.json` and following the system's light or dark theme. The PDF
is the same page printed by the browser: light, A4 landscape, each clip as a still with its steps in words.
Both go into `target/guide/`, which git ignores. A link to an anchor that does not exist stops the build.
The workflow `.github/workflows/guide.yml` builds both on every push to `main` and keeps them with the run.

## Packages, and why each

| package | what for |
| --- | --- |
| `playwright-core` | Drives the headless browser that takes the pictures and prints the PDF. |
| `marked` | Reads the Markdown for the HTML. It has no dependencies of its own. |
| `@fontsource-variable/inter`, `@fontsource/ibm-plex-mono` | The studio's two faces, inside the HTML and PDF so they look the same offline. The versions the screens use, under the SIL Open Font License. |
