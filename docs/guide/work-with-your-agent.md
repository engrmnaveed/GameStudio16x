# Work with your agent

**Agent** starts your own coding agent in the project, Claude Code or Codex, and shows what you asked, what
it did, and what it waits for you to allow.

> **Not yet run with a real agent.** The studio was built where neither agent was installed. Everything on
> this page was tested against a made-up agent that speaks the same language as each real one. Until both
> have been run from the studio, expect rough edges.

## Choose the agent

![Agent with no conversation yet: Choose an agent. Claude Code 2.1.330, Ready, signed in with claude.ai, with the button Start Claude Code. Codex 0.162.1, Not signed in: sign in with Codex itself, then check again; the studio never signs in for you. On the right, Through the bridge: no agent has called the bridge since the project opened.](images/agent-choose.png)

*Recorded answers: Claude Code installed and signed in, Codex installed and not signed in.*

The studio asks each agent's own command whether it is installed, which version, and whether it is signed
in, and says so beside it in words:

- **Ready**: installed in a version the studio knows, and signed in. **Start** starts it.
- **Not signed in**: sign in with the agent itself, in its own way, then **Check again**.
- **Not installed**: the line gives its maker's page.
- **Failed**: a version the studio does not know, or a command it cannot ask. The line says what was found
  and what the studio knows.

The studio looks for each agent on the same `PATH` your terminal has: once when it starts, it asks your
login shell for its `PATH`, and nothing else of it, and starts the agent with it, so the agent finds your
tools as it does in a terminal. If an agent is installed where the studio does not look, **Choose its
program…** on its line and pick the program; the studio keeps your choice in its settings.

The studio never installs an agent, never signs in for you, and never sees, stores or sends your agent's
credentials. The agent works on your own plan with its maker.

When you start one, the studio starts it in the project's folder with the studio's
[bridge](../bridge.md) as its only tool server, so it can check the project, run it, run the playtests and
look at the world the way the studio does. Any other tool server the agent would start stops it, and the
screen says why.

## Ask, and see what it did

![A conversation with Claude Code, waiting for you. The end of the first request: Claude Code changed scenes/valley.toml, used the studio's tool test, 7 of 7 playtests pass, and said the name is fixed; Claude Code finished this request. Request 2, Clear out the old build output too: Claude Code ran the command rm -rf build, not back yet, and asks to run the command rm -rf build, with the buttons Allow and Do not allow. Below, the box for the next request, pointing at Live view. On the right, what Claude Code reported: total_cost_usd 0.0421 and its other numbers.](images/agent.png)

*Recorded answers: a made-up conversation with Claude Code in River Town.*

Write your request in the box at the foot, in plain words, and **Send**. The request carries what you were
looking at before you opened Agent, such as the playtest or the entity you had selected: the box says what,
and **Leave it out** sends the words alone. The quickest way to point is the **Ask the agent about this**
button on a problem, a playtest, a picture's difference or an entity: it opens Agent with that thing
pointed at and the box ready.

What the agent does arrives as it does it, in plain words, with what it printed set apart:

- what it **said**;
- what it **ran**: a command, a file it read, a tool of the studio, and what came back;
- what it **changed**: the files, by their place in the project.

Each request ends with **finished**, **did not finish** and why, or **stopped**.

What the agent changes during a request is grouped under your words in
[Changes](review-what-changed.md), with the playtests before and after, so you can accept it or put it back.
While they wait for your review, a finished request has **See its changes**, and each file it changed opens
its own change.

## Allow, or do not allow

When the agent asks to do something, the request waits for you. Agent says so in the list of areas
(**asks**) and shows the exact action: the command, or the file, as the agent gave it, and why the agent
says it needs it. **Everything it gave** shows the whole of it. A file outside the project folder is said
so.

**Allow** lets the agent do it; **Do not allow** tells it no. Nothing is allowed until you click, and no
setting allows everything. If the agent takes its question back, the card says so.

## Stop and resume

**Stop** stops the agent at once; the request it was on ends as stopped. **Resume** takes the conversation
up where it was. If the agent fails, the screen says why, in the agent's last words when it gave any.

The studio keeps the conversation while the project is open. When you close the project it is gone from
the Agent screen; the words of your requests and what the agent changed stay in
[Changes](review-what-changed.md).

## What else it shows

- **What the agent reported** about its costs and limits, under the agent's own names, and nothing the
  studio worked out.
- **Through the bridge**: every tool an agent called through the bridge, this one or one working in its own
  app, with who called it and whether it worked.

---

Next: [Review what changed](review-what-changed.md) · [Guide](README.md)
