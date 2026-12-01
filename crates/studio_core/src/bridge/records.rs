//! What the bridge keeps and tells: where it is, each call an agent made, what the producer
//! is looking at, and the limits an agent reported.
//!
//! `BridgeCall` and `LookingAt` cross to the screens, so their JSON is mirrored in
//! `app/ui/src/backend/bridge.ts`. Field names are snake_case on the wire.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{Diagnostic, ImageRef, Moment};

/// What `.gamestudio16x/bridge.json` holds while the studio has the project open: where an
/// agent reaches the bridge, and the token it must send. Written when the bridge starts and
/// removed when it stops. The token is new at each start and worth nothing after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeFile {
    /// The layout of this file. 1.
    pub format: u32,
    /// The program that serves it: `GameStudio16x`.
    pub studio: String,
    pub version: String,
    /// The address an agent posts to: `http://127.0.0.1:<port>/mcp`.
    pub url: String,
    /// Sent by the agent as `Authorization: Bearer <token>`.
    pub token: String,
    /// The process of the studio that serves it.
    pub pid: u32,
    /// When it started, in UTC.
    pub started: String,
}

/// One call of a tool by an agent, as the studio saw it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeCall {
    /// From 1, in the order the calls arrived since the bridge started.
    pub id: u64,
    /// When it arrived, in UTC.
    pub at: String,
    /// The agent, as it named itself to the bridge (`claude-code 2.1.330`). None when it did not say.
    pub by: Option<String>,
    pub tool: String,
    /// The input, as the agent sent it.
    pub input: Value,
    /// True when the tool ran and gave its answer. An answer that says the project has problems
    /// is still an answer.
    pub worked: bool,
    /// Why it did not work, in one line. None when it worked.
    pub message: Option<String>,
    /// From the request read to the answer ready, in milliseconds.
    pub took_ms: f64,
    /// The engine's own share of that, when the tool ran the engine.
    pub engine_ms: Option<f64>,
    /// The pictures the tool drew, in the studio's cache, for the screens to show.
    pub pictures: Vec<ImageRef>,
}

/// What is on the producer's screen, as the screens tell the shell when it changes. Every
/// field is optional: the screens say what they know and nothing more.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LookingAt {
    /// The area in view, by id (`live`, `problems`, `playtests`, `world`, ...).
    pub area: Option<String>,
    /// The problem selected in Problems, as the engine reported it.
    pub problem: Option<Diagnostic>,
    /// The playtest selected, by its file relative to the project folder.
    pub playtest: Option<String>,
    /// The moment in view: in World, or a playtest replayed in Live view.
    pub moment: Option<Moment>,
    /// The entity selected at that moment, by its id in the engine's answer.
    pub entity: Option<String>,
}

/// A limit of the engine an agent reported: what the producer needed, what the engine could
/// not do, and what the agent did instead. Kept in `.gamestudio16x/limits.toml` for the
/// producer to read; a report to the engine is made from it only with the producer's yes.
///
/// The same entry is the project's record of the workaround (handover part 3): its lines sit
/// between two marks named by its `id` in the `files`, its `proof` must pass before and after
/// it is removed, and `issue`, `fingerprint` and `fixed_in` tie it to the report behind it
/// (`crate::workarounds`, record 0009). Those four fields are empty until known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitClaim {
    /// `l-0001`, in the order they were reported in this project.
    pub id: String,
    /// When, in UTC.
    pub at: String,
    /// The agent, as it named itself. Empty when it did not say.
    pub by: String,
    /// The engine's version when it was reported. Empty when the engine did not answer.
    pub engine: String,
    /// What the producer needed, in the agent's words.
    pub need: String,
    /// What the engine cannot do, in the agent's words.
    pub limit: String,
    /// What the agent did instead. Empty when it found no way around.
    pub workaround: String,
    /// The project's files the workaround is in, relative to the project folder.
    pub files: Vec<String>,
    /// The playtest that shows the need is met, before and after the workaround is removed.
    #[serde(default)]
    pub proof: String,
    /// The issue of the engine's report on it, by its address.
    #[serde(default)]
    pub issue: String,
    /// The fingerprint of the fault, once a report was written.
    #[serde(default)]
    pub fingerprint: String,
    /// The release that fixes its issue, once one does.
    #[serde(default)]
    pub fixed_in: String,
}

/// The file of reported limits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    #[serde(default, rename = "limit")]
    pub limits: Vec<LimitClaim>,
}

impl Limits {
    /// The id of the next entry: one more than the highest so far, so that an id is never used
    /// twice, even after an entry was removed.
    pub fn next_id(&self) -> String {
        let highest =
            self.limits.iter().filter_map(|claim| claim.id.strip_prefix("l-")?.parse::<u32>().ok()).max();
        format!("l-{:04}", highest.unwrap_or(0) + 1)
    }
}
