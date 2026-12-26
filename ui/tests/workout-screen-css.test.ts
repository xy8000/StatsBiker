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
    expect(css).toContain("padding-inline: var(--grid-margin)");
    // The viewport height minus the shell's safe-area bands (issue 430).
    expect(css).toContain("min-block-size: var(--sb-viewport-block)");
    expect(css).not.toContain("min-block-size: 100dvh");
    expect(css).toContain("font-size: var(--type-title-screen)");
    expect(css).toContain("font-variant-numeric: tabular-nums");
    // The eight extra pixels before the first time row (style-guide §10).
    expect(css).toContain('[data-metric="intervalLeft"]');
  });

  it(`${WORKOUT} lays out the UI-13 control zone: band, target readout and action bar`, () => {
    const css = stripComments(readCss(WORKOUT));
    // The top row carries the header and the 176 x 40 mode switch (WKT-29).
    expect(css).toContain(".sb-screen-workout__top");
    expect(css).toContain(".sb-screen-workout__mode");
    // The control band pins above the bar with the flex auto margin.
    expect(css).toContain(".sb-screen-workout__band");
    expect(css).toContain("margin-block-start: auto");
    expect(css).toContain(".sb-screen-workout__target-label");
    expect(css).toContain(".sb-screen-workout__target-value");
    // The bar is full-bleed (the screen inset is cancelled) and the free ride
    // lets the bar itself take the auto margin.
    expect(css).toContain(".sb-screen-workout__actions");
    expect(css).toContain("margin-inline: calc(var(--grid-margin) * -1)");
    expect(css).toContain('[data-ride="free"]');
  });

  it(`${WORKOUT} draws the DSN-14 pause overlay: scrim, shared countdown, warning End`, () => {
    const css = stripComments(readCss(WORKOUT));
    expect(css).toContain(".sb-screen-workout__scrim");
    expect(css).toContain("position: fixed");
    expect(css).toContain("background-color: var(--color-overlay-scrim)");
    // The frozen ELAPSED figure and the lead-in track are the shared
    // <sb-lead-in-countdown> now: the screen stylesheet keeps neither.
    expect(css).not.toContain("__paused-value");
    expect(css).not.toContain("__paused-caption");
    expect(css).not.toContain("__paused-context");
    expect(css).not.toContain("__lead-in");
    expect(css).not.toContain("grid-template-columns: repeat(5, minmax(0, 1fr))");
    expect(css).not.toContain('[data-lit="true"]');
    // DSN-14: `End workout` uses the warning token, not danger red.
    expect(css).toContain("border-color: var(--color-status-warning)");
    expect(css).not.toContain("--color-status-danger");
  });

  it(`${WORKOUT} dims only the stale source's current value (LIVE-06)`, () => {
    const css = stripComments(readCss(WORKOUT));
    expect(css).toContain('[data-stale="true"]');
    expect(css).toContain("--color-text-secondary");
  });

  it(`${WORKOUT} places the standing notice row inside the gauge's free lower band and the dialog above the scrim (UI-14)`, () => {
    const css = stripComments(readCss(WORKOUT));
    // fixes-2026-12-13-anchor.md: 228 in the 280-high gauge == 8 px above its
    // bottom edge, absolutely placed so nothing reflows (NFR-27).
    expect(css).toContain(".sb-screen-workout__notice-row");
    expect(css).toContain("position: absolute");
    expect(css).toContain("inset-block-end: 8px");
    expect(css).toContain("inset-inline: 0");
    // The notice dialog shell is a fixed overlay above the pause scrim.
    expect(css).toContain(".sb-screen-workout .sb-screen-workout__notice-shell");
    expect(css).toContain("z-index: 2");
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
    expect(css).toContain("font-size: var(--type-body)");
    expect(css).toContain("font-size: var(--type-label)");
    // The target block moved to the band in UI-13: the header is the title
    // block only (no metric/caption step left in this stylesheet).
    expect(css).not.toContain("--type-metric-medium");
    expect(css).not.toContain("--type-caption");
  });
});
