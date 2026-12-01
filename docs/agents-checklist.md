# Checks to run on the day the agents are installed

The adapters for Claude Code and Codex were built and proven against a made-up agent, because neither was
installed on the build machine ([decision 0007](decisions/0007-agents-by-their-command-lines.md)). This is
the short list of what only the real programs can prove. Run it once both are installed and signed in by
their owner, in their own way; the studio never signs in for anyone.

Use a copy of a test project, never a real one: the agent will change its files. Note each answer, the
version of each agent, and the date, in a new decision record that replaces 0007 where they disagree.

## Before the studio

1. `claude --version` and `codex --version`. Is each inside the range the studio knows (Claude Code
   2.1.268 and later 2.1; Codex 0.162.0 and later 0.x)? If not, the Agent screen says so in one line:
   check that line, and decide whether to widen the range after the checks below.
2. `claude --help`: does it list `--print`, `--output-format`, `--input-format`, `--verbose`,
   `--mcp-config`, `--strict-mcp-config`, `--permission-mode`, `--permission-prompt-tool`, `--resume`?
   `codex --help`: `app-server`, `login`, `--config`? Does `codex app-server --help` answer?
3. `claude auth status` and `codex login status`, signed in and signed out: is the exit code 0 and then
   not 0? (Only the exit code is read, and Claude Code's `authMethod`.)

## In the studio, with each agent

Open the copy of the project with the bridge running, open Agent, start the agent.

4. **The bridge alone.** Add another tool server to the agent's own settings first. Does the agent start
   with only the studio's bridge? For Claude Code, the `system`/`init` line lists one server, connected.
   For Codex, does `-c mcp_servers={…}` replace the whole table (the code marks this GUESSED), and what does
   `mcpServer/startupStatus/updated` look like (also GUESSED)? If another server starts, the studio must
   stop the agent and say so.
5. **A conversation.** Send "Say hello and do nothing else." Does the answer appear, and the costs the
   agent reports? How long to the first word? (A number for the record.)
6. **A tool call through the bridge.** Ask it to run the playtests with the studio's tool. Does the call
   arrive at the bridge with the token, and does the Agent screen show what came back?
7. **Permission, allowed and refused.** Ask it to change one line of a scene file, and allow it; then to
   run `ls`, and refuse it. For Claude Code: does `--permission-prompt-tool stdio` send `can_use_tool` to
   the studio, outside the Agent SDK? For Codex: is the reply `{"id": …, "result": {"decision": "accept"}}`
   taken (GUESSED)? Does the agent wait until the click, every time?
8. **Taken back.** Interrupt with Stop while a request for permission waits. Is it shown as no longer
   asked, and does the process end within two seconds?
9. **Resume.** Stop, then Resume. Does the agent remember the conversation (Claude Code's `--resume=<id>`,
   Codex's `thread/resume`)?
10. **Signed out in the middle.** Sign the agent out in its own way while it is started, then send a
    request. Is the failure said in words, without the studio touching any credential?
11. **Nothing left running.** Close the project and quit the studio. Is any `claude` or `codex` process
    left (`ps`)?

## After

12. Note what each agent printed that the studio skipped as "not its stream" (it is told once per run).
13. Put every disagreement into the adapters, with the made-up agent changed to print what the real one
    did, so the tests keep it true.
