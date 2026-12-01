# Review what changed

**Changes** shows every file of the game that differs from the last time you accepted the project, with
the playtests before and after, and lets you accept the changes or put the files back.

![Changes after a request: the words asked, Paint the houses magenta, and make the playtests pass again; the playtests before and after with their state hashes, seven changed, town and village now failed; three files: prefabs/house.toml changed, tests/catalog.toml removed, tests/refs/hamlet.png changed. Below, a note added by hand.](images/changes.png)

*Recorded answers: in River Town, a request repainted the houses, replaced a reference picture and removed
a playtest; then a note was added by hand.*

## What it compares with

The first time the studio opens a project, it keeps a copy of the game's files as they are, with the
results of the playtests at that moment. That is the **accepted state**. Every time you accept, the files as
they are become the accepted state.

The copy is the studio's own, in the project's `.gamestudio16x/snapshots/` folder. It is not git, and it
stays on your machine. It holds the files of the game, never the engine's `out/` folder, and keeps each
file's content once however many times it is kept.

## Groups

The changes are grouped by when they were made:

- **You asked**, with your words: the files that changed while a request you sent from
  [Agent](work-with-your-agent.md) ran. The studio keeps a copy when a request starts and when it ends.
- **The studio's own change**, with its words: the files the studio changed itself on your click, such as
  "Moved this project to engine 0.1.1." when you [move to a newer engine](the-engine.md#moving-to-a-newer-engine).
- **Changed by hand, or outside the studio**: the files that changed while no request ran. An agent working
  in a terminal of its own is outside the studio.

A file is in the group that changed it last. If an earlier group changed it too, the file says so, because
putting it back undoes both.

## The evidence

Each group shows the playtests as they were when it began and when it ended, or **Now** for the group that
runs to the present: passed or failed, and the state hash of each. A playtest whose result or state hash
differs between the two is marked **changed**; **Pictures** shows its first picture on both sides. A
playtest's name opens it in [Playtests](does-it-still-work.md), with its pictures and their difference.

Click a file to see both sides:

![Both sides of prefabs/house.toml: line 10 as accepted, color = "#e8d8b0", marked removed, and line 10 now, color = "#ff00ff", marked added, with three lines around them and the rest folded.](images/changes-file.png)

*Recorded answers: the colour of the house, as accepted and now.*

- **A text**: the lines as accepted and now, numbered on each side. A removed line is marked `−`, an added
  one `+`. Long stretches that are the same are folded; click to show them.
- **A picture**: as accepted and now, side by side.
- **Anything else**: a line that says why it cannot be shown.

## Accept or reject

- **Accept these files** or **Accept all** makes the files as they are the accepted state. Nothing in the
  project changes.
- **Reject…** puts files back as they were accepted: one file, a group, or all. It carries a sign of its own
  (an arrow turning back) and stands apart from Accept. It asks once first and names every file it will
  write back and every file it will remove (those added since); **Keep them** has the focus, so `Enter`
  or `Esc` change nothing. Nothing else in the project is touched.

Rejecting is one of the two times the studio writes your game's files (the other is
[moving to a newer engine](the-engine.md#moving-to-a-newer-engine)), and only when you click. If a file changed
again after you looked at it, the studio leaves it as it is and says so, so that you never undo a change you
have not seen. Afterwards Problems and Playtests check the files again, as after any change.

## Limits

- A file larger than 64 MiB is compared but not kept, so it cannot be put back.
- A project whose files are larger than 512 MiB, or more than 50,000, has no Changes: the screen says so.
- Links in the project are never followed or kept; Changes lists them.
- The studio keeps 100 copies besides the accepted one and lets the oldest go. When the copies that would
  say who changed a file are gone, the group says so.

---

Next: [The engine, its limits and newer versions](the-engine.md) · [Guide](README.md)
