import { defineConfig } from "vitest/config";

// Q23 = a: Vite builds `ui/dist` (the path tauri.conf.json names as
// frontendDist) and Vitest runs the colocated DOM tests against happy-dom.
export default defineConfig({
  base: "./",
  build: {
    outDir: "dist",
    emptyOutDir: true
  },
  test: {
    environment: "happy-dom",
    include: ["src/**/*.test.ts", "tests/**/*.test.ts"]
  }
});
