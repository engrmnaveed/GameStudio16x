# GameStudio16x user guide

GameStudio16x is a desktop app where you see your game run and check that it still works. You direct a
coding agent that builds the game. The studio shows you what the game does after each change, so you do
not have to read the game's files or a terminal to follow the work.

> **Status: early.** Version 0.1, "see and run", is being accepted. The [quick start](quick-start.md) says how
> to install a release, when there is one, or build the app from source. It passes its acceptance test on
> macOS; Windows and Linux have not run it yet. The
> Agent area can start Claude Code or Codex, and has not yet been run with either installed.
> [What comes next](how-it-works.md#what-comes-next) says what is planned.

## Start here

**[Quick start](quick-start.md)**: install or build the app, give it an engine, open a project. About two minutes of
reading.

## Your jobs

| you want to | read | the screen |
| --- | --- | --- |
| see the game run, now | [See the game run](see-the-game-run.md) | Live view |
| know what is wrong, and where | [What is wrong, and where](what-is-wrong.md) | Problems |
| know whether it still works after a change | [Does it still work?](does-it-still-work.md) | Playtests |
| understand why the game did something | [Why did the game do that?](why-did-the-game-do-that.md) | World |
| tell your agent what to do next, and allow what it asks | [Work with your agent](work-with-your-agent.md) | Agent |
| review what changed, and accept it or put it back | [Review what changed](review-what-changed.md) | Changes |
| know what the engine cannot do yet, tell it, and move to a newer one | [The engine, its limits and newer versions](the-engine.md) | Engine |

Then, when you want to know more:

- [How it works](how-it-works.md): where the facts come from, what the studio writes and where, and what
  never leaves your machine.
- [Common questions](questions.md).

## The window

Open a project and the studio shows one window for it.

![The window of River Town after a change: on the left the areas Live view, Problems, Playtests and World, with 4 fail beside Playtests, then Agent, Changes with 1 beside it and Engine; Timeline at the foot, under Later. In the middle, the screen in view. At the foot, 4 of 7 playtests fail, No problems, and the last change, prefabs/house.toml.](images/playtests-failed.png)

*Recorded answers: River Town, the engine's example game, after a colour was changed.*

- **On the left, the areas.** Live view, Problems, Playtests, World, Agent, Changes and Engine work.
  Timeline has its place at the foot, under **Later**: it comes in a later version. A number beside an area
  tells its state in words, such as `4 fail`, or beside Changes, how many files wait for your review. Point
  at an area to read what it holds. The arrow keys move between the areas, and `⌘1` to `⌘7` (`Ctrl+1` to
  `Ctrl+7` on Windows and Linux) show one. Click **← All projects** to go back to Home.
- **In the middle, the screen in view.** Its title says first what is true, with its sign, such as
  `✕ 3 errors` or `4 files wait for your review`, and then, smaller, the proof: how long the check took,
  since when.
- **At the foot, one line of evidence:** how many playtests pass or fail, how many problems there are, and
  the file that changed last. Click the first two to go to their screens.

The studio follows the system's light or dark theme. A word of the studio's own, such as *engine*, can carry
a small **?** beside it: press it for one sentence on what the word means.

## Words

| word | what it means here |
| --- | --- |
| **project** | A folder of files that is one game. |
| **engine** | The program that runs, checks and draws the game. The studio's first is [rwgpuengine](https://github.com/engrmnaveed/rwgpuengine). |
| **way to build** | An engine together with what the studio knows about its files and commands. There is one today. |
| **scene** | A file that sets up one part of the game: the ground, what is in it and what happens. |
| **prefab** | A reusable thing a scene places, such as a house. |
| **entity** | One thing in the game's world at a moment: a house, a road, a button. |
| **frame** | One step of the game's clock. The same input gives the same game at the same frame. |
| **playtest** | A file in the project that plays the game by itself and then checks what must be true. |
| **state hash** | A short code, such as `7641be113609588e`, made from everything in the game at a frame. The same code means the same state. |
| **reference picture** | A picture kept in the project of how a frame should look. |

## About the pictures

The pictures and clips here are the app's real screens, made by a script. Most show answers recorded from
the engine on its example game River Town, not a live project. Each picture says what it shows. The
[pipeline](tools/README.md) that makes them is part of the repository.

---

Next: [Quick start](quick-start.md).
