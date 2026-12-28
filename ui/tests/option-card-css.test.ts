// Stylesheet contract for the shared choice card (v0.1.8 operator report
// 2026-12-20: the RideStart option cards and the wide free-ride start card
// share one card look — "keine eigene Kachel-Optik"). Token rules like every
// other hand-written stylesheet, plus the pinned Settings card geometry.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/lib/optionCard.css";

describe("shared option card stylesheet", () => {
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

  it(`${PATH} draws the Settings card geometry: surface, 1 px border, radius.md, 168 px floor, space-4 inset`, () => {
    const css = stripComments(readCss(PATH));
    const card = /\.sb-option-card\s*\{([^}]*)\}/.exec(css);
    if (card === null) throw new Error("no .sb-option-card rule");
    const body = card[1] ?? "";
    expect(body).toMatch(/display:\s*flex/);
    expect(body).toMatch(/flex-direction:\s*column/);
    expect(body).toMatch(/gap:\s*var\(--space-2\)/);
    expect(body).toMatch(/min-block-size:\s*calc\(var\(--space-5\) \* 7\)/);
    expect(body).toMatch(/padding:\s*var\(--space-4\)/);
    expect(body).toMatch(/background-color:\s*var\(--color-bg-surface\)/);
    expect(body).toMatch(/border:\s*1px solid var\(--color-border-surface\)/);
    expect(body).toMatch(/border-radius:\s*var\(--radius-md\)/);
  });

  it(`${PATH} draws the 18/600 title, the 13/400 caption and the bottom-pinned action`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toMatch(
      /\.sb-option-card__title\s*\{[^}]*font-size:\s*var\(--type-title-section\)[^}]*font-weight:\s*600/
    );
    expect(css).toMatch(
      /\.sb-option-card__caption\s*\{[^}]*font-size:\s*var\(--type-small\)[^}]*font-weight:\s*400/
    );
    expect(css).toMatch(/\.sb-option-card__action\s*\{[^}]*margin-block-start:\s*auto/);
  });

  it(`${PATH} stretches the card's one control across the card content width (issue 511)`, () => {
    const css = stripComments(readCss(PATH));
    const rule = /\.sb-option-card__action\s*>\s*\*\s*\{([^}]*)\}/.exec(css);
    if (rule === null) throw new Error("no .sb-option-card__action > * rule");
    const body = rule[1] ?? "";
    // The contract button is inline-flex and took its intrinsic width; the
    // action row now grows the one child to the card's content width.
    expect(body).toMatch(/flex:\s*1\s+1\s+auto/);
    // No literal width: the rule must not pin a px/rem/em box.
    expect(body).not.toMatch(/(?:min-|max-)?(?:inline-size|width)\s*:\s*\d/);
  });
});
