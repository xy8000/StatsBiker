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
//
// Timeouts (#283) are sized from the measured suite: 180 tests, `--workers=2`,
// 1.6 min total, per-test median 0.8 s, p90 1.7 s, slowest 6.9 / 6.7 / 4.5 s.
// The CI runner (ubuntu-latest, 4 vCPU, Playwright's default 2 workers) is
// assumed ~2× slower: 6.9 s → ~14 s, so the per-test limit is 15 s.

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
  // 2.2× the slowest measured test (6.9 s) — a hung spec fails in 15 s, not
  // in half a minute. Only `pair.spec.ts`'s ISSUE-272 test (two injected 1.5 s
  // fixture delays) overrides this.
  timeout: 15_000,
  // Every expectation checks local DOM without a network; 3 s is ~1.8× the
  // p90 of a *whole* test. The two delayed-fixture expectations in
  // `pair.spec.ts` keep their explicit 8 s (5× PAIR_SLOW_MS).
  expect: { timeout: 3_000 },
  use: {
    baseURL: BASE_URL,
    // A hung click/locator fails with its own action name in 5 s (>2.9× the
    // slowest whole test) instead of waiting for the 15 s test timeout.
    actionTimeout: 5_000,
    // `page.goto` against `vite preview` on 127.0.0.1 takes milliseconds; a
    // stuck navigation fails after 5 s instead of never (Playwright default 0).
    navigationTimeout: 5_000,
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
    // ~2 s measured locally, ≤ ~5 s cold on the runner → 3× reserve, a failed
    // start surfaces in 15 s instead of after a full minute.
    timeout: 15_000
  }
});
