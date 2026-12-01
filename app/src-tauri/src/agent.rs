//! The Agent screen's commands: the agents the studio can start, and the conversation with one in
//! the open project. Each has the name `app/ui/src/backend/tauri.ts` uses. The calls through the
//! bridge are the bridge's own commands (`bridge.rs`).
//!
//! The shell adds only what a desktop app has: the window, told each time the conversation
//! changes (`conversation-changed`). The conversation itself is the core's (`studio_core::agent`).

use std::sync::Arc;

use agents::Adapter;
use studio_core::agent::{NoChanges, RequestHooks};
use studio_core::bridge::records::LookingAt;
use studio_core::model::{AgentInfo, Answer, Conversation, FailureKind};
use studio_core::project::OpenProject;
use tauri::{AppHandle, Emitter, State};

use crate::Shell;

/// The event that tells the screens the conversation changed. It carries the whole conversation.
const CONVERSATION_CHANGED: &str = "conversation-changed";

/// The agents the studio knows, and what it does at the start and end of each request.
pub struct Agents {
    pub adapters: Vec<Arc<dyn Adapter>>,
    /// The changes package (F3) takes its snapshots here; until it lands, nothing is done.
    pub hooks: Arc<dyn RequestHooks>,
}

impl Agents {
    pub fn new() -> Agents {
        Agents { adapters: agents::all(), hooks: Arc::new(NoChanges) }
    }
}

/// Ask the open project's agent, or say that no project is open.
fn asked<T>(app: &AppHandle, shell: &Shell, ask: impl FnOnce(&OpenProject) -> Answer<T>) -> Answer<T> {
    match shell.project() {
        Some(project) => {
            listen(app, &project);
            ask(&project)
        }
        None => Answer::failed(FailureKind::BadRequest, "No project is open."),
    }
}

/// The window hears every change of the conversation.
fn listen(app: &AppHandle, project: &OpenProject) {
    let window = app.clone();
    project.agent().listen(move |changed: Conversation| {
        let _ = window.emit(CONVERSATION_CHANGED, changed);
    });
}

/// Each agent and where it stands, asked of its own command.
#[tauri::command(async)]
pub fn agents(shell: State<'_, Shell>, agents: State<'_, Agents>) -> Vec<AgentInfo> {
    match shell.project() {
        Some(project) => project.agent().agents(&agents.adapters),
        None => studio_core::agent::describe(&agents.adapters),
    }
}

/// The conversation in the open project, if an agent was started there.
#[tauri::command(async)]
pub fn conversation(app: AppHandle, shell: State<'_, Shell>) -> Option<Conversation> {
    let project = shell.project()?;
    listen(&app, &project);
    project.agent().conversation()
}

#[tauri::command(async)]
pub fn start_agent(
    app: AppHandle,
    shell: State<'_, Shell>,
    agents: State<'_, Agents>,
    agent: String,
) -> Answer<Conversation> {
    let Some(adapter) = agents.adapters.iter().find(|adapter| adapter.id() == agent).cloned() else {
        return Answer::failed(FailureKind::BadRequest, format!("The studio knows no agent `{agent}`."));
    };
    let hooks = agents.hooks.clone();
    asked(&app, &shell, |project| project.agent().start(adapter, hooks))
}

#[tauri::command(async)]
pub fn send_request(
    app: AppHandle,
    shell: State<'_, Shell>,
    words: String,
    looking_at: Option<LookingAt>,
) -> Answer<Conversation> {
    asked(&app, &shell, |project| project.agent().send(&words, looking_at))
}

#[tauri::command(async)]
pub fn answer_permission(
    app: AppHandle,
    shell: State<'_, Shell>,
    ask: String,
    allow: bool,
) -> Answer<Conversation> {
    asked(&app, &shell, |project| project.agent().answer(&ask, allow))
}

#[tauri::command(async)]
pub fn stop_agent(app: AppHandle, shell: State<'_, Shell>) -> Answer<Conversation> {
    asked(&app, &shell, |project| project.agent().stop())
}

#[tauri::command(async)]
pub fn resume_agent(app: AppHandle, shell: State<'_, Shell>) -> Answer<Conversation> {
    asked(&app, &shell, |project| project.agent().resume())
}
