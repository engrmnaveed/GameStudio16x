# How it works

## The files are the truth

A game is a folder of files. The studio keeps no hidden state about your game. What it shows comes from the
files and from what the engine says about them. It does not form a second opinion: a playtest passes
because the engine says so.

## The same commands your agent runs

Whenever the studio needs to know something, it starts the engine's program, reads the JSON it prints, and
shows it. Your agent can run the same commands and gets the same answers.

| the studio shows | the engine command behind it |
| --- | --- |
| Problems | `check` |
| what a code means | `explain` |
| Playtests and their pictures | `test` |
| World's entities and events | `inspect` |
| World's picture | `shot` |
| Live view | `serve` |
| a new project | `new` |
| the engine's version | `version` |

Each question starts the program once. The studio reads one layout of the engine's JSON, layout 2. For
another layout it refuses and says both, instead of guessing.

The studio looks for the engine in this order: the `GS16X_RWGPU` environment variable, then the program
chosen on Home, then `rwgpu` on `PATH`. A place that is named but holds no program is reported, not skipped.

Everything the studio knows about this engine sits behind one boundary in its code, so that other ways to
build can follow. Today there is one.

## What the studio writes, and where

**In your project, only its own folder, `.gamestudio16x/`:** `project.toml`, with the way the project is
built and the engine version it last ran on, written when you open a project and the version differs; and
`snapshots/`, its copies of the game's files for [Changes](review-what-changed.md), with a `.gitignore` that
keeps them out of your own repository; and `limits.toml`, the limits of the engine your agent recorded with
the workaround of each, for [Engine](the-engine.md).

**A file of the game only when you reject a change or move to a newer engine.** When you reject, the studio
writes back exactly the files it named when it asked, as they were accepted, and removes those it named as
added since. When you move, it writes the engine version in the project's file and the lines between a
workaround's two comments, and puts everything back if a step fails. Otherwise it never writes, renames or
deletes a file of the game.

**The engine writes its own output.** When playtests run, the engine writes new pictures and differences
into the project's `out/` folder, as it does when your agent runs them. **New project** creates its files
through the engine.

**The studio's own files, outside the project:**

| what | where |
| --- | --- |
| which engine you chose, and the projects you opened | the system's configuration folder for the app: on macOS, under `~/Library/Application Support/com.16xbrains.gamestudio16x`; on Windows, under `%APPDATA%\com.16xbrains.gamestudio16x`; on Linux, under `~/.config/com.16xbrains.gamestudio16x` |
| what you did with each report to the engine, and the engine's latest release as last asked | the same configuration folder: `reports.toml` and `releases.toml` |
| the copy of a project kept while it moves to a newer engine | the cache folder below |
| when it starts Claude Code: a file that gives it the studio's bridge for that run, removed once Claude Code has read it | the same cache folder |
| pictures the studio drew for World | the system's cache folder for the app: on macOS, under `~/Library/Caches/com.16xbrains.gamestudio16x`; on Windows, under `%LOCALAPPDATA%\com.16xbrains.gamestudio16x`; on Linux, under `~/.cache/com.16xbrains.gamestudio16x` |

The acceptance run checks this on a copy of River Town: after it, only files under `.gamestudio16x/` and the
engine's `out/` had changed.

**Your login shell, once.** When it starts, on macOS and Linux, the studio asks your login shell for its
`PATH`, so that it finds your agents and the engine where your terminal does; an app opened from the
Finder or a launcher is not given it. It takes `PATH` and nothing else, and writes nothing.

## What leaves your machine

Nothing, unless you send a report to the engine. It needs no account.

- **Send** on a report opens the engine's page for a new issue in your browser, with the report's exact text
  filled in; you submit it there. The studio checks the text for what must never leave your computer before
  it shows it to you. See [The engine](the-engine.md#a-report-to-the-engine).
- The studio asks for the engine's latest release only once the engine has releases. Today it asks nothing.
- Live view is served by the engine on `127.0.0.1`, which only your machine can reach. If it also answers
  on the machine's network address, the studio stops it and says so.
- The studio's window loads nothing from the internet.
- The studio never sees, stores or sends your agent's credentials, and never signs in for you. To know
  whether an agent is signed in, it asks the agent's own command, which answers yes or no.

[SECURITY.md](../../SECURITY.md) says what counts as a security problem and how to report one.

## What comes next

Version 0.2 is being built. [Review what changed](review-what-changed.md) and
[The engine](the-engine.md) work now. The [**Agent**](work-with-your-agent.md) area lists Claude Code and
Codex, says whether each is installed and signed in, and starts the one you choose in the project, with the
studio's bridge as its one tool server; what it changes is grouped by what you asked. Neither agent has been
run from the studio yet: they were not installed where it was built. Later versions plan templates for new
games and more than one engine version side by side. The area **Timeline** holds its place at the foot of
the list of areas, under "Later". The [roadmap](../roadmap.md) says what is being built and what waits for a decision.

---

Next: [Common questions](questions.md) · [Guide](README.md)
