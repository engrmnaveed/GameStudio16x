<p align="center">
  <img src="Branding/Lockup.png" width="540" alt="GameStudio16x by 16X Brains">
</p>

# GameStudio16x

A desktop app where you see your game run, steer the coding agent that builds it, and review what changed.

GameStudio16x is a project by Muhammad Naveed Akram, developed under the [16X Brains](https://16xbrains.com/) banner.

> **Status: early, nothing to download yet.** Version 0.1, "see and run", is being built: open a project,
> see its problems, play it, run its playtests with picture differences, look at the world at a frame. The
> [roadmap](docs/roadmap.md) says what is done, what is being built and what waits for a decision.

## What it is

You want a game and you direct a coding agent to make it. With a terminal and a browser tab you cannot
easily see what the agent changed, whether the game still works, or why it does what it does.
GameStudio16x is the place for that:

- **See the game run**, at any moment of the work.
- **Know whether it still works.** Playtests pass or fail, each with its state hash and its pictures, the
  old beside the new with the difference marked.
- **See what is wrong**, with the file, the line and the engine's own hint.
- **Understand why the game did something**: what exists at a frame, what happened, what was refused and
  why.
- Later versions: **talk to your agent** (Claude Code or Codex) inside the studio, and **review its
  changes** with the evidence beside them.

It is a studio for building games with an agent. It is not an editor in which you place every object by
hand, and it is not an engine.

## How it works

Files are the truth. A game is a folder of files, and the studio shows what is in them and what the
engine's own commands say about them. It keeps no hidden state about your game, and it runs the same
commands your agent runs, so you and the agent always see the same project.

Its first way to build a game is [rwgpuengine](https://github.com/engrmnaveed/rwgpuengine), an open-source
engine made for coding agents: a game is text files, and the engine is a command line that checks, runs,
draws and inspects them, with the same result on every machine. Everything in the studio that knows this
engine sits behind one boundary, so that other ways to build can follow.

Your projects stay on your machine. The studio never sees or stores your agent's credentials.

## Read more

- [PRD.md](PRD.md): the product, its screens, its releases and how each is accepted.
- [docs/roadmap.md](docs/roadmap.md): the plan and its progress.
- [docs/decisions/](docs/decisions/README.md): how it is built, each choice with its measured numbers.
- [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md): how to work on it.
- [SECURITY.md](SECURITY.md): how to report a vulnerability.

## Licence

[Apache-2.0](LICENSE).
