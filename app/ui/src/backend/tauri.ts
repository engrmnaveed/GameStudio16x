// The backend that talks to the desktop shell.
//
// Each method is one command of the shell (app/src-tauri/src/commands.rs),
// with the same name in snake_case. The shell answers with the core's types as
// JSON, so nothing is reshaped here.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { Backend, LoadedImage } from "./backend";
import type { ImageRef, ProjectChanged } from "./types";

export function tauriBackend(): Backend {
  return {
    studio: () => invoke("studio"),
    knownProjects: () => invoke("known_projects"),
    chooseFolder: () => invoke("choose_folder"),
    chooseEngine: (wayId) => invoke("choose_engine", { way: wayId }),
    openProject: (key) => invoke("open_project", { key }),
    newProject: (parentKey, name) => invoke("new_project", { parent: parentKey, name }),
    closeProject: () => invoke("close_project"),
    problems: () => invoke("problems"),
    explain: (topic) => invoke("explain", { topic }),
    playtests: (only) => invoke("playtests", { only: only ?? null }),
    world: (moment) => invoke("world", { moment }),
    picture: (moment) => invoke("picture", { moment }),
    live: (ask) => invoke("live", { ask }),
    readFile: (path) => invoke("read_file", { path }),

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
