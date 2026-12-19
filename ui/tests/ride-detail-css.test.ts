// Stylesheet contract for L11 Ride details (UI-27): no colour literal, every
// var() resolves in the code token set, no width media query and no physical
// width property, no font-size literal, [hidden] honoured — plus the drawn
// facts the card pins: the wide 1152 column, the 520 px detail plot, the
// neutral HR-zone block (no power-zone colour token at all) and the 44 px
// action floor.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/RideDetail.css";
const GRAPH_PATH = "src/ride/RideGraph.css";

describe("ride detail screen stylesheet (UI-27)", () => {
  it(`${PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${PATH} has no width media query and no physical width property`, () => {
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
    expect(css).toContain(".sb-screen-ride-detail [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} caps the wide L11 column at 1152 px and insets the actions`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain("max-inline-size: 1152px");
    expect(css).toContain('data-layout="wide"');
    expect(css).toMatch(/\.sb-screen-ride-detail__export\s*\{[^}]*min-inline-size:\s*200px/);
    expect(css).toMatch(
      /\.sb-screen-ride-detail__export\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-ride-detail__delete\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
  });

  it(`${PATH} draws the HR-zone block in neutral tokens only (no power-zone colour)`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).not.toContain("--zone-");
    expect(css).not.toContain("--color-accent-brand");
    const chip = /\.sb-screen-ride-detail__hr-chip\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(chip).toContain("background-color: var(--color-text-secondary)");
    expect(chip).toContain("inline-size: 4px");
    expect(chip).toContain("block-size: 14px");
    expect(css).toMatch(
      /\.sb-screen-ride-detail__hr-time\s*\{[^}]*font-weight:\s*600/
    );
    expect(css).toContain("color: var(--color-status-danger)");
  });

  it("RideGraph.css sizes the detail plot at the frame's 520 px", () => {
    const css = stripComments(readCss(GRAPH_PATH));
    expect(css).toMatch(
      /\.sb-ride-graph\[data-variant="detail"\]\s+\.sb-ride-graph__plot\s*\{[^}]*block-size:\s*520px/
    );
  });
});
