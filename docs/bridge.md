# The bridge

The bridge is the tool server a coding agent connects to. While a project is open in GameStudio16x, an
agent connected to the bridge can check the project, run it, run its playtests, draw a frame, look at the
world at a frame, read the engine's help, ask what the producer is looking at, and record a limit of the
engine it had to work around. It does these on the open project only. It edits nothing: the agent edits
the project's files with its own tools.

It speaks the [Model Context Protocol](https://modelcontextprotocol.io) (MCP). Why it is built this way,
with the numbers: [decision record 0006](decisions/0006-the-bridge.md). This page is the reference; the
user guide explains it for producers.

## Where it is

The studio starts the bridge when it opens a project and stops it when the project closes. It listens on
`127.0.0.1` only, on a port the system picks, and wants a token that is made new at each start. Both are
in a file inside the project, in the studio's own folder:

`.gamestudio16x/bridge.json`, written when the project opens and removed when it closes:

```json
{
  "format": 1,
  "studio": "GameStudio16x",
  "version": "0.1.0",
  "url": "http://127.0.0.1:54819/mcp",
  "token": "64 hex characters",
  "pid": 77678,
  "started": "2026-12-01T03:06:26Z"
}
```

| field | what it is |
|---|---|
| `format` | The layout of this file: 1. |
| `url` | Where an agent posts: always `http://127.0.0.1:<port>/mcp`. |
| `token` | Sent as `Authorization: Bearer <token>`. Worth nothing once the studio closes the project. |
| `pid` | The studio's process. |
| `started` | When the bridge started, in UTC. |

Only the file's owner can read it (mode `0600` on macOS and Linux). The studio adds `bridge.json` to
`.gamestudio16x/.gitignore`, so a project kept in git does not commit it.

## Connecting an agent

There are two ways in. Both reach the same bridge.

- **Over HTTP**, for an agent that speaks MCP's Streamable HTTP: post to `url` with the token. The port and
  token change each time the studio opens the project, so this suits an agent the studio starts itself.
- **Over standard input and output**, for an agent that starts its tool servers as programs: the studio's
  own program with `--bridge`, and the project's folder or nothing. This pass-through reads `bridge.json`
  each time it needs to, so one entry keeps working across restarts of the studio.

```bash
gamestudio16x --bridge /Users/you/games/river_town
```

With no studio running that project, it says so in one line on standard error and exits with code 1:

```text
GameStudio16x is not running with this project open. Open the project in the studio, then connect again.
```

Named no project, the pass-through works on the project of the folder the agent was started in: that
folder, or the nearest folder above it that is a project. That project must be open in the studio. A
project further up is never used in its place, so an agent working in one project never gets answers about
another. Otherwise it says why in one line, with what to pass:

```bash
gamestudio16x --bridge
```

```text
/Users/you/notes is not inside a project. Start the agent in a project's folder, or name one: gamestudio16x --bridge PROJECT
GameStudio16x does not have the project in /Users/you/games/maze open. Open it in the studio, then connect again.
```

The first exits with code 2, the second with code 1.

If the studio closes the project while the agent is connected, the pass-through answers each request with
that same line as an error, and carries on when the studio opens the project again.

The studio's program is where the app is installed:

| system | the program |
|---|---|
| macOS | `/Applications/GameStudio16x.app/Contents/MacOS/gamestudio16x` |
| Windows | `gamestudio16x.exe` in the folder the installer chose, usually `C:\Program Files\GameStudio16x\` |
| Linux | `gamestudio16x` where the package put it, usually `/usr/bin/gamestudio16x` |

### The Claude desktop app

The Claude app starts its tool servers once, when the app starts, for every chat. They are never started
in a project's folder, so its entry names the project. Five steps, once per project:

1. Open the project in GameStudio16x.
2. In the Claude app, open **Settings**, then **Developer**, then **Edit Config**. This opens
   `claude_desktop_config.json`.
3. Add this entry under `mcpServers` (keep any entries that are already there), with the studio's program
   and the project's folder:

   ```json
   {
     "mcpServers": {
       "gamestudio16x": {
         "command": "/Applications/GameStudio16x.app/Contents/MacOS/gamestudio16x",
         "args": ["--bridge", "/Users/you/games/river_town"]
       }
     }
   }
   ```

4. Save the file, then quit the Claude app and open it again.
5. In a new chat, the tools of `gamestudio16x` are in the list of tools. Ask, for example, "check the
   project".

For a second project, add a second entry under another name (`"gamestudio16x-maze"`) with that project's
folder.

On Windows, write the paths with doubled backslashes inside the JSON: `"C:\\Program Files\\GameStudio16x\\gamestudio16x.exe"`.

### Claude Code in a terminal

Claude Code is started in a project's folder, so its entry needs no project. One command, once per
machine:

```bash
claude mcp add --scope user gamestudio16x -- /Applications/GameStudio16x.app/Contents/MacOS/gamestudio16x --bridge
```

Then, for any project: open it in GameStudio16x, and start `claude` in the project's folder. `/mcp` lists
`gamestudio16x` as connected.

### An agent the studio starts

The studio knows where its own program is and which project is open, so it can point an agent at the
bridge without the producer doing anything. Two forms, both made by the core
(`studio_core::bridge::stdio_config` and `http_config`):

```json
{"mcpServers": {"gamestudio16x": {"command": "<the studio's program>", "args": ["--bridge", "<the project's folder>"]}}}
```

```json
{"mcpServers": {"gamestudio16x": {"type": "http", "url": "<url>", "headers": {"Authorization": "Bearer <token>"}}}}
```

For Claude Code, the form is passed with `--mcp-config` and `--strict-mcp-config`, so the agent uses this
server and no other. The first form keeps the token off the command line, where other users of the same
machine could read it in the list of processes; prefer it.

### Any other MCP client

Over HTTP: `POST` the JSON-RPC message to `url` with `Authorization: Bearer <token>` and
`Content-Type: application/json`. Over standard input and output: run the pass-through as above, one
JSON-RPC message per line.

## The tools

Nine at most: the engine's seven, each one of its commands, then the studio's own two. The engine's tools
are described in the engine's own words: the bridge reads them from the installed engine's
`help --json` at each `tools/list`, and offers only the commands and inputs that engine lists. Each returns
**the engine's JSON as the engine printed it**, without the spaces between its parts. The agent's
instructions from the engine (`docs` with `agents`) describe that JSON.

With engine 0.1.0:

| tool | the engine's command | inputs | writes |
|---|---|---|---|
| `check` | `check` | `path` | nothing |
| `run` | `run` | `path`, `frames`, `input`, `seed`, `events`, `watch`, `hash-every`, `track` | nothing |
| `test` | `test` | `path`, `filter` | the engine's own `out/tests/` in the project, as the Playtests screen does; one run at a time with the studio's own runs of the playtests |
| `shot` | `shot` | `path`, `frame`, `input`, `seed` | a picture in the studio's cache, returned with the answer as a PNG |
| `inspect` | `inspect` | `path`, `frame`, `input`, `seed`, `entity`, `component`, `events`, `since`, `watch`, `place` | nothing |
| `explain` | `explain` | `topic` | nothing |
| `docs` | `docs` | `agents`, and `topic` when the engine's `docs` takes one | nothing |
| `looking_at` | none: the studio's own | none | nothing |
| `report_limit` | none: the studio's own | `need`, `limit`, `workaround`, `files`, `proof` | `.gamestudio16x/limits.toml`, also the project's record of the workaround (record 0009) |

Every path is relative to the project folder. What each input may hold:

- A **path** (`path`, `input`) must name a file or folder inside the project. `..`, an absolute path, a
  path with `\` or `:`, and a link that leads outside the project are refused.
- A **word** (`watch`, `track`, `filter`, `entity`, `component`, `place`, `topic`) must not be empty or
  start with `-`, so it is never read as a flag.
- A **count** (`frames`, `seed`, `frame`, `since`, `hash-every`) is a whole number, 0 or more.
- A **switch** (`events`, `agents`) is true or false.
- No text longer than 1,024 characters, no list longer than 64 items, no input larger than 16 KiB.

`docs` answers what the engine answers. With engine 0.1.0 that is its whole reference, about 100 KB: its
`docs` takes no topic. The bridge never cuts an answer. When the installed engine's `docs` takes a topic,
the tool offers `topic`, and its description tells the agent to ask for one.

Never offered: the inputs that would write where the studio does not choose (`out` of `docs` and `shot`,
`update-refs` of `test`, which would accept new reference pictures without the producer's yes, `compare`
of `shot`), the commands that start another program or serve the network (`serve`, `play`, `export`), and
`new` and `schema`. No tool reaches the network.

A refusal is the tool's answer with `isError: true` and one line that says what was wrong:

```text
`../secret.toml` may not hold `..`.
`--update-refs` cannot be given to the engine: it is empty or starts with `-`.
`out` is not an input of `shot`. It takes: frame, input, path, seed.
```

A tool that does not exist is a protocol error, `-32602`, which names the tools there are.

### `looking_at`

What is on the producer's screen. The screens tell the studio when it changes.

```json
{
  "project": {"name": "river-town", "folder": "/Users/you/games/river_town", "way": "rwgpuengine"},
  "area": "world",
  "problem": null,
  "playtest": "tests/hamlet.toml",
  "moment": {"playtest": "tests/hamlet.toml", "scene": null, "frame": 71},
  "entity": "17"
}
```

| field | what it is |
|---|---|
| `area` | The area in view: `live`, `problems`, `playtests`, `world`, or another area's id. |
| `problem` | In Problems, the problem shown selected, as the engine reported it. |
| `playtest` | In Playtests, the playtest selected; in World and Live view, the playtest whose input drives the moment. |
| `moment` | In World, the moment in view; in Live view, the playtest replayed and the frame it pauses at. |
| `entity` | In World, the entity selected, by its id in the engine's answer. |

Only what the area in view has selected is told; everything else is `null`.

### `report_limit`

The agent says that the engine cannot do what the producer needs, and what it did instead. The studio
only records it, for the producer to read; nothing is sent anywhere. A report to the engine is made from it
only with the producer's yes on its exact text.

```toml
[[limit]]
id = "l-0001"
at = "2026-12-01T03:07:07Z"
by = "claude-code 2.1.330"
engine = "0.1.0"
need = "A button that works for every tool except the one already chosen."
limit = "A `when` cannot say 'not equal'."
workaround = "One connection per other tool."
files = ["scenes/main.toml"]
```

`need` and `limit` are required. `files` must be files of the project. A project keeps at most 200.

## What the studio sees

Every tool call is kept while the project is open (the last 1,000) and told to the screens as the event
`bridge-call`; `bridge_calls` gives the list. One call:

```json
{
  "id": 3,
  "at": "2026-12-01T03:06:27Z",
  "by": "claude-code 2.1.330",
  "tool": "shot",
  "input": {"input": "tests/hamlet.toml"},
  "worked": true,
  "message": null,
  "took_ms": 18.7,
  "engine_ms": 17.2,
  "pictures": [{"store": "cache", "path": "bridge/shot-1f0c9a7e5b2d4c18.png"}]
}
```

`by` is the agent as it named itself to the bridge. `worked` is false when the tool refused the input or
the engine could not answer; `message` says why. A check that finds problems worked: its answer says so.

## The protocol

Both eras of MCP are served on the one address:

- **2026-07-28**: no handshake. Each request carries `_meta` with
  `io.modelcontextprotocol/protocolVersion` and `io.modelcontextprotocol/clientCapabilities`, and over
  HTTP the headers `MCP-Protocol-Version`, `Mcp-Method` and, for `tools/call`, `Mcp-Name`.
  `server/discover`, `tools/list`, `tools/call`.
- **2025-11-25 and 2025-06-18**: `initialize` first, which gives a session in the header `Mcp-Session-Id`;
  then `tools/list`, `tools/call`, `ping`.

One JSON-RPC message per request, answered with one JSON object (`application/json`); a notification is
answered `202 Accepted`. No batches, no event stream, no `GET`.

| answer | when |
|---|---|
| `401` | No token, or a wrong one. |
| `403` | A `Host` that is not `127.0.0.1:<port>` or `localhost:<port>`, or an `Origin` that is not one of them: a web page. |
| `404` | Another path than `/mcp`; a method the bridge does not have (2026-07-28); a session it does not know (2025). |
| `405` | `GET`, `DELETE` or another method than `POST`. |
| `413`, `431` | A body larger than 1 MiB, headers larger than 16 KiB. |
| `415` | A body that is not `application/json`. |
| `400` | A body that is not one JSON-RPC message; a 2026-07-28 request whose headers or `_meta` do not match (`-32020`), whose version the bridge does not speak (`-32022`), or that lacks the client's capabilities (`-32602`). |
| `503` | More than 16 calls at once. |

Each refusal has a JSON-RPC error with one line that says why. A request refused before the bridge
read all of it (`400`, `413`, `431`, `503`) still ends as an answer does: the bridge writes the refusal,
then reads and throws away what the caller still sends, up to 4 MiB or half a second, and closes after
the caller does. A caller that sends more than that before it reads may see a reset.

## Not verified yet

- With the Claude desktop app and with Claude Code themselves: neither was connected while the bridge was
  built. The official MCP clients for Rust (rmcp 3.12.0) and TypeScript (1.32.2, which Claude's apps are
  built on) were, over HTTP and through the pass-through ([0006](decisions/0006-the-bridge.md)).
- That Claude Code starts a tool server in the folder `claude` was started in, which `--bridge` with no
  project needs. The pass-through itself was run that way from a project's folder and from a folder above
  any project.
- On Windows and Linux.
