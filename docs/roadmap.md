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

**Resume here** — Phase D, with phases E and F started beside it (the owner's direction of 2026-12-01:
do not stop at 0.1; guides, clips and the README in advance; use the other models for the building).
On `main` and pushed: everything of phases A to C, the shell's commands on the core, CI and the budgets,
and the acceptance run (`cargo xtask accept`), **which passes on macOS** (2026-12-01). It needs the app as
it ships: `npm --prefix app/ui run build`, then `cargo build --release -p gamestudio16x --features
tauri/custom-protocol` (or `tauri build`). A plain `cargo build` makes a development build that shows the
screens from the dev server's address; that was why the window never sent its first note, and such a
build now refuses the run in one line. Left for D1: the run on Windows through CI (CI runs the acceptance
on macOS only, until a run by hand passes on Windows). CI is green on the three systems (C5, `68b1bc0`;
`main` green again on `28cba54`, with a second try for the bundler's flaky downloads). Phase E is merged (`b2100ec`): the user guide, its pictures and
clips, the README, and a gate step that fails when the pictures are older than the screens. D2 is done
(2026-12-01): first window 346.5 ms, memory at rest 205.6 MiB with a project open, Live view at about 60
frames a second, and a click and a key reach the game; those two limits are checked at a release, not in
CI (D4). Next: D3, the audit. Phase F's four packages are on `main`: F1, the bridge (`bb3052d`), F3,
changes (`4c8b5c6`), F2, the agents (`2034f10`), and F4, reports (`d91ddd2`, with the screens' JavaScript
limit moved to 390,000 and the move as AGENTS.md's second exception). F2 is proven against a made-up agent
only, now also end to end in the built app through the real bridge by the acceptance run's second part
(`cargo xtask accept --part 0.2`, see CONTRIBUTING; since `fe00f27` it also covers F4's first join: a
limit the agent records, its small project, its draft, one per fingerprint, nothing sent), and F4's channel against a stand-in: 0.2's acceptance test (the handover's part 2) waits for the
owner (F5). `--bridge` with no project (from the agent's folder) is merged (`4e3b3bd`); the recorded
backend's two faults are fixed (`ecf361b`). A call to the engine could wait its whole limit when another
process inherited its pipe on macOS; proven and fixed (`08e78d9`); the agents crate's twin is fixed too (`3339c57`). A retake of the guide's pictures
rewrites only what looks different (`0c8945d`); only the Live view clip changes on every full retake. F4's
two joins are merged: a report from a limit an agent recorded, and a workaround's replacement offered
to the agent (both on the producer's click, `7bf9cdc`). A refused caller of the bridge reads the refusal,
not a reset (`e3bd5d8`), and closing a project waits 2 s at most for its bridge to stop (`23a83bb`). The macOS download is 4,637,099 bytes after 0.2 (limit 5,100,000, `2da641e`). Every decision the
packages need is under [Decided by the architect for 0.2](#decided-by-the-architect-for-02).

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

- [x] C1 The boundary and the core: find the engine, run its commands, read its JSON (layout 2 only, and
      refuse another with a clear line), turn a changed file into fresh problems in under a second, start
      and stop the live view. A mistake reaches the callback in 74 ms median, 79 ms p95
      ([0002](decisions/0002-watching-files.md)).
- [x] C2 Home and Problems. A click on a problem opens the file at the line, to read.
- [x] C3 Playtests: passed or failed, state hashes, the reference picture beside the new one with the
      difference marked. Run one, run all.
- [x] C4 World and Live view: the game playable in the window; the entities at a frame with their
      properties; a click on the picture selects the entity under it.
- [x] C5 CI on macOS, Windows and Linux; `budgets.toml` checked by `cargo xtask budgets`. Green on the
      three systems (PR 2, run 46653894450, merged in `68b1bc0`); the Windows installer and the Linux
      `.deb` have limits; the AppImage is dropped, not postponed, until someone asks for one (its bundling
      downloads tools that failed the build again and again); the acceptance run is on in CI for macOS (both parts)
      and off for Windows and Linux until a run by hand is seen to pass there.

### Phase D. Accept 0.1

- [~] D1 The shell's commands are on the core and `cargo xtask accept` exists. **It passes on macOS**
      (2026-12-01): a mistake in Problems in 72 to 88 ms, the fix in about 70 ms (the first window: D2). The
      window had been loading the dev server's address: a plain `cargo build` leaves out Tauri's
      `custom-protocol`, so the screens were never inside the program. Three races in the run's own
      checks were behind it and are fixed. Left: the run on Windows, through CI.
- [x] D2 Record the first window and memory at rest on macOS (the download is recorded: the `.dmg` budget).
      They become budgets. Also take what phase A left: the pace of frames in Live view, and input
      reaching the game in the frame. First window 346.5 ms (median of 10, limit 400), memory at rest
      205.6 MiB with River Town open (median of 3, limit 240), Live view about 60 frames a second, and a
      click and a key reach the game in the frame once the window is in front. Method in
      [0003](decisions/0003-the-shell-is-tauri.md). Nothing checks these two limits yet.
- [~] D3 An audit of 0.1 against its acceptance test by a session that built none of it. Done by the lead
      for 0.1 and 0.2 together, on the owner's word: [docs/audits/0.2.md](audits/0.2.md) (pull request 5).
- D4 became phase G: 0.1 and 0.2 are released together as 0.2.0.

### Phase E. Guides, pictures, clips, README

Words for the people who use the studio, kept current by a pipeline and not by hand.

- [x] E1 The user guide: Markdown under [`docs/guide/`](guide/README.md) that reads well on GitHub. A
      quick start, then one page per job of the producer (see the game run, what is wrong, does it still
      work, why did it do that), then "how it works" and common questions. Says only what the built app
      does. Update its status lines when 0.1 is tagged or Windows passes.
- [x] E2 One script builds the guide's HTML and PDF from the same Markdown: `cargo xtask guide build`
      (3.2 MB of HTML that works offline, a PDF of 31 pages).
- [x] E3 Pictures and short clips of the screens, made by a script that drives the screens on the recorded
      answers in a headless browser (`cargo xtask guide pictures`): 11 pictures (630 KB in all) and 4 clips
      of 12 to 17 s (140 to 380 KB each). Live view's are of the real engine. Never taken by hand. Captions
      as text beside each clip.
- [x] E4 The README with pictures, a short "how it looks", and the guide linked near the top.
- [x] E5 The pipeline: the gate fails when the pictures are stale against the screens, the recorded answers
      or the script (a hash of the inputs, not the pixels; the HTML and PDF are built, not committed), and
      `guide.yml` builds both on a push to `main`. A change that alters a screen refreshes the guide in the
      same change (a rule in `AGENTS.md`). Publishing the HTML on a site waits for the owner.

### Phase F. 0.2: agents built in, review, reports

Each package is one session on a branch of its own. Each writes the decision record its row names.

- [x] F1 The bridge (record 0006): the tool server an agent connects to, and "what the producer is
      looking at". On `main` (`bb3052d`): MCP written here, both eras of the protocol, nine tools, the
      pass-through, the call log. An agent's `test` takes turns with the studio's own runs of the
      playtests, so it never runs beside a snapshot's (`work/bridge-lock`). `--bridge` with no project
      works on the project of the agent's folder, so Claude Code is set up once per machine; the Claude
      desktop app stays once per project. `docs` offers a topic when the engine's takes one
      (`work/bridge-follow`). A refused caller (busy, too large) reads the refusal, not a reset
      (`work/bridge-refusals`). Stopping the bridge waits 2 s at most, even when the connection that
      wakes it fails (`work/bridge-stop`). Not yet walked with the Claude desktop app or Claude Code,
      nor on Windows and Linux. Reference: [bridge.md](bridge.md).
- [x] F2 Agents started by the studio (record 0007): the adapter for Claude Code and the adapter for
      Codex, tested against a made-up agent that speaks the same stream; then the Agent screen. Proven
      against a made-up agent; the real ones wait for the owner (F5, and
      [the checklist](agents-checklist.md)). Built on F1 (`bridge.json` layout 1, the bridge's call log,
      its record of what the producer is looking at) and on F3 (`OpenProject::request_started` and
      `request_ended` at each end of a request; a request whose first snapshot fails is not sent).
      The acceptance run's second part walks 0.2's chain in the built app with the made-up agent: a
      request from the Agent screen, the real bridge's `check` and `looking_at`, a permission allowed,
      the change in Changes under its request with the playtests before and after, reject byte for byte,
      a second request accepted; nothing left running, no token kept (`cargo xtask accept`, CONTRIBUTING).
      The audit's B1 and R5 are done on `work/login-path`: once at start on macOS and Linux the studio asks
      the login shell for its `PATH` (5 s limit, marked output, the installers' folders as the fallback),
      finds the agents and the engine on it and gives it, and nothing else of the shell's, to the agent;
      an agent's program can be chosen by hand; the acceptance run starts the app with a bare environment,
      as the Finder does. The conversation lives in memory only (a test says so), and the Agent screen
      says it; the requests' words already stay with the snapshots.
- [x] F3 Changes (record 0008): the studio's own snapshots, playtests on both sides, accept and reject;
      then the Changes screen. On `main` (`4c8b5c6`). A snapshot of River
      Town takes 107 ms, 99 of them the engine's playtests; listing changes 0.7 ms. The agents package
      calls `OpenProject::request_started` and `request_ended`.
- [x] F4 Reports to the engine (record 0009): the report and its screen, the fingerprint, workarounds
      and their marks, noticing a newer engine and moving a project to it; then the Engine screen and the
      dry run of the handover's part 3. On `main` (`d91ddd2`): `cargo xtask dry-run` passes its eight steps
      (steps 2, 4 and 5 prove only the stand-in on the engine's side, which does not exist yet); three
      drafts of reports in `docs/reports/`, filed by nobody. Left for the owner (F5): the channel's proof,
      and whether the drafts are filed. The architect's conditions on the move are met: it saves with
      F3's snapshots, shows on Changes as the studio's own change, puts back every file byte for byte
      (tested), says the program serves every project of the way, and Home and Engine say when a
      project asks for another engine version. The joins with F1 and F2 are merged (`7bf9cdc`): a report
      from a limit the bridge's `report_limit` recorded, and the workaround's replacement offered to the
      agent as a request the producer sends (0009, amended). Not run with a real agent (F5). The audit's
      R1 and R2 are fixed on `work/reports-audit`: on Windows an address over 2,000 bytes goes by the
      clipboard, and the watch asks a source off this machine only once the person turns it on.
- [ ] F5 **owner** The two agents installed and signed in on the build machine; the answer on how a
      report proves its channel. Without them F2 is proven only against the made-up agent, and F4 sends a
      report by opening the browser with the text filled in.

### Phase G. The first release: 0.2.0, a pre-release first

The first public release holds 0.1 and 0.2. It is offered as a pre-release for the owner to test, unsigned
and saying so. Nothing is tagged until the architect says so.

- [ ] G1 The audit ([docs/audits/0.2.md](audits/0.2.md)) merged; B1 (an agent started from a Finder-opened
      app gets the person's `PATH`, agents session) and B2 (licences: a dependency policy in CI and a file
      of third-party notices in the bundle, guide session) fixed and merged. R1 and R2 (reports session),
      R5 (agents session) as they land.
- [ ] G2 The UI and UX work merged: the `ux` session's stages, each a branch the integrator merges before
      the next starts, without changing what the studio does. The findings, the principles and the
      proposals that need the core are in [the review](design/ux-review.md) (P1 to P5, for the architect).
      - [~] Stage 0, the review and the tokens it needs (pull request 7).
      - [ ] Stage 1, the shell, the shared parts, Home and the first run.
      - [ ] Stage 2, the links of the loop, and the primary and dangerous actions.
      - [ ] Stage 3, each screen in turn: hierarchy, density, waiting and empty states, words, keys.
- [~] G3 `release.yml` merged and its dry run green on three systems (the CI session): a tag makes a draft
      pre-release, unsigned, with checksums, an `install.sh` for macOS, and the engine's archive per system.
      Built, with its checklist in [releasing.md](releasing.md); not yet run on GitHub.
- [ ] G4 The release's own pull request: the workspace version (0.2.0, as `0.2.0-beta.1` if the bundlers
      take it), the changelog's section, the guide's and README's status lines, and the notes' fixed part:
      unsigned and how to open it; the engine and where it is; what is not proven (the two real agents;
      the acceptance run only on macOS; memory at rest, 206 MiB with a project open). With it, from the
      audit: R3 (the number in the notes), R4 (the acceptance run by hand on a Windows runner if the
      workflow makes that cheap), S1 (the environment switches listed in `SECURITY.md`), S2 (the commit
      beside the version).
- [ ] G5 The release checklist on this machine: the gate, both parts of the acceptance run, and
      `cargo xtask accept --numbers` with the screen unlocked (asked of the owner under
      [Waiting for the owner](#waiting-for-the-owner)); no release over the first window's or memory's limit.
- [ ] G6 The integrator tells the architect G1 to G5 are done; the architect says tag; the tag
      `v0.2.0-beta.1` makes the draft; the architect reads it and publishes it as a pre-release; the owner
      tests it.
- [ ] G7 The owner's feedback; the vision and the roadmap re-aligned with the owner; the stable 0.2.0
      follows B3 (the two real agents) and, for macOS, the owner's signing certificate when it exists.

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
| D1, D2 and the merging of every later package | Opus 5.5, one session that stays | From 2026-12-01 the owner asks that the building and the merging run on the other models, and that the architect only decides. |
| E1 to E5 the guide, its pictures and clips, the README | Sonnet 5.5 | Careful writing and a script; the screens already run on recorded answers. |
| F1 the bridge, F2 the agents, F3 changes, F4 reports | Opus 5.5, one session each | New ground with failure cases; each on its own branch. |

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
- [x] Numbers are recorded for the download, the first window and memory at rest, and are the budgets
      (macOS; Windows and Linux have their downloads from CI and the rest not yet).

## 0.2: agents built in, review, and reports

The bridge. Claude Code and Codex by their command lines. The Claude desktop app through the bridge. The
Agent and Changes screens. Reports to the engine, workarounds, the update prompt. Its acceptance test is
the handover's: part 2, "0.2", and the dry run of part 3.

### Decided by the architect for 0.2

Decided on 2026-12-01 from what phases A to C measured and built. Each package confirms its row with
numbers in its decision record, and says so plainly if the numbers disagree.

| | decision | why, and what to measure |
|---|---|---|
| **The bridge** (0006) | The running studio hosts it: an MCP server over HTTP on 127.0.0.1, on a port the studio picks, with a token made at each start. `.gamestudio16x/bridge.json` in the open project tells an agent where it is. For an agent that only speaks standard input and output, `gamestudio16x --bridge PROJECT` is a small server in the same program that passes everything on to the studio's. | The studio must know what the agent does and must answer "what is the producer looking at", so the server lives where the window lives. Measure: steps for a producer to connect the Claude desktop app; time of one tool call against the engine's own time. |
| **Its tools** | Nine at most, named in plain words, each a thin cover over one command of the way to build: `check`, `run`, `test`, `shot`, `inspect`, `explain`, `docs`, `report_limit`, and `looking_at`. A tool returns the engine's JSON as it is. The way to build lists its tools with their descriptions and input, and runs them; the bridge names no engine. | Every tool definition costs the agent context: measure the size of the list in tokens. It reaches only the open project's folder and has no network tool. |
| **The protocol's code** | Measure the official Rust SDK for MCP against a small server written here (initialize, list tools, call a tool): crates added, build time, size. Take the smaller unless it is wrong. | Dependencies are kept few. |
| **Agents** (0007) | Started by their command lines and read as a stream, never through a key of the studio's own. An adapter does six things: is it installed and which version, is it signed in, start it in the project with the bridge connected and no other server, send a message, read what it says and does, pass a request for permission to the producer and the answer back, stop and resume. It asks the installed command what it offers and refuses a version it does not know with one clear line. | Neither agent is installed on the build machine. Build against a made-up agent that speaks the same stream, kept in the tests; verify with the real ones when the owner has installed them. |
| **Changes** (0008) | The studio's own snapshots under `.gamestudio16x/snapshots/`: the files the way to build says concern the game, stored by their content, with the playtests' results of that moment. Never git, and no git word on any screen. A snapshot is taken when the producer accepts, and at the start of each request to an agent. Changes are the files that differ from the last accepted snapshot, grouped by request. Accept makes a new snapshot. Reject puts the files back: the one time the studio writes a project's own files, and only on the producer's click. | A producer who has never used git must never meet it, and Windows may not have it. Measure: time and bytes of a snapshot of River Town; time to list changes. |
| **Reports** (0009) | As the handover's part 3 describes the studio's side. The way to build writes the report's text; the core computes the fingerprint, keeps the limits (a few a day, never one fingerprint twice, never without the producer's yes on the exact text) and the workarounds file. Until the engine's channel exists, a report is sent by opening the engine's new-issue page in the browser with the text filled in. Signing a report waits for the owner's answer. | The dry run of part 3 is the acceptance test: a test repository and a made-up engine release. |
| **Order** | F1 first to its interface, then F2 on it. F3 and F4 beside them. Each package adds its own files and changes shared ones (the model, the screens' state, the areas) as little as it can. | Four sessions at once must merge. |

### For the engine: what to report when 0.2 can report

Met while building 0.1. Each is a report of its own, with the smallest project that shows it.

1. The web player tells a page that embeds it nothing: not its frame, not its state. And it has no way to
   show only the game, without its own lists of problems and events.
2. `serve` has no `--json` and no sign that it is ready; with `--port 0` the port is told only in text.
3. A playtest that cannot load has no name and no reason of its own; the reasons come once per playtest
   at the top of the answer, with nothing saying whose they are.
4. Nothing answers "which entity is drawn at this pixel"; the studio guesses from rectangles.
5. `check FOLDER` looks up through parent folders for a project, so it can answer for an enclosing one.
6. `explain` of a topic it does not know exits with 2, the code for a bad command line.
7. A refusal because the project has errors has no field of its own.
8. No `--` separator: a value that starts with `-` cannot be passed safely.
9. A diagnostic's `column` does not say whether it counts characters or bytes.
10. On Windows, paths inside a project come in the JSON with `\` between their parts
    (`tests\refs\hamlet.png`). The studio turns them into `/` at the boundary, only where the system's
    separator is `\`; that is a workaround until the JSON says `/` on every system.
11. `docs` answers 95 to 100 KB, which may be more than an agent takes as one tool's output. The engine
    should offer an index and an answer per topic. (Whether it is too large is measured with the real
    agents, F5; the bridge never cuts an answer.)
12. The web player hangs with `?frames=0`.
13. The web player's Restart, while paused, does not draw the new start.

## 0.3: templates and several engines

A gallery of the engine's templates by kind. Several engine versions side by side. Moving a project to a
new engine version with its playtests as the safety net. Sharing a game. Planned when 0.2 is accepted.
A program per project: in 0.2 a move sets the program for every project of that way; 0.3 lets each project
keep its own.

## Decided by the owner

On 2026-12-01, asked by the architect after the plan was written:

| question | decision |
|---|---|
| How does work land in the public repository? | The architect merges reviewed work into `main` and pushes when the gate passes, once the name check is clean. |
| Who is the producer, which systems first, what may a person edit by hand, does the studio run an agent with a key of its own? | As the handover recommends. They are written into [PRD.md](../PRD.md). |
| How far does this run go? | 0.1 complete and audited, then a stop for the owner's review before 0.2. |
| The credit line. | The form DiskUse16x uses, as it stands in the README. |
| Push under the name GameStudio16x, after the name check? (Asked the same day, with the check's result.) | Yes. The exact names were free everywhere the check looked, and no trademark holds the full name. It also found that "Game Studio" already names game-making software (Conitec's Gamestudio, the editor of the Stride engine, a plugin for Codex by OpenAI) and that another maker of developer tools uses "16x". It was a search and not legal advice, and some registers were not searched. |

On 2026-12-01, later the same day:

| direction | what it changes |
|---|---|
| Do not stop at 0.1: keep building. | 0.2 starts beside the acceptance of 0.1 (phase F). |
| Guides as Markdown, HTML and PDF, short clips of the studio in use, a better README, each kept current by a pipeline. | Phase E. |
| The architect decides; the building and the merging run on the other models. | The table under "Who builds what". |

On 2026-12-01, at night:

| direction | what it changes |
|---|---|
| Release unsigned, with its limits said plainly, as DiskUse16x is; a Mac certificate later, Windows unsigned. | Phase G: 0.2.0 first as a pre-release. Signing waits for the certificate. |
| Improve the UI and UX now. | The `ux` session; G2. |
| Merges reach `main` by pull request on `macos`, `windows`, `linux` green, with no required review and no bypass. | The working agreement; CONTRIBUTING. |
| The lead does the audit of 0.1 and 0.2. | `docs/audits/0.2.md`; G1. |
| The owner tests the pre-release, then re-aligns the vision and the roadmap. | G6, G7. |

## Waiting for the owner

| question | recommendation | needed for |
|---|---|---|
| `claude` and `codex` installed and signed in on the build machine. | Install both. | F2's proof with the real agents |
| File the three report drafts in [`docs/reports/`](reports/README.md) on the engine's repository (the web player tells a page nothing; a playtest that cannot load has no name; Windows paths in JSON)? Each has its smallest project and its exact text; nothing was filed. | Yes, by hand, after the architect reads them: they are the first test of the report's form on the engine's side. | the engine's fixes for 0.2's workarounds |
| How a report proves its channel (the handover's Q22). | The handover's three layers: a GitHub App files the issue, the installation signs the report, the engine reproduces before it trusts. | F4's last step |
| Signing and notarising a release download. | Decided on 2026-12-01 at night: unsigned for now, said plainly; a Mac certificate later; Windows unsigned. | G7, for the stable release on macOS |
| The screen unlocked for about ten minutes on the build machine, for the release checklist's `cargo xtask accept --numbers` (a locked screen slows the web view about threefold). | Say when; the integrator runs it then. | G5 |
| A lawyer's view of the name, in the markets the owner cares about. | Before money is spent on the name. | nothing in the code |
| Publish the user guide's HTML as a site (GitHub Pages)? Today `guide.yml` builds the HTML and PDF on each push to `main` and keeps them with the run; nothing is published. To switch it on: Pages' source "GitHub Actions" and the repository variable `GUIDE_PAGES=true`. | The architect's to recommend; the guide says only what the built app does, and its status lines name what has not passed yet. | E, nothing in the code |

## Working agreement

- Choose on measured numbers. Write the options, the numbers and the reason into a decision record.
- An owner-level decision is proposed with a recommendation and never made silently.
- The repository is public and every push publishes. Stage files by name.
- Commits carry the repository's configured identity only, with no co-author or "generated with" lines.
- Do not build a screen that no accepted release needs. A place in the layout is not a screen.
- Run the gate before every commit: `cargo xtask ci`.
- `main` is protected (the owner's rulesets of 2026-12-01): it is never deleted, force-pushed, amended or
  rebased; a mistake on it is fixed forward. A change reaches it only by a pull request with `macos`,
  `windows`, `linux` green; no review is required and nobody bypasses the rule, the owner included. The
  integrator opens one pull request per reviewed branch (or one for a batch that belongs together) after
  the gate with and without the engine and the acceptance run on its machine, says in it what it
  checked, and merges it with `gh pr merge --merge` when the three are green (the owner's word of
  2026-12-01, night). Pull requests are kept small; when two touch the same files, one is merged and
  `main` is brought into the other before it runs again.
- A session's own ground is its own to change. The CI session's is tests, CI files and `xtask`; it may
  also fix alone a product fault that shows only on Windows or Linux when the change stays inside one
  crate, changes no type in `model.rs` and no behaviour on macOS, and is about 30 lines. Anything larger,
  anything in the contract or in `app/ui`, goes to the integrator, who decides where the roadmap and the
  decision records already answer, and otherwise asks the architect, or writes the question under
  [Waiting for the owner](#waiting-for-the-owner) when it is the owner's.

## How to resume

Read **Resume here**, then `AGENTS.md`, then the decision records. The engine for development is a local
build whose path is given to the studio in one place, never written into the repository.
