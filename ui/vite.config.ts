import { defineConfig } from "vitest/config";

// Q23 = a: Vite builds `ui/dist` (the path tauri.conf.json names as
// frontendDist) and Vitest runs the colocated DOM tests against happy-dom.
// The dev server port is fixed to the `devUrl` of the laptop shell
// (apps/laptop/src-tauri/tauri.conf.json): `strictPort` makes a busy port fail
// instead of silently moving to another one the window would not load.
export default defineConfig({
  base: "./",
  build: {
    outDir: "dist",
    emptyOutDir: true
  },
  server: {
    port: 5173,
    strictPort: true
  },
  test: {
    environment: "happy-dom",
    include: ["src/**/*.test.ts", "tests/**/*.test.ts"]
  }
});
