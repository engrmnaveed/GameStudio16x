# 0001. The engine is started as a process per call

**State** accepted · **Date** 2026-12-01

## Question

The studio asks the engine for problems after every change to a file, for the world at a frame, for
pictures and for playtest results. The engine has no long-running session: each command starts the program
anew. Is a process per call fast enough, or does the studio need a pool of warm processes?

## Options

1. **A process per call.** Start the engine's program for each question and read one JSON object.
2. **A pool.** Keep processes warm. The engine offers nothing to keep warm today: a started program reads
   its arguments, answers and exits. A pool would only pre-start the operating system's part of the work.
3. **A session.** Not offered by the engine. It is added there "when a number says so".

## Numbers

Apple M5 Pro, macOS 27.2. Engine 0.1.0 built with its `dist` task from commit `a9a9524`. The project is
River Town (3 scenes, 10 prefabs, 7 playtests). Each call was started from a script 20 times (the playtests
10 times) and timed from before the start of the program to after its exit, output captured.

| call | median ms | p90 ms | max ms |
|---|---|---|---|
| `version` | 2.8 | 3.1 | 3.5 |
| `check` | 5.4 | 6.0 | 6.1 |
| `explain` of one code | 2.6 | 2.8 | 2.9 |
| `inspect` at frame 71 | 8.3 | 8.5 | 8.8 |
| `inspect` at frame 800 with the event log | 32.9 | 33.5 | 33.7 |
| `shot` at frame 71 | 18.7 | 19.1 | 19.4 |
| `shot` at frame 346 | 28.1 | 28.4 | 28.6 |
| `run` of 349 frames | 14.0 | 14.3 | 15.0 |
| `test`, all seven playtests | 96.4 | 97.0 | 97.4 |

The start of the program itself is the `version` row: under 3 ms. A pool could save at most that.

## Decision

A process per call. The acceptance test of 0.1 allows one second from a typed mistake to its line in
Problems; the engine's share of that second is about 6 ms. Looking at the world at a frame costs 8 to 33
ms, and a picture 19 to 28 ms: both under two frames of a 60 Hz screen and one frame of a person's
patience.

Every call goes through one function in the boundary (`crates/ways/src/rwgpuengine/`), so a pool or a
session can replace it later without a change to any screen.

## What would change it

- Scrubbing a timeline frame by frame (planned after 0.2). A picture per frame at 19 to 28 ms gives about
  40 frames a second on this machine and less on a slower one, and each call replays the run from frame 0.
  If scrubbing is not smooth, that is a report to the engine with these numbers.
- A project much larger than River Town. Measure again on the first one.
- A slower machine or Windows, where starting a process costs more. CI records the same table there.
