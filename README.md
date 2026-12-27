<p align="center">
  <img src="Branding/Lockup.png" width="540" alt="GameStudio16x by 16X Brains">
</p>

# GameStudio16x

> **Development discontinued on 2026-12-27.** GameStudio16x remains available as an Apache-2.0
> research prototype. The [unsigned beta](https://github.com/engrmnaveed/GameStudio16x/releases/tag/v0.2.0-beta.1)
> was the only release. No maintenance, security updates or further releases are planned.

GameStudio16x let a game designer watch a game run, see why a playtest failed and accept or undo
a coding agent's changes. Muhammad Naveed Akram developed it under the [16X Brains](https://16xbrains.com/) banner.

## Why development ended

We built the studio around [rwgpuengine](https://github.com/engrmnaveed/rwgpuengine#why-development-ended).
When the engine project ended, we shifted our small-game research to purpose-built Rust. That changes
what the studio can show. For example, the playtest screen can compare two pictures because the
engine knows how to replay a game and draw a particular frame. A standalone Rust program has no
standard command for either operation.

We ran the studio's [project detector](crates/ways/src/lib.rs) on all 12 examples in the engine's
final source tree. It recognized **12 of 12**. It did not recognize the standalone Rust
experiment in that same tree. The studio has one adapter, which looks for `rwgpu.toml`. Supporting
the new games would mean defining how each exposes its state, failures and pictures. We chose
to put that work into the games and their own tests.

The [engine study](https://github.com/engrmnaveed/rwgpuengine/blob/101a0432b15247531d247c189dc66f275406a975/docs/experiments/2026-12-27-direct-rust.md)
illustrates why we want to try this. Four Coin Vault replays took **193.59 µs** in the general
simulation and **0.54 µs** on a fixed Rust board. The board matched the checked gameplay state
but omitted general services. Only 74 of 790 steps attempted movement. Both times are for game
logic alone on one Mac. They tell us nothing about the speed of the desktop app or a coding agent.

## What worked

On an Apple M5 Pro, all five macOS acceptance runs passed **27 checks each**. River Town started
with seven passing playtests. Repainting a building broke four, and the studio showed the picture
differences. A mistake appeared in Problems after a median **75 ms** and cleared **74 ms** after
the fix. The review workflow used a simulated agent. Real Claude Code and Codex sessions and
equivalent Windows and Linux acceptance runs remained unverified.

[Read the measurements, method and limits](docs/decisions/0010-end-development.md) or
[browse the historical roadmap](docs/roadmap.md).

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

## What the beta can do

- **See the game run**, at any moment of the work.
- **Know whether it still works.** Playtests pass or fail, each with its state hash (a short code of the
  game's whole state) and its pictures, the old beside the new with the difference marked.
- **See what is wrong**, with the file, the line and the engine's own hint.
- **Understand why the game did something**: what exists at a frame, what happened, what was refused and
  why.
- **Review changes by request.** The studio can restore the previous files or keep the new ones.

## How it works

Files are the truth. A game is a folder of files, and the studio shows what is in them and what the
engine's own commands say about them. It runs the same commands your agent runs, so you both see the same
project. Your projects stay on your machine, and the studio never sees or stores your agent's credentials.

The [engine adapter](crates/ways/src/rwgpuengine/) runs the engine's command line, reads its
JSON and starts its web player for Live view. See [how it works](docs/guide/how-it-works.md).

## Reproduce the beta

The [beta release](https://github.com/engrmnaveed/GameStudio16x/releases/tag/v0.2.0-beta.1) preserves
the original downloads for macOS, Windows and Linux. The [quick start](docs/guide/quick-start.md)
includes the original Homebrew instructions. To repeat the tests from source, use the
[matching engine revision](CONTRIBUTING.md#the-engine-for-development).

## Read more

- [PRD.md](PRD.md): the product, its screens, its releases and how each is accepted.
- [docs/roadmap.md](docs/roadmap.md): the plan at closure.
- [docs/decisions/](docs/decisions/README.md): how it is built, each choice with its measured numbers.
- [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md): how to work on it.
- [SECURITY.md](SECURITY.md): how to report a vulnerability.

## Licence

[Apache-2.0](LICENSE).
