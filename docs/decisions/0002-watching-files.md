# 0002. Watching the project's files

**State** accepted · **Date** 2026-12-01

## Question

The acceptance test of 0.1 asks that a mistake typed into a scene file appear in Problems within one
second, and disappear when it is fixed. How does the core notice a changed file, how long does it wait
for a save to finish, and how does it tell an editor's temporary file from a real change?

## Options

How to notice a change:

1. **The system's own notifications, through the `notify` crate** (FSEvents on macOS, inotify on Linux,
   `ReadDirectoryChangesW` on Windows), in the core, on a thread of its own.
2. **Polling** the modification times of the project's files every N ms. The delay is N on average and the
   cost grows with the project; at 100 ms it is already a tenth of the budget.
3. **The shell's watcher** (the desktop framework's file-system plugin). It is `notify` underneath, and it
   would put the logic in the shell, where it cannot be tested without a window.

How to gather the events of one save:

4. **No gathering**: check on every event. A save is 4 to 10 events (below), so 4 to 10 checks, and a save
   that deletes and creates the file again would show "file missing" for a moment.
5. **A quiet window**: check once no change came for Q ms, and at the latest L ms after the first change of a
   burst, so that a long run of changes (a checkout, an agent writing many files) is still checked.

How to tell a temporary file:

6. **By the event's kind**: a file created and gone within the burst is temporary. Wrong on macOS, which adds
   up a file's changes and calls a recently made file "created" in every later change, its deletion
   included: a real deletion was dropped as temporary (found by the test of a deleted scene).
7. **By what was there before**: the watcher keeps the names of the project's files (those the way says
   concern the game, at most 200,000) and lists a file that is gone at the end of a burst only if it was
   known before it.

## Numbers

Apple M5 Pro, macOS 27.2, engine 0.1.0, `notify` 8.2.2 (FSEvents, latency 0, no defer). River Town in a
temporary folder. `check` itself takes 5.4 ms (record 0001).

What a save looks like to the watcher, 5 saves of each kind, timed from before the write:

| save | events | first event after the write | from first to last event |
|---|---|---|---|
| write in place | 4 | 10.6 to 12.4 ms | ≤ 0.02 ms |
| temporary file, renamed over | 6 to 10 | 1.4 to 12.4 ms | ≤ 0.02 ms |
| delete, then create | 5 to 7 | 11.4 to 12.4 ms | ≤ 0.02 ms |
| rename to a backup, write, delete the backup | 9 | 11.9 to 12.4 ms | ≤ 0.02 ms |

FSEvents hands over each save in one batch about 11 ms after it. inotify and `ReadDirectoryChangesW` hand
over each event as it happens; between the steps of one save an editor may call `fsync`, which takes a few
ms to some tens of ms on a slow disk.

From the write of the mistake to the callback holding the engine's `E0201` with its hint
(`crates/ways/tests/watching.rs`, 30 times, with Q = 50 ms and L = 300 ms; two runs):

| | median ms | p95 ms | worst ms |
|---|---|---|---|
| the mistake, run 1 | 73.6 | 79.2 | 81.1 |
| the mistake, run 2 | 73.7 | 78.5 | 78.8 |
| the fix, run 2 | 73.1 | 77.5 | — |
| noticed to problems known (`took_ms`), run 2 | 62.6 | 67.0 | — |

So the time is about 11 ms to be told, 50 ms of quiet, 6 ms to check and a little to hand over: 7 % of the
budget.

## Decision

`notify` in the core (option 1), a quiet window of **50 ms** with a longest burst of **300 ms** (option 5),
and temporary files told by what was there before (option 7).

50 ms is more than twice the longest pause expected between the steps of one save on a slow disk, and the
whole path stays under 80 ms on this machine. 300 ms keeps a long run of changes from holding Problems back
by more than a third of the budget. When the project's folder itself disappears, the next answer is "no
longer a project", and the folder is watched again when it comes back.

## What would change it

- The same table on Windows and Linux, from CI. A notification much later than 11 ms there would call for
  a smaller quiet window.
- An editor or an agent whose saves are split by more than 50 ms: the screens would show a passing state
  between the steps. The window is one constant.
- A project folder on a network drive, where the system does not notify: polling would be the fallback.
- A project whose `check` takes hundreds of milliseconds: then the check, not the waiting, is the cost.
