// Stylesheet contract for the choose screen (UI-09): no colour literal, every
// var(--…) resolves in the code token set, no width media query in a screen
// stylesheet (NFR-63: the breakpoints live only in theme/base.css) and no
// fixed page width. Font sizes come from the type tokens like every other
// hand-written stylesheet.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4). The Stepper and DialogForm
// stylesheets are covered by their own component tests.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/ChooseWorkout.css";

describe("choose workout screen stylesheet", () => {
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
    expect(css).toContain(".sb-screen-choose-workout [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} marks the pre-selected row with the accent bar beside the word`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain('.sb-screen-choose-workout__row[data-preselected="true"]');
    expect(css).toContain("var(--color-accent-brand)");
  });

  it(`${PATH} draws the dialog scrim from the overlay token over the live library`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain("var(--color-overlay-scrim)");
    expect(css).toMatch(/position\s*:\s*fixed/);
    expect(css).toContain("inset: 0");
  });

  it(`${PATH} gives the estimate its own surface step on the canvas token`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain("var(--color-bg-canvas)");
    expect(css).toContain("var(--color-bg-surface)");
    expect(css).toContain("var(--color-border-subtle)");
  });
});
