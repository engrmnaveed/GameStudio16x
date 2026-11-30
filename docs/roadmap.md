# GameStudio16x roadmap

This file is the durable record of the plan and its progress. Work can stop at any time, so any session
must be able to pick it up from here and from git alone. Progress is kept current in the same change as
the work.

The plan comes from the engine side's handover of 2026-11-30, published in the engine's repository under
[`docs/handoff/desktop-app/`](https://github.com/engrmnaveed/rwgpuengine/tree/main/docs/handoff/desktop-app).
On what the owner decided, the handover wins. On how the studio is built, this page and the
[decision records](decisions/README.md) win.

## Progress

Status key: `[x]` landed on `main` · `[~]` in progress · `[ ]` not started · **owner** waits for the owner.

**Resume here** — Phase C. On `main` (local, nothing pushed): the repository (B1), the contract with its
recorded answers (B2), the base of the screens (B3), the brand (B4), the standard files (B5), the desktop
shell with one command, and the decision records 0001 and 0003 to 0005. Running in sessions of their own,
each in a worktree under `.claude/worktrees/` on a branch `work/<name>`: the boundary and the core (C1,
`core`), the screens (C2 `ui-problems`, C3 `ui-playtests`, C4 `ui-world`), CI and the budgets (C5, `ci`).
Next for the architect, as each lands: review, merge, wire the shell's commands to the core, then the
acceptance run (D1). **Waiting for the owner:** whether to push under the name after the name check (see
below).

### Phase A. Study and measure

- [x] A1 Read the handover. Build the engine from source and run its examples with `--json`.
- [x] A2 Measure the shell, the live view and the UI framework. Records 0003, 0004, 0005. Left for the
      acceptance run, because the machine's screen was locked: the pace of frames and input in the frame.
- [x] A3 Check the name on GitHub, the registries, the stores, domains and trademarks. Result under
      [Waiting for the owner](#waiting-for-the-owner).
- [x] A4 Measure how the engine is started: a process per call.
- [x] A5 The owner's decisions of 2026-12-01, recorded in [PRD.md](../PRD.md) and under
      [Decided by the owner](#decided-by-the-owner).

### Phase B. Foundation

- [x] B1 The repository: `PRD.md`, `AGENTS.md`, the first decision record, the Cargo workspace, the gate
      (`cargo xtask ci`), the check that only the boundary names the engine, the check for paths.
- [x] B2 The contract between the core and the screens: the questions asked of a way to build, their
      answers as types, and the same answers recorded as files that the screens are built against.
- [x] B3 The base of the screens: the layout with every area in its place, the colours and type of the
      brand as tokens tested for contrast, the few shared parts every screen uses.
- [x] B4 `Branding/`: one script that draws the icon, the lockup and the social preview.
- [x] B5 The files every open-source app of the firm has: security page, contributing page, issue forms.

### Phase C. Build 0.1, see and run

- [~] C1 The boundary and the core: find the engine, run its commands, read its JSON (layout 2 only, and
      refuse another with a clear line), turn a changed file into fresh problems in under a second, start
      and stop the live view.
- [~] C2 Home and Problems. A click on a problem opens the file at the line, to read.
- [~] C3 Playtests: passed or failed, state hashes, the reference picture beside the new one with the
      difference marked. Run one, run all.
- [~] C4 World and Live view: the game playable in the window; the entities at a frame with their
      properties; a click on the picture selects the entity under it.
- [~] C5 CI on macOS, Windows and Linux. `budgets.toml` checked in CI. A run of the built app that opens a
      project by itself and writes down what it showed, for the acceptance test.

### Phase D. Accept 0.1

- [ ] D1 Wire the screens to the core. Run the acceptance test below on macOS, and on Windows through CI.
- [ ] D2 Record the download, the first window and memory at rest. They become the budgets.
- [ ] D3 An audit of 0.1 against its acceptance test by a session that built none of it.
- [ ] D4 Changelog for 0.1.0. Report to the owner. Propose 0.2.

## What phase A found

Measured on an Apple M5 Pro, macOS 27.2, engine 0.1.0 at commit `a9a9524`, on 2026-12-01.

| what | number |
|---|---|
| Build of the engine, `cargo xtask dist` | 42 s |
| The engine's program, and its web player | 2,418,416 bytes, and 743,981 bytes of wasm |
| River Town, `test --json` | 7 of 7 pass. `town` ends in state `7641be113609588e`, as the handover says. |

One call of the engine, the start of the program included, median of 20 runs on River Town:

| call | ms |
|---|---|
| `version` | 2.8 |
| `check` | 5.4 |
| `inspect` at frame 71 | 8.3 |
| `inspect` at frame 800 with the event log | 32.9 |
| `shot` at frame 71, at frame 346 | 18.7, 28.1 |
| `run` of 349 frames | 14.0 |
| `test`, all seven playtests | 96.4 |

So a process per call is enough for 0.1: a changed file can show fresh problems in about 6 ms plus the
time to notice the change. No pool, no session.

Four things the handover does not say, found by running the engine:

1. `serve` has no `--json`. It prints one line for people. The studio picks the port itself and asks the
   address until it answers, so it reads no text meant for people.
2. The web player shows its frame and state hash on its page and tells an embedding page nothing. The
   studio cannot follow the frame of the live view. In 0.1 the World screen chooses its own frame. This is
   the first candidate for a report to the engine in 0.2.
3. `test` writes the new picture and the difference into `out/tests/` inside the project. That folder is
   the engine's. The studio reads it and never writes there.
4. `shot --out` takes any path, so the studio's own pictures stay in the studio's cache, outside the
   project.

Neither `claude` nor `codex` is installed on the machine where 0.1 is built. That matters for 0.2.

## Who builds what

The lead architect plans, decides on measured numbers, lays the foundation, reviews and integrates. Each
package below runs as a session of its own, on the model that fits the work, all at extra-high effort.

| package | model | why |
|---|---|---|
| A2 shell and live-view measurements | Sonnet 5.5 | Building three small apps and timing them is careful, mechanical work. |
| A3 name check | Sonnet 5.5 | A search with a judgement at the end. A wrong "free" costs more than the run. |
| B1 to B3 foundation | the architect, Fable 5.2 | Every boundary and the look of every screen is set here. |
| B4 branding script | Sonnet 5.5 | Bounded, visual, a script and three pictures. |
| B5 repository files | Haiku 5.5 | The firm's pattern exists. This is filling it in. |
| C1 the boundary and the core | Opus 5.5 | Everything else stands on it. Parsing, processes, timing, failure cases. |
| C2, C3, C4 the screens | Sonnet 5.5, one session each | Each screen is specified, with recorded answers to build against. |
| C5 CI, budgets, the run for acceptance | Sonnet 5.5 | Configuration and scripts on three systems. |
| D1, D2, D4 integration | the architect | The pieces meet here. |
| D3 audit | Opus 5.5 | Fresh eyes on the acceptance test before 0.1 is called done. |

## Shape of the code

Tauri, the engine's web player in a frame of the window, a process per call: records 0001, 0003, 0004.

```text
crates/studio_core/   the studio's own model: projects, problems, playtests, the world at a frame.
                      It asks a way to build its questions. It names no engine.
crates/ways/          the boundary of "ways to build". The one place that names the engine.
app/src-tauri/        the desktop shell: the window, and the commands the screens call.
app/ui/               the screens.
Branding/             the script and the pictures it draws.
docs/                 this roadmap, the decision records, the measurements.
budgets.toml          the studio's budgets, checked in CI.
```

Rules that the gate checks, from the first commit:

- Only `crates/ways/` names the engine or its command. Everything else asks the boundary.
- The studio writes inside a project only under `.gamestudio16x/`. It never writes an engine file.
- No absolute path of anyone's machine in a file or a commit message.

## 0.1: see and run

Open a project. Problems, live view, playtests with picture differences, the world at a frame. No agent
yet. The layout already holds the places for what comes later, empty: Agent, Changes, Timeline, Engine,
and the areas the engine's plan will fill (templates, budgets, files, map, look, game code).

Accepted when, on macOS and Windows:

- [ ] River Town opens, plays, and all seven playtests show as passed with the state hashes that
      `test --json` prints.
- [ ] A mistake typed into a scene file appears in Problems within one second, with the engine's hint,
      and disappears when it is fixed.
- [ ] A playtest made to fail shows the old and the new picture and the difference between them.
- [ ] The studio writes nothing into the project's engine files, and no file of its own outside its
      folder.
- [ ] No code outside the boundary names the engine's command.
- [ ] Numbers are recorded for the download, the first window and memory at rest, and are the budgets.

## 0.2: agents built in, review, and reports

The bridge (a small MCP server hosted by the studio, eight tools at most). Claude Code and Codex by their
command lines. The Claude desktop app through the bridge. The Agent and Changes screens. Reports to the
engine, workarounds, the update prompt. Its acceptance test is the handover's, part 2 and the dry run of
part 3. Planned in detail when 0.1 is accepted.

It needs from the owner: `claude` and `codex` installed and signed in on the build machine, and the
answer to how a report proves its channel (the handover's Q22, with a GitHub App to set up).

## 0.3: templates and several engines

A gallery of the engine's templates by kind. Several engine versions side by side. Moving a project to a
new engine version with its playtests as the safety net. Sharing a game. Planned when 0.2 is accepted.

## Decided by the owner

On 2026-12-01, asked by the architect after the plan was written:

| question | decision |
|---|---|
| How does work land in the public repository? | The architect merges reviewed work into `main` and pushes when the gate passes, once the name check is clean. |
| Who is the producer, which systems first, what may a person edit by hand, does the studio run an agent with a key of its own? | As the handover recommends. They are written into [PRD.md](../PRD.md). |
| How far does this run go? | 0.1 complete and audited, then a stop for the owner's review before 0.2. |
| The credit line. | The form DiskUse16x uses, as it stands in the README. |

## Waiting for the owner

| question | recommendation | needed for |
|---|---|---|
| Push under the name GameStudio16x? The check of 2026-12-01 found the exact names free everywhere it looked: GitHub, crates.io, npm, PyPI, Homebrew, the app stores, and the `.com`, `.dev`, `.io` and `.app` domains; no trademark holds the full name. It also found that "Game Studio" already names game-making software (Conitec's Gamestudio, the editor of the Stride engine, a plugin for Codex by OpenAI), and that another maker of developer tools uses "16x". It is a search and not legal advice; some registers were not searched. | Push. The family name sets it apart, and DiskUse16x already ships under it. A lawyer's view before money is spent on the name. | the first push, and with it Windows and Linux in CI |
| How a report proves its channel (the handover's Q22). | The handover's three layers: a GitHub App files the issue, the installation signs the report, the engine reproduces before it trusts. | 0.2 |
| `claude` and `codex` installed and signed in on the build machine. | Install both before 0.2 starts. | 0.2 |

## Working agreement

- Choose on measured numbers. Write the options, the numbers and the reason into a decision record.
- An owner-level decision is proposed with a recommendation and never made silently.
- The repository is public and every push publishes. Stage files by name.
- Commits carry the repository's configured identity only, with no co-author or "generated with" lines.
- Do not build a screen that no accepted release needs. A place in the layout is not a screen.
- Run the gate before every commit: `cargo xtask ci`.

## How to resume

Read **Resume here**, then `AGENTS.md`, then the decision records. The engine for development is a local
build whose path is given to the studio in one place, never written into the repository.
