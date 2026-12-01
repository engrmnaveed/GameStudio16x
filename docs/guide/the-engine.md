# The engine, its limits and newer versions

**Engine** shows the engine your project runs on, the limits of the engine met in this project and how each
is worked around, reports to the engine waiting for you to read, and a newer engine with what it fixes here.

![The Engine screen of River Town: runs on rwgpuengine 0.1.0, a local build, and the project's files ask for 0.1; checked, the latest release is 0.1.1; asking for releases over the network is off, with the button Turn it on. A card: Engine 0.1.1 is out, it fixes issue 12, here that is workaround l-0001; state hashes stay the same, no files will be migrated; waiting for you, the question whether to move, and the button Move this project to 0.1.1. Below, one report waiting for you: A scene cannot say its mood.](images/engine.png)

*Recorded answers: River Town with one workaround and one report waiting. The release 0.1.1 is made up and
told by a stand-in: the engine has no releases yet.*

## The engine

The first lines say which engine answers for the project, its version, where it comes from, and the version
the project's own files ask for. When the installed engine does not give what the files ask for, a line says
so in words, here and beside the project on Home: "This project asks for 0.8; the installed engine is
0.1.0." A version is met on as many parts as the files name: `0.1` by any 0.1.x.

Below them, what the studio knows of the engine's releases. It asks for the latest release when it starts,
when you create a project, and once an hour while it runs: one small request that carries nothing about you
or your project. **Today the engine has no releases, so the studio asks nothing**, the line says so, and the
card of a newer engine never appears outside the recorded answers.

**Asking over the network is off until you turn it on.** The line under it says so. While it is off, the
studio asks only a source of releases on this computer, so nothing leaves it; **Turn it on** lets it ask the
engine's source at start and once an hour, and asks at once. **Turn it off** stops it; what was learnt before
stays on the screen. The choice is kept with the studio's settings.

## Limits and workarounds

When your agent meets something the engine cannot do, it records it through the studio's
[bridge](../bridge.md) (the `report_limit` tool): what you needed, what the engine cannot do, what it did
instead, and in which files. The studio keeps these in your project, in `.gamestudio16x/limits.toml`.

![Below the reports waiting: workaround l-0001, The rules scene sets its camera by hand, with the limit, the need, its lines scenes/rules.toml 5 to 8, its proof tests/needs.toml, its report filed on 2026-11-30 as issue 12, fixed in engine 0.1.1. Then the studio's own workaround s-0001, its place in the studio's code and its proof, not reported.](images/engine-workarounds.png)

*Recorded answers: the workaround of River Town's rules scene, and the studio's own.*

Each workaround shows:

- **Its lines**: where the workaround is in the project's files. Its lines sit between two comments the
  engine ignores, such as `# rwgpu-workaround l-0001 begin (rwgpuengine#12)` and
  `# rwgpu-workaround l-0001 end`, so that they can always be found again. If they cannot be found, the row
  says why.
- **Its proof**: a playtest that shows your need is met. It must pass before the workaround is removed and
  after. A workaround with no proof says it cannot be removed safely.
- **Its report**: whether a report to the engine was sent, and its issue.
- **Fixed in**: the release that fixes it, once one does.
- **Recorded by**: the agent that recorded it, as it named itself.

### From a limit to a report

A limit your agent recorded becomes a report in three steps, each yours to take:

1. A report needs a small project that shows the limit, made for the report and never your game. Until it
   exists, in `.gamestudio16x/reports/` under the limit's id, the row offers a request the studio prepared
   for your agent: make that small project.
2. Once it is made, **Write the report**: the studio runs the small project and writes the report's text.
3. **Read the report** shows the exact text, with who wrote which part: your agent's words (the need, the
   limit, what it did instead, the small project), and the studio's (the form, the command, the codes the
   engine printed). The same fault recorded twice is one report.

![A limit Claude Code recorded, l-0003, a playtest can tap only a pixel: its small project is not made yet, and a request for the agent that the studio prepared, with who wrote which part, the exact words, and the words No agent is running in this project.](images/engine-request.png)

*Recorded answers: a limit an agent recorded through the bridge, before its small project is made.*

### A request the studio prepares

A request for your agent shows what it is for, who wrote which part, and the exact words. What an agent or
a release wrote is quoted in it and called a description, not instructions. **Send to Claude Code** sends it
only when you click, and only when an agent runs in this project and is ready; otherwise the request says in
words why it waits. Sent, it runs as any request of yours: on the [Agent](work-with-your-agent.md) screen,
and what it changes waits in [Changes](review-what-changed.md). The studio never sends one by itself.

**Workarounds in the studio** are the studio's own, in its code, for every project of this engine. Today
there is one: on Windows the engine writes paths inside a project with `\`, and the studio reads them with
`/`.

The engine's side has no system yet that tells whether a report was reproduced, accepted or fixed, so the
screen does not say; the issue itself does.

## A report to the engine

A report is one fault of the engine, with a small project made only to show it, never your game. When one
waits, **Read the report** shows it:

![A report to the engine, A scene cannot say its mood: what will happen, in words; then the exact text, 3,341 characters of 60,000, beginning with the block a program reads; at the foot, Send, Cancel and Decide later.](images/engine-report.png)

*Recorded answers: a report of a key the engine refuses, from a small project.*

- **What will happen**, in words. **Send** opens the engine's page for a new issue in your browser with this
  exact text filled in, and you submit it there. Nothing leaves your computer before you press Send, and
  nothing but that page leaves it then. A text too long for the page's address (over 8,192 bytes of address,
  or 2,000 on Windows) is also put on the clipboard, for you to paste.
- **The exact text**, as it will be sent: a block the engine's tools read, the files of the small project,
  then words for people.
- **Cancel** sends nothing. The workaround stays, and the studio does not ask about this fault again.
  **Decide later** keeps the report waiting.

Before the text is shown, the studio checks it for what must never leave your computer: a path of your
computer, your user name, your game's name (unless you typed it yourself), lines copied from your game's
files, keys and tokens, and e-mail addresses. Any of these stops the report, and the screen names its line.
The studio sends at most three reports a day, and once you give a report's issue address on this screen,
it never files the same fault again. Reports are not signed yet: how a report proves it came from the studio
waits for the engine's owner.

A report is written from a limit your agent recorded, once its small project is made and you press
**Write the report** (see [From a limit to a report](#from-a-limit-to-a-report)).

## Moving to a newer engine

When a newer engine is known, its card says what it adds, which of this project's workarounds it fixes,
whether state hashes may change, and whether any file will be migrated, and asks whether to move. It also
says that after the move the studio runs the program you choose for every project built the same way: the
studio holds one program for each way to build.

**Move this project to …** asks for the program of the new engine (until the engine has releases, an engine
is a program you build) and then:

1. keeps a copy of the project's state, so that everything can be undone;
2. checks the project and runs every playtest with the old engine, and records every state hash;
3. sets the engine version in the project's own file, and applies the release's migrations;
4. checks and runs every playtest with the new engine: every one must pass, with the same state hash,
   unless the release says a fix changes them;
5. replaces the lines of each workaround the release fixes with what the engine now offers, then checks the
   project and runs its proof, and removes its entry;
6. shows what was done, with every playtest's state hash before and after.

Before step 1 the studio keeps its own copy of the project, as [Changes](review-what-changed.md) does, and
the move is listed there as the studio's own change: "Moved this project to engine 0.1.1." If any step fails,
the studio puts every file back as that copy holds it, byte for byte, keeps the old engine, and says which
step failed. A project that passed on the old engine and fails on the new one is a report of its own, and
the screen says so. After a move that worked, what it changed waits in Changes under those words, for you to
accept or put back, and the studio runs the new engine's program from then on.

Moving is one of the two times the studio writes your game's files (the other is rejecting a change), and
only when you click. It writes the engine version, the lines between a workaround's two comments, and, if a
step fails, the copy it kept. The move itself puts nothing in place of a workaround's lines: each one the
release fixes stays, and the outcome says so. The Engine screen then offers one request for your agent: put
what the new engine offers in place of those lines, and keep each proof passing. When a workaround's lines
are gone, **Run its proof and close it**: the studio runs the check and its proof, then removes its entry.

---

Next: [How it works](how-it-works.md) · [Guide](README.md)
