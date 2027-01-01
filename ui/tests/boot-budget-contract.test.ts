// issue 543 (F2): the boot budget the UI gives one start read must sit above
// the bound the shared core gives that same read — otherwise the UI calls a
// read dead ("<read> did not answer") while the core still has it in flight,
// which is exactly the cold-start error the operator saw in v0.1.25: the shell
// answers one read within `STARTUP_WAIT` (a shell that is still opening) plus
// `LANE_CALL_TIMEOUT` (the session-lane call behind the command), and the old
// shared 8 000 ms window was smaller than both.
//
// This is the cross-layer guard for that mismatch: the UI constant and the two
// core constants are read from their one source each, so neither side can be
// retuned alone. Behaviour is pinned in `ui/src/app-boot.test.ts`.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const repoRoot = resolve(process.cwd(), "..");
const read = (relativePath: string): string =>
  readFileSync(resolve(repoRoot, relativePath), "utf8");

/** `BOOT_READ_DEADLINE_MS = 25_000` from ui/src/app.ts, in milliseconds. */
function uiReadBudgetMs(): number {
  const match = /const BOOT_READ_DEADLINE_MS = ([0-9_]+);/.exec(read("ui/src/app.ts"));
  if (match?.[1] === undefined) throw new Error("ui/src/app.ts has no BOOT_READ_DEADLINE_MS");
  return Number(match[1].replaceAll("_", ""));
}

/** `(pub )?const <NAME>: Duration = Duration::from_millis(2_500)` (or from_secs). */
function coreDurationMs(source: string, name: string): number {
  const match = new RegExp(
    `const ${name}: Duration = Duration::from_(millis|secs)\\(([0-9_]+)\\);`
  ).exec(source);
  if (match?.[1] === undefined || match[2] === undefined) {
    throw new Error(`no ${name} duration in the given core source`);
  }
  const value = Number(match[2].replaceAll("_", ""));
  return match[1] === "secs" ? value * 1_000 : value;
}

describe("issue 543 the UI boot budget sits above the core's own bound for one read", () => {
  it("is longer than STARTUP_WAIT + LANE_CALL_TIMEOUT", () => {
    const startupWait = coreDurationMs(
      read("crates/sb-shell-core/src/startup.rs"),
      "STARTUP_WAIT"
    );
    const laneCall = coreDurationMs(read("crates/sb-shell-core/src/lane_runtime.rs"), "LANE_CALL_TIMEOUT");
    // The core answers one read (value or its own named error) inside
    // STARTUP_WAIT + LANE_CALL_TIMEOUT; the UI budget is the outer net for an
    // answer that never arrives at all, so it must be strictly larger.
    expect(uiReadBudgetMs()).toBeGreaterThan(startupWait + laneCall);
  });

  it("is above the measured cold-start read (8 000 ms tripped it on v0.1.25)", () => {
    // issue 543 measurement: the dialog fired 8 000 ms after `boot()` entry on
    // a cold start after a force-stop, the pending read named `capabilities`
    // (Pixel 9, Android 17, v0.1.25); a Retry ran all three reads in 1.6 s.
    expect(uiReadBudgetMs()).toBeGreaterThan(8_000);
  });

  it("has a STARTUP_WAIT that covers the store's SQLite busy timeout (#755)", () => {
    const startupWait = coreDurationMs(
      read("crates/sb-shell-core/src/startup.rs"),
      "STARTUP_WAIT"
    );
    const busyTimeout = coreDurationMs(read("crates/sb-adapter-store/src/db.rs"), "BUSY_TIMEOUT");
    expect(startupWait).toBeGreaterThan(busyTimeout);
  });
});
