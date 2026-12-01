import { fileURLToPath } from "node:url";

import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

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
