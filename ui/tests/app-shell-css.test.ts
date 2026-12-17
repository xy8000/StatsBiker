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
