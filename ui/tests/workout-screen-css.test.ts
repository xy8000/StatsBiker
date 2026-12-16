// Stylesheet contract for the 04 Workout screen and its ride header (UI-12):
// no colour literal, every var() resolves in the code token set, no width
// media query in a screen stylesheet (NFR-63: the breakpoints live only in
// theme/base.css) and no fixed page width. Tests under ui/tests/ live outside
// src/, so the token lint does not scan this file (fixtures rule of the plan
// §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const WORKOUT = "src/screens/Workout.css";
const RIDE_HEADER = "src/ride/RideHeader.css";

describe("04 Workout screen stylesheet", () => {
  it(`${WORKOUT} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(WORKOUT));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${WORKOUT} has no width media query and no fixed page width`, () => {
    const css = stripComments(readCss(WORKOUT));
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${WORKOUT} has no font-size or radius literal`, () => {
    const css = stripComments(readCss(WORKOUT));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
    for (const match of css.matchAll(/border-radius\s*:\s*([^;]+)/g)) {
      expect(match[1], "border-radius").toContain("var(--radius-");
    }
  });

  it(`${WORKOUT} honours [hidden] explicitly for its own display rules`, () => {
    const css = stripComments(readCss(WORKOUT));
    expect(css).toContain(".sb-screen-workout [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${WORKOUT} places the notice badge in the gauge's free upper-right space`, () => {
    const css = stripComments(readCss(WORKOUT));
    expect(css).toContain(".sb-screen-workout__gauge-region");
    expect(css).toContain("position: relative");
    expect(css).toContain(".sb-screen-workout__badge");
    expect(css).toContain("position: absolute");
    expect(css).toContain("inset-inline-end: 8px");
  });

  it(`${WORKOUT} lays out the master's column and four-row stats body`, () => {
    const css = stripComments(readCss(WORKOUT));
    expect(css).toContain("flex-direction: column");
    expect(css).toContain("gap: var(--space-4)");
    expect(css).toContain("padding-inline: var(--grid-margin)");
    expect(css).toContain("min-block-size: 100dvh");
    expect(css).toContain("font-size: var(--type-title-screen)");
    expect(css).toContain("font-variant-numeric: tabular-nums");
    // The eight extra pixels before the first time row (style-guide §10).
    expect(css).toContain('[data-metric="intervalLeft"]');
  });

  it(`${WORKOUT} dims only the stale source's current value (LIVE-06)`, () => {
    const css = stripComments(readCss(WORKOUT));
    expect(css).toContain('[data-stale="true"]');
    expect(css).toContain("--color-text-secondary");
  });

  it("the screen stylesheet carries no transition or animation on the body", () => {
    const css = stripComments(readCss(WORKOUT));
    expect(css).not.toMatch(/\btransition\s*:/);
    expect(css).not.toMatch(/\banimation\s*:/);
  });
});

describe("ride header stylesheet", () => {
  it(`${RIDE_HEADER} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(RIDE_HEADER));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${RIDE_HEADER} has no width media query and no fixed page width`, () => {
    const css = stripComments(readCss(RIDE_HEADER));
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${RIDE_HEADER} uses only type tokens for its font sizes`, () => {
    const css = stripComments(readCss(RIDE_HEADER));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
    expect(css).toContain("font-size: var(--type-metric-medium)");
    expect(css).toContain("font-size: var(--type-caption)");
  });
});
