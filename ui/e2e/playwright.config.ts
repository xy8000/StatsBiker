// PW-01 (Q24 = Playwright mandatory, NFR-63, NFR-27, NFR-64): the browser
// harness config.
//
// Chromium only — no webkit, no Firefox, no gtk packages. The harness serves
// the BUILT `ui/dist` through `vite preview` on a fixed local port (the
// `preview` script of ui/package.json), so it needs no Tauri webview, no Rust
// build, no BLE adapter and no `window.__TAURI__`: the shell boots on the
// fixture transport of UI-06 (`?route=…&fixture=default`).
//
// `npm run build` has to run before `npm run e2e` (README; the `browser` job
// of .github/workflows/ci.yml builds first). The webServer below only serves
// the existing `dist/`.

import { defineConfig, devices } from "@playwright/test";

/** The fixed local port of the preview server (`vite preview --port 4173`). */
export const PREVIEW_PORT = 4173;

/** The origin the specs load, also handed to Playwright as `baseURL`. */
export const BASE_URL = `http://127.0.0.1:${PREVIEW_PORT}`;

export default defineConfig({
  testDir: ".",
  testMatch: "**/*.spec.ts",
  // Traces and failure screenshots land in ui/e2e/test-results (git-ignored;
  // the `browser` job uploads them when a spec fails).
  outputDir: "test-results",
  fullyParallel: true,
  forbidOnly: true,
  retries: 0,
  reporter: "list",
  timeout: 30_000,
  expect: { timeout: 5_000 },
  use: {
    baseURL: BASE_URL,
    trace: "retain-on-failure",
    screenshot: "only-on-failure"
  },
  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"] }
    }
  ],
  // Playwright spawns the webServer in the config's directory (ui/e2e), so
  // `npm --prefix ..` runs ui/package.json's `preview` script from ui/.
  webServer: {
    command: "npm --prefix .. run preview",
    url: BASE_URL,
    reuseExistingServer: true,
    timeout: 60_000
  }
});
