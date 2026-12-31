// Cross-layer copy pin (issue #699): the live notification copy lives once in
// `crates/sb-app/src/notifications.rs` (Rust renders the finished strings for
// Kotlin over JNI); the shared words it reuses are the UI catalogue's own and
// must not drift.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const repoRoot = resolve(process.cwd(), "..");
const read = (relativePath: string): string =>
  readFileSync(resolve(repoRoot, relativePath), "utf8");

function rustConst(name: string): string {
  const source = read("crates/sb-app/src/notifications.rs");
  const match = new RegExp(`pub const ${name}: &str = "([^"]*)";`).exec(source);
  if (match?.[1] === undefined) throw new Error(`notifications.rs has no ${name}`);
  return match[1];
}

describe("live notification copy (issue #699)", () => {
  const catalogue = read("ui/src/copy/strings.ts");

  it("reuses the UI catalogue's words instead of duplicating them", () => {
    expect(catalogue).toContain(`pause: "${rustConst("PAUSE")}"`);
    expect(catalogue).toContain(`continue: "${rustConst("CONTINUE")}"`);
    expect(catalogue).toContain(`notAvailable: "${rustConst("NOT_AVAILABLE")}"`);
    expect(catalogue).toContain(`freeRide: "${rustConst("FREE_RIDE")}"`);
    expect(catalogue).toContain(`stale: "${rustConst("VALUE_STALE")}"`);
  });

  it("carries the Design's fixed words for the notification-only copy", () => {
    expect(rustConst("CHANNEL_NAME")).toBe("Live ride");
    expect(rustConst("STATE_RIDING")).toBe("Riding");
    expect(rustConst("STATE_PAUSED")).toBe("Paused");
    expect(rustConst("STATE_MIRRORED")).toBe("Mirrored");
    expect(rustConst("SUMMARY_RECORDING_HERE")).toBe("Recording on this phone");
    expect(rustConst("SUMMARY_NOT_APPLIED")).toBe("Not applied");
  });
});
