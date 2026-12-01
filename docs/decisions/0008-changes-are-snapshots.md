# 0008. Changes are the studio's own snapshots

**State** accepted · **Date** 2026-12-01

## Question

The producer must see what changed in a project since they last accepted it, grouped by what the agent
was asked, with the playtests on both sides, and accept or reject each group. Where do the earlier versions
of the files come from, and what does the studio keep of each moment? The architect's starting decision
for 0.2 was the studio's own snapshots, never git; this record checks it with numbers.

## Options

Where the earlier versions come from:

1. **git in the project folder**, under a plain surface (the handover's suggestion). The producer's own
   repository, if there is one, or one the studio makes. A commit per moment.
2. **git kept apart**, a repository in the studio's folder (`GIT_DIR`) over the project's files.
3. **The studio's own snapshots**: a copy of each file of the game, stored once by its content, and a small
   record per moment.
4. **A whole copy per moment**, with no sharing between moments.

How a stored file is named, for option 3:

5. **FNV-1a, 64 bits**, already in the core. Fast, but anyone who can write a file can make two contents
   with one name, and a reject would then put back the wrong one.
6. **SHA-256** (`sha2`), already in the lockfile through the shell, so no new crate is built.
7. **BLAKE3**, faster, a new crate.

## Numbers

Apple M5 Pro, macOS 27.2.1, engine 0.1.0, Rust 1.100.0 release build, git 2.54.0. River Town: 27 files,
352,892 bytes. Median of 20 runs (`crates/ways/tests/changes.rs`, the two `measure_` tests); git's of 10.

| | ms | bytes added |
|---|---|---|
| **Snapshots (option 3)**: first snapshot, with the playtests run for it | 107.1 (p95 107.8) | 352,892 |
| the same, without the engine's own test run | 8.6 (p95 9.0) | |
| a snapshot after one changed file, with the playtests (4 now fail) | 159.7 (p95 162.7) | 474,348 |
| the same, without the engine's test run | 5.6 (p95 7.1) | |
| of those 474,348 bytes: the changed file | | 464 |
| of those: the pictures the failing run drew, kept as evidence | | 473,884 |
| list changes, nothing changed / one file changed | 0.6 / 0.7 | |
| both sides of the changed file (the line diff) | 0.1 | |
| reject the changed file (written beside, synced, renamed) | 6.9 (p95 7.2) | |
| **git in the folder (option 1)**: `init`, `add -A`, `commit` | 48.7 | `.git` 294,492 after two commits |
| `add -A`, `commit` after one changed file | 23.1 | |
| `status` after one changed file | 8.2 | |
| **A whole copy per moment (option 4)**, each moment | ≈ 8.6 | 352,892 every time |

A larger project, River Town and 5,000 text files of 8 KiB beside it (5,027 files, 41,294,152 bytes): the
first snapshot takes 829 ms and adds 41,294,152 bytes; listing the changes takes 98.8 ms (p95 105.1).

What the numbers do not show:

- git is not on every Windows machine, and the producer may have never used it. With option 1 the studio
  writes into the producer's own repository (its index, its history), or makes one in their folder; a
  producer who already uses git sees commits they did not make. Option 2 needs git all the same.
- git's words ("commit", "stage", "branch") leak into every error it prints, and an error is what a person
  sees when something goes wrong.
- The cost of a snapshot is the playtests, not the copy: 99 ms of the 107 ms is the engine running seven
  playtests. The copy is 8.6 ms for River Town, and an unchanged file costs nothing to keep again.
- Kept uncompressed, a snapshot is about 20 % larger than git's compressed objects for River Town
  (352,892 against 294,492 bytes for two commits). The bulk of what later snapshots add is the evidence:
  the pictures a failing run draws, which git would not keep at all.

## Decision

The studio's own snapshots (option 3), named by SHA-256 (option 6), confirming the architect's row.

- **Where**: `.gamestudio16x/snapshots/` in the project: one record per snapshot (`1.json`, `2.json` …,
  layout 1; another layout is refused with one line), the contents under `objects/`, and a `.gitignore`
  holding `*` so the snapshots never enter the producer's own repository.
- **What**: every file the way to build says concerns the game (never the engine's `out/`, `.git/` or the
  studio's folder), and the playtests' answer of that moment with every picture it names, so "before"
  shows without running anything. Links are never followed or kept, and are listed as not kept.
- **When**: the first time a project is opened, each accept, and the start and the end of each request to
  an agent (`OpenProject::request_started`, `OpenProject::request_ended`).
- **Changes**: the files that differ between the last accepted snapshot and the folder now. Each is in the
  group of the newest stretch between two snapshots in which it changed: the request that ran then, or
  "by hand or outside the studio". The other groups that changed it since it was as accepted are named.
- **Accept** of every change makes the folder now the accepted state, with its playtests. Accept of some
  makes an accepted state that never was on disk, so it has no playtests of its own, and says so.
- **Reject** writes the accepted version of each file the producer picked, at the version they saw (a file
  changed again since is left alone, with the reason), through a file beside it and a rename; it removes a
  file added since; it never writes through a folder that is a link, nor a file the way says is not the
  game's, nor anything a record names outside the project; a kept copy is checked against its SHA-256 before
  it is put back. It never removes a folder.

Limits:

| limit | value | past it |
|---|---|---|
| largest file kept | 64 MiB | compared by its SHA-256, listed as not kept, cannot be put back |
| a project's files | 512 MiB | Changes is unanswered, in words; nothing is copied, nothing is run |
| a project's files, counted | 50,000 | the same |
| snapshots kept | 100 beside the accepted one | the oldest not accepted are let go first, then the oldest accepted; their copies go with them |
| words of a request | 64 KiB | the request is refused |

When snapshots were let go, a stretch over them is not called "by hand": the group says the studio no
longer keeps the snapshots that would tell who changed those files (`known: false`).

## What would change it

- Projects of hundreds of megabytes: listing reads every file; at 41 MB it takes 99 ms after each save.
  Past a few hundred MB, keep each file's size and time from the last snapshot and read only what moved.
- Snapshots that grow too large on disk: compress the stored copies, or keep only the pictures of failing
  playtests.
- A way to build whose playtests take many seconds: a request then waits for them before it starts. The
  snapshot could record the files at once and the playtests when they end.
- A producer who wants the history in git: export the accepted snapshots as commits, on request.
- Not measured here: Windows and Linux (CI will tell), and two windows of the studio on one project, which
  this does not guard against.
