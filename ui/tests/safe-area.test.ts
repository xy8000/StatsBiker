// Safe-area contract test (issue 430, Android edge-to-edge).
//
// Operator finding on the Android phone build: the Setup heading "Set up
// StatsBiker" sat behind the status bar and the bottom action bar behind the
// gesture bar. The phone shell runs `enableEdgeToEdge()` (targetSdk 37), so
// the page draws under both system bars. The fix is one UI contract, proven
// here at the file level:
//
//   1. `index.html` asks for the full screen: `viewport-fit=cover` in the
//      viewport meta (without it the WebView never reports a safe area);
//   2. `theme/base.css` defines the two inset names the Kotlin WindowInsets
//      bridge of part 2 writes inline on <html> — `--sb-inset-top` and
//      `--sb-inset-bottom` — with `env(safe-area-inset-*)` as the fallback
//      (0 px on every surface without a safe area), plus the derived
//      `--sb-viewport-block` (viewport minus both bands);
//   3. `app.css` makes the shell reserve both bands once, for every screen;
//   4. every full-height screen fills `--sb-viewport-block` instead of
//      `100dvh` — a `100dvh` screen inside the padded shell overflows the
//      viewport by both insets and pushes its bottom action bar back under
//      the gesture bar.
//
// The UI part alone proves nothing on the device: Android WebView < 140
// reports `env(safe-area-inset-top)` as 0 even with `viewport-fit=cover`
// (ionic-team/capacitor#8651, tauri-apps/tauri#14240), which is why the
// Kotlin bridge writes the same two names (card part 2, t_395e53df). This
// file pins the names and the fallback that bridge depends on.
//
// Tests under `ui/tests/` live outside `src/`, so the token lint does not
// scan this file.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { stripComments } from "./css-contract";

const read = (relativePath: string): string =>
  readFileSync(fileURLToPath(new URL(relativePath, import.meta.url)), "utf8");

const indexHtml = read("../index.html");
const baseCss = stripComments(read("../src/theme/base.css"));
const appCss = stripComments(read("../src/app.css"));

/** The four screens that pin a bottom action bar with a viewport-height floor. */
const FULL_HEIGHT_SCREENS = [
  "../src/screens/ChooseWorkout.css",
  "../src/screens/Workout.css",
  "../src/screens/PreRideCheck.css",
  "../src/screens/Summary.css"
];

describe("viewport meta (issue 430)", () => {
  const meta = /<meta[^>]*name="viewport"[^>]*>/i.exec(indexHtml)?.[0] ?? "";

  it("carries one viewport meta with viewport-fit=cover", () => {
    expect(meta).not.toBe("");
    expect(meta).toContain("viewport-fit=cover");
  });

  it("keeps the compact device-width composition of NFR-63", () => {
    expect(meta).toContain("width=device-width");
    expect(meta).toContain("initial-scale=1");
  });
});

describe("safe-area custom properties in theme/base.css", () => {
  it("names the two contract insets as the max of env() and the Android bridge (issue 457)", () => {
    // The contract names take the maximum of Chromium's own safe area and the
    // Android source variables the Kotlin WindowInsets bridge writes inline on
    // <html> — never the sum (no double padding) and never a 0 px override of
    // a working env() value.
    expect(baseCss).toMatch(
      /--sb-inset-top:\s*max\(env\(safe-area-inset-top,\s*0px\),\s*var\(--sb-android-inset-top\)\)/
    );
    expect(baseCss).toMatch(
      /--sb-inset-bottom:\s*max\(env\(safe-area-inset-bottom,\s*0px\),\s*var\(--sb-android-inset-bottom\)\)/
    );
  });

  it("defaults the Android source variables to 0 px until the decor view reports insets", () => {
    expect(baseCss).toMatch(/--sb-android-inset-top:\s*0px/);
    expect(baseCss).toMatch(/--sb-android-inset-bottom:\s*0px/);
  });

  it("derives the screen height from the viewport minus both insets", () => {
    expect(baseCss).toMatch(
      /--sb-viewport-block:\s*calc\(100dvh\s*-\s*var\(--sb-inset-top\)\s*-\s*var\(--sb-inset-bottom\)\)/
    );
  });

  it("keeps the env() fallback in base.css only — the shell reads the variables", () => {
    expect(appCss).not.toContain("env(");
  });
});

describe("full-height screens fill the shell's viewport, not the raw 100dvh", () => {
  for (const path of FULL_HEIGHT_SCREENS) {
    it(`${path} pins its bottom bar with --sb-viewport-block`, () => {
      const css = stripComments(read(path));
      expect(css).toContain("min-block-size: var(--sb-viewport-block)");
      expect(css).not.toContain("min-block-size: 100dvh");
    });
  }

  it("no screen stylesheet still floors a screen at 100dvh", () => {
    for (const path of FULL_HEIGHT_SCREENS) {
      const css = stripComments(read(path));
      expect(css).not.toMatch(/min-block-size:\s*100dvh/);
    }
  });
});
