// Stylesheet contract for the two device route placeholders (UI-32): no
// colour literal, every var(--…) resolves in the code token set, no width
// media query in a screen stylesheet (NFR-63: the breakpoints live only in
// theme/base.css), no fixed page width, no font-size literal, and the
// [hidden] rule each screen's own `display` rules would otherwise override.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const SCREENS = [
  { path: "src/screens/Pair.css", screen: "sb-screen-pair" },
  { path: "src/screens/Devices.css", screen: "sb-screen-devices" }
] as const;

describe("device route placeholder stylesheets", () => {
  for (const { path, screen } of SCREENS) {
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

    it(`${path} has no font-size literal`, () => {
      const css = stripComments(readCss(path));
      for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
        expect(match[1], "font-size").toContain("var(--type-");
      }
    });

    it(`${path} honours [hidden] explicitly for its own display rules`, () => {
      const css = stripComments(readCss(path));
      expect(css).toContain(`.${screen} [hidden]`);
      expect(css).toMatch(/display\s*:\s*none/);
    });

    it(`${path} draws the compact header inset, the body and the wide 1152 content column`, () => {
      const css = stripComments(readCss(path));
      expect(css).toContain(`.${screen}__header`);
      expect(css).toContain(`.${screen}__body`);
      expect(css).toMatch(
        new RegExp(`\\.${screen}__header\\s*\\{[^}]*padding-inline:\\s*var\\(--grid-margin\\)`)
      );
      expect(css).toMatch(
        new RegExp(`\\.${screen}__body\\s*\\{[^}]*padding-inline:\\s*var\\(--grid-margin\\)`)
      );
      // Wide: the LaptopShell content slot is the scroll area, so the screen
      // requests no second viewport height and caps the body at 1152 px.
      expect(css).toContain(`.${screen}[data-layout="wide"] {`);
      expect(css).toContain("min-block-size: 0");
      expect(css).toContain("max-inline-size: 1152px");
    });
  }
});
