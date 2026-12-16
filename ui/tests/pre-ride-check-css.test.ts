// Stylesheet contract for the pre-ride check screen (UI-10): no colour
// literal, every var(--…) resolves in the code token set, no width media query
// in a screen stylesheet (NFR-63: the breakpoints live only in
// theme/base.css) and no fixed page width. Font sizes come from the type
// tokens like every other hand-written stylesheet.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/PreRideCheck.css";

describe("pre-ride check screen stylesheet", () => {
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
    expect(css).toContain(".sb-screen-pre-ride-check [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} stretches the one control-mode switch and GO to the content column`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(".sb-screen-pre-ride-check__control");
    expect(css).toContain(".sb-screen-pre-ride-check__footer > sb-button-primary");
    expect(css).toContain("inline-size: 100%");
  });

  it(`${PATH} keeps GO pinned to the bottom of a short viewport`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain("min-block-size: 100dvh");
    expect(css).toContain("flex-direction: column");
    expect(css).toContain("flex: 1 1 auto");
  });
});
