import { fileURLToPath } from "node:url";

import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// The screens' tests run in one time zone, whatever the machine's, so that a time read from the recorded
// answers shows the same everywhere; src/test/setup.ts fixes the day. Set before the test workers start.
if (process.env.VITEST) process.env.TZ = "UTC";

// The recorded answers the screens are built against (fixtures/README.md).
const fixtures = fileURLToPath(new URL("../../fixtures/ipc", import.meta.url));

export default defineConfig({
  plugins: [react()],
  resolve: { alias: { "@fixtures": fixtures } },
  // The desktop shell loads this address while developing; it must not move.
  server: { port: 5173, strictPort: true, fs: { allow: ["../.."] } },
  clearScreen: false,
  build: { target: "es2022", outDir: "dist", emptyOutDir: true },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
    setupFiles: ["src/test/setup.ts"],
    restoreMocks: true,
  },
});
