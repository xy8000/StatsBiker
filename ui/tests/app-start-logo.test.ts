// issue 508 (F1.1): the start surface's brand plate is the app icon master,
// copied byte-identical into the webview bundle — the webview cannot read
// `apps/*/src-tauri/icons/`. Pinned by hash so a redraw of the icon without the
// UI copy (or a re-encode of the copy) fails loudly. The master is now rendered
// from `docs/brand/statsbiker-icon.svg` (the StatsBiker mark); the UI copy was
// replaced with that same 512 px render, so both hashes moved together.
//
// Tests under `ui/tests/` live outside `src/`, so the token lint does not scan
// this file.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const read = (relativePath: string): Buffer =>
  readFileSync(fileURLToPath(new URL(relativePath, import.meta.url)));

const sha256 = (bytes: Buffer): string => createHash("sha256").update(bytes).digest("hex");

/** The 512 px render of `docs/brand/statsbiker-icon.svg` (the app-icon master). */
const MASTER_SHA256 = "f9ce064bc0c9ceecc2c6e696aabf06f5ffb35be77c11843bcdd5a891b858cc4e";

describe("start surface logo asset (issue 508)", () => {
  const uiCopy = read("../src/assets/start-logo.png");
  const phoneMaster = read("../../apps/phone/src-tauri/icons/icon.png");

  it("is the app icon master, byte-identical to the UI copy", () => {
    expect(sha256(uiCopy)).toBe(MASTER_SHA256);
    expect(sha256(phoneMaster)).toBe(MASTER_SHA256);
    expect(uiCopy.equals(phoneMaster)).toBe(true);
  });

  it("is a 512 x 512 PNG, so the 96 px plate stays sharp at DPR 1, 2 and 3", () => {
    // PNG magic + IHDR: width/height are big-endian uint32 at bytes 16 and 20.
    expect(uiCopy.subarray(1, 4).toString("ascii")).toBe("PNG");
    expect(uiCopy.readUInt32BE(16)).toBe(512);
    expect(uiCopy.readUInt32BE(20)).toBe(512);
  });
});
