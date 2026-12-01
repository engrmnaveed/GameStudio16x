<p align="center">
  <img src="Branding/Lockup.png" width="540" alt="GameStudio16x by 16X Brains">
</p>

# GameStudio16x

A desktop app where you see your game run, steer the coding agent that builds it, and review what changed.

GameStudio16x is a project by Muhammad Naveed Akram, developed under the [16X Brains](https://16xbrains.com/) banner.

> **Status: pre-release.** Version 0.2.0-beta.1 is the first download to try: open a project, see its
> problems, play it, run its playtests with picture differences, look at the world at a frame, start a coding
> agent in it and review what it changed. It passes its acceptance run on macOS; Windows and Linux have not
> run it yet, and Claude Code and Codex have not been run in the studio. The [roadmap](docs/roadmap.md) says
> what is done, what is being built and what waits for a decision.

**[User guide](docs/guide/README.md)** · [Quick start: install or build it, and open a game](docs/guide/quick-start.md)

## How it looks

A playtest plays the game by itself and checks the result. When one fails, the studio shows the picture it
should have drawn, what it draws now, and the difference:

![A short clip: all seven playtests pass. A colour changes and four fail. One is opened and its reference picture, what the game draws now and the difference are compared with a flip button.](docs/guide/clips/playtest-fails.gif)

*Recorded answers from the engine's example game, River Town, after a colour was changed.
[What happens, in words](docs/guide/clips/playtest-fails.txt).*

Live view runs the game in the window:

![Live view: the game River Town with four houses, a well, a road and a farm, and the player's own controls, frame number and state hash.](docs/guide/images/live.png)

*A running copy of River Town, drawn by the engine's CPU renderer, replaying one of its playtests. The
studio around it is on recorded answers.*

Problems names the file, the line and the engine's own hint:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/guide/images/problems.png">
  <img src="docs/guide/images/problems-light.png" alt="Problems with three errors: unknown prefab hause in scenes/valley.toml, with the hint did you mean house and the marked line.">
</picture>

*Recorded answers: a wrong name typed into one of River Town's scene files.*

## What it is

You want a game and you direct a coding agent to make it. With a terminal and a browser tab you cannot
easily see what the agent changed, whether the game still works, or why it does what it does.
GameStudio16x is the place for that:

- **See the game run**, at any moment of the work.
- **Know whether it still works.** Playtests pass or fail, each with its state hash (a short code of the
  game's whole state) and its pictures, the old beside the new with the difference marked.
- **See what is wrong**, with the file, the line and the engine's own hint.
- **Understand why the game did something**: what exists at a frame, what happened, what was refused and
  why.
- Later versions: **talk to your agent** (Claude Code or Codex) inside the studio, and **review its
  changes** with the evidence beside them.

It is a studio for building games with an agent. It is not an editor in which you place every object by
hand, and it is not an engine.

## How it works

Files are the truth. A game is a folder of files, and the studio shows what is in them and what the
engine's own commands say about them. It runs the same commands your agent runs, so you both see the same
project. Your projects stay on your machine, and the studio never sees or stores your agent's credentials.

Its first way to build a game is [rwgpuengine](https://github.com/engrmnaveed/rwgpuengine), an open-source
engine made for coding agents: a game is text files, and the engine is a command line that checks, runs,
draws and inspects them, with the same result on every machine. Everything in the studio that knows this
engine sits behind one boundary, so that other ways to build can follow. More in
[the guide](docs/guide/how-it-works.md).

## Install

Releases are on the [Releases page](https://github.com/engrmnaveed/GameStudio16x/releases); the first,
0.2.0-beta.1, is a pre-release. Their downloads are not signed, and each release says how to open them on
macOS, Windows and Linux and where to get the engine. To work on the studio,
[build it from source](docs/guide/quick-start.md).

On a Mac, the release's one command installs the app without the warning macOS shows the first time. Homebrew
is a second way:

```bash
brew tap engrmnaveed/tap
brew trust engrmnaveed/tap
brew install --cask engrmnaveed/tap/gamestudio16x
```

Homebrew 6 and later load casks only from taps you trust, so the first two commands are needed once. What
Homebrew downloads carries the download mark, so macOS blocks the first launch until you allow it once in
**System Settings → Privacy & Security**; the cask says how.

## Read more

- [PRD.md](PRD.md): the product, its screens, its releases and how each is accepted.
- [docs/roadmap.md](docs/roadmap.md): the plan and its progress.
- [docs/decisions/](docs/decisions/README.md): how it is built, each choice with its measured numbers.
- [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md): how to work on it.
- [SECURITY.md](SECURITY.md): how to report a vulnerability.

## Licence

[Apache-2.0](LICENSE).
