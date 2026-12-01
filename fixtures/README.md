# Recorded answers

`ipc/` holds the answers the core gives the screens, recorded from a real engine. They are the contract
between the two sides, written down:

- `cargo xtask fixtures` produces each answer again from a real engine, through the core's own code, and
  writes the files that differ; `cargo xtask fixtures --check`, also a test when `GS16X_RWGPU` is set,
  fails when a file differs (the times in `took_ms` aside). A difference is a change to the contract and is
  made on purpose, in the same change as the screens that read it.
- The screens are built and tested against these files, and run in a plain browser from them.

The types are in `crates/studio_core/src/model.rs`, mirrored by hand in `app/ui/src/backend/types.ts`.

## The project and the three situations

The project is River Town, the second reference game of
[rwgpuengine](https://github.com/engrmnaveed/rwgpuengine) (`examples/river_town`, Apache-2.0), recorded with
engine 0.1.0. `projects/river_town/` is a copy of that example as it stood at the engine's commit `a9a9524`,
kept here so that the tests need only an engine's program and no clone of the engine. The pictures under
`ipc/images/project/` are copies of its reference pictures and of what the engine drew.

Tests never run the engine inside `projects/`: they copy the project to a temporary folder first, because
the engine writes its output into the project it is given.

| situation | how it is made from the example | recorded as |
|---|---|---|
| **clean** | the example as it is | `project.json`, `problems.clean.json`, `playtests.pass.json`, `world.hamlet.json`, `picture.hamlet.json`, `explain.E0201.json` |
| **mistake** | in `scenes/valley.toml`, every `prefab = "house"` becomes `prefab = "hause"` | `problems.mistake.json`, `project-changed.mistake.json`, `playtests.mistake.json`, `file.scenes-valley.json` |
| **repaint** | in `prefabs/house.toml`, the first `color = "#e8d8b0"` becomes `color = "#ff00ff"` | `playtests.fail.json`, and the pictures under `ipc/images/project/` |

`world.hamlet.json` and `picture.hamlet.json` are the moment of the playtest `tests/hamlet.toml` at its
last frame, 71, with the event log.

## The other files

| file | what it is |
|---|---|
| `studio.json` | What the studio is and which engine it found. |
| `known-projects.json` | Home's list: two projects that are there and one whose folder is gone. Made up. |
| `answer.unanswered.json`, `answer.failed.json` | The two other states every answer can have. Made up. |
| `agents.json`, `agents.none.json` | The Agent screen's list of agents: Claude Code ready and Codex not signed in; and neither installed. Made up. |
| `conversation.waiting.json` | A short conversation with Claude Code: a tool call through the bridge, a file read and changed, a request for permission allowed, and a second request waiting for the producer's answer to run a command. Made up. |
| `conversation.failed.json` | A conversation with Codex that failed in the middle of a request, with the reason in words. Made up. |
| `bridge-calls.json` | Calls that reached the bridge from an agent working in its own app. Made up, in the shape the Agent screen asks of the bridge until the bridge says its own. |

The agent's answers are made up because neither agent was installed where they were written. Their shapes
are the core's (`crates/studio_core/src/model.rs`), and a test of the core reads each of them into the
model. What the agents themselves print is proven against a made-up agent in `crates/agents/` (decision
[0007](../docs/decisions/0007-agents-by-their-command-lines.md)).
| `images/project/…` | A picture of the project, by its path in the project. |
| `images/cache/…` | A picture the studio made for itself, by its name in the cache: the playtest's or scene's name, the frame, and a short hash of the moment's paths. |
