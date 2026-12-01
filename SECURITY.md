# Security policy

## Supported versions

Security fixes go into the latest published release, and into `main` while there is none. Older releases do
not receive backported fixes, so upgrade to the newest version first and check whether the problem still
occurs.

## Report a vulnerability

Report vulnerabilities privately. Open the repository's **Security** tab and choose **Report a
vulnerability** if available. If the button is unavailable, use the contact listed on the
[16X Brains](https://16xbrains.com/) site to ask for a private reporting channel before you share
vulnerability details.

Include:

- the affected part: the studio's window and its screens, the boundary to the engine, the live view, or a
  build or release workflow
- the studio's version, the engine's version (the studio shows it), and your operating system
- reproduction steps, using a small made-up project where possible
- what you expected to happen, and what an attacker gains

Leave out personal paths, file names, user names and credentials.

Use the private report for follow-up. Tell the maintainer if you prefer to stay anonymous in the changelog.

## Scope

GameStudio16x reads a project's files. It starts the engine's program as a separate process and reads the
JSON that the program prints. Through the engine, it starts a web server for the live view. While a project
is open, it serves a bridge that a coding agent can call ([docs/bridge.md](docs/bridge.md)). Both listen on
127.0.0.1 only. The bridge answers only a request that carries its token, which is made new each time the
project opens and kept in `.gamestudio16x/bridge.json` (readable by your account only on macOS and Linux).

Inside a project, the studio writes only under `.gamestudio16x/`, with two exceptions, each only on your
click: **Reject** on the Changes screen puts the game's files back as you last accepted them, and moving a
project to a newer engine changes the engine version it names (the studio saves the state first, and puts it
back if the playtests do not pass). Its own settings and its picture cache go to the system's folders for the
app. It never sees or stores an agent's credentials.

The studio sends nothing off the machine by itself. A report to the engine and the studio's own page open in
your browser only when you click. Asking for the engine's newer releases from a source off the machine is
off until you turn it on, and in 0.2 there is no such source to ask. An agent you start talks to its own
service as it always does; that traffic is the agent's.

In-scope reports include:

- the studio writing, renaming or deleting a file outside `.gamestudio16x/` in a project other than by the
  two clicks above, or outside its own folders
- a crafted project file, file name or engine output that makes the studio run a program, read or change
  files outside the project, or put markup or script into its screens
- the live view's server or the bridge being reachable from another machine, or the bridge answering a
  request without its token
- the studio's window loading content from the network
- anything that sends data off the machine without the user's approval
- weaknesses in the build and release workflows

## Switches in the environment

The app reads a few variables of its environment, for tests and for the acceptance run. No installer sets
them, and setting one needs control of your account already.

| variable | what it does |
| --- | --- |
| `GS16X_HOME` | The studio keeps its settings and its cache in this folder, not in the system's folders for the app. |
| `GS16X_RWGPU` | The engine's program to use, before the one chosen on Home and the one on `PATH`. |
| `GS16X_ACCEPT_PROJECT` and `GS16X_ACCEPT_REPORT` | Together they start the acceptance run: the app opens that project by itself, walks its screens and writes what it showed to that file. A development build refuses the run. |
| `GS16X_ACCEPT_AGENT` | In an acceptance run only: the agent's program to start in place of Claude Code. |

The studio also sets `GS16X_BRIDGE_TOKEN` in the environment of a Codex it starts, so that Codex can call the
bridge; the studio itself does not read it.
