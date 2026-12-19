import { defineConfig } from "vitest/config";

// The lcov reporter relativizes `SF:` paths against `projectRoot`; point it at
// the repository root (one level above ui/) so the report reads `ui/src/...`,
// the repo-relative paths `scripts/check-coverage.py` aggregates for the 80 %
// line gate in the `coverage` job of .github/workflows/ci.yml.
// `pathname` of a file: URL is `/C:/...` on Windows: drop that slash.
const repoRoot = decodeURIComponent(new URL("..", import.meta.url).pathname).replace(
  /^\/([A-Za-z]:)/,
  "$1"
);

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
    // `npm run coverage` (ci.yml `coverage` job): v8 line coverage of the
    // product sources, written as ui/coverage/lcov.info for the 80 % gate in
    // scripts/check-coverage.py plus the text table in the log. Tests and
    // generated files are not product code.
    coverage: {
      provider: "v8",
      reporter: ["text", ["lcov", { projectRoot: repoRoot }]],
      reportsDirectory: "coverage",
      include: ["src/**/*.ts"],
      exclude: ["src/**/*.test.ts", "src/**/*.generated.ts"]
    }
  }
});
