// UI-46 — one capability truth (PLT-12): the surfaces that state capabilities
// read them from the capability matrix of the one capability read
// (`diagnostics().capabilities`, RC-12 / BE-78) and never from the bare
// `capabilities` probe or a hard-coded boolean.
//
// This test parses the production sources under ui/src (tests excluded) and
// pins:
//   - no screen hard-codes a capability boolean (`ble: true`, `ant: true`);
//   - no screen module calls the `capabilities()` probe wrapper — the pair
//     surface and the Settings Devices card read `diagnostics().capabilities`
//     through `src/lib/capabilities.ts`;
//   - the shell boot probe in `app.ts` stays a liveness probe only: its answer
//     is not assigned to a capability statement;
//   - the capability statement helpers live in one module, re-exported by the
//     diagnostics screen for UI-45's exports.
//
// The file sits under ui/tests (outside the token lint) and reads the sources
// from disk.

import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const SRC = resolve(process.cwd(), "src");

function sourceFiles(dir: string, files: string[] = []): string[] {
  for (const entry of readdirSync(resolve(SRC, dir), { withFileTypes: true })) {
    const relative = dir === "" ? entry.name : `${dir}/${entry.name}`;
    if (entry.isDirectory()) {
      sourceFiles(relative, files);
    } else if (relative.endsWith(".ts") && !relative.endsWith(".test.ts")) {
      files.push(relative);
    }
  }
  return files;
}

function read(relative: string): string {
  return readFileSync(resolve(SRC, relative), "utf8");
}

/** Strip block and line comments so prose about `ble: true` never trips the scan. */
function codeOnly(source: string): string {
  return source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "");
}

describe("one capability truth (UI-46)", () => {
  const screens = sourceFiles("screens");
  const all = sourceFiles("");

  it("finds the screens and the shared helpers it scans", () => {
    expect(screens).toContain("screens/Pair.ts");
    expect(screens).toContain("screens/Settings.ts");
    // The Settings screen's concern modules are scanned with it.
    expect(screens).toContain("screens/settings/cards.ts");
    expect(screens).toContain("screens/Diagnostics.ts");
    expect(all).toContain("lib/capabilities.ts");
  });

  it("no screen hard-codes a capability boolean", () => {
    for (const file of screens) {
      const code = codeOnly(read(file));
      expect(code, `${file} hard-codes ble: true`).not.toMatch(/\bble\s*:\s*true\b/);
      expect(code, `${file} hard-codes ant: true`).not.toMatch(/\bant\s*:\s*true\b/);
      expect(code, `${file} hard-codes ble: false`).not.toMatch(/\bble\s*:\s*false\b/);
    }
  });

  it("no screen reads the bare capabilities() probe", () => {
    for (const file of screens) {
      const code = codeOnly(read(file));
      expect(code, `${file} calls the capabilities() probe`).not.toMatch(
        /(?:await\s+|=\s*|return\s+)?\bcapabilities\s*\(\s*\)\s*\./
      );
      expect(code, `${file} awaits the capabilities() probe`).not.toMatch(
        /\bawait\s+capabilities\s*\(/
      );
      expect(code, `${file} imports the capabilities wrapper`).not.toMatch(
        /import\s*\{[^}]*\bcapabilities\b[^}]*\}\s*from\s*"\.\.\/ipc"/
      );
    }
  });

  it("the pair surface and Settings state capabilities from the diagnostics read", () => {
    const pair = codeOnly(read("screens/Pair.ts"));
    const settings = codeOnly(read("screens/Settings.ts"));
    // The Settings screen's Devices card copy lives in its concern module.
    const settingsCards = codeOnly(read("screens/settings/cards.ts"));
    expect(pair).toMatch(/\bdiagnostics\s*\(\s*\)/);
    expect(pair).toMatch(/capabilityAvailable\(/);
    expect(settings).toMatch(/\bdiagnostics\s*\(\s*\)/);
    expect(settingsCards).toMatch(/capabilityAvailable\(/);
    // Neither screen reads the `devices_state` DTO's own capability copy.
    expect(settings).not.toMatch(/devices\s*\.\s*capabilities/);
    expect(settingsCards).not.toMatch(/devices\s*\.\s*capabilities/);
    expect(pair).not.toMatch(/devices\s*\.\s*capabilities/);
  });

  it("the shell boot probe stays a liveness check with no capability statement", () => {
    const app = codeOnly(read("app.ts"));
    expect(app).toMatch(/await capabilities\(\)/);
    // The answer is awaited and discarded — never stored or compared.
    expect(app).not.toMatch(/=\s*await capabilities\(\)/);
    expect(app).not.toMatch(/\.ble\b/);
  });

  it("the capability helpers live in one module and Diagnostics re-exports them", () => {
    const diagnostics = codeOnly(read("screens/Diagnostics.ts"));
    expect(diagnostics).toMatch(/export\s*\{[\s\S]*capabilityAvailable[\s\S]*\}\s*from\s*"\.\.\/lib\/capabilities"/);
    expect(diagnostics).not.toMatch(/export function capabilityLabel\(/);
    expect(codeOnly(read("lib/capabilities.ts"))).toMatch(/export function capabilityLabel\(/);
  });
});
