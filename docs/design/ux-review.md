# A review of the screens, before the first public pre-release

**State** written for stage 0 of the work on the screens · **Date** 2026-12-01

Every screen and state was walked on the recorded answers (`fixtures/ipc/`), in the dark and the light
theme, at the size the app opens at (1280 × 800) and at the smallest window (960 × 600). The pictures here
were taken then, by script, and show what was found; they are not retaken when the screens change.

The question asked of each screen: would a producer who has never seen the studio know what it is for,
what is true, what to do next, and whether they are waiting for something? A finding's rank is what it
costs that person: first what stops them, then what misleads them, then what slows them.

The rules in `AGENTS.md` ("The screens") hold throughout and are not repeated here.

## Findings

### 1. A first run has no path

![Home with no engine and no project](images/first-run.png)

With no engine and no project, Home says "No engine is set up" in amber and the boundary's hint: "Choose
the engine's program in Settings, or put it on PATH". The studio has no Settings, and PATH is a word for
developers. Nothing says that the engine is a separate program, where it is got, or what happens once it
is chosen. "Open a project folder…" and "New project…" stay offered and look as able as ever, though
neither can work without the engine. The panel is called "Ways to build, and their engines": a builder's
phrase that a producer has no use for.

With an engine and projects, Home is a 720-pixel column in a 1280-pixel window, its two buttons look the
same, and the projects are a plain list. A project whose folder is gone stays in the list, greyed, and can
be neither opened, found again nor taken off the list. A project that asks for another engine version
says so in amber, without saying what to do.

**Stage 1.** Home becomes a first-run path when something is missing, in steps: the engine (what it is,
that it is a separate program, where it is got, "Choose its program…"), then a project. Once both are
there, the first action is the project the producer opened last; "Open a project folder…" is the primary
button only when there is none. The engine moves to a quiet line under the projects. A project row says
what to do when its folder is gone or its engine differs. Where the boundary's address of the engine is
needed, see proposal P1.

### 2. The loop is not connected

The producer's loop is "see what is wrong, ask the agent, see what changed, check it still works". Today
each step is a screen, and the producer walks between them by the rail. These links exist:

| from | to | how |
| --- | --- | --- |
| the status line | Playtests, Problems | a click on its words |
| a playtest | Live view (a replay), World (its last frame) | two buttons in its details |
| an event in World | the entity it is about | a click on the event |
| a picture in World | the entity under the pointer | a click on the picture |
| any screen | Agent, pointing at what was in view | the rail; the request box then says "Pointing at …" |
| a group in Changes | the pictures of a playtest that changed | "Pictures", in the group's table |
| the Engine screen | a request for the agent (a workaround's replacement) | a button on the offer |

These are missing, and each costs the producer a walk and a guess:

- From a problem, a failed playtest, a picture's difference or an entity in World: one step to "Ask the
  agent about this", with that thing pointed at. Today the pointer is there, but nothing says it will be,
  and it is lost if the producer looks at anything else first.
- From a finished request: one step to the changes it made. From "Claude Code changed `scenes/valley.toml`":
  one step to that file's change.
- From a group of changes: one step to a playtest in Playtests (its details, its pictures and their
  difference), and to its problems.
- From a failed playtest: whether a group of changes waits for review, and one step to it.
- After a reject or an accept: one step back to where the producer came from.

**Stage 2.** An "Ask the agent" action on each of the four, which opens Agent pointing at that thing
(the same record the bridge's `looking_at` gets), the box focused. "See its changes" on a finished request
and on each changed file. "Open in Playtests" on each row of a group's playtests. The status line names a
change that waits for review.

### 3. No action reads as the first one, and dangerous ones look safe

![Agent waiting for an answer](images/agent.png)

Every button has the same outline: "Allow" and "Do not allow", "Accept all" and "Reject all…", "Send to
Claude Code" and "Leave it out", "Stop" beside the title. "Put them back", which writes the project's
files, looks like "Keep them". A producer has to read every button to find the one they came for, and
nothing slows them before the ones that cannot be undone.

![Changes: accept and reject look the same](images/changes.png)

![The question before a reject](images/changes-reject.png)

**Stage 2.** Four ranks of button (see the principles): one primary action per view, filled with the
text's own colour; secondary outlined; quiet as text; dangerous ones (reject, put back, stop) outlined
with a sign of their own, kept apart from the safe ones, never the primary, never the default focus,
asking first. No state's colour on any of them.

### 4. The claim does not lead

![Changes: the table of hashes weighs as much as the verdict](images/changes.png)

A screen's title is set at 13 pixels, the size of its summary. In Changes, "Before: 7 of 7 pass ·
After: 4 of 6 pass, 2 fail" is a line of small text above a table of 14 state hashes, and the table weighs
more. The result a producer needs (did this change break anything?) has no sign. In Playtests, a failed playtest's
details start with six facts in a row (file, scene, seed, frames, expects, state hash) before what failed.
In the Agent screen, what the agent reported (`total_cost_usd`, `num_turns`) sits beside the conversation
with the same weight as a request waiting for an answer.

**Stage 3.** Each screen's header states the claim in words, with its state's sign, at the size of a
heading; the proof (hashes, times, counts) follows in mono, smaller and muted. Tables of hashes stay, under
their verdict, folded where nothing changed.

### 5. Long text from the engine is hard to read

![Problems at 960 pixels](images/problems-small.png)

What a code means arrives as the engine's text, wrapped by the engine near 76 columns. At 960 pixels the
column is narrower than that, so every line breaks twice ("lives in / `prefabs/wall.toml`"). At 1280 it
runs at full width in 13-pixel mono. Text is small everywhere: 13 pixels for reading, 12 for most facts.

**Stage 3.** Reading text at 14 pixels with a measure of about 72 characters. The engine's text is shown as
paragraphs: a line break the engine made inside a paragraph becomes a space, so a narrow column breaks it
once; blank lines, lists and indented lines stay, and every word stays in its order. (Scrolling sideways
was tried first: it cut every line at 960 pixels.)

### 6. Waiting is silent, or looks like a state

![Live view while the game starts](images/live-loading.png)

Running the playtests, an agent working, a picture loading and the first open of a project all show a
still word, mostly with the sign of "not yet" (an open circle). "Working" for an agent wears the sign of
"passed", a tick, so it reads as done. Live view shows a white panel, in the dark theme too, until the
game's page draws, with no words. "Run all" turns into a disabled "Running…" and nothing else on the
screen moves. A producer cannot tell waiting from stuck.

**Stage 1** (the shared parts) and **stage 3** (each screen). A sign of its own for work in progress: a
small mark that steps (no spin, no bounce), still under reduced motion, always with a word that says what
is being done ("Running 7 playtests…", "Claude Code is working"). Live view says "Starting the game…" over
a dark panel until the page has drawn.

### 7. The studio's own words are not explained

"Bridge", "workaround", "fingerprint", "state hash", "way to build", "reference picture", "seed",
"expects", "snapshot" and "Pointing at" appear with no word on what they are. "State hash" is on every
playtest and is the studio's chief proof; a producer meets it on the first screen and is never told that it
is a fingerprint of everything in the game at the last frame, so two equal hashes mean the same game.

**Stage 1** (a shared part) and **stage 3** (each screen): the first time a term appears on a screen, it
carries a small "what is this?" that opens one plain sentence in place, reachable by keys. The guide's
questions page holds the longer form. No tooltips that only a mouse can reach.

### 8. A newcomer is not told what the areas are for

![The rail: Timeline "not yet"](images/timeline.png)

The rail lists eight areas under "Game", "Work" and "Project" with no word on what each is for or where to
start. "Timeline" carries the sign and word of a state, "not yet", in the same place where other areas
show "3 errors" or "7 pass", so it reads as a broken area rather than a later one. Its page says so plainly
once opened.

**Stage 1.** Each area in the rail carries its one line from `areas.ts` (`holds`) for screen readers and
on hover and focus. An area that comes later sits at the foot of the rail, muted, under "Later", with no
state sign. The first open of a project says, once, what the studio shows and where to start.

### 9. Keys and focus

The rail is eight buttons reached one by one with Tab; there are no arrow keys and no shortcuts between
areas. Changing area leaves the focus on the rail, so a screen reader hears nothing of the new screen. The
Playtests grid has no arrow keys; Problems and World's entities do. The question before a reject focuses
"Keep them" and closes on Escape, but Tab leaves it for the screen behind. The status line is a live region
that holds two buttons, so it is read out again on every change of the files. Focus rings are visible
everywhere, which is good.

**Stage 1** (the shell) and **stage 3** (each screen): arrow keys in the rail and every list; `Ctrl` or
`⌘` with 1 to 7 for the areas, shown beside each; the new screen's heading takes the focus; a dialog keeps
the focus until it is answered; the status line announces only what changed.

### 10. The smallest window

![World at 960 pixels](images/world-small.png)

At 960 × 600 most screens hold. Headers wrap their tools onto a second line (World, Changes), the Agent
screen's request box falls below the fold while the agent waits for an answer, and Problems wraps the
engine's text twice (finding 5). Home is fine.

**Stage 3.** Headers keep the claim first and move their tools under it when the window is narrow. In Agent,
a request for permission stays in view rather than the box: a box kept at the foot covered the card with
Allow on a small window, and while the agent waits the box cannot send anyway.

### 11. Smaller things

- The playtest cards without pictures say "no pictures" in a dashed box the size of a picture, three
  times in a grid of seven.
- World's unanswered moment (only on the recorded answers) and every other unanswered panel say "Nothing
  to show here", a heading that hides the reason under it.
- The status line's "Last change" names files without saying when.
- A failed playtest's "Problems" repeats the engine's hint with its full commands; good, but at the same
  weight as the pictures, which a producer looks at first.

![A failed playtest](images/playtests-failed.png)

## Principles every screen is held to

1. **Type.** 11 px only for small capitals of a label; 12 px for proof and facts (hashes, times, counts);
   13 px for dense lists that are scanned (the rail, rows, tables); 14 px for anything read as sentences
   (`--gs-text-read`); 15 px for a section's heading; 20 px for a screen's claim; 28 px for Home's name. A
   paragraph is at most `--gs-measure` (72 characters) wide. Mono for everything the engine or an agent
   printed, at the size of the text around it.
2. **Space.** Steps of 4 (`--gs-space-1` to `-7`). A screen's body is inset by 24; sections are 24 apart;
   a card's inside is 16; rows are 8 or 12 high around their text.
3. **Buttons.** Four ranks, from `parts`:
   - *primary*: the one first action of a view, filled with `--gs-primary` (the text's own colour) and
     lettered in `--gs-on-primary`. At most one in sight.
   - *secondary*: outlined, the default.
   - *quiet*: words only, for "Leave it out", "Close", "Show more".
   - *danger*: outlined, with its own sign before the word (↶ put back, ■ stop), kept apart from the safe
     buttons, never primary, never the default focus, and it asks first when it writes files.
   No button wears a state's colour. A disabled button says why nearby, in words.
4. **Claim, then proof.** A screen's header states what is true in words, with its state's sign. The proof
   follows, in mono, smaller and muted. A table of proof sits under its verdict and folds what did not change.
5. **Empty states** say what the place is for, why it is empty, and offer the one next step as a button.
   Never a heading that hides the reason.
6. **Waiting** longer than a moment shows the work sign (stepped, still under reduced motion) and a word
   that names the work and who does it. The control that started it says so too.
7. **Help lives beside the word.** A studio term carries a "what is this?" in place, once per screen; the
   guide holds the long form. Nothing is only in a tooltip.
8. **Keys.** Every list moves with the arrows, every area has its shortcut, focus is always visible and
   moves to what just opened, a dialog keeps it.
9. **The window is used.** Two columns where there is room (from about 1100 px), one below; nothing
   important below the fold at 960 × 600.

## Tokens added in stage 0

| token | value | for |
| --- | --- | --- |
| `--gs-primary`, `--gs-on-primary` | from `Branding/palette.json`: navy on light, light on navy | the primary button; checked for contrast (on-primary on primary at least 4.5; primary on every background at least 3) |
| `--gs-text-read` | 14 px | text read as sentences |
| `--gs-text-claim` | 20 px | a screen's claim |
| `--gs-measure` | 72 ch | the widest paragraph |
| `--gs-control` and `--gs-control-l` | 28 px and 32 px | the height of a button; the larger for a primary action on its own |

## Proposals for the architect

Each would give a real gain and needs a new question to the core, or a change in what the studio does.
None is built by this work.

| | proposal | gain for the producer | cost |
| --- | --- | --- | --- |
| P1 | The boundary gives the address where a way's engine is got (`WayInfo` gains `get_from`), and the core opens an address it gave in the person's browser (one command, which opens only addresses the core itself named: the engine's page, an agent's install page, the guide). | The first run can say "Get the engine" with a working link, as the architect asked; the agents' install pages and the guide become links too. Without it the screens can only show the address as text to copy. | `model.rs` and the boundary: about 40 lines with tests; the shell: one command; fixtures recorded again; a line in the security notes. |
| P2 | A picture of the game on each project's row in Home: the core keeps a shot of the main scene's start in the studio's cache, taken when a project is closed. | A producer finds a game by its look, not its folder name. | One `shot` per close (about 19 ms on River Town), a cached file per project, `KnownProject` gains a picture. |
| P3 | The game stays visible beside the Agent screen: a small live view in Agent's side panel while a request runs. | The producer watches the agent's change land in the game, without leaving the conversation. | A second frame of the player, or moving the one frame between areas; memory at rest rises; the Live view budget measured again. |
| P4 | Forget a project whose folder is gone, and find it again by choosing its new folder. | Home stops carrying rows that cannot be opened. | Two calls on the core's list of known projects. |
| P5 | The first open of a project shows "Start here" once, and the studio remembers in its own settings that it did. | A newcomer is told once where to start, and not again. | One flag in the studio's settings; the screens ask for it and set it. |
