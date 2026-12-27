# Changelog

## 2026-12-27 — Development ended

- The [closing record](docs/decisions/0010-end-development.md) preserves the final verification
  results and the reason for stopping. The beta remains the only release.
- The final source build uses pin-project-lite 0.2.19, Serde 1.0.230 and serde_json 1.0.157
  to resolve dependency checks. The beta downloads are unchanged. Scheduled dependency
  update requests ended with development.

## After the beta

- The Mac app can be installed with Homebrew: `brew install --cask engrmnaveed/tap/gamestudio16x`, after
  `brew tap engrmnaveed/tap` and `brew trust engrmnaveed/tap` once. It installs the newest release, today
  0.2.0-beta.1; the engine is still a separate download.

## 0.2.0-beta.1 — 2026-12-02

The first pre-release, to try the studio and tell us what you find. It holds 0.1, "see and run": open a
project, see its problems, play it, run its playtests with picture differences, and look at the world at a
frame. And 0.2, "agents built in, review, and reports": start a coding agent in the project and connect it to
the studio, review what changed by the request during which it changed, accept or reject it, and report a
limit of the engine. The plan and its progress are in [docs/roadmap.md](docs/roadmap.md).

What is proven, and where. The screens were built against answers recorded from the engine; the desktop app
connects them to a real project and passes both parts of its acceptance run on macOS, the second with a
made-up agent. Windows and Linux build, pass the tests and make their downloads in CI, but have not run the
acceptance run, and nobody has installed their downloads yet. Claude Code and Codex have not been run in the
studio. Measured on an M5 Pro, on this version: the window shows the screens about 0.35 s after the start
(347.5 ms, the median of 10 runs), the app holds about 198 MiB at rest with a project open (the median of 3;
102 MiB at Home), most of it the web view drawing the game, and Live view plays at about 60 frames a second.
Not measured on Windows or Linux.

- **Home**: the projects opened before, open a folder, start a new project, and the engine found for each
  way to build.
- **Problems**: every problem with its file, line, the engine's hint and what its code means, and the
  place in the file with the line marked. It follows the files as they change.
- **Playtests**: each playtest passed or failed with its state hash, and for a picture that differs the
  reference, what the game draws now and the difference, side by side.
- **World**: one moment of a run: a picture to click, everything that exists with its properties, and the
  log of what happened and what was refused, with the engine's reasons.
- **Live view**: the game, playable, in the window; play live or replay a playtest.

### Added

- **Home** leads a first run: when the engine is missing it says that the engine is a separate program,
  that each release has it for each system as a download of its own, and the steps (get it, unpack it,
  choose its program here, open a project), with one first action. With projects, the one opened last comes
  first; a project whose folder is gone, or that asks for another engine version, says what to do. Beside
  the projects, what each area is for.
- **About**, on Home and at the foot of the list of areas: the studio's version and the commit it was built
  from, the guide and the releases, and the third-party notices the app carries.
- The list of areas says what each holds, moves with the arrow keys, and `⌘1` to `⌘7` (`Ctrl` on Windows
  and Linux) show an area; the screen that opens takes the focus. Areas of later versions sit under
  **Later**. A word of the studio's own can carry a **?** that explains it in one sentence.
- Waiting is told: a sign that steps for work in progress (still under reduced motion), "Starting the
  game…" in Live view, "Opening…" on a project's row. A panel that has no answer leads with the reason.
- One step between the screens: **Ask the agent about this** on a problem, a playtest, a picture's
  difference and an entity opens Agent with it pointed at; a finished request opens its changes, and a file
  the agent changed opens its change; a playtest in Changes opens in Playtests; a failed playtest, and the
  line at the foot, say when changed files wait for review.
- The first action of a view is told apart (Send, Allow, Accept all, Move, the first run's choice), and
  dangerous ones have a sign of their own and stand apart: reject puts back, Stop stops. The question
  before a reject keeps the focus on **Keep them** until it is answered.
- Each screen says first what is true, with its sign, then the proof, smaller: Problems, Playtests,
  Changes, Agent, Engine and World. In Changes, a group's playtests lead with the side after it. What a code
  means reads as paragraphs at any width. A playtest's details lead with what it found; its facts follow.
  The playtest cards move with the arrow keys.
- **Releases**: downloads for macOS (one for Apple Silicon and Intel), Windows and Linux, a macOS install
  script, the engine built from its source at the commit the studio is tested with, the guide as a PDF and
  HTML, and a checksum beside each. Nothing is signed with a certificate yet; each release says how to open
  its downloads. The licence is inside the app, and the macOS disk image no longer asks you to agree to it.

- The app carries the licences of the others' work in it (`THIRD-PARTY-NOTICES.txt`, in the app's
  resources): the Rust crates, the packages in the screens and the two fonts.

- **Agent** (0.2): start Claude Code or Codex in the project, by its own command line and with the
  studio's bridge as its one tool server; send requests that carry what you are looking at; see what it
  said, ran and changed in plain words; allow or refuse each request for permission with a button that
  shows the exact action; stop and resume. What the agent changes is grouped in Changes by what you asked.
  The studio never signs in for you and never sees an agent's credentials. Proven against a made-up agent;
  not yet run against the real ones.

- The studio finds the engine (the `GS16X_RWGPU` variable, then Settings, then `PATH`), runs its commands
  and reads their JSON, layout 2 only; another layout is refused with one line that names both.
- An open project answers the screens: its summary, problems, playtests with their pictures, the world at a
  moment, a picture of a moment, an explanation, the live view, a file to read and the bytes of a picture.
  Every path a screen sends must stay inside the project.
- Problems update by themselves: a changed file is checked again and told to the screens in about 75 ms.
- Home's list of projects and the settings live in the app's config folder. Inside a project the studio
  writes only under `.gamestudio16x/`: `project.toml`, and its snapshots for Changes.
- `cargo xtask accept` runs 0.1's acceptance test on the built app with a copy of River Town: it opens,
  plays, shows the engine's state hashes, shows a mistake in Problems within a second and clears it, shows
  the pictures of a failed playtest, and writes nothing into the project's own files. It needs the app as
  it ships, with its screens inside the program; a development build refuses the run with one line that
  says how to build it.
- `cargo xtask fixtures` makes the recorded answers in `fixtures/ipc/` again from the real engine;
  `--check` fails when one differs.
- A [user guide](docs/guide/README.md) with pictures and short clips of the screens, also built as one
  offline HTML page and a PDF (`cargo xtask guide build`). Its pictures are made by a script
  (`cargo xtask guide pictures`), and the gate fails when they are older than the screens.
- **Engine** and reports to the engine: the engine a project runs on, a newer version and what it fixes in
  this project, the project's workarounds with the reports behind them, and a report screen that shows the
  exact text of a report with Send and Cancel. Send opens the engine's new-issue page in the browser with
  that text filled in; nothing leaves before it, and a text that holds a path of this computer, a user name,
  the game's name, lines of the game's files, a key or an e-mail address cannot be sent. Moving a project to
  a newer engine runs every playtest with both engines and puts everything back if a step fails. The
  engine has no releases yet, so the studio asks for none. `cargo xtask dry-run` runs the whole loop
  against made-up engines and a local stand-in.
- A limit your agent records through the bridge becomes a report on the Engine screen: the studio offers a
  request for the agent to make its small project, writes the report when you ask, and says who wrote which
  part. After a move that kept a workaround, it offers one request for the agent to put the new engine's
  feature in its place, and closes the workaround after its proof. The studio never sends a request alone.
- Asking for the engine's releases over the network is off until you turn it on, on the Engine screen. While
  it is off, the studio asks only a source on this computer.

- **The bridge**: while a project is open, a coding agent can connect to the studio (MCP over
  `127.0.0.1` with a token, or `gamestudio16x --bridge PROJECT`) and check, run, test, draw and inspect the
  project, ask what the producer is looking at, and record a limit of the engine it worked around. Every
  call is kept for the screens. See [docs/bridge.md](docs/bridge.md).
- **Changes** (0.2): what changed since you last accepted the project, grouped by the request to an agent
  during which it changed (or "by hand"), with the playtests before and after and each file's two sides:
  the text with its changed lines marked, or the two pictures. Accept a group or everything; reject one
  file, a group or everything, after one question that names every file. The studio keeps its own
  snapshots in `.gamestudio16x/snapshots/`, never git; a reject is the one time it writes a project's own
  files (record 0008).

### Fixed

- An app opened from the Finder, the Dock or a downloaded `.dmg` now finds an agent installed through npm,
  Homebrew or a version manager, and starts it with the `PATH` your terminal has: once when it starts, the
  studio asks your login shell for its `PATH`, and nothing else of it. The engine is looked for on it too.
  An agent installed elsewhere can be chosen by hand on the Agent screen.

### Changed

- On Windows, a report whose address would be over 2,000 bytes opens with its title only, and its text goes
  by the clipboard; Windows is known to cut longer addresses. Elsewhere the limit stays 8,192 bytes.
- A change of the project's files that the studio is told of straight after the project opens is shown at
  once. Before, the screens began to listen a moment after the open, and such a change showed only with the
  next one.
- A call of the engine ends when the engine's program does. On macOS another program started at the same
  moment (the live view's game, an agent) could keep its output open, and the call then waited its whole
  limit: 30 seconds, or 10 minutes for the playtests.
- Asking an agent's command its version, its help or whether it is signed in ends when that command does,
  and an agent that exits is told as ended at once, even when another program holds its output open.
  Before, asking could wait as long as that program lived, and a crashed agent could look busy.
- Closing a project waits 2 seconds at most for its bridge to stop. Before, it could wait forever when
  the connection that stops the bridge could not be made, as on a machine with no local port free.
- An agent the bridge refuses because it is busy, or because a message is too large, reads the refusal
  and its reason. Before, the bridge closed with the message unread, and the agent could see only a reset
  of the connection or a failed send.
- `gamestudio16x --bridge` with no project works on the project of the folder the agent was started in,
  if the studio has it open, so Claude Code is connected once per machine.
- An agent's `test` through the bridge waits for the studio's own run of the playtests, and the other
  way round, so a snapshot is never taken beside an agent's run.
- On Windows, a path inside a project that the engine prints with `\` is read with `/`, so the pictures of
  a playtest open there too.
- A playtest says whether it could be loaded (`loaded`); one that could not has no state hash.
