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

  it(`${PATH} draws the five-segment countdown track in the accent token`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toMatch(/grid-template-columns\s*:\s*repeat\(5,/);
    expect(css).toContain('.sb-screen-free-ride-start__lead-in-segment[data-lit="true"]');
    expect(css).toContain("var(--color-accent-brand)");
  });
});
