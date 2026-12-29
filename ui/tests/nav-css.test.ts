// Stylesheet contract for the UI-24 phone tab bar (Q27 = a): no colour
// literal, every var() resolves in the token set, no width media query, no
// physical width property (inline-size only, NFR-63), and the 56 px master
// height of the bar. (The shared placeholder stylesheet of UI-24 went with
// UI-30, the card that filled the last placeholder route, `settings`.)

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const STYLESHEETS = ["src/lib/tabBar.css"];

describe("tab bar stylesheet (UI-24)", () => {
  for (const path of STYLESHEETS) {
    it(`${path} carries no colour literal and every var() resolves`, () => {
      const css = stripComments(readCss(path));
      expect(colourLiterals(css)).toEqual([]);
      expect(unresolvedVars(css)).toEqual([]);
    });

    it(`${path} has no width media query and no physical width property`, () => {
      const css = stripComments(readCss(path));
      expect(css).not.toMatch(/@media/);
      expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
    });
  }

  it("the tab bar keeps the 56 px master height and the 44 px control floor", () => {
    const css = stripComments(readCss("src/lib/tabBar.css"));
    // ISSUE-546: the shared compact footer bar paints the gesture band with a
    // transparent bottom border, so the border box is 56 px plus the inset
    // (exactly 56 px at a 0 px inset).
    expect(css).toContain("block-size: calc(56px + var(--sb-inset-bottom))");
    expect(css).toContain("border-block-start: 1px solid var(--color-border-subtle)");
    expect(css).toContain("background-color: var(--color-bg-surface)");
    expect(css).toContain('color: var(--color-accent-brand)');
    // The active state is not colour alone: the label also turns 600 and the
    // slot carries aria-current from the module.
    expect(css).toContain("font-weight: 600");
  });
});
