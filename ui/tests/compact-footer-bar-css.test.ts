// ISSUE-438 — the one pinned compact footer bar; ISSUE-546 — the bar fills
// through the Android gesture band down to the viewport bottom.
//
// The compact/medium screens close with a footer bar that sticks to the bottom
// edge of the visible screen while the document scrolls: the shared
// `.sb-compact-footer-bar` rule carries the pin and the wide bar's anatomy
// (surface fill + 1 px color.border.subtle top rule) and nothing else, so no
// screen changes its own padding. ISSUE-546: the bar's border box reaches the
// viewport bottom (a transparent bottom border of `--sb-inset-bottom` paints
// the surface fill over the gesture band, negated by the same margin so the
// flow footprint and the controls' box do not move). Wide compositions reset
// it through `[data-layout="wide"]` and keep their own footer.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/lib/compactFooterBar.css";

/** Every module that puts the class on its compact footer element. */
const OWNERS = [
  "src/screens/Summary.ts",
  "src/screens/PreRideCheck.ts",
  "src/screens/Pair.ts",
  "src/screens/Setup.ts",
  "src/screens/Diagnostics.ts",
  "src/screens/Workout.ts",
  "src/lib/tabBar.ts"
];

describe("compact footer bar stylesheet (ISSUE-438, ISSUE-546)", () => {
  const css = stripComments(readCss(PATH));
  const rule = /\.sb-compact-footer-bar\s*\{[^}]*\}/.exec(css)?.[0] ?? "";

  it(`${PATH} pins the bar to the bottom edge of the visible screen`, () => {
    expect(rule).toContain("position: sticky");
    // ISSUE-546: sticky offsets are measured against the border box, which is
    // pinned to the screen edge; the bottom border keeps the controls clear.
    expect(rule).toContain("inset-block-end: 0");
    // No own layer: the bar stays behind the fixed overlays (menu, dialogs).
    expect(css).not.toMatch(/z-index\s*:/);
  });

  it(`${PATH} fills the surface through the gesture band down to the screen edge (ISSUE-546)`, () => {
    // Transparent bottom border of the inset: the background paints under it
    // (default background-clip: border-box) so the surface reaches the
    // viewport bottom; the negated margin keeps the flow space and the
    // controls' box unchanged.
    expect(rule).toContain("border-block-end: var(--sb-inset-bottom) solid transparent");
    expect(rule).toContain("margin-block-end: calc(var(--sb-inset-bottom) * -1)");
  });

  it(`${PATH} draws the wide bar's anatomy: surface fill and the 1 px border.subtle top rule`, () => {
    expect(rule).toContain("background-color: var(--color-bg-surface)");
    expect(rule).toContain("border-block-start: 1px solid var(--color-border-subtle)");
  });

  it(`${PATH} keeps the screen's own geometry (no padding of its own)`, () => {
    expect(css).not.toMatch(/\bpadding/);
    expect(css).not.toMatch(/@media/);
  });

  it(`${PATH} drops the pin, the edge fill and the anatomy in the wide composition`, () => {
    const reset =
      /\[data-layout="wide"\]\s*\.sb-compact-footer-bar\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(reset).toContain("position: static");
    expect(reset).toContain("inset-block-end: auto");
    expect(reset).toContain("margin-block-end: 0");
    expect(reset).toContain("border-block-end: 0");
    expect(reset).toContain("background-color: transparent");
    expect(reset).toContain("border-block-start: 0");
  });

  it("the fixed 56 px phone tab bar grows its block size by the inset (ISSUE-546)", () => {
    const tabBar = stripComments(readCss("src/lib/tabBar.css"));
    expect(tabBar).toContain("block-size: calc(56px + var(--sb-inset-bottom))");
  });

  it(`${PATH} carries no colour literal and every var() resolves`, () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("every compact footer owner imports the shared rule and applies the class", () => {
    for (const file of OWNERS) {
      const ts = readCss(file);
      expect(ts, `${file} imports compactFooterBar.css`).toContain("compactFooterBar.css");
      expect(ts, `${file} applies sb-compact-footer-bar`).toContain("sb-compact-footer-bar");
    }
  });

  it("the contract bottom bar and the tab bar carry the class on the host element", () => {
    expect(readCss("src/screens/Pair.ts")).toContain(
      'footer.classList.add("sb-screen-pair__footer", "sb-compact-footer-bar")'
    );
    expect(readCss("src/lib/tabBar.ts")).toContain(
      'this.classList.add("sb-tab-bar", "sb-compact-footer-bar")'
    );
  });
});
