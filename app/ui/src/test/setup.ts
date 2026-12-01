import "@testing-library/jest-dom/vitest";

import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";

/**
 * The day the recorded answers were made (fixtures/ipc/, 1 December 2026), at noon UTC. Every test runs
 * as if it were then, so that a screen that says "today" or "1 Dec" says the same on any day. Only the
 * date is fixed: timers run as they do, and the zone is UTC for every test (vite.config.ts).
 */
export const RECORDED_DAY = Date.UTC(2026, 11, 1, 12, 0);

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"], now: RECORDED_DAY });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});
