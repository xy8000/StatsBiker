// The shared busy ring (issue 499, style-guide §11/§20): one definition for
// the three screens that show background work — Pair (`Scan sources` row,
// device tile, sheet primary), Sync (destination line) and Cluster (`NEARBY`
// scanning line). The ring owns the geometry, the turn and `aria-hidden`; each
// screen keeps its slot class for position and gate.

import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { createSpinner } from "./spinner";

const read = (path: string): string => readFileSync(resolve(process.cwd(), path), "utf8");

describe("createSpinner", () => {
  it("returns an aria-hidden span carrying the shared class", () => {
    const spinner = createSpinner();
    expect(spinner.tagName).toBe("SPAN");
    expect(spinner.className).toBe("sb-spinner");
    expect(spinner.getAttribute("aria-hidden")).toBe("true");
    expect(spinner.textContent).toBe("");
  });

  it("keeps the screen's slot class beside the shared one", () => {
    const spinner = createSpinner("sb-screen-pair__spinner");
    expect(spinner.className).toBe("sb-spinner sb-screen-pair__spinner");
    expect(spinner.getAttribute("aria-hidden")).toBe("true");
  });

  it("mints a fresh ring per call (the three Pair slots are three rings)", () => {
    const first = createSpinner("sb-screen-pair__spinner");
    const second = createSpinner("sb-screen-pair__spinner");
    expect(first).not.toBe(second);
    expect(first.className).toBe(second.className);
  });
});

describe("the shared spinner CSS contract (issue 499)", () => {
  const css = stripComments(readCss("src/lib/spinner.css"));

  it("draws the 16 px / 2 px ring and the 960 ms transform-only turn", () => {
    expect(css).toContain(".sb-spinner");
    expect(css).toMatch(/\.sb-spinner\s*\{[^}]*box-sizing:\s*border-box;/);
    expect(css).toMatch(/\.sb-spinner\s*\{[^}]*inline-size:\s*var\(--space-4\);/);
    expect(css).toMatch(/\.sb-spinner\s*\{[^}]*block-size:\s*var\(--space-4\);/);
    expect(css).toMatch(
      /\.sb-spinner\s*\{[^}]*border:\s*2px solid var\(--color-border-subtle\);/
    );
    expect(css).toMatch(
      /\.sb-spinner\s*\{[^}]*border-block-start-color:\s*var\(--color-accent-brand\);/
    );
    expect(css).toMatch(/\.sb-spinner\s*\{[^}]*border-radius:\s*var\(--radius-pill\);/);
    expect(css).toMatch(
      /\.sb-spinner\s*\{[^}]*animation:\s*sb-spin calc\(var\(--motion-slow\) \* 4\) linear infinite;/
    );
    expect(css).toMatch(/@keyframes sb-spin\s*\{\s*to\s*\{\s*transform:\s*rotate\(360deg\);/);
  });

  it("carries no slot, no display and no own reduced-motion query", () => {
    // The screen owns the slot: the ring never sets `display` or `position`,
    // and it never adds a local `@media` that would out-turn the global
    // base.css resting-picture rule (Pair precedent, style-guide §11 rule 4).
    expect(css).not.toMatch(/display\s*:/);
    expect(css).not.toMatch(/position\s*:/);
    expect(css).not.toContain("@media");
    const base = read("src/theme/base.css");
    expect(base).toContain("prefers-reduced-motion: reduce");
  });

  it("resolves every var() and carries no colour literal", () => {
    expect(unresolvedVars(css)).toEqual([]);
    expect(colourLiterals(css)).toEqual([]);
  });

  it("is the only place the screens' busy-ring animation is declared", () => {
    for (const path of ["src/screens/Pair.css", "src/screens/Sync.css", "src/screens/Cluster.css"]) {
      const screenCss = stripComments(readCss(path));
      // No screen keeps a spin keyframe or a spinner animation of its own: the
      // slot classes position/gate the one ring.
      expect(screenCss, path).not.toMatch(/@keyframes\s+sb-\w*spin/);
      expect(screenCss, path).not.toMatch(/__spinner\s*\{[^}]*animation:/);
    }
    // Cluster's stylesheet has no keyframe at all (its only motion is the
    // shared ring).
    expect(stripComments(readCss("src/screens/Cluster.css"))).not.toContain("@keyframes");
  });
});
