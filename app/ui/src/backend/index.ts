import type { Backend } from "./backend";

export type { Backend, LoadedImage } from "./backend";
export type * from "./types";
export type * from "./bridge";

/** The backend for where the screens run: the desktop shell, or the recorded answers. */
export async function connect(): Promise<Backend> {
  if ("__TAURI_INTERNALS__" in window) {
    const { tauriBackend } = await import("./tauri");
    return tauriBackend();
  }
  // Outside the shell there is no core to ask. While developing, or in a build
  // made for it, the recorded answers stand in; a release build has no such branch.
  if (import.meta.env.DEV || import.meta.env.VITE_FIXTURES) {
    const { fixtureBackend } = await import("./fixture");
    const wanted = new URLSearchParams(window.location.search).get("situation");
    const situation = wanted === "mistake" || wanted === "repaint" || wanted === "review" ? wanted : "clean";
    const agents = ["none", "ready", "waiting", "failed"] as const;
    const agent = agents.find((candidate) => candidate === new URLSearchParams(window.location.search).get("agent"));
    const backend = fixtureBackend({ situation, agent, liveUrl: import.meta.env.VITE_LIVE_URL });
    Object.assign(window, { gsFixture: backend });
    return backend;
  }
  throw new Error("GameStudio16x's screens run inside its desktop app.");
}
