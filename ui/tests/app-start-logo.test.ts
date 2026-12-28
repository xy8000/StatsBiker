// issue 508 (F1.1): the start surface's brand plate is the app icon master,
// copied byte-identical into the webview bundle — the webview cannot read
// `apps/*/src-tauri/icons/`. Pinned by hash so a redraw of the icon without the
// UI copy (or a re-encode of the copy) fails loudly. The icon itself is not
// redrawn by this card (no vector source exists in the repo).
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

/** The master icon hash the design card (t_776e89c1) measured at `origin/main`. */
const MASTER_SHA256 = "d758bdd685bc0a7bd44407933d8e5f0968a19e12cdad478907c6412de100f7d8";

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
