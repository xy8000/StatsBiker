// Stylesheet contract for the app shell (UI-06): no colour literal, every
// var(--…) resolves in the code token set, no width media query in a
// shell/screen stylesheet (NFR-63: the breakpoints live only in
// theme/base.css) and no fixed page width.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

// UI-15 replaced the last placeholder screen (`summary`), so the shared
// placeholder stylesheet of UI-06 is gone and only the shell box remains.
const STYLESHEETS = ["src/app.css"];

describe("app shell stylesheets", () => {
  for (const path of STYLESHEETS) {
    it(`${path} carries no colour literal and every var() resolves`, () => {
      const css = stripComments(readCss(path));
      expect(colourLiterals(css)).toEqual([]);
      expect(unresolvedVars(css)).toEqual([]);
    });

    it(`${path} has no width media query and no fixed page width`, () => {
      const css = stripComments(readCss(path));
      expect(css).not.toMatch(/@media/);
      expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
    });
  }
});

describe("app shell safe-area contract (issue 430)", () => {
  const css = stripComments(readCss("src/app.css"));
  const shell = /\.sb-app-shell\s*\{[^}]*\}/.exec(css)?.[0] ?? "";

  it("reserves the system-bar insets above and below every screen", () => {
    expect(shell).toContain("padding-block-start: var(--sb-inset-top)");
    expect(shell).toContain("padding-block-end: var(--sb-inset-bottom)");
  });

  it("reads the insets from the two custom properties, never env() itself", () => {
    // The env() fallback lives once, in theme/base.css; the phone bridge
    // writes the same two names inline on <html>.
    expect(css).not.toContain("env(");
  });
});

describe("app shell error details stylesheet contract (ISSUE-261)", () => {
  const css = stripComments(readCss("src/app.css"));

  it("gives the Details toggle the 44 px target floor and the canvas tokens", () => {
    const toggle = /\.sb-app-shell__details-toggle\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(toggle).toContain("min-block-size: var(--density-target-min)");
    expect(toggle).toContain("min-inline-size: var(--density-target-min)");
    expect(toggle).toContain("color: var(--color-text-primary)");
    expect(toggle).toContain("border: 1px solid var(--color-border-subtle)");
  });

  it("wraps the selectable error text block anywhere without a fixed width", () => {
    const block = /\.sb-app-shell__details-text\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(block).toContain("white-space: pre-wrap");
    expect(block).toContain("overflow-wrap: anywhere");
    expect(block).toContain("user-select: text");
    expect(block).toContain("max-inline-size: 100%");
    expect(block).toContain("font-family: inherit");
  });
});
