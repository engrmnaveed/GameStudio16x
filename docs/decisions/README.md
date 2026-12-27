# Decision records

How GameStudio16x is built is decided on measured numbers. Each record gives the question, the options,
the numbers with how they were taken, the choice, and what would change it. A record is never rewritten
after it is accepted: a later record replaces it and says so.

What the product is, its name, its licence and what leaves the user's machine are the owner's decisions.
They are recorded in [PRD.md](../../PRD.md) with their dates, not here.

| # | decision | state |
|---|---|---|
| [0001](0001-a-process-per-call.md) | The engine is started as a process per call | accepted |
| [0002](0002-watching-files.md) | Watching the project's files: system notifications, a 50 ms quiet window | accepted |
| [0003](0003-the-shell-is-tauri.md) | The shell is Tauri | accepted |
| [0004](0004-the-live-view-is-the-web-player.md) | The live view is the engine's web player, in a frame of the studio's window | accepted |
| [0005](0005-the-screens-are-react.md) | The screens are written in React and TypeScript | accepted |
| [0006](0006-the-bridge.md) | The bridge: hosted by the studio, MCP written here | accepted |
| [0007](0007-agents-by-their-command-lines.md) | Agents are started by their command lines, read as a stream | accepted |
| [0008](0008-changes-are-snapshots.md) | Changes are the studio's own snapshots, named by SHA-256, never git | accepted |
| [0009](0009-reports-to-the-engine.md) | Reports to the engine through a channel the way implements; sent by the browser until the engine's channel exists; workarounds; the move to a newer engine | accepted |
| [0010](0010-end-development.md) | End development after the engine project closed | accepted |

## Form of a record

```markdown
# NNNN. Title

**State** proposed | accepted | replaced by NNNN · **Date** YYYY-MM-DD

## Question
## Options
## Numbers        (the machine, the versions, the method, the table)
## Decision
## What would change it
```
