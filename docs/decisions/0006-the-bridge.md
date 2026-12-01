# 0006. The bridge: hosted by the studio, MCP written here

**State** accepted · **Date** 2026-12-01

## Question

How does a coding agent reach the open project? The architect's row for 0.2 says: the running studio
hosts an MCP server over HTTP on 127.0.0.1 with a token made at each start, `.gamestudio16x/bridge.json`
says where it is, and `gamestudio16x --bridge PROJECT` passes standard input and output on for agents
that need it. Left to measure: the protocol's code (the official Rust SDK or a small server written here),
the cost of the tool list, the time of one call, and the steps for a producer to connect.

## Options

1. **rmcp 3.12.0**, the official Rust SDK, with its Streamable HTTP server, its stdio transport, tokio and
   hyper.
2. **A small server written here**, std only: HTTP/1.1 for one request per connection, JSON-RPC, and the
   four methods needed (`server/discover` or `initialize`, `tools/list`, `tools/call`, `ping`).

The specification changed under both: version 2026-07-28 (the current one, read on 2026-12-01) removed
the `initialize` handshake and sessions, and puts the version and the client's capabilities in each
request's `_meta`, repeated in headers. The newest TypeScript SDK on npm (1.32.2), which Claude's apps are
built on, still speaks only the handshake era (up to 2025-11-25). So a server must speak both.

## Numbers

Apple M5 Pro, macOS 27.2, Rust 1.100.0, engine 0.1.0, River Town. The machine was shared with other
builds (load 7 to 8). Each server built alone in a scratch workspace with `cargo build --release` from
clean, serving the same seven tools over HTTP with a token and over stdio.

| | rmcp 3.12.0 | written here |
|---|---|---|
| Crates in the build | 81 | 14 |
| Crates new to the studio's `Cargo.lock` | 16 | 0 |
| Clean release build, wall / CPU | 13.7 s / 71 s | 2.8 s / 6.8 s |
| Program, unstripped / stripped | 6.9 MB / 4.6 MB | 0.72 MB / 0.57 MB |
| An async runtime in the core | yes (tokio) | no |
| Lines of protocol code kept here | about 150 | about 910 (HTTP, MCP, text, pass-through) |

Correct against real clients, each over HTTP and through the built `gamestudio16x --bridge`:

| client | handshake era | 2026-07-28 | wrong token |
|---|---|---|---|
| rmcp 3.12.0 client (Initialize, Discover, Auto) | works | works | refused |
| TypeScript SDK 1.32.2 client | works (negotiates 2025-11-25) | not offered by it | refused |

Each listed nine tools, called `check`, `shot` (picture returned as `image/png`), a hostile input
(refused, `isError`), an unknown tool (`-32602`), `looking_at` and `report_limit`.

The tool list as an agent receives it: **5,902 characters**, about 1,500 to 1,700 tokens (4 and 3.5
characters a token). The engine's own words for each input make most of it; `inspect` and `run` are the
largest (1.6 and 1.2 KB).

One call, `check` of River Town, 20 times, release build, three runs:

| | median ms | p95 ms |
|---|---|---|
| through the bridge, from the client | 4.2 to 4.5 | 4.5 to 4.8 |
| the engine inside that call | 4.0 to 4.2 | 4.2 to 4.5 |
| the engine run directly | 4.0 to 4.1 | 4.2 to 4.5 |
| through the pass-through, average | 4.2 to 4.3 | |

The bridge adds 0.2 to 0.4 ms. A `shot` adds about 1.5 ms more, to read and encode its 40 KB picture.

Steps to connect ([bridge.md](../bridge.md)), counted from an open project: the Claude desktop app, four
(open Edit Config, paste one entry, save, restart the app), once per project; Claude Code in a terminal,
two (one `claude mcp add` command, start `claude`), once per project. Neither app was on the machine, so
these steps are written from their documentation and not yet walked.

## Decision

**The server written here.** It is the smaller on every measure, adds no crate to the studio, keeps the
core free of an async runtime, and was correct against both official clients in both eras. rmcp would save
about 750 lines and follow the specification's next change for us; that is its case, and a reason to
measure again at the next change of the specification.

The rest of the architect's row stands as written. Added on measurement:

- Both eras on one address: 2026-07-28 statelessly, the handshake with a session for older clients.
- Answers are `application/json` only; no event stream, no `GET`.
- The engine's JSON is passed without the spaces between its parts: same keys, order and values, about a
  third fewer characters than the engine's indented print.
- `shot` returns its picture with the answer, so an agent without file tools (the Claude desktop app) sees
  it.
- The pass-through reads `bridge.json` again when the studio stops answering, and starts an older client's
  session again, so one entry in an agent's settings survives restarts of the studio.

## What would change it

- A specification change that the code here cannot follow in a day: measure rmcp again.
- Claude Code or the Claude desktop app failing against the bridge when the owner installs them.
- Steps to connect: a desktop app entry is per project. `gamestudio16x --bridge` with no project, following
  whichever project the studio has open, would make it once per machine; that is a change to the
  architect's row, proposed and not built.
