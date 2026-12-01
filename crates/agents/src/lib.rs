//! The agents GameStudio16x starts: Claude Code and Codex, by their command lines.
//!
//! The producer's own agent is the agent. The studio never runs one with a key
//! of its own, never signs in for the producer, and never sees, stores or sends
//! an agent's credentials: signing in is done by the agent's own command, in its
//! own way, and the studio only asks that command whether it is signed in.
//!
//! An adapter does six things for one agent (`Adapter` and `Session`): is it
//! installed and which version; is it signed in; start it in the project folder
//! with the studio's bridge as its one tool server; send a message; read the
//! stream of what it says and does (`Event`, handed to `Start::on_event`); pass
//! a request for permission to the producer and the answer back; stop it, and
//! resume it later.
//!
//! Neither agent was installed where this was written. Every flag and every
//! event's shape comes from the makers' documentation, read on 2026-12-01 and
//! cited in `docs/decisions/0007-agents-by-their-command-lines.md`, and was run
//! only against the made-up agent in `src/bin/`. Each adapter asks the installed
//! command what it offers before it starts it, and refuses a version it does not
//! know.
//!
//! This crate names agents, not engines.

use std::path::{Path, PathBuf};

use serde_json::Value;

pub mod bridge;
mod claude;
mod codex;
mod process;
mod program;
pub mod version;
mod words;

pub use bridge::Bridge;
pub use claude::ClaudeCode;
pub use codex::Codex;
pub use program::{search_path, set_search_path};

/// The agents the studio knows, in the order the Agent screen lists them. None is favoured:
/// the order is the alphabet's.
pub fn all() -> Vec<std::sync::Arc<dyn Adapter>> {
    vec![std::sync::Arc::new(ClaudeCode::default()), std::sync::Arc::new(Codex::default())]
}

/// What the studio asks of an agent.
pub trait Adapter: Send + Sync {
    /// Stable, lower case: `claude-code`, `codex`.
    fn id(&self) -> &'static str;
    /// The name people know it by.
    fn name(&self) -> &'static str;
    /// The page where its maker says how to install it and sign in. Shown when it is not installed.
    fn install_page(&self) -> &'static str;
    /// Use this program instead of looking for the command. `None` goes back to looking.
    fn use_program(&self, program: Option<&Path>);

    /// Is it installed, and which version? Asks the installed command for its version and its
    /// help, and refuses a version or a command line the studio does not know.
    fn find(&self) -> Found;

    /// Is it signed in? Asked of the agent's own command, never by reading its files.
    fn signed_in(&self, installed: &Installed) -> SignIn;

    /// Start it in the project folder, with the bridge as its one tool server.
    fn start(&self, installed: &Installed, start: Start) -> Result<Box<dyn Session>, Refusal>;
}

/// An agent the studio started. Dropping it stops the agent: no process is left running.
pub trait Session: Send {
    /// Send the producer's next message.
    fn send(&mut self, words: &str) -> Result<(), Refusal>;
    /// The producer's answer to a request for permission, by the id of `Event::Asks`.
    fn answer(&mut self, ask: &str, decision: Decision) -> Result<(), Refusal>;
    /// Stop it now: what it is doing is interrupted and its process ends. The conversation can
    /// be taken up again with `Start::resume` and `resume_id`.
    fn stop(&mut self);
    /// The id under which the agent saved this conversation, once it has said it.
    fn resume_id(&self) -> Option<String>;
    /// The agent's process, for the tests that check nothing is left running.
    fn pid(&self) -> u32;
}

/// Whether an agent is installed and can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// No command of that name on this machine.
    NotInstalled,
    /// Installed, and the studio cannot use it. `reason` is one line for people that says what
    /// was found and what the studio knows.
    Unusable {
        reason: String,
    },
    Installed(Installed),
}

/// An agent that is installed in a version the studio knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub program: PathBuf,
    /// As the command printed it, `2.1.330`.
    pub version: String,
}

/// What the agent's own command said about signing in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignIn {
    /// Signed in. `how` is the kind of sign-in in the agent's own word (`claude.ai`), when it said.
    Yes {
        how: Option<String>,
    },
    No,
    /// The command could not be asked, or answered something the studio cannot read.
    Unknown {
        reason: String,
    },
}

/// How to start an agent for one project.
pub struct Start {
    /// The project's folder, canonical. The agent works here and nowhere else.
    pub project: PathBuf,
    /// The studio's bridge for this project.
    pub bridge: Bridge,
    /// A folder of the studio's own for this run, outside the project, where the adapter may write
    /// the agent's configuration for this run.
    pub scratch: PathBuf,
    /// Take up the conversation the agent saved under this id.
    pub resume: Option<String>,
    /// Everything the agent says and does, in order, on a thread of the adapter's own.
    pub on_event: Box<dyn Fn(Event) + Send + Sync>,
}

/// The producer's answer to a request for permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

/// Why something could not be done, in one line for people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal(pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Something an agent did, about to be done, or asks to do, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// The agent's own name for the tool: `Bash`, `commandExecution`, `mcp__gamestudio16x__test`.
    pub tool: String,
    /// What it asks to do, to follow "asks to": "run the command".
    pub ask: String,
    /// What it did, to follow the agent's name: "ran the command".
    pub did: String,
    /// What it acts on, exactly as the agent gave it: the command, the file (relative to the
    /// project when it is inside it), the address.
    pub subject: Option<String>,
    /// The subject is a file outside the project folder.
    pub outside_project: bool,
}

/// What an agent says and does, as the studio reads it from its stream.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The agent is running. `session` is the id to resume it by.
    Started { session: String, version: Option<String> },
    /// The agent said something to the producer.
    Said { text: String },
    /// The agent used a tool.
    Ran { id: String, action: Action, input: Value },
    /// What came back from a tool the agent used.
    CameBack { id: String, ok: bool, text: String },
    /// The agent changed these files, relative to the project when inside it.
    Changed { files: Vec<String> },
    /// The agent asks the producer's permission. Nothing happens until `Session::answer`.
    Asks { id: String, action: Action, reason: Option<String>, input: Value },
    /// The agent no longer asks this.
    Withdrawn { id: String },
    /// Something the producer should know, in the studio's words: the agent is trying again, it
    /// printed something that is not its stream.
    Note { text: String },
    /// What the agent reported about costs and limits, in its own names and values.
    Reported { items: Vec<(String, String)> },
    /// The agent finished the producer's last message. `reason` says why it did not succeed.
    TurnEnded { ok: bool, reason: Option<String> },
    /// The agent's process ended. `reason` is `None` when the studio stopped it.
    Ended { reason: Option<String> },
}

/// Text cut to `max` characters, saying how much was left out.
pub fn clip(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}… ({} more characters)", count - max)
}
