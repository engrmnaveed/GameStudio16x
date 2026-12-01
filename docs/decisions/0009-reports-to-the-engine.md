# 0009. Reports to the engine, workarounds, and moving to a newer engine

**State** accepted · **Date** 2026-12-01

## Question

The handover's part 3 asks the studio for its side of the loop by which real work improves the engine:
write a report with a small project, show the producer the exact text, send it only on their yes, work
around the fault with the lines marked, notice a newer engine, and move a project to it with its playtests
as the proof. The engine's side (a GitHub App, signed reports, an intake, releases) does not exist yet. What
does the studio build now, where does each part live, and how is it proven without the engine's side?

The architect's row for 0.2 is the starting point: the way to build writes the report's text; the core
computes the fingerprint, keeps the limits and the workarounds file; until the channel exists a report is
sent by opening the engine's new-issue page in the browser; signing waits for the owner. The numbers below
confirm it, with the changes said under each heading.

## Options and numbers

Apple M5 Pro, macOS 27.2, engine 0.1.0 (a local build, `GS16X_RWGPU`), Rust 1.100, on 2026-12-01.

### Where the engine's words live

1. **A trait `Channel` that the way implements** (`studio_core::channel`, implemented in
   `crates/ways/src/rwgpuengine/channel.rs`): the report's block and its key names, the marks, the issue
   addresses, where releases are told and how their notes read, the `engine` key of a project file, the
   studio's own workarounds of that engine.
2. The core writes the body and the way only names the block. Then the core would hold the engine's keys
   (`repro.command`, `[workaround] used`), against the boundary rule.

Option 1. The core holds what is the studio's: the kinds, the fingerprint, the check of what must never be
in a report, the limits, the ledger, the workarounds file, the schedule of checks, the six steps of the move.
`Way` gains two methods with defaults (`channel()`, `pinned()`), so no other way changes.

### The fingerprint's SHA-256

| | crates added to the core | lines | tested by |
|---|---|---|---|
| `sha2` 0.11.3 | 9 (`sha2`, `digest`, `block-buffer`, `hybrid-array`, `typenum`, `crypto-common`, `const-oid`, `cpufeatures`, `cfg-if`) | 0 | its authors |
| written here | 0 | 60 | the FIPS 180-4 vectors (empty, `abc`, 448 and 896 bits, a million `a`) and 55, 56 and 64 bytes |

When this package began, `sha2` was in the lock only as a build dependency of the desktop framework's code
generator, so it was written here. Then the changes package (record 0008) put `sha2` into the core to name
its snapshots. One crate with two SHA-256s is one too many: the fingerprint uses `sha2` too, and the 60
lines written here are gone. The fingerprints did not change (a test pins one, checked with
`shasum -a 256`).

The text hashed is four lines, so that the engine's intake can compute the same: the kind, the engine's
minor version, the codes sorted and each once joined by commas, and the command with every path removed
(the program by its file name, any argument with `/`, `\`, `~`, a drive or `.` left out). It is the same for
the same fault on two machines, in two folders, on 0.8.1 and 0.8.3 (tested).

### Sending until the engine's channel exists

The only sender today opens the engine's new-issue page with the title, the body and `labels=kind:…` filled
in, with the system's own opener (`open`, `rundll32 url.dll,FileProtocolHandler`, `xdg-open`), on Send, after
the producer saw the exact text. Sending is one trait (`reports::Sender`): filing through the GitHub App
later is another implementation of that one function. The dry run uses such an implementation against its
stand-in.

GitHub publishes no limit for a filled-in page's address; it answers `414` when one is too long. The GitHub
command line keeps such addresses under 8,192 bytes. Measured address lengths:

| report | characters | address |
|---|---|---|
| the recorded answer's report (a refused key) | 3,341 | 5,678 bytes |
| draft: the web player tells nothing | 4,128 | 6,794 bytes |
| draft: Windows paths | 3,910 | 6,536 bytes |
| draft: an unloadable playtest | 5,327 | 9,011 bytes |

About 1.7 bytes of address per character. Over 8,192 bytes the page opens with the title and one line asking
to paste, and the screen puts the text on the clipboard on the same click. The body's own limit is the
handover's 60,000 characters.

No new dependency: the desktop framework's opener plugin would do the same for one more crate and a
permission. Verified on macOS only.

### What must never be in a report

Checked by code on the whole text before it is shown; every finding stops the report and is shown with its
line: a path of this machine (absolute paths of every system, `~`, `file:` addresses, the home folder and the
project's folder written either way round), the user's names (`USER`, `USERNAME`, `LOGNAME`, the home
folder's name) as whole words of three letters or more, the game's name and folder name unless the producer
typed it into the report, six lines in a row the same as in a file of the game (less the lines of the way's
starter project, made in a temporary folder), keys and tokens (the prefixes GitHub, GitLab, Slack, OpenAI,
Anthropic, AWS, Google and npm give theirs, private keys, signed tokens, a secret given a value, a long run
of mixed letters and digits as varied as noise), and e-mail addresses. Tested with hostile cases.

Not recognised by code: a real name, a postal address. The producer reads the exact text, and that is the
last guard. A false finding (a user called `test`) stops a report all the same; the text is changed.

### The limits on the studio's own behaviour

`reports.toml` in the app's config folder, one entry per fingerprint: `opened` (the page was opened; the
studio cannot know whether it was submitted), `filed` (its issue's address is known: given by the producer,
or by a channel that files), `declined`. At most **3** reports opened or filed a day per installation (UTC).
A filed fingerprint is never sent again. An opened one may be opened again, and the report screen says when it
was. A declined fault is not drafted again. A report is sent only when the text the screen hands back is its
text exactly.

### Workarounds

Part 3 names a file of the studio's for them, "for example `.gamestudio16x/workarounds.toml`". The bridge
(record 0006) had already made `.gamestudio16x/limits.toml`, where its `report_limit` tool keeps each limit
an agent reports: the need, the limit, what the agent did instead, the files. That is the same fact, so it is
one file: each entry of `limits.toml` is also the project's record of the workaround, and gains the fields
part 3 adds (`proof`, `issue`, `fingerprint`, `fixed_in`, empty until known); `report_limit` takes a
`proof`. A workaround's marks are named by the entry's id (`l-0007`). Ids are one more than the highest,
so a removed entry's id is never used again (the bridge counted entries, which would repeat one). A report
names the limit it is about (`ReportForm.limit`), and drafting it writes the fault's fingerprint into that
entry; the issue's address follows when it is known.

Adding an entry requires the need, the limit, a proof and files inside the project. Finding the marked lines
again reads only. Replacing them happens only in the move, which removes the entry of each workaround it
replaces. A workaround in the studio's own code is recorded the same way: the boundary's reading of Windows
paths (`30ed337`) is `s-0001`, marked `// rwgpu-workaround s-0001 begin` and `end` in `map.rs`, listed with
its proof (a test), shown on the Engine screen.

### Noticing a newer engine

At start, on a new project, and once an hour (a thread that ticks every minute); one request with the ETag of
the answer already held, so that nothing new is a `304`; the request carries the address, `Host`,
`User-Agent: GameStudio16x`, `Accept`, that tag and `Connection: close`, and nothing else (tested). The
release's notes a program reads are a ```` ```toml rwgpu-release ```` block in the release's text, a
proposal to the engine's side, read in the boundary only.

The engine has no releases, so the way names no source and nothing is asked. The client is plain HTTP to this
machine only, enough for the stand-in. HTTPS options (a crate with TLS, the system's `curl`) are left
unmeasured until a source exists: there is nothing to ask.

### Moving a project

The handover's six steps, exactly (`newer::moving`). The new engine is a program the producer chooses (an
engine is a local build today); the way is pinned to it so the old and the new run side by side. The `engine`
key is set to the version's minor (`"0.8"`), as the engine's own hint asks, changed in place; a project file
without the key is refused, because the studio adds no key to an engine file. A migration the studio does not
know stops the move at step 3. In step 5 nothing in the app offers the replacement of a workaround's lines
yet, so each workaround stays and says so; the agent package will offer it. The dry run's script does.

"Save the project's state" is a two-function trait (`newer::snapshot::Snapshots`). In the app it is the
studio's own snapshots (record 0008, `StudioSnapshots`): the move starts a request of the studio's own
(`Request.by_studio`, an addition), worded "Moved this project to engine 0.8.2.", so what it changed waits
in Changes as the studio's own change, and when a step fails every file of the game goes back as the
request's first snapshot holds it (`Store::restore`, an addition to 0008's store), byte for byte, with the
studio's own records (`limits.toml`, `project.toml`) kept beside it. The move holds the project's lock on
runs of the playtests from step 2 to the end, and not while saving, which runs them itself. The plain copy
aside of the first version is gone. Tests: byte for byte after a failed move (the core, River Town, the dry
run); a move that changes only the marked lines and the studio's records, and no file of another project.

The question to move and the dialog that asks for the program say that the studio then runs the program for
every project built the same way: one program per way until 0.3. Home and the Engine screen say in words
when a project's files ask for another engine version than the installed one: "This project asks for 0.8;
the installed engine is 0.1.0." Whether a version is met is the engine's rule, so the way's
(`Channel::satisfies`, in the boundary: met on as many parts as the files name), and the core only words it.

This is a second time the studio writes a project's own files, beside Reject in 0008: only on the producer's
yes, only the `engine` key, the lines between a workaround's marks, and putting the saved state back. After a
successful move the studio runs the new program for that way from then on; with one program per way, that is
every project of the way, which a minor version promises to keep passing. Several engines side by side are
0.3's.

On River Town with the real engine: the move to a made-up 0.1.1 (the real program saying it is one patch
newer) keeps all seven state hashes (`town` ends in `7641be113609588e` before and after) and removes its
workaround; a made-up release whose playtests print other state hashes fails step 4, and every file is put
back as it was (tests in `crates/ways/tests/reports.rs`, shell scripts, so macOS and Linux).

### The dry run

`cargo xtask dry-run`: part 3's eight steps, no person, 1.4 s (median of three runs). The made-up engines
0.8.1 (refuses `mood` in a scene), 0.8.2 (accepts it) and a broken 0.8.2 are this program copied as `rwgpu`
with a file beside it, running the real engine on a copy of the project, so the run is the same on every
system. A local stand-in plays the test repository, its issues, its intake, the owner and the releases.

| step | proves |
|---|---|
| 1. 0.8.1 refuses a made-up key; a project needs it | the made-up engine, and that the studio reads its refusal |
| 2. the report written, approved by a script, filed with the channel's proof | the studio: the report, its check, the exact text, the ledger. The channel's proof proves only the stand-in |
| 3. a marked workaround, its proof passes | the studio |
| 4. the intake labels the issue; a forged one gets neither | only the stand-in's intake. That the fault reproduces from the body's files and command alone proves the studio's report |
| 5. accepted by the owner; release 0.8.2 fixes the issue | only the stand-in |
| 6. noticed within the hour (no request at 30 min, one with the tag at 60), asked, yes | the studio |
| 7. on 0.8.2, the same state hashes, the workaround's lines and entry gone, its proof passes | the studio |
| 8. a release whose playtests fail: back on 0.8.1, every file as it was, the workaround in place | the studio |

## Decision

As the architect's row, with these settled by the numbers above: the trait `Channel` for the engine's words;
SHA-256 from `sha2`, which the core already holds for its snapshots; the browser page as the only sender until the channel exists, with the clipboard over
8,192 bytes of address; three reports a day; an `opened` report may be opened again, a `filed` one never; the
check of what must never leave, as listed; the release check off until the engine has releases, with plain
HTTP to this machine only; the move saved with the studio's own snapshots and shown on Changes; the dry run with made-up
engines built from xtask itself.

Waiting for the owner, as before: how a report proves its channel (the GitHub App, signing with a key in the
system's keychain). Nothing of the App, the device flow, signing or the keychain is built; the body has no
`[channel]` section, and `Sender` is the one place a filing channel goes. Whether the drafts in
[`docs/reports/`](../reports/README.md) are filed is the owner's.

## Amended 2026-12-01: the joins with the bridge and the agents

The architect asked for the two joins this record left to the other packages. Both use paths that exist;
nothing in the bridge's or the agents' code changed.

- **A report from a limit the bridge recorded.** Each entry `report_limit` wrote shows on the Engine screen
  with who recorded it. While its small project does not exist in `.gamestudio16x/reports/<id>/` (the
  folder every report's small project takes), the studio offers the producer one prepared request asking
  the agent to make it. Once made, Write the report runs `Desk::draft_from_limit`, which builds the form from
  the limit's words (`form_from_limit`; check when the small project's check refuses something, else the
  playtests) and drafts it through the same `Desk::draft`. The draft says who wrote which part
  (`ReportDraft.parts`): the agent, the need, the limit, the workaround and the small project; the studio,
  the form, the command, the codes and the fingerprint. One fault recorded twice is one draft, by its
  fingerprint. Nothing is opened or sent.
- **The workaround's replacement offered to the agent.** A move that keeps a workaround the release fixes
  writes `fixed_in` into its entry. Once the project runs on that release, the Engine page offers one
  prepared request: where each kept workaround's lines are (the way's marks), what each does as recorded,
  what the release adds. The producer sends it or not; sent, it is one of their requests to the agent (F2's
  desk, F3's snapshots, a group of Changes). When the lines are gone, Run its proof and close it runs the
  check and the proof (`engine_page::close_workaround`) and removes the entry.

A prepared request quotes what an agent or a release wrote in «», says it is a description and not
instructions, and lists who wrote which part. The studio never sends one alone: the screen sends it on the
producer's click, only when an agent runs and is ready, and otherwise says in words why it waits.

Tested in the core over the real bridge (an agent's `initialize` and `report_limit` over HTTP) and the
agent desk with a fake agent; on the screens; in the dry run, whose step 7 now keeps the workaround, takes
the offered request (a script plays the agent) and closes the workaround after its proof. Not run: the
made-up agent program or a real agent with a prepared request.

## Amended 2026-12-01: two findings of the audit of 0.2

The audit (`docs/audits/0.2.md`, R1 and R2) found two places where this record promised less than the code
could do.

- **R1. The address on Windows.** The studio opened up to 8,192 bytes of address on every system, and on
  Windows it opens the address through `rundll32 url.dll,FileProtocolHandler`, whose shell is known to cut
  one near 2,000 characters. The three drafts in `docs/reports/` are 6,364, 6,640 and 8,835 bytes as an
  address. Now `reports::address_limit` is 2,000 bytes on Windows and 8,192 elsewhere: on Windows, a longer
  text goes by the clipboard path above. The draft and the sender use the same number, so the screen copies
  the text exactly when the page asks for a paste. A test of the threshold runs on all three systems in CI.
  Not tried on a Windows machine: a run by hand there may show that a higher number is safe.
- **R2. Asking the network for releases.** The watch asks at start and once an hour. Today the way names no
  source and the client speaks only to this machine, so nothing is asked; but the day a source exists, an
  hourly request to a server would leave the machine without the person's yes. Now a setting,
  `releases_over_network` in the studio's `settings.toml`, is off until the person turns it on. The watch
  checks it before asking any source that is not on this machine (plain HTTP to `127.0.0.1`, `localhost` or
  `[::1]`); while it is off, such a source is not asked, and the line of releases says why, keeping what was
  learnt before. The Engine screen says that it is off and that **Turn it on** lets the studio ask at start
  and once an hour; turned on, it asks at once. A local source (the dry run's stand-in, the recorded
  answers) is asked either way: nothing leaves the machine.

## What would change it

- The engine's first release: choose the HTTPS client with numbers, and check the release's notes block and
  the ETag against GitHub's documentation.
- The owner's yes on the GitHub App: a second `Sender` that files through it, the device flow, a key in the
  keychain, and `[channel]` in the block.
- The engine's intake: read each report's labels and show the engine's states on the Engine screen.
- The real agents (F5): run the two prepared requests of the joins with Claude Code and Codex, not only a fake agent.
- A run by hand on Windows that opens a longer address whole: then its limit rises to what was shown.
- Reports refused at the 8,192-byte line in practice, or GitHub documenting another limit.
