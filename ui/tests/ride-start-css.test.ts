// Stylesheet contract for the ride-start screen (v0.1.6): no colour literal,
// every var(--…) resolves in the code token set, no width media query in a
// screen stylesheet (NFR-63: the breakpoints live only in theme/base.css) and
// no fixed page width. Font sizes come from the type tokens like every other
// hand-written stylesheet.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/RideStart.css";

describe("ride start screen stylesheet", () => {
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
    expect(css).toContain(".sb-screen-ride-start [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} draws the two choices as cards with their one action`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(".sb-screen-ride-start__options");
    expect(css).toContain(".sb-screen-ride-start__option");
    expect(css).toContain(".sb-screen-ride-start__option-title");
    expect(css).toContain(".sb-screen-ride-start__option-caption");
    expect(css).toContain(".sb-screen-ride-start__option-action > *");
    // The surface card geometry of the Settings cards.
    expect(css).toMatch(/__option\s*\{[^}]*background-color:\s*var\(--color-bg-surface\)/);
    expect(css).toMatch(/__option\s*\{[^}]*border-radius:\s*var\(--radius-md\)/);
    // Wide: two equal columns in the wide content column.
    expect(css).toContain("grid-template-columns: repeat(2, minmax(0, 1fr))");
    expect(css).toContain("max-inline-size: 1152px");
  });
});
