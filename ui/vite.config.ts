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
    include: ["src/**/*.test.ts", "tests/**/*.test.ts"],
    // `npm run coverage` (ci.yml, flag `ui`): v8 line coverage of the product
    // sources, written as lcov for Codecov plus the text table in the log.
    // Generated files and tests are not product code — codecov.yml ignores the
    // same set on its side.
    coverage: {
      provider: "v8",
      reporter: ["text", "lcov"],
      reportsDirectory: "coverage",
      include: ["src/**/*.ts"],
      exclude: ["src/**/*.test.ts", "src/**/*.generated.ts"]
    }
  }
});
