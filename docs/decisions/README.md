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
