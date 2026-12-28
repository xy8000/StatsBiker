// The shared device status model under its stylesheet and copy contracts
// (device report F2): one `.sb-spinner` ring (style-guide §20 rule 8), no
// local motion (the reduced-motion resting picture is the global base.css
// rule — §11 rule 4), a layout that wraps instead of overflowing, and exactly
// ONE exported mapping in the source (no second copy in a screen).

import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const ROOT = resolve(process.cwd(), "src");
const css = stripComments(readCss("src/lib/deviceStatus.css"));

function sourceFiles(dir: string): string[] {
  const files: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) files.push(...sourceFiles(path));
    else if (entry.name.endsWith(".ts") && !entry.name.endsWith(".test.ts")) files.push(path);
  }
  return files;
}

describe("shared device status stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("is one inline-flex line: the ring never shrinks and the word may wrap", () => {
    expect(css).toContain(".sb-device-status {");
    expect(css).toMatch(/\.sb-device-status\s*\{[^}]*display:\s*inline-flex;/);
    expect(css).toMatch(/\.sb-device-status\s*\{[^}]*align-items:\s*center;/);
    expect(css).toMatch(/\.sb-device-status\s*\{[^}]*gap:\s*var\(--space-1\);/);
    expect(css).toMatch(/\.sb-device-status\s*\{[^}]*min-inline-size:\s*0;/);
    expect(css).toMatch(/\.sb-device-status__ring\s*\{[^}]*flex:\s*0 0 auto;/);
    expect(css).toMatch(/\.sb-device-status__word\s*\{[^}]*min-inline-size:\s*0;/);
  });

  it("adds no motion of its own: the ring turns in the shared spinner sheet, reduced motion in base.css", () => {
    expect(css).not.toContain("@media");
    expect(css).not.toContain("@keyframes");
    expect(css).not.toContain("animation");
    expect(css).not.toContain("transition");

    const spinner = stripComments(readCss("src/lib/spinner.css"));
    expect(spinner).toContain(".sb-spinner");
    expect(spinner).toContain("animation: sb-spin calc(var(--motion-slow) * 4) linear infinite;");
    expect(spinner).not.toContain("@media");

    const base = stripComments(readCss("src/theme/base.css"));
    const reduced = base.slice(base.indexOf("@media (prefers-reduced-motion: reduce)"));
    expect(reduced).toContain("animation-duration: var(--motion-instant) !important;");
    expect(reduced).toContain("animation-iteration-count: 1 !important;");
  });
});

describe("one device status mapping in the source", () => {
  const files = sourceFiles(ROOT);
  const read = (relative: string): string => readFileSync(join(ROOT, relative), "utf8");

  it("defines deviceStateLabel / deviceRoleLabel / deviceTone once, in lib/deviceStatus.ts", () => {
    const definitions = files.filter((path) =>
      /export function deviceStateLabel\b/.test(readFileSync(path, "utf8"))
    );
    expect(definitions).toEqual([join(ROOT, "lib", "deviceStatus.ts")]);
    const roleDefinitions = files.filter((path) =>
      /export function deviceRoleLabel\b/.test(readFileSync(path, "utf8"))
    );
    expect(roleDefinitions).toEqual([join(ROOT, "lib", "deviceStatus.ts")]);
    const toneDefinitions = files.filter((path) =>
      /export function deviceTone\b/.test(readFileSync(path, "utf8"))
    );
    expect(toneDefinitions).toEqual([join(ROOT, "lib", "deviceStatus.ts")]);
  });

  it("leaves no second copy in the screens and no second string table", () => {
    for (const file of ["screens/Home.ts", "screens/PreRideCheck.ts"]) {
      const source = read(file);
      expect(source, file).not.toMatch(/const (STATE_KEYS|ROLE_KEYS)\b/);
      expect(source, file).not.toMatch(/function device(State|Role)Label\b/);
      expect(source, file).toContain("../lib/deviceStatus");
    }
    const devicesScreen = read("screens/Devices.ts");
    expect(devicesScreen).not.toContain('screens.preRideCheck.deviceState');
    expect(devicesScreen).toContain("../lib/deviceStatus");
    const strings = read("copy/strings.ts");
    expect(strings).not.toContain("screens.home.deviceState");
    // The shared DEV-05 table lives once (only the pre-ride group carries it;
    // the other `deviceState` hits are protocol words, not the catalogue table).
    expect(strings.match(/deviceState: \{/g)?.length).toBe(1);
  });
});
