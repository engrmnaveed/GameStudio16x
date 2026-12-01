# The guide's pipeline

The guide's words are the Markdown in `docs/guide/`, written by people. Everything else is made from them
and from the app by script: nothing here is drawn, retouched or edited by hand.

| command, from the repository's folder | what it does | needs |
| --- | --- | --- |
| `cargo xtask guide` | Checks that the pictures and clips are as new as what they were made from, and that the guide's and the README's links lead somewhere. The gate (`cargo xtask ci`) runs it. | Node, git |
| `cargo xtask guide pictures` | Takes every picture and clip again and writes `manifest.json`. | Node, ffmpeg, the engine, Chromium |
| `cargo xtask guide build` | Builds `target/guide/index.html` and `target/guide/GameStudio16x-guide.pdf`. | Node, Chromium |

When a screen, the recorded answers or these scripts change, take the pictures again, look at each of them
and every clip, and commit them with the change.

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

`node capture.mjs --only NAME` takes one of them while you work on it and leaves the manifest alone.

## How stale pictures are found

Pixels differ from one system to another, so they are not compared. `manifest.json` records a hash of every
input of a picture:

- the screens' source (`app/ui/src/`, without tests, the acceptance run and the desktop shell's calls,
  which never reach a browser), `index.html` and the Vite settings;
- the recorded answers and the project Live view plays;
- `capture.mjs`, `lib/` and `manifest.mjs`;
- the versions of the screens' packages and of Playwright.

It also records a hash of every picture and clip, so that one changed by hand is found. The check fails
when anything differs and says which files changed and which command to run.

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
