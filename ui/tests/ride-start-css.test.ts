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

  it(`${PATH} draws the two choices as a two-column grid using the shared option card`, () => {
    const css = stripComments(readCss(PATH));
    const shared = stripComments(readCss("src/lib/optionCard.css"));
    expect(css).toContain(".sb-screen-ride-start__options");
    expect(css).toMatch(/__options\s*\{[^}]*gap:\s*var\(--space-4\)/);
    // The card geometry lives in the one shared stylesheet (v0.1.8); this
    // screen stylesheet only places the grid, never redefines the card look.
    expect(shared).toContain(".sb-option-card");
    expect(css).not.toMatch(/background-color\s*:\s*var\(--color-bg-surface\)/);
    expect(css).not.toMatch(/border-radius\s*:/);
    // Wide: two equal columns, and the wide buttons reach the 44 px floor.
    expect(css).toContain("grid-template-columns: repeat(2, minmax(0, 1fr))");
    expect(css).toMatch(
      /\[data-layout="wide"\]\s+\.sb-option-card__action\s*>\s*\*\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    // The screens mount the shared card classes.
    const rideStartTs = readCss("src/screens/RideStart.ts");
    expect(rideStartTs).toContain("sb-option-card sb-screen-ride-start__option");
    expect(rideStartTs).toContain("sb-option-card__title");
    expect(rideStartTs).toContain("sb-option-card__caption");
    expect(rideStartTs).toContain("sb-option-card__action");
  });

  it(`${PATH} runs the wide option grid edge to edge: no cap, no auto centring, the shell inset cancelled`, () => {
    const css = stripComments(readCss(PATH));
    const wide = /\[data-layout="wide"\]\s+\.sb-screen-ride-start__body\s*\{([^}]*)\}/.exec(css);
    if (wide === null) throw new Error("no wide body rule");
    const body = wide[1] ?? "";
    // v0.1.8 operator report: no gutter between the rail and the window edge,
    // also at 1920 — the 1152 content-column cap and the auto centring are gone.
    expect(body).toMatch(/inline-size:\s*auto/);
    expect(body).toMatch(/align-self:\s*stretch/);
    expect(body).toMatch(/margin-inline:\s*calc\(var\(--space-5\) \* -1\)/);
    expect(body).toMatch(/padding-inline:\s*0/);
    expect(css).not.toContain("max-inline-size: 1152px");
    expect(css).not.toMatch(/margin-inline:\s*auto/);
  });
});
