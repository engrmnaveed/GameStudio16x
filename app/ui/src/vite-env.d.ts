/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Set to build the screens with the recorded answers instead of the desktop shell. */
  readonly VITE_FIXTURES?: string;
  /** With the recorded answers: the address of a running game for Live view. */
  readonly VITE_LIVE_URL?: string;
}
