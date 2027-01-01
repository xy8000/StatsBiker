// Stylesheet and import contract for the wide L03 Ride (UI-20): the screen's
// wide block, the chart's reserved notice rail, the zone fills the chart
// paints on its canvas and the one-import rule for the chart library.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { readdirSync, readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars, varRefs } from "./css-contract";

const WORKOUT_CSS = "src/screens/Workout.css";
const RIDE_GRAPH_CSS = "src/ride/RideGraph.css";
const SEMANTIC_CSS = "src/theme/semantic.css";
const UI_SRC = resolve(process.cwd(), "src");

function declarations(css: string, property: string): string[] {
  const pattern = new RegExp(`(?:^|[;{\\s])${property}\\s*:\\s*([^;{}]+)`, "gi");
  return [...css.matchAll(pattern)].map((match) => (match[1] ?? "").trim());
}

function sourceFiles(dir: string): string[] {
  const found: string[] = [];
  for (const entry of readdirSync(dir)) {
    const path = resolve(dir, entry);
    if (statSync(path).isDirectory()) found.push(...sourceFiles(path));
    else if (/\.(ts|js|css|html)$/.test(entry)) found.push(path);
  }
  return found;
}

describe("wide L03 Ride — Workout.css", () => {
  const css = stripComments(readCss(WORKOUT_CSS));

  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("has no width media query and no fixed page width", () => {
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it("lays the wide body out as the 360fr | 984fr grid with a 32 px gutter (L03)", () => {
    expect(css).toMatch(
      /\.sb-screen-workout__wide-body\s*\{[^}]*grid-template-columns:\s*minmax\(0,\s*360fr\)\s+minmax\(0,\s*984fr\)/
    );
    expect(css).toMatch(/\.sb-screen-workout__wide-body\s*\{[^}]*column-gap:\s*var\(--space-6\)/);
  });

  it("places the next | pause bar, the scale stepper and the one mode switch in the wide bottom bar", () => {
    expect(css).toContain(".sb-screen-workout__wide-bar .sb-screen-workout__actions");
    // Issue 789: equal side clusters centre the chips on the bar's midpoint
    // (flex 1 1 0 + min-inline-size: max-content keeps the actions box out of
    // the bottom bar's min-inline-size: 0 shrink at 1200 px); the right
    // cluster grows only while the chips are shown, the stepper sits 16 px
    // right of the chips (margin-inline-end: auto) and ERG|SIM keeps the end;
    // the secondary slot keeps the master's 132 px constant.
    const actions =
      /\.sb-screen-workout__wide-bar \.sb-screen-workout__actions\s*\{([^}]*)\}/.exec(css)?.[1] ??
      "";
    expect(actions).toContain("flex: 1 1 0");
    expect(actions).toContain("min-inline-size: max-content");
    const barEnd = /\.sb-screen-workout__wide-bar-end\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(barEnd).toContain("display: flex");
    expect(barEnd).toContain("gap: var(--space-4)");
    expect(barEnd).toContain("justify-content: flex-end");
    expect(barEnd).toContain("min-inline-size: max-content");
    expect(css).toMatch(
      /\.sb-screen-workout__chips:not\(\[hidden\]\)\s*~\s*\.sb-screen-workout__wide-bar-end\s*\{[^}]*flex:\s*1 1 0/
    );
    expect(css).toMatch(
      /\.sb-screen-workout__wide-bar-end > \.sb-screen-workout__scale,\s*\.sb-screen-workout__wide-bar-end > \.sb-screen-workout__free-stepper\s*\{[^}]*margin-inline-end:\s*auto/
    );
    expect(css).toMatch(
      /\.sb-screen-workout__wide-bar \.sb-screen-workout__actions \.sb-bottom-bar-two-action__slot-secondary\s*\{[^}]*flex:\s*0 0 132px/
    );
    expect(css).toMatch(
      /\.sb-screen-workout__wide-bar \.sb-screen-workout__mode\s*\{[^}]*border-color:\s*var\(--color-border-strong\)/
    );
    expect(css).toMatch(/\.sb-screen-workout__chips\s*\{[^}]*flex-wrap:\s*wrap/);
    expect(css).toMatch(/\.sb-screen-workout__chips\s*\{[^}]*justify-content:\s*center/);
    expect(css).toContain(".sb-screen-workout__wide-bar .sb-screen-workout__mode");
    expect(css).toMatch(
      /\.sb-screen-workout\[data-layout="wide"\] \.sb-screen-workout__mode[\s\S]*?min-block-size:\s*var\(--density-target-min\)/
    );
    // The footer carries the contract ScaleStepper (and the free ride's shared
    // Stepper) beside ERG|SIM (operator report 2026-12-20): the one stepper
    // rule keeps its 190 px box out of the flex shrink in either slot
    // (compact band or wide footer).
    expect(css).toMatch(/\{[^}]*flex:\s*0 0 auto/);
    expect(css).toContain(".sb-screen-workout__scale,\n.sb-screen-workout__free-stepper {");
  });

  it("sizes the rail's fixed action slots 96 wide with the 44 px floor", () => {
    expect(css).toMatch(
      /\.sb-screen-workout__rail-slot\s*\{[^}]*min-inline-size:\s*96px/
    );
    expect(css).toMatch(
      /\.sb-screen-workout__rail-slot\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(/\.sb-screen-workout__rail-notice\s*\{[^}]*max-inline-size:\s*740px/);
  });

  it("lets the chart column and the live graph fill the window height (operator report 2026-12-19)", () => {
    expect(css).toMatch(/\.sb-screen-workout__wide-body\s*\{[^}]*align-items:\s*stretch/);
    expect(css).toMatch(/\.sb-screen-workout__wide-stats\s*\{[^}]*align-self:\s*start/);
    expect(css).toMatch(/\.sb-screen-workout__wide-panel\s*\{[^}]*flex:\s*1 1 0/);
    expect(css).toMatch(/\.sb-screen-workout__wide-graph\s*\{[^}]*flex:\s*1 1 0/);
    expect(css).toMatch(
      /\.sb-screen-workout__wide-graph \.sb-ride-graph__plot\s*\{[^}]*flex:\s*1 1 0/
    );
  });

  it("keeps the fullscreen toggle in the ride header at the 44 px analysis target (issues #658, #691)", () => {
    const base = /\.sb-screen-workout__fullscreen\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    // On the header surface: the base rule declares no background at all (the
    // header's --color-bg-surface shows through), and keeps the exit radius.
    expect(base).toContain("color: var(--color-text-primary)");
    expect(base).toContain("border-radius: var(--radius-sm)");
    expect(base).not.toContain("background-color");
    expect(base).not.toContain("align-self");
    expect(base).not.toContain("margin-inline-end");
    expect(base).not.toMatch(/border\s*:|box-shadow\s*:|outline\s*:/);
    expect(css).toMatch(
      /\.sb-screen-workout__fullscreen\[aria-pressed="true"\]\s*\{[^}]*background-color:\s*var\(--color-bg-subtle\)/
    );
    expect(css).not.toContain("--color-bg-raised");
    const icon = /\.sb-screen-workout__fullscreen-icon\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(icon).toContain("display: block");
    expect(icon).toContain("inline-size: 24px");
    expect(icon).toContain("block-size: 24px");
    // The shared icon-button box carries --density-target-min (44 px at
    // analysis density), so the glyph button meets the NFR-63 floor.
    const iconCss = stripComments(readCss("src/lib/iconButton.css"));
    expect(iconCss).toMatch(/\.sb-icon-button\s*\{[^}]*block-size:\s*var\(--density-target-min\)/);
    expect(iconCss).toMatch(/\.sb-icon-button\s*\{[^}]*inline-size:\s*var\(--density-target-min\)/);
    // The cluster role/state slot keeps its distance from the glyph.
    expect(css).toMatch(
      /\.sb-screen-workout__role\s*\{[^}]*inset-inline-end:\s*calc\(var\(--space-5\)\s*\+\s*var\(--density-target-min\)\s*\+\s*var\(--space-3\)\)/
    );
  });
});

describe("wide L03 Ride — RideGraph.css (the reserved notice rail)", () => {
  const css = stripComments(readCss(RIDE_GRAPH_CSS));

  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("fixes the reserved rail at 56 px in every state (requirements §9.6, NFR-27)", () => {
    const band = /\.sb-ride-graph__band\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    const heights = declarations(band, "block-size");
    expect(heights).toContain("56px");
    expect(declarations(band, "min-block-size")).toContain("56px");
    expect(declarations(band, "max-block-size")).toContain("56px");
    expect(band).toContain("background-color: var(--color-bg-raised)");
    // The band never depends on its content: no `auto` height, no padding push.
    expect(band).not.toMatch(/block-size:\s*auto/);
  });

  it("keeps the rail row clear of the 216 px window control at the band's right end", () => {
    expect(css).toMatch(/\.sb-ride-graph__rail\s*\{[^}]*margin-inline-end:\s*232px/);
    expect(css).toMatch(/\.sb-ride-graph__window-button\s*\{[^}]*min-inline-size:\s*108px/);
    expect(css).toMatch(
      /\.sb-ride-graph__window-button\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(declarations(css, "inset-inline-end")).toContain("var(--space-4)");
  });

  it("draws the plot 340 px high and has no width media query", () => {
    expect(css).toMatch(/\.sb-ride-graph__plot\s*\{[^}]*block-size:\s*340px/);
    expect(css).not.toMatch(/@media/);
  });

  it("keeps one token gap between the notice rail and the plot box (ISSUE-327)", () => {
    const graph = /\.sb-ride-graph\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    // The rail sits directly above the canvas and the heart-rate trace reaches
    // its top edge: the flex gap is the DOM-side half of the breathing room.
    expect(declarations(graph, "gap")).toEqual(["var(--space-2)"]);
    // Still a rail-plus-plot column, no margins standing in for the gap.
    expect(graph).toContain("flex-direction: column");
    expect(declarations(graph, "margin")).toEqual([]);
  });

  it("draws the live playhead as a bare line with tokens and drops the rail reserve without a window switch", () => {
    expect(css).toMatch(
      /\.sb-ride-graph__playhead\s*\{[^}]*background-color:\s*var\(--color-text-secondary\)/
    );
    expect(css).toMatch(/\.sb-ride-graph__playhead\s*\{[^}]*inline-size:\s*2px/);
    // The knob/dot at the playhead's top is gone for good (operator report
    // 2026-12-20: remove the white circle at the timestamp completely).
    expect(css).not.toMatch(/\.sb-ride-graph__playhead::before/);
    expect(css).not.toMatch(/\.sb-ride-graph__playhead::after/);
    expect(css).toMatch(
      /\.sb-ride-graph\[data-window="off"\] \.sb-ride-graph__rail\s*\{[^}]*margin-inline-end:\s*0/
    );
  });

  it("draws the two playhead value markers as round series-coloured dots with a surface ring (ISSUE-275)", () => {
    const marker = /\.sb-ride-graph__marker\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(declarations(marker, "inline-size")).toContain("var(--space-2)");
    expect(declarations(marker, "block-size")).toContain("var(--space-2)");
    expect(declarations(marker, "border-radius")).toContain("var(--radius-full)");
    expect(declarations(marker, "border")).toContain("2px solid var(--color-bg-surface)");
    expect(declarations(marker, "pointer-events")).toContain("none");
    expect(declarations(marker, "transform")).toContain("translate(-50%, -50%)");
    expect(css).toMatch(
      /\[data-marker="power"\]\s*\{[^}]*background-color:\s*var\(--series-power\)/
    );
    expect(css).toMatch(/\[data-marker="hr"\]\s*\{[^}]*background-color:\s*var\(--series-hr\)/);
    // A stale source draws a hollow dot: surface fill, series-colour ring.
    expect(css).toMatch(
      /\[data-stale="true"\]\[data-marker="power"\]\s*\{[^}]*background-color:\s*var\(--color-bg-surface\)/
    );
    expect(css).toMatch(
      /\[data-stale="true"\]\[data-marker="power"\]\s*\{[^}]*border-color:\s*var\(--series-power\)/
    );
    expect(css).toMatch(
      /\[data-stale="true"\]\[data-marker="hr"\]\s*\{[^}]*border-color:\s*var\(--series-hr\)/
    );
  });

  it("honours [hidden] explicitly for the rail content", () => {
    expect(css).toContain(".sb-ride-graph [hidden]");
    expect(css).toMatch(/display:\s*none/);
  });
});

describe("zone fills for the live plan (LIVE-03, style-guide §13)", () => {
  const semantic = stripComments(readCss(SEMANTIC_CSS));
  const generated = stripComments(readCss("src/theme/tokens.generated.css"));

  it("defines one fill token per ANA-11 zone in the catalog tokens and none in semantic.css (ISSUE-269)", () => {
    for (let zone = 1; zone <= 7; zone += 1) {
      expect(generated).toContain(`--zone-z${zone}-fill:`);
    }
    // One source: the chart colours are catalog tokens generated from
    // docs/design-system/tokens.json; semantic.css carries no chart colour.
    expect(semantic).not.toMatch(/--zone-z\d-fill:/);
    expect(semantic).not.toMatch(/--series-[a-z]+:/);
    expect(semantic).not.toContain("--color-data-grid:");
    expect(varRefs(semantic).filter((name) => name.includes("-fill")).length).toBeLessThanOrEqual(0);
  });

  it("keeps each fill the zone's own hue at the stronger contrast alpha of each theme", () => {
    const cases = [
      { theme: "dark", alpha: 0.35 },
      { theme: "light", alpha: 0.28 }
    ] as const;
    const fills: string[] = [];
    for (const { theme, alpha } of cases) {
      const generatedBlock =
        new RegExp(`\\[data-theme="${theme}"\\]\\s*\\{([^}]*)\\}`).exec(generated)?.[1] ?? "";
      expect(generatedBlock, `${theme} block`).not.toBe("");
      for (let zone = 1; zone <= 7; zone += 1) {
        const fill = new RegExp(`--zone-z${zone}-fill:\\s*rgba\\(([^)]*)\\)`).exec(
          generatedBlock
        )?.[1];
        const zoneHex = new RegExp(`--zone-z${zone}:\\s*#([0-9a-fA-F]{6})`).exec(generatedBlock)?.[1];
        expect(fill, `${theme} --zone-z${zone}-fill`).toBeDefined();
        expect(zoneHex, `${theme} --zone-z${zone}`).toBeDefined();
        const [r, g, b, a] = (fill ?? "").split(",").map((part) => part.trim());
        expect(Number(r)).toBe(parseInt((zoneHex ?? "000000").slice(0, 2), 16));
        expect(Number(g)).toBe(parseInt((zoneHex ?? "000000").slice(2, 4), 16));
        expect(Number(b)).toBe(parseInt((zoneHex ?? "000000").slice(4, 6), 16));
        expect(Number(a ?? ""), `${theme} alpha`).toBeCloseTo(alpha, 5);
        fills.push(`${theme}:${fill ?? ""}`);
      }
    }
    expect(new Set(fills).size).toBe(14);
  });
});

describe("the chart library import rule (Q4 = a, Q23 = a)", () => {
  it("imports uplot only under ui/src/ride/", () => {
    const offenders: string[] = [];
    for (const file of sourceFiles(UI_SRC)) {
      const text = readFileSync(file, "utf8");
      if (!/\bfrom\s+["']uplot["']|import\s+["']uplot\//.test(text)) continue;
      const relative = file.slice(UI_SRC.length + 1);
      if (!relative.startsWith("ride/")) offenders.push(relative);
    }
    expect(offenders).toEqual([]);
  });
});
