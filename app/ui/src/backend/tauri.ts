// The backend that talks to the desktop shell.
//
// Each method is one command of the shell (app/src-tauri/src/commands.rs),
// with the same name in snake_case. The shell answers with the core's types as
// JSON, so nothing is reshaped here.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { Backend, LoadedImage } from "./backend";
import type { BridgeCall } from "./bridge";
import type { AgentInfo, Answer, Conversation, EngineInfo, ImageRef, KnownProject, MoveOutcome, ProjectChanged } from "./types";

/** Listen to an event of the shell. Returns how to stop, even before listening has begun. */
function listenTo<T>(event: string, listener: (payload: T) => void): () => void {
  let stopped = false;
  let stop: (() => void) | undefined;
  void listen<T>(event, (message) => listener(message.payload)).then((unlisten) => {
    if (stopped) unlisten();
    else stop = unlisten;
  });
  return () => {
    stopped = true;
    stop?.();
  };
}

/** Ask a command whose answer is an `Answer`. If the shell itself fails, that is a failed answer too. */
async function ask<T>(command: string, args?: Record<string, unknown>): Promise<Answer<T>> {
  try {
    return await invoke<Answer<T>>(command, args);
  } catch (error) {
    const message = typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
    return { status: "failed", error: { kind: "io", message, hint: null } };
  }
}

export function tauriBackend(): Backend {
  return {
    about: () => invoke("about"),
    notices: () => ask<string>("notices"),
    openPage: (page) => ask<null>("open_page", { name: page }),
    studio: () => invoke("studio"),
    knownProjects: () => invoke<KnownProject[]>("known_projects").catch(() => []),
    chooseFolder: () => invoke<string | null>("choose_folder").catch(() => null),
    chooseEngine: (wayId) => invoke<Answer<EngineInfo> | null>("choose_engine", { way: wayId }).catch(() => null),
    openProject: (key) => ask("open_project", { key }),
    newProject: (parentKey, name) => ask("new_project", { parent: parentKey, name }),
    closeProject: () => invoke<void>("close_project").catch(() => undefined),
    problems: () => ask("problems"),
    explain: (topic) => ask("explain", { topic }),
    playtests: (only) => ask("playtests", { only: only ?? null }),
    world: (moment) => ask("world", { moment }),
    picture: (moment) => ask("picture", { moment }),
    live: (request) => ask("live", { ask: request }),
    readFile: (path) => ask("read_file", { path }),
    changes: () => ask("changes"),
    fileSides: (path) => ask("file_sides", { path }),
    accept: (picks) => ask("accept", { picks }),
    reject: (picks) => ask("reject", { picks }),

    lookingAt: (look) => invoke<void>("looking_at", { look }).catch(() => undefined),
    bridgeCalls: () => ask("bridge_calls"),

    onBridgeCall(listener) {
      let stopped = false;
      let stop: (() => void) | undefined;
      void listen<BridgeCall>("bridge-call", (event) => listener(event.payload)).then((unlisten) => {
        if (stopped) unlisten();
        else stop = unlisten;
      });
      return () => {
        stopped = true;
        stop?.();
      };
    },
    engine: () => ask("engine_page"),
    reportDraft: (id) => ask("report_draft", { id }),
    sendReport: (id, shown) => ask("send_report", { id, shown }),
    declineReport: (id) => ask("decline_report", { id }),
    recordIssue: (fingerprint, address) => ask("record_issue", { fingerprint, address }),
    draftFromLimit: (id) => ask("draft_from_limit", { id }),
    closeWorkaround: (id) => ask("close_workaround", { id }),
    setReleasesOverNetwork: (on) => ask("set_releases_over_network", { on }),
    moveEngine: () =>
      invoke<Answer<MoveOutcome> | null>("move_engine").catch(
        (error: unknown): Answer<MoveOutcome> => ({
          status: "failed",
          error: { kind: "io", message: error instanceof Error ? error.message : String(error), hint: null },
        }),
      ),
    agents: () => invoke<AgentInfo[]>("agents").catch(() => []),
    chooseAgent: (agentId) => invoke<AgentInfo[] | null>("choose_agent", { agent: agentId }).catch(() => null),
    conversation: () => invoke<Conversation | null>("conversation").catch(() => null),
    onConversation: (listener) => listenTo<Conversation>("conversation-changed", listener),
    startAgent: (agentId) => ask("start_agent", { agent: agentId }),
    sendRequest: (words, lookingAt) => ask("send_request", { words, lookingAt }),
    answerPermission: (askId, allow) => ask("answer_permission", { ask: askId, allow }),
    stopAgent: () => ask("stop_agent"),
    resumeAgent: () => ask("resume_agent"),

    onProjectChanged(listener) {
      let stopped = false;
      let stop: (() => void) | undefined;
      void listen<ProjectChanged>("project-changed", (event) => listener(event.payload)).then((unlisten) => {
        if (stopped) unlisten();
        else stop = unlisten;
      });
      return () => {
        stopped = true;
        stop?.();
      };
    },

    async image(ref: ImageRef): Promise<LoadedImage | null> {
      try {
        const bytes = await invoke<ArrayBuffer>("image", { store: ref.store, path: ref.path });
        const url = URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
        return { url, release: () => URL.revokeObjectURL(url) };
      } catch {
        return null;
      }
    },
  };
}
