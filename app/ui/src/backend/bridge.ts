// What the screens and the bridge say to each other: what the producer is looking at, and
// each tool call an agent made. Mirrors crates/studio_core/src/bridge/records.rs; the
// field names are the core's, in snake_case.

import type { Diagnostic, ImageRef, Moment } from "./types";

/** What is on the producer's screen. The screens say what they know and nothing more. */
export interface LookingAt {
  /** The area in view, by id. */
  area: string | null;
  /** The problem selected in Problems, as the engine reported it. */
  problem: Diagnostic | null;
  /** The playtest selected, by its file relative to the project folder. */
  playtest: string | null;
  /** The moment in view: in World, or a playtest replayed in Live view. */
  moment: Moment | null;
  /** The entity selected at that moment, by Entity.id. */
  entity: string | null;
}

/** One call of a tool by an agent, as the studio saw it. */
export interface BridgeCall {
  /** From 1, in the order the calls arrived since the bridge started. */
  id: number;
  /** When it arrived, in UTC. */
  at: string;
  /** The agent, as it named itself. Null when it did not say. */
  by: string | null;
  tool: string;
  /** The input, as the agent sent it. */
  input: unknown;
  /** True when the tool ran and gave its answer, even one that says the project has problems. */
  worked: boolean;
  /** Why it did not work, in one line. */
  message: string | null;
  took_ms: number;
  /** The engine's own share of took_ms, when the tool ran the engine. */
  engine_ms: number | null;
  /** The pictures the tool drew, in the studio's cache. */
  pictures: ImageRef[];
}
