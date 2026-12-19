import { defineConfig } from "vitest/config";

// The lcov reporter relativizes `SF:` paths against `projectRoot`; point it at
// the repository root (one level above ui/) so the report reads `ui/src/...` —
// the path SonarCloud resolves from the repository root. A monorepo lcov must
// carry the workspace folder or SonarQube cannot match the file and reports
// 0 %. `pathname` of a file: URL is `/C:/...` on Windows: drop that slash.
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
    // `npm run coverage` (ci.yml, SonarCloud): v8 line coverage of the product
    // sources, written as lcov for SonarCloud plus the text table in the log.
    // Generated files and tests are not product code — sonar-project.properties
    // excludes the same set on its side.
    coverage: {
      provider: "v8",
      reporter: ["text", ["lcov", { projectRoot: repoRoot }]],
      reportsDirectory: "coverage",
      include: ["src/**/*.ts"],
      exclude: ["src/**/*.test.ts", "src/**/*.generated.ts"]
    }
  }
});
