# 0007. Agents are started by their command lines, read as a stream

**State** accepted · **Date** 2026-12-01

## Question

The owner decided that Claude Code and Codex are built in, that none is favoured, that the producer's own
agent is the agent, and that the studio never sees, stores or sends an agent's credentials. How does the
studio start each agent in a project, hold a conversation with it, and bring its requests for permission to
the producer?

The handover names six things an adapter does: is it installed and which version, is it signed in; start
it in the project folder with the bridge connected; send a message; read the stream of what it says and
does; pass a request for permission to the producer and the answer back; stop it and resume it later.

Neither `claude` nor `codex` is installed on the build machine, and nothing may be installed or signed in to
there. So every flag and shape below comes from the makers' documentation, and the adapters are proven
against a made-up agent. What only the real programs can prove is listed at the end, and in
[the checklist](../agents-checklist.md) for the day they are installed.

## Options

1. **Each agent's command line, read as a stream.** Start the installed program as a child process in the
   project folder, write messages to its standard input and read newline-delimited JSON from its output.
2. **Each maker's SDK.** Anthropic's Agent SDK (TypeScript and Python) and OpenAI's Codex SDK
   (TypeScript) wrap the same programs: the Agent SDK starts `claude` with the same flags and speaks the
   same stream. Using them from the studio's Rust core means carrying a Node or Python runtime beside it,
   or a second program in another language, to reach the same process.
3. **For Codex: `codex exec --json`, or `codex app-server`.** `exec` runs one request to its end and
   prints JSON events; it cannot ask anyone for approval: it runs in a sandbox or sends approvals to an
   automatic review. The app server holds a conversation over JSON-RPC on standard input and output and
   sends each request for approval to its client, then waits for the answer.
4. **For Claude Code's permission prompts: `--permission-prompt-tool stdio`, a permission tool on the
   bridge, or a `PermissionRequest` hook.** With `stdio`, each prompt arrives on the stream as a
   `control_request` of subtype `can_use_tool` and the answer goes back as a `control_response`, which is
   how the maker's Agent SDK does it (its `can_use_tool` callback sets the tool to `stdio`). A tool on the
   bridge would be a tenth tool that every agent connected to the bridge sees and pays for in context, and
   would tie the bridge to one agent. A hook is a program run per prompt, with its own way back to the
   studio.

## Numbers

Apple M5 Pro, macOS 27.2, Rust 1.100.0, on 2026-12-01. The made-up agent is `crates/agents/src/bin/`.

| what | number |
|---|---|
| Tests of both adapters against the made-up agent (`crates/agents/tests/made_up.rs`) | 37, every failure it plays, for each agent |
| One run of those tests, eight runs in a row | 1.0 to 1.3 s, all passing every time |
| Agent processes left on the machine after the eight runs (`ps`) | 0 |
| Stopping an agent in the middle of a slow answer | under 3 s, the test's limit, each run |
| Crates added | 1 (`agents`), with one dependency the workspace already had (`serde_json`) |
| The screens' JavaScript with the Agent screen, after the bridge's merge | 306,085 bytes, limit 330,000 (284,874 before both) |

What the SDKs would add was not measured: they need a runtime the studio does not ship, and the programs
they wrap are not installed here. Time to the first word, whether resuming works and what breaks across
versions can only be measured with the real programs (the checklist).

The documentation read, on 2026-12-01 (none of the pages shows a date of its own):

| maker | page | what it gave |
|---|---|---|
| Anthropic | [CLI reference](https://code.claude.com/docs/en/cli-reference) | `-p`, `--output-format stream-json`, `--input-format stream-json`, `--verbose`, `--mcp-config`, `--strict-mcp-config`, `--permission-mode` and its values, `--permission-prompt-tool`, `--resume`, `--session-id`; `claude auth status` prints JSON and exits 0 when signed in, 1 when not (its `authMethod`, from 2.1.268) |
| Anthropic | [Run Claude Code programmatically](https://code.claude.com/docs/en/headless) | the stream's `system`/`init`, `api_retry`, `permission_denied`, `result` with `session_id`, `total_cost_usd`, `permission_denials`; from 2.1.302 `-p` denies what needs approval unless a hook or a permission tool approves it |
| Anthropic | [Agent SDK, TypeScript](https://code.claude.com/docs/en/agent-sdk/typescript) | the shapes of `SDKSystemMessage` (`claude_code_version`, `mcp_servers` with `status`), `SDKAssistantMessage`, `SDKUserMessage`, `SDKResultMessage` (its subtypes and `errors`), `PermissionResult` (`allow` with `updatedInput`, `deny` with `message`) |
| Anthropic | [MCP](https://code.claude.com/docs/en/mcp) | an HTTP tool server as `{"type": "http", "url", "headers"}`; `--strict-mcp-config` loads only the servers passed with `--mcp-config` |
| Anthropic | [Agent SDK for Python](https://github.com/anthropics/claude-agent-sdk-python), `_internal/transport/subprocess_cli.py`, `_internal/query.py`, `client.py`, `types.py` on `main` | the control protocol: `control_request` `initialize` and `interrupt`, `can_use_tool` with `tool_name`, `input`, `tool_use_id`, `decision_reason`, `blocked_path`; `control_response` `success` and `error`; `control_cancel_request`; a user message as `{"type": "user", "message": {"role": "user", "content": …}, "parent_tool_use_id": null, "session_id": …}`; `--resume=<id>` as one word; the SDK removes `CLAUDECODE` from the agent's environment. Parts of `types.py` were read only as a summary. |
| OpenAI | [Non-interactive mode](https://developers.openai.com/codex/noninteractive) | `codex exec --json` and its events; `exec` cannot ask for approval |
| OpenAI | [App server](https://developers.openai.com/codex/app-server) | `codex app-server`, JSON-RPC without the `"jsonrpc"` field over JSONL; `initialize`, `initialized`, `thread/start`, `thread/resume`, `turn/start`, `turn/interrupt`; `item/started`, `item/completed` with `agentMessage`, `commandExecution`, `fileChange`, `mcpToolCall`; `turn/completed` with its status; `error` with `willRetry`; `item/commandExecution/requestApproval` and `item/fileChange/requestApproval` with the decisions `accept` and `decline`; `serverRequest/resolved`; `thread/tokenUsage/updated` |
| OpenAI | [MCP](https://developers.openai.com/codex/mcp) and [configuration](https://developers.openai.com/codex/config-reference) | `mcp_servers.<name>` with `url`, `bearer_token_env_var`, `required`; `approval_policy` `on-request`; `sandbox_mode` `workspace-write` |
| OpenAI | the CLI's commands reference, linked from those pages | `codex login status` exits 0 when signed in |

Codex's pages name no version. A third-party tracker of its releases gave 0.162.1 as the newest on
2026-10-09; it was not confirmed against the project's own releases page.

## Decision

**Option 1, the command lines, for both agents**: a crate of its own, `crates/agents`, that names agents and
no engine. One trait for the six things (`Adapter`, `Session`), one adapter per agent, and the core's
`studio_core::agent` turns their events into the conversation the Agent screen shows. The SDKs reach the
same processes through a second runtime; the stream is the same either way, and the studio keeps one
language.

**Claude Code** is started in the project folder as

```text
claude -p --output-format stream-json --verbose --input-format stream-json
       --mcp-config <file> --strict-mcp-config
       --permission-mode default --permission-prompt-tool stdio [--resume=<id>]
```

- The bridge for this run only: `--mcp-config` names a file the adapter writes into the studio's own
  folder for the run (outside the project, readable only by the person), holding the bridge's address and
  `Authorization: Bearer <token>`. It is removed once Claude Code has said it started. The token is never
  on a command line, where other programs could read it.
- No other tool server: `--strict-mcp-config`, and the adapter reads the servers in `system`/`init`. If
  any server but the bridge is there, it stops the agent and says so; if the bridge is not connected it
  says that in words.
- Permission: `--permission-prompt-tool stdio` (option 4). Each prompt becomes a record the screen shows
  as a card with the exact action (the tool, the file relative to the project or marked outside it, the
  command) and two buttons. The answer goes back only from the producer's click, with the input as the
  agent gave it. `--permission-mode default` makes it ask whatever its own settings say. A prompt the
  agent takes back (`control_cancel_request`) is shown as withdrawn. Any other request of the agent's is
  answered with an error, never with yes.
- Its version is asked with `--version` and must be 2.1.268 or a later 2.1 version (the line the
  documentation of 2026-12-01 describes; the handover saw 2.1.330). Its `--help` must list every flag
  above. Signed in is `claude auth status`'s exit code; of what it prints only `authMethod` is read.

**Codex** is started in the project folder as

```text
codex -c 'mcp_servers={gamestudio16x={url="…",bearer_token_env_var="GS16X_BRIDGE_TOKEN",required=true}}' app-server
```

with the bridge's token in that one variable of the agent's own environment. The app server (option 3),
because only it passes approvals to the studio. The conversation opens with `initialize`, `initialized`
and `thread/start` in the project folder with Codex's own posture for asking, `on-request` in a
`workspace-write` sandbox; each message is a `turn/start`; stop is `turn/interrupt` and the end of the
process; resume is `thread/resume` with the thread's id. Its version must be 0.162.0 or a later 0.x
version; its `--help` must list `app-server`, `login` and `--config`, and `codex app-server --help` must
answer. Signed in is `codex login status`'s exit code; what it prints is not read.

**For both**:

- The studio never reads, stores or sends a credential, never signs in for anyone, and never starts an
  agent outside the project folder. How this was checked: `crates/agents/tests/no_credentials.rs` fails
  if any line of the crate's code names a place where an agent keeps its credentials, a keychain or a way
  to sign in, and if the library opens any file but the bridge's or writes any but the run's tool server
  file. The short questions (`--version`, `--help`, the sign-in status) run in the system's temporary
  folder, so they are handed nothing of any project.
- The bridge is read from `.gamestudio16x/bridge.json` by one function, `agents::bridge::read`: layout 1
  as the bridge writes it ([bridge.md](../bridge.md), record 0006), `format` checked first, then `url` and
  `token`; another layout, or an address that is not on this machine, is refused in one line. If the
  bridge's file changes, that function changes and nothing else. The calls an agent makes through the
  bridge are the bridge's own log; the Agent screen lists them.
- Each request has an id unique in the project (`req-<milliseconds>-<n>`) and the words the producer
  wrote, and carries what the producer is looking at as one line after the words: the bridge's own record
  of it (`LookingAt`), the same that answers an agent's `looking_at`, taken from the last area in view
  before Agent. At its start and its end the core calls the changes package's
  `OpenProject::request_started` and `request_ended` (record 0008), so what the agent changed is grouped
  by request and can be rejected. If the first snapshot cannot be taken, the request is not sent: the
  producer could not reject what the agent would change. A project that closes while a request runs ends
  it with its snapshot.
- Costs and limits: the screen shows what the agent reported (`total_cost_usd`, `usage.*`,
  `tokenUsage.*`), under its own names, and nothing invented.
- No agent process outlives its session: stopping closes the agent's input, waits up to 2 s, then ends the
  process; dropping a session does the same; closing the project stops its agent.

**What the made-up agent proves**: that each adapter starts the program with the flags, configuration and
environment above, in the project folder; reads every shape of the cited pages that the screen needs;
passes a request for permission to the producer and does nothing until the answer; tells an error, a crash
in the middle of an answer (with the agent's last line), output that is not the stream, and a tool server
besides the bridge, in words; makes a real HTTP call to a bridge with the token it was given; stops a slow
answer at once; resumes by id; and leaves no process running.

**What only the real programs can prove**, never run here:

- That `claude` accepts these flags together, and that `--permission-prompt-tool stdio` sends
  `can_use_tool` requests to a client that is not the Agent SDK. The value `stdio` is the SDK's, not the
  CLI reference's.
- That Claude Code needs no answer to `initialize` beyond what is sent, and when it prints `system`/`init`
  (at start or at the first message).
- That `codex -c 'mcp_servers={…}'` replaces the whole table of tool servers rather than adding to it
  (marked GUESSED in the code), and the form of `mcpServer/startupStatus/updated` (also GUESSED).
- The form of the reply to a Codex approval, `{"id": …, "result": {"decision": "accept" | "decline"}}`
  (GUESSED: the decisions' words are documented, the envelope was not found).
- That `thread/start` takes `cwd`, `approvalPolicy` and `sandbox` as named here.
- The version lines and help texts of the real programs, the time to the first word, and what each prints
  when it is not signed in in the middle of a conversation.
- A real agent's call through the real bridge. The made-up agent's call is a bare `tools/call` over HTTP
  with the token, answered by a fake bridge in the tests; the real bridge wants MCP's headers, which a
  real agent sends.

## What would change it

- The checklist run against the real programs disagrees with a shape or a flag: the adapter changes, and
  this record is replaced by one that says what was found.
- Claude Code stops offering `stdio` as a permission tool to programs other than its SDK: a permission tool
  on the bridge (option 4) is the next choice, and the bridge's decision changes with it.
- Codex's app server changes in a way its `--help` does not show: the version range narrows, or the
  adapter follows its generated schema (`codex app-server generate-json-schema`).
- A third agent: the trait is written for these two; the third will show what it got wrong.
