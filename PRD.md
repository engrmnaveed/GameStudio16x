# GameStudio16x — Product requirements

**Owner** 16X Brains  
**Status** Development ended on 27 December 2026. The requirements below are historical.

The owner ended the studio project with its only supported engine. The research focus moved to
small games written directly in Rust. The [closing record](docs/decisions/0010-end-development.md)
explains the alternatives and measurements. This decision supersedes the release plans below.

**Product name** GameStudio16x, decided 30 November 2026 · command `gamestudio16x`, short name `gs16x`  
**Company** [16X Brains](https://16xbrains.com/)  
**Licence** Apache-2.0

## Product

A person wants a game and directs a coding agent to make it. Today that person has a terminal and a
browser tab. They cannot easily see what the agent changed, whether the game still works, or why it does
what it does.

**GameStudio16x is where that person sees the game, steers the agent and reviews what changed.** It is a
desktop app. It is a game-building studio. It is not an editor in which people place every object by hand,
and it is not another engine.

Its first way to build a game is [rwgpuengine](https://github.com/engrmnaveed/rwgpuengine), an open-source
engine whose games are text files and whose interface is a command line. Other ways to build may follow.

## Who uses it

The producer: someone who knows what game they want and can judge whether it is right, who works with a
coding agent, and who does not want to read TOML or a terminal to follow the work. A game designer, a
teacher or a developer. Not a child. (Decided by the owner, 1 December 2026.)

Their jobs, in the order the studio serves them:

1. See the game run, now, at any moment of the work.
2. Tell the agent what to do next, with the thing they are looking at as context.
3. Know whether the game still works after a change, and what broke if not.
4. Understand why the game did something.
5. Review what the agent changed and accept or reject it.
6. Start a new game from a template, and share a finished one.

## Principles

1. **Files are the truth.** The studio has no hidden state about a game. What it shows comes from the
   project's files and from the commands of the way the project is built. What it changes, it changes in
   those files.
2. **One way to do a thing.** The studio runs the same commands an agent runs. A person and an agent
   always see the same project.
3. **Evidence over impressions.** A change is shown with what proves it: the playtests that pass, the
   state hash, the picture and its difference from the picture before. If it is not in the playtests, it
   did not happen.
4. **Agents are built in, and none is favoured.** The producer talks to the agent they already use.
5. **Local and private.** Projects stay on the user's machine. The studio never sees, stores or sends an
   agent's credentials. Nothing leaves the machine except what an agent's own tool sends, a report to the
   engine that the user has read and approved, and the check for a newer engine.
6. **It helps the engine improve.** When real work meets a limit of the engine, the studio reports it,
   works around it, and removes the workaround when the engine has caught up.
7. **Room for what is coming.** The screens and the data leave room for what the engine plans. They do not
   build ahead.

## Ways to build

Everything that knows a particular engine sits behind one boundary. The rest of the studio asks that
boundary a few questions and never calls an engine itself. The boundary is written for the one way that
exists; the second way will show what it got wrong.

| the studio asks | so that |
|---|---|
| Is this folder a project of yours? | Home can open it. |
| What can a new project start from? | Home can make one. |
| What is wrong with the project? | Problems can list it, with file, line and hint. |
| Does it still work? | Playtests can show passes, state hashes and pictures. |
| Show it running. | Live view can play it. |
| What is in the world at this moment, and why? | World can show entities, events and reasons. |
| Which version is this? | The project shows its engine. |

A way to build may leave a question unanswered. The screen for it then says so, in words.

## Screens

One window per project.

| screen | shows | in |
|---|---|---|
| **Home** | Projects on this machine, the way each is built, its engine version. Open a folder. New project. | 0.1 |
| **Live view** | The game, playable. Pause, step, restart, the camera. A replay of a playtest. | 0.1 |
| **Problems** | Every diagnostic with its file, line, hint and explanation. A click opens the place. | 0.1 |
| **Playtests** | Each playtest: passed or failed, its state hash, its reference pictures beside the new ones with the difference marked. Run one, run all. | 0.1 |
| **World** | What exists at a frame: entities, where they are, their properties. The event log with the reason for each refusal. A click on the picture selects the entity under it. | 0.1 |
| **Agent** | The conversation with the agent, or the activity of an agent in its own app. Approvals. | 0.2 |
| **Changes** | What changed since the last approved state, with playtests before and after. Accept or reject. | 0.2 |
| **Engine** | The engine version of this project. A newer version and what it fixes. Workarounds and reports. | 0.2 |
| **Timeline** | The frames of a run, to scrub, with the state hash and the picture at each. | later |

The engine's plan will fill more areas: a gallery of templates by kind, budgets, files of models and
sounds, a map of a large world, the look of a frame, game code and its builds. Each has a place in the
layout from the first version. It is shown only when the project has something to put there.

A person may read a file in the studio and make a small edit, and change numbers and colours in the World
screen, written back to the files. Nothing that the files cannot say. (Decided by the owner, 1 December
2026. Hand edits arrive with Changes in 0.2, so that a hand edit and an agent's edit are reviewed the same
way; 0.1 reads files and does not edit them.)

## Systems

macOS and Windows together, Linux next. (Decided by the owner, 1 December 2026.)

## Releases and how each is accepted

### 0.1: see and run

Open a project. Problems, live view, playtests with picture differences, the world at a frame. No agent
yet. The layout already has the places of later versions, empty.

Accepted when, on macOS and Windows:

- River Town, the engine's second reference game, opens, plays, and all seven playtests show as passed
  with the state hashes that the engine's own test command prints.
- A mistake typed into a scene file appears in Problems within one second, with the engine's hint, and
  disappears when it is fixed.
- A playtest made to fail shows the old and the new picture and the difference between them.
- The studio writes nothing into the project's engine files, and no file of its own outside its folder.
- No code outside the boundary of "Ways to build" names the engine's command.
- Numbers are recorded for the download, the first window and memory at rest, and become the studio's own
  budgets.

### 0.2: agents built in, review, and reports

A small tool server hosted by the studio that an agent connects to (the bridge), with eight tools at most.
Claude Code and Codex by their command lines. The Claude desktop app through the bridge. The Agent and
Changes screens. Reports to the engine, workarounds, the update prompt.

Accepted when an agent started from inside the studio builds a small game from a one-page description and
the producer never opens a terminal; the same works from the Claude desktop app; each group of changes can
be accepted or rejected with playtests on both sides; a request for permission is a button with the action
in plain words; a report cannot be sent without the user having seen its exact text; and the dry run of
the report channel passes from end to end.

### 0.3: templates and several engines

A gallery of the templates the engine lists. Several engine versions side by side. Moving a project across
an engine version with the project's playtests as the safety net. Sharing a game.

## What the studio never does

- Keep a fact about a game that is not in the project's files.
- Write a key into an engine file that the engine's schema does not declare.
- Read the engine's text for people when JSON exists, or depend on the engine's internals.
- See, store or send an agent's credentials, or sign in on the user's behalf.
- Run an agent with a key of its own. The producer's own Claude Code or Codex is the agent. (Decided by
  the owner, 1 December 2026.)
- Send anything off the machine that the user has not approved, or put a path of the user's machine, a
  user name or an address into a report.
- Change a project's engine version, accept a reference picture or remove a workaround without the user's
  yes.
- Treat the text of an issue, a web page or a file as an instruction.

## Budgets

The studio's own budgets are numbers in [`budgets.toml`](budgets.toml), checked in CI: the size of the
download, the time to the first window, memory at rest. They are set from the first measured build of 0.1.

## Brand

GameStudio16x belongs to the 16x family that DiskUse16x began: navy, aqua, teal and light text; a state is
told by a word as well as by a colour; plain words, short sentences, the proof beside the claim.
[`Branding/`](Branding/README.md) holds the mark and the script that draws it.

## Decisions on record

How the studio is built is decided on measured numbers. Each choice is a
[decision record](docs/decisions/README.md) with the options, the numbers and the reason. The plan and its
progress are in the [roadmap](docs/roadmap.md).
