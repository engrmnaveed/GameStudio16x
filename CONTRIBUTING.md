# Contributing to GameStudio16x

Open an issue with the exact action in the studio, the screen it happened on, your operating system, and the
result you expected. Include the studio's version and the engine's version, which the studio shows. Use a
small made-up project to reproduce the problem. Remove local paths and names before sharing reports, logs
or screenshots. Use the bug report or the feature request form.

Report security vulnerabilities privately as described in [SECURITY.md](SECURITY.md), not in a public issue.

## Development

GameStudio16x is written in Rust. Install Rust through [rustup](https://rustup.rs/). The repository pins its
toolchain in [rust-toolchain.toml](rust-toolchain.toml), and rustup installs that version the first time you
run a cargo command in the repository.

The gate needs Node.js. Its brand check and its guide check run with Node alone. The screens, in `app/ui`, need Node.js 22 or later, and when `app/ui/node_modules` is missing the gate runs `npm ci` there first.

The folders and their roles:

| Path | Role |
| --- | --- |
| `crates/studio_core/` | The studio's own model and logic: projects, problems, playtests, the world at a frame. It asks a way to build its questions through the `Way` trait. It names no engine. |
| `crates/ways/` | The boundary of "ways to build". The one place that names the engine. |
| `crates/ways/src/rwgpuengine/` | The engine's way: where its program is, how its commands are called, what its JSON looks like. |
| `app/` | The desktop app: the shell that owns the window. |
| `app/ui/` | The screens. |
| `xtask/` | The gate and the other automation. |
| `packaging/` | What a release carries besides the builds: the macOS install script and the texts. |
| `Branding/` | The script that draws the pictures. |
| `fixtures/` | The recorded answers of the engine. The screens are built and tested against them. |
| `docs/` | The roadmap and the decision records, with the measurements they cite. |

## The gate

Run `cargo xtask ci` before every commit. It runs these steps in order, stops at the first one that fails,
and says which one failed:

1. **format**: `cargo fmt --all --check`.
2. **brand**: `node Branding/generate.mjs --check`: the contrast of each colour pair, and that the screens' palette file is up to date.
3. **guide**: the guide pipeline's tests (`node --test`), then `node docs/guide/tools/manifest.mjs --check`: the [user guide](docs/guide/README.md)'s pictures are as new as the screens, and its links lead somewhere.
4. **screens**: in `app/ui`, `npm run check`: types, tests and a build. This step comes before the Rust steps, because the desktop shell holds the built screens inside it.
5. **notices**: `cargo xtask notices --check`: the [licences the app ships](#licences-of-what-the-app-ships)
   are listed as the app is built now.
6. **clippy**: `cargo clippy --workspace --all-targets --locked -- -D warnings`, with warnings denied.
7. **tests**: `cargo test --workspace --locked`.
8. **boundary**: only `crates/ways/` may name the engine or its commands, in code, in a string or in a
   comment. Documentation, `xtask/`, `fixtures/` and `.github/` are outside this rule.
9. **paths**: no absolute path of anyone's machine in a file.

The boundary and the paths steps can also run on their own: `cargo xtask boundary` and `cargo xtask paths`.

The gate does not check the [budgets](#budgets).

## The user guide

The guide is Markdown in [docs/guide/](docs/guide/README.md). Its pictures and clips are made by a script
and committed. A change that alters a screen takes them again in the same change with
`cargo xtask guide pictures`. That takes only the ones older than their screens, and replaces a file only
when it looks different; [docs/guide/tools/](docs/guide/tools/README.md) says how, and what it needs.
`cargo xtask guide build` makes the guide's HTML and PDF in `target/guide/`.

## Licences of what the app ships

The app carries others' work: Rust crates, a few npm packages in the screens and two fonts. Their licences
travel with it in `app/src-tauri/resources/THIRD-PARTY-NOTICES.txt`, which is bundled into the app. After a
change of dependencies, run `cargo xtask notices` and commit the file; the gate fails until you do.
`cargo xtask notices --complete` also fails while a licence text is missing that cannot be read from your
machine; run it before a release.

[deny.toml](deny.toml) says which licences and sources are allowed and CI runs
[`cargo deny check`](https://github.com/EmbarkStudios/cargo-deny) with it, which also fails on a known fault
in a crate; for the screens' packages CI runs `npm audit --omit=dev`. `cargo deny` is a tool you need only
to run that check yourself: `cargo install cargo-deny --version 0.22.2 --locked`.

## Budgets

A budget is a limit on a number that grows by itself when nobody watches it. The limits are in
[budgets.toml](budgets.toml): the size of the built screens and of each system's download and, once they are
measured, the time to the first window and memory at rest. Beside each limit is the last measured number
with its date. Check them with:

```bash
cargo xtask budgets
```

It measures what is built on your system: the screens in `app/ui/dist`, which the gate builds, and the
bundles under `target/release/bundle/`, which `npm run tauri build` makes in `app/` (run `npm ci` there and
in `app/ui` first). It prints one line for each budget and fails when a number is over its limit. What was
not built is reported as "not built" and a budget without a limit as "not set yet"; neither fails. CI builds
the bundles on macOS, Windows and Linux and runs `cargo xtask budgets --require-bundles`, which also fails
when something that system should have built is missing. The universal macOS download is built and checked
by the release workflow only ([docs/releasing.md](docs/releasing.md)).

A limit moves only in the change that grows the number: that change edits the limit, the measured number
and its date, and says in its commit message what was added and the number measured. A limit is the measured
number with about 15 percent of room, and about 10 percent for a download. Do not raise one only to make a
failed run pass. The screens' JavaScript may be moved this way by the one who merges up to 500,000 bytes
and all of the screens' files up to 750,000; above either, the architect decides. The screens are not split
into lazily loaded files to stay under a limit: they are read from the app's own bundle. When a change grows
the JavaScript by more than about 25,000 bytes, its commit says what grew: a screen's own code, or a new
package. The macOS download's limit may be set by the one who merges to the measured size plus 10 percent,
up to 8,000,000 bytes; above that the architect decides. Linux is limited on the `.deb`; no AppImage is built, until someone asks for one.
A number that is recorded and not limited has `watched = true` and no limit in `budgets.toml`.

The first window and memory at rest are not checked in CI: a runner's times say nothing about a person's
machine. They are checked at a release. The release checklist runs `cargo xtask accept --numbers FILE` on
the release machine with the screen unlocked, and a release is not cut over either limit
([docs/releasing.md](docs/releasing.md)). CI may print
these numbers; it does not fail on them.

## The acceptance run

`cargo xtask accept` starts the app as it ships on a copy of River Town and plays the producer's part from
outside, reading what the screens showed from notes the app writes. It needs the engine (`GS16X_RWGPU`, see
below) and the app built with its screens inside it:

```bash
npm --prefix app/ui run build
```

```bash
cargo build --release -p gamestudio16x --features tauri/custom-protocol
```

```bash
cargo xtask accept
```

It has two parts. The first is 0.1's test: the project opens, the playtests pass with the engine's state
hashes, a mistake appears in Problems within a second, a failed playtest shows its pictures. The second is
0.2's chain: the Agent screen starts an agent and sends two requests; the agent calls the studio's bridge,
asks to change a file and changes it once allowed; Changes shows each change under its request with the
playtests before and after; the first is rejected and the project is back byte for byte, the second is
accepted and stays. Then the agent records a limit of the engine through the bridge, twice: the Engine screen
shows who recorded it, the request the studio prepared has the agent make its small project, and Write the
report drafts it, naming who wrote which part; the same limit gives one fingerprint and one report waiting,
and nothing is sent. At the end nothing of the app runs, the bridge is gone, and no file of the studio holds
the bridge's token or a secret the agent printed. `--part 0.1` or `--part 0.2` runs one part alone.

On macOS and Linux the run starts the app with a bare environment, as the Finder starts it: the system's
short `PATH` and a few variables such as `HOME`, `SHELL` and `TMPDIR`, nothing of your terminal's. The agent
must then have been given the `PATH` your login shell gives from that same bare start.

The agent of the second part is the made-up agent of `crates/agents` (`src/bin/made_up_agent.rs`), built by
the run and given to the app as Claude Code's program through `GS16X_ACCEPT_AGENT`, for that run only. The
run says so in its output. The same chain with the real Claude Code and Codex waits for them to be installed
on the machine; [docs/agents-checklist.md](docs/agents-checklist.md) is the list for that day.

Run it with the screen unlocked. With the screen locked the app may be slowed while no one can see it: the
run then still fails when something is wrong, but it can fail by its own time limit rather than at the step
that went wrong.

In CI the acceptance run is on for macOS only: the workflow's `ACCEPTANCE` names the systems where it runs.
Windows and Linux stay off until a run started by hand with the workflow's `acceptance` input has been seen
to pass there; turning one on is the architect's decision.

## The engine for development

The studio's first way to build a game is [rwgpuengine](https://github.com/engrmnaveed/rwgpuengine), a program
that the studio starts as a separate process. Tests that need a real engine read the path of its program from
the environment variable `GS16X_RWGPU`. Without the variable, those tests are skipped, and they say so. The
first of them arrives with the boundary, step C1 in the [roadmap](docs/roadmap.md), which is in progress.

To get an engine today, clone the engine, build its release program and point the variable at it:

```bash
git clone https://github.com/engrmnaveed/rwgpuengine
cd rwgpuengine
cargo xtask dist
export GS16X_RWGPU="$PWD/target/release/rwgpu"
```

On Windows the program is `target/release/rwgpu.exe`. Run the `export` line in the clone's folder, in the same
shell that runs the gate. The measurements in the roadmap were taken with engine 0.1.0 at commit `a9a9524`. Check
out that commit in the clone to repeat them.

Never write the path of your engine into a file of this repository or into a commit message.

## How changes are made

- Choose on measured numbers. A decision gets a record in [docs/decisions/](docs/decisions/README.md) with
  the options, the numbers and how they were taken, and the reason for the choice.
- Keep each change focused on one thing.
- Write conventional commit messages, such as `feat:`, `fix:` or `docs:`. The subject says what changed. The
  body says what was measured or verified, and what is not done.
- Keep the progress in [docs/roadmap.md](docs/roadmap.md) current, and add user-facing changes to
  [CHANGELOG.md](CHANGELOG.md), in the same change as the work.
- Keep dependencies few. A change that adds one names it and says what it replaces.
- In a pull request, say which checks you ran.

A change reaches `main` only through a pull request whose three checks, `macos`, `windows` and `linux`, are
green; a maintainer reviews it and merges it. Nobody pushes to `main` directly, and `main` is never
force-pushed or rewritten; a mistake on it is fixed by a new commit.

Owner-level decisions, such as the product's direction, its name, its licence and what leaves the user's
machine, are not made in a pull request. Propose them in an issue, with a recommendation, and the owner
decides.
