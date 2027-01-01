// Issue #547 (operator finding 2026-12-29, v0.1.25 item 2): the ride graph
// power trace and the wide table header band must be ONE blue.
//
// The sources settle the token: the wide table band is `color.accent.brand`
// (style-guide §2/§14/§19, ISSUE-260) and the chart draws its traces from the
// series tokens (§10, ISSUE-269). `series.power` therefore carries the
// `color.accent.brand` value in `docs/design-system/tokens.json` (maintained
// by hand while Penpot is offline, §12 rule 1), both sets and both resolved
// views, and `tokens.generated.css` carries the same two hexes per theme.
//
// This file pins that equality end to end inside the repo:
//   1. tokens.json — authored set values and the resolved view agree with
//      `color.accent.brand` in Dark and Light;
//   2. tokens.generated.css — the resolved `--series-power` equals
//      `--color-accent-brand` in both theme blocks;
//   3. every consumer reads the token, not a colour: the uPlot theme seam
//      (`uplot.ts`), the playhead markers (`RideGraph.css`) and the shared
//      table band (`tableBand.css`);
//   4. the neighbours on `color.bg.canvas` stay readable — the power trace
//      keeps the §10 4.48:1 floor against surface and canvas in both themes,
//      the dashed `series.target` keeps the §2 3:1 graphical floor on canvas
//      and stays visibly apart from the trace (CIEDE2000 ≥ 15).
//
// Lives under ui/tests/ (outside src/, so the token lint does not scan it).

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

interface TokenEntry {
  type: string;
  value: string;
}

interface TokenCatalog {
  sets: Record<string, { tokens: Record<string, TokenEntry> }>;
  resolved: Record<string, Record<string, string>>;
}

const repoRoot = resolve(process.cwd(), "..");
const readRepo = (relativePath: string): string =>
  readFileSync(resolve(repoRoot, relativePath), "utf8");

const catalog = JSON.parse(readRepo("docs/design-system/tokens.json")) as TokenCatalog;

/** The pinned one blue (style-guide §2 `color.accent.brand` / §10 `series.power`). */
const ONE_BLUE = { Dark: "#5B8CFF", Light: "#1F5EFF" } as const;
const THEMES = [
  { theme: "Dark", attr: "dark" },
  { theme: "Light", attr: "light" }
] as const;

const generated = stripComments(readCss("src/theme/tokens.generated.css"));

/** One custom property of one generated theme block (`[data-theme="…"]`). */
function generatedToken(attr: string, name: string): string {
  const block = new RegExp(`\\[data-theme="${attr}"\\]\\s*\\{([^}]*)\\}`).exec(generated)?.[1];
  if (block === undefined) throw new Error(`tokens.generated.css has no ${attr} block`);
  const value = new RegExp(`${name}:\\s*([^;]+);`).exec(block)?.[1];
  if (value === undefined) throw new Error(`tokens.generated.css ${attr} has no ${name}`);
  return value.trim();
}

function hexToRgb(hex: string): [number, number, number] {
  const body = hex.replace("#", "");
  return [0, 2, 4].map((index) => Number.parseInt(body.slice(index, index + 2), 16)) as [
    number,
    number,
    number
  ];
}

function linear(channel: number): number {
  const value = channel / 255;
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

function luminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex).map(linear);
  return 0.2126 * (r ?? 0) + 0.7152 * (g ?? 0) + 0.0722 * (b ?? 0);
}

/** WCAG 2.1 contrast ratio of two opaque hex colours. */
function contrast(first: string, second: string): number {
  const a = luminance(first);
  const b = luminance(second);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

function lab(hex: string): [number, number, number] {
  const [r, g, b] = hexToRgb(hex).map(linear);
  const x = (r ?? 0) * 0.4124564 + (g ?? 0) * 0.3575761 + (b ?? 0) * 0.1804375;
  const y = (r ?? 0) * 0.2126729 + (g ?? 0) * 0.7151522 + (b ?? 0) * 0.072175;
  const z = (r ?? 0) * 0.0193339 + (g ?? 0) * 0.119192 + (b ?? 0) * 0.9503041;
  const f = (t: number): number => (t > 0.008856 ? t ** (1 / 3) : 7.787 * t + 16 / 116);
  const fx = f(x / 0.95047);
  const fy = f(y);
  const fz = f(z / 1.08883);
  return [116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)];
}

/** CIEDE2000 colour difference (used here only for the two series blues). */
function deltaE00(first: string, second: string): number {
  const [l1, a1, b1] = lab(first);
  const [l2, a2, b2] = lab(second);
  const degrees = (value: number): number => (value * 180) / Math.PI;
  const radians = (value: number): number => (value * Math.PI) / 180;
  const c1 = Math.hypot(a1, b1);
  const c2 = Math.hypot(a2, b2);
  const mean = (c1 + c2) / 2;
  const g = 0.5 * (1 - Math.sqrt(mean ** 7 / (mean ** 7 + 25 ** 7)));
  const a1p = a1 * (1 + g);
  const a2p = a2 * (1 + g);
  const c1p = Math.hypot(a1p, b1);
  const c2p = Math.hypot(a2p, b2);
  const h1p = (degrees(Math.atan2(b1, a1p)) + 360) % 360;
  const h2p = (degrees(Math.atan2(b2, a2p)) + 360) % 360;
  const dLp = l2 - l1;
  const dCp = c2p - c1p;
  let dhp = 0;
  if (c1p * c2p !== 0) {
    if (Math.abs(h2p - h1p) <= 180) dhp = h2p - h1p;
    else dhp = h2p - h1p > 180 ? h2p - h1p - 360 : h2p - h1p + 360;
  }
  const dHp = 2 * Math.sqrt(c1p * c2p) * Math.sin(radians(dhp / 2));
  const meanL = (l1 + l2) / 2;
  const meanC = (c1p + c2p) / 2;
  let meanH = h1p + h2p;
  if (c1p * c2p !== 0) {
    if (Math.abs(h1p - h2p) <= 180) meanH = (h1p + h2p) / 2;
    else meanH = h1p + h2p < 360 ? (h1p + h2p + 360) / 2 : (h1p + h2p - 360) / 2;
  }
  const t =
    1 -
    0.17 * Math.cos(radians(meanH - 30)) +
    0.24 * Math.cos(radians(2 * meanH)) +
    0.32 * Math.cos(radians(3 * meanH + 6)) -
    0.2 * Math.cos(radians(4 * meanH - 63));
  const dTheta = 30 * Math.exp(-(((meanH - 275) / 25) ** 2));
  const rc = 2 * Math.sqrt(meanC ** 7 / (meanC ** 7 + 25 ** 7));
  const sl = 1 + (0.015 * (meanL - 50) ** 2) / Math.sqrt(20 + (meanL - 50) ** 2);
  const sc = 1 + 0.045 * meanC;
  const sh = 1 + 0.015 * meanC * t;
  const rt = -Math.sin(radians(2 * dTheta)) * rc;
  return Math.sqrt(
    (dLp / sl) ** 2 + (dCp / sc) ** 2 + (dHp / sh) ** 2 + rt * (dCp / sc) * (dHp / sh)
  );
}

describe("issue 547 one blue for the table band and the ride-graph power trace", () => {
  it("tokens.json gives series.power the color.accent.brand value in both themes (#547)", () => {
    for (const { theme } of THEMES) {
      const set = catalog.sets[theme === "Dark" ? "theme.dark" : "theme.light"];
      const tokens = set?.tokens ?? {};
      const brand = tokens["color.accent.brand"]?.value;
      const power = tokens["series.power"]?.value;
      expect(brand, `${theme} authored color.accent.brand`).toBe(ONE_BLUE[theme]);
      expect(power, `${theme} authored series.power`).toBe(brand);
      const resolved = catalog.resolved[theme] ?? {};
      expect(resolved["series.power"], `${theme} resolved series.power`).toBe(
        resolved["color.accent.brand"]
      );
      expect(resolved["series.power"]).toBe(ONE_BLUE[theme]);
    }
  });

  it("tokens.generated.css resolves --series-power to the --color-accent-brand value per theme", () => {
    for (const { theme, attr } of THEMES) {
      const brand = generatedToken(attr, "--color-accent-brand");
      const power = generatedToken(attr, "--series-power");
      expect(brand, `${attr} --color-accent-brand`).toBe(ONE_BLUE[theme]);
      expect(power, `${attr} --series-power`).toBe(brand);
      expect(power).toBe(catalog.resolved[theme]?.["series.power"]);
    }
    // Both themes really are different blues — a copy of one block would pass
    // the equality above and lose the light theme.
    expect(generatedToken("light", "--series-power")).not.toBe(
      generatedToken("dark", "--series-power")
    );
  });

  it("every consumer reads the token instead of a colour (#547)", () => {
    // The one chart seam: uPlot colours arrive resolved from the custom property.
    const uplot = readRepo("ui/src/ride/uplot.ts");
    expect(uplot).toContain('power: cssToken("--series-power"');
    // The power curve's Max line reads series.aux through the same seam.
    expect(uplot).toContain('aux: cssToken("--series-aux"');
    // The live graph and the finished-ride graph both paint through that seam.
    const rideGraph = readRepo("ui/src/ride/RideGraph.ts");
    expect((rideGraph.match(/stroke: theme\.power/g) ?? []).length).toBeGreaterThanOrEqual(2);
    // The playhead markers take the same token in CSS.
    const rideGraphCss = stripComments(readCss("src/ride/RideGraph.css"));
    expect(rideGraphCss).toMatch(
      /\[data-marker="power"\]\s*\{[^}]*background-color:\s*var\(--series-power\)/
    );
    expect(rideGraphCss).toMatch(
      /\[data-stale="true"\]\[data-marker="power"\]\s*\{[^}]*border-color:\s*var\(--series-power\)/
    );
    // The wide table header band stays on the accent token.
    const band = stripComments(readCss("src/lib/tableBand.css"));
    expect(band).toMatch(/\.sb-table-band\s*\{[^}]*background-color:\s*var\(--color-accent-brand\)/);
    expect(band).toMatch(
      /\.sb-table-band th\s*\{[^}]*background-color:\s*var\(--color-accent-brand\)/
    );
    expect(colourLiterals(band)).toEqual([]);
    expect(unresolvedVars(band)).toEqual([]);
  });

  it("keeps the trace readable on canvas and apart from the dashed target (#547)", () => {
    for (const { theme, attr } of THEMES) {
      const power = generatedToken(attr, "--series-power");
      const surface = generatedToken(attr, "--color-bg-surface");
      const canvas = generatedToken(attr, "--color-bg-canvas");
      const target = generatedToken(attr, "--series-target");
      const aux = generatedToken(attr, "--series-aux");
      // §10: every series keeps 4.48:1 against the surface; §2 rule 2: a
      // graphical object keeps 3:1 against what it actually sits on.
      expect(contrast(power, surface), `${theme} power on surface`).toBeGreaterThanOrEqual(4.48);
      expect(contrast(aux, surface), `${theme} aux on surface`).toBeGreaterThanOrEqual(4.48);
      expect(contrast(power, canvas), `${theme} power on canvas`).toBeGreaterThanOrEqual(3);
      expect(contrast(target, canvas), `${theme} target on canvas`).toBeGreaterThanOrEqual(3);
      // The two blues of one chart stay apart (and target stays dashed, §10 rule 2).
      expect(deltaE00(power, target), `${theme} power vs target`).toBeGreaterThanOrEqual(15);
      expect(power).not.toBe(target);
    }
  });
});
