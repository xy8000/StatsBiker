// Stylesheet contract for the free-ride start step (v0.1.6 operator report
// 2026-12-20): no colour literal, every var(--…) resolves in the code token
// set, no width media query in a screen stylesheet (NFR-63: the breakpoints
// live only in theme/base.css) and no fixed page width. Font sizes come from
// the type tokens like every other hand-written stylesheet.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/FreeRideStart.css";

describe("free-ride start step stylesheet", () => {
  it(`${PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${PATH} has no width media query and no fixed page width`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${PATH} has no font-size literal`, () => {
    const css = stripComments(readCss(PATH));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it(`${PATH} honours [hidden] explicitly for its own display rules`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(".sb-screen-free-ride-start [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} stretches the one primary action full width in a column`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(".sb-screen-free-ride-start__actions > *");
    expect(css).toMatch(/inline-size\s*:\s*100%/);
  });

  it(`${PATH} leaves the countdown to the shared <sb-lead-in-countdown>`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).not.toContain("lead-in");
    expect(css).not.toContain("__countdown-figure");
    expect(css).not.toContain("__countdown-caption");
  });

  it(`${PATH} draws no card look of its own: the wide card is the shared .sb-option-card`, () => {
    const css = stripComments(readCss(PATH));
    // v0.1.8: the wide step mounts the same full-width card as RideStart —
    // the geometry lives in lib/optionCard.css, this file never redefines it.
    expect(css).not.toMatch(/background-color\s*:/);
    expect(css).not.toMatch(/border-radius\s*:/);
    expect(css).not.toMatch(/border\s*:/);
    const freeRideTs = readCss("src/screens/FreeRideStart.ts");
    expect(freeRideTs).toContain("sb-option-card sb-screen-free-ride-start__card");
    expect(freeRideTs).toContain("sb-option-card__title");
    expect(freeRideTs).toContain('import "../lib/optionCard.css"');
  });

  it(`${PATH} runs the wide body edge to edge through the shell's bleed mode instead of the narrow 480 px column (ISSUE-257)`, () => {
    const css = stripComments(readCss(PATH));
    const wide = /\[data-layout="wide"\]\s+\.sb-screen-free-ride-start__body\s*\{([^}]*)\}/.exec(
      css
    );
    if (wide === null) throw new Error("no wide body rule");
    const body = wide[1] ?? "";
    // v0.1.8 operator report: the free-ride start step was a narrow centred
    // column ("Der ist zu klein"); it now fills the window like RideStart.
    expect(css).not.toContain("max-inline-size: 480px");
    expect(body).toMatch(/inline-size:\s*auto/);
    expect(body).toMatch(/align-self:\s*stretch/);
    expect(body).toMatch(/padding-inline:\s*0/);
    // ISSUE-257: the shell's bleed mode drops the content inset; the screen
    // stylesheet no longer cancels it with a negative margin (which clipped
    // the card's left 24 px outside the scrollport).
    expect(body).not.toMatch(/margin-inline/);
    expect(css).not.toMatch(/\* -1/);
    expect(css).not.toMatch(/max-inline-size:\s*\d+px/);
  });

  it(`${PATH} pins the wide card's Start action to the card's bottom edge`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toMatch(
      /\[data-layout="wide"\]\s+\.sb-screen-free-ride-start__card\s+\.sb-screen-free-ride-start__actions\s*\{[^}]*margin-block-start:\s*auto/
    );
  });
});
