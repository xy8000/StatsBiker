// Stylesheet and SVG token contract for the two ride instruments (UI-11):
// <sb-gauge> and <sb-zone-progress-bar>. Both stylesheets carry no colour
// literal, every var(--…) resolves in the code token set and there is no width
// media query, no fixed page width and no transition or animation (the dot
// jumps, the bar advances linearly — LIVE-01 / LIVE-11). The gauge's SVG
// string names classes only, never a colour.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { renderGauge } from "../src/ride/Gauge";
import {
  codeTokens,
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars,
  varRefs
} from "./css-contract";

const GAUGE_CSS = "src/ride/Gauge.css";
const BAR_CSS = "src/ride/ZoneProgressBar.css";

function declarations(css: string, property: string): string[] {
  const pattern = new RegExp(`(?:^|[;{\\s])${property}\\s*:\\s*([^;{}]+)`, "gi");
  return [...css.matchAll(pattern)].map((match) => (match[1] ?? "").trim());
}

describe("ride instrument stylesheets — shared rules", () => {
  for (const path of [GAUGE_CSS, BAR_CSS]) {
    it(`${path} carries no colour literal and every var() resolves`, () => {
      const css = stripComments(readCss(path));
      expect(colourLiterals(css)).toEqual([]);
      expect(unresolvedVars(css)).toEqual([]);
    });

    it(`${path} has no width media query and no fixed page width`, () => {
      const css = stripComments(readCss(path));
      expect(css).not.toMatch(/@media/);
      expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
    });

    it(`${path} has no font-size literal`, () => {
      const css = stripComments(readCss(path));
      for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
        expect(match[1], "font-size").toContain("var(--type-");
      }
    });

    it(`${path} declares no transition and no animation`, () => {
      const css = stripComments(readCss(path));
      expect(css).not.toMatch(/\btransition\s*:/);
      expect(css).not.toMatch(/\banimation\s*:/);
      expect(css).not.toMatch(/@keyframes/);
    });
  }
});

describe("Gauge.css — the zoned arc (LIVE-01, WKT-26)", () => {
  const css = stripComments(readCss(GAUGE_CSS));

  it("draws the outer thirds in the warning colour and the band in success", () => {
    expect(css).toMatch(
      /\.sb-gauge__arc-left,\s*\.sb-gauge__arc-right\s*\{\s*stroke:\s*var\(--color-status-warning\)/
    );
    expect(css).toMatch(/\.sb-gauge__arc-band\s*\{\s*stroke:\s*var\(--color-status-success\)/);
    expect(varRefs(css)).toContain("--color-status-warning");
    expect(varRefs(css)).toContain("--color-status-success");
  });

  it("draws the 240° arc with the master's 10 px stroke and square caps", () => {
    expect(declarations(css, "stroke-width")).toContain("10");
    expect(css).toMatch(/\.sb-gauge__arc\s*\{[^}]*stroke-linecap:\s*square/);
    expect(css).toMatch(/\.sb-gauge__arc\s*\{[^}]*fill:\s*none/);
  });

  it("recolours the three arcs to one grey when greyed, with no geometry rule", () => {
    expect(css).toMatch(
      /\.sb-gauge\[greyed\]\s+\.sb-gauge__arc-left,\s*\.sb-gauge\[greyed\]\s+\.sb-gauge__arc-right,\s*\.sb-gauge\[greyed\]\s+\.sb-gauge__arc-band\s*\{\s*stroke:\s*var\(--color-border-subtle\)/
    );
    // The greyed state is a colour override only: no display/visibility/size
    // rule on the arcs or the SVG box (NFR-59 shape rule).
    for (const block of css.split("}")) {
      if (!block.includes("greyed")) continue;
      expect(block).not.toMatch(/\bdisplay\s*:/);
      expect(block).not.toMatch(/\binline-size\s*:/);
      expect(block).not.toMatch(/\bblock-size\s*:/);
    }
  });

  it("draws the dot in the accent colour with the canvas ring", () => {
    expect(css).toMatch(/\.sb-gauge__dot\s*\{[^}]*fill:\s*var\(--color-accent-brand\)/);
    expect(css).toMatch(/\.sb-gauge__dot\s*\{[^}]*stroke:\s*var\(--color-bg-canvas\)/);
    expect(css).toMatch(/\.sb-gauge__dot\s*\{[^}]*stroke-width:\s*2/);
  });

  it("sets the readout on the metric, unit and body-small type steps", () => {
    expect(css).toMatch(/\.sb-gauge__readout\s*\{[^}]*font-size:\s*var\(--type-display-metric\)/);
    expect(css).toMatch(/\.sb-gauge__value\s*\{[^}]*font-size:\s*var\(--type-display-metric\)/);
    expect(css).toMatch(/\.sb-gauge__unit\s*\{[^}]*font-size:\s*var\(--type-unit\)/);
    expect(css).toMatch(/\.sb-gauge__delta\s*\{[^}]*font-size:\s*var\(--type-small\)/);
    expect(varRefs(css)).toContain("--color-text-primary");
    expect(varRefs(css)).toContain("--color-text-secondary");
  });

  it("the rendered SVG names classes only and carries no colour value", () => {
    const scene = renderGauge({
      powerW: 218,
      targetW: 203,
      toleranceW: 10.15,
      effectiveFtpW: 225,
      greyed: false
    });
    expect(colourLiterals(scene.svg)).toEqual([]);
    expect(scene.svg).not.toContain("var(");
    expect(scene.svg).not.toMatch(/\s(?:fill|stroke)="/);
    expect(scene.svg).not.toMatch(/\sstyle="/);
  });
});

describe("ZoneProgressBar.css — the zone bar (LIVE-11, WKT-26)", () => {
  const css = stripComments(readCss(BAR_CSS));

  it("draws all seven zone colours, one explicit rule per zone word", () => {
    for (const zone of ["z1", "z2", "z3", "z4", "z5", "z6", "z7"]) {
      expect(css).toContain(`[data-zone="${zone}"]`);
      expect(varRefs(css)).toContain(`--zone-${zone}`);
    }
    // No template-built token name: every zone rule names its token directly.
    expect(css.match(/--zone-z[0-9]/g)).toHaveLength(7);
  });

  it("is 12 px high with a 2 px gap and the 4 px radius", () => {
    expect(declarations(css, "block-size")).toContain("12px");
    expect(declarations(css, "gap")).toContain("2px");
    expect(css).toMatch(/border-radius:\s*var\(--radius-sm\)/);
  });

  it("whitens the completed part with the overlay token", () => {
    expect(css).toMatch(
      /\.sb-zone-progress-bar__completed\s*\{[^}]*background-color:\s*var\(--color-progress-overlay\)/
    );
    expect(codeTokens().has("--color-progress-overlay")).toBe(true);
  });

  it("keeps the overlay on the white 85 % value of style-guide §15", () => {
    const semantic = stripComments(readCss("src/theme/semantic.css"));
    expect(semantic).toContain("--color-progress-overlay: rgba(255, 255, 255, 0.85);");
  });

  it("makes the free ride one neutral elapsed bar, with no zone token in sight", () => {
    expect(css).toMatch(/\.sb-zone-progress-bar\[free-ride\]\s*\{[^}]*display:\s*block/);
    expect(css).toMatch(
      /\.sb-zone-progress-bar\[free-ride\]\s*\{[^}]*background-color:\s*var\(--color-border-subtle\)/
    );
    expect(css).toMatch(
      /\.sb-zone-progress-bar__elapsed\s*\{[^}]*background-color:\s*var\(--color-border-strong\)/
    );
  });

  it("keeps the segments time-proportional and the completed sheet absolute", () => {
    expect(css).toMatch(/\.sb-zone-progress-bar__segment\s*\{[^}]*flex:\s*0 1 0/);
    expect(css).toMatch(/\.sb-zone-progress-bar__segment\s*\{[^}]*position:\s*relative/);
    expect(css).toMatch(/\.sb-zone-progress-bar__completed\s*\{[^}]*position:\s*absolute/);
  });
});
