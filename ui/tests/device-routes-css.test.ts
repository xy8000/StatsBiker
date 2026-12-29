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

    it(`${path} draws the body and the wide 1152 content column`, () => {
      const css = stripComments(readCss(path));
      // The compact phone header lives on Pair; Devices is wide-only since
      // ISSUE-234 (its compact `devices` route mounts the Pair surface).
      if (screen === "sb-screen-pair") expect(css).toContain(`.${screen}__header {`);
      else expect(css).not.toContain(`.${screen}__header {`);
      expect(css).toContain(`.${screen}__body`);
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

  it("Pair.css carries the capability card, the Scan-sources rows with the spinner, progress line, device grid and sheet (UI-33, ISSUE-255/268)", () => {
    const css = stripComments(readCss("src/screens/Pair.css"));
    for (const selector of [
      ".sb-screen-pair__capabilities",
      ".sb-screen-pair__source-list",
      ".sb-screen-pair__source",
      ".sb-screen-pair__spinner",
      ".sb-screen-pair__progress",
      ".sb-screen-pair__progress-track",
      ".sb-screen-pair__progress-fill",
      ".sb-screen-pair__hint",
      ".sb-screen-pair__nearby",
      ".sb-screen-pair__device-list",
      ".sb-screen-pair__device",
      ".sb-screen-pair__connected",
      ".sb-screen-pair__note",
      ".sb-screen-pair__sheet"
    ]) {
      expect(css).toContain(selector);
    }
    // ISSUE-255/268: the per-discovery-kind scan block and the 4 px track
    // under the source row are gone; the spinner sits in the row.
    expect(css).not.toContain(".sb-screen-pair__scan");
    expect(css).not.toContain(".sb-screen-pair__source-track");
    expect(css).not.toContain(".sb-screen-pair__source-fill");
    // The wide actions row moved into the LaptopShell footer (ISSUE-249).
    expect(css).not.toContain(".sb-screen-pair__wide-actions");
    // One tile column compact, two on the laptop (the Settings grid rhythm).
    expect(css).toContain("grid-template-columns: minmax(0, 1fr)");
    expect(css).toContain("grid-template-columns: repeat(2, minmax(0, 1fr))");
    // The sheet buttons reach the 44 px analysis floor; the spinner is gated
    // on the scanning state of a source row, so an unavailable (ANT+) row
    // never shows it.
    expect(css).toContain("min-block-size: var(--density-target-min)");
    expect(css).toContain(
      '.sb-screen-pair__source:not([data-state="scanning"]) .sb-screen-pair__spinner'
    );
    expect(css).not.toMatch(/\.sb-screen-pair__source\[data-capability="ant"\][^{]*\{[^}]*animation/);
    // No radius, shadow or transition literal is written here.
    expect(css).not.toMatch(/border-radius\s*:\s*\d/);
    expect(css).not.toMatch(/box-shadow\s*:/);
    expect(css).not.toMatch(/font-size\s*:\s*\d/);
  });

  it("Pair.css animates the scan spinner and the pairing progress fill and drops the tile's green dot (ISSUE-235, ISSUE-255/268)", () => {
    const css = stripComments(readCss("src/screens/Pair.css"));
    // The frozen 61 % picture is gone: the pairing progress fills are
    // indeterminate, token-timed transform animations over a 40 % fill; the
    // scan spinner turns once per 4 × motion-slow on its own ring (the global
    // base.css reduced-motion rule freezes it). No new @media lives here.
    expect(css).not.toContain("61%");
    expect(css).not.toContain("@media");
    expect(css).toMatch(
      /\.sb-screen-pair__progress-fill\s*\{[^}]*inline-size:\s*40%;/
    );
    expect(css).toMatch(
      /\.sb-screen-pair__progress-fill\s*\{[^}]*animation:\s*sb-pair-scan calc\(var\(--motion-slow\) \* 5\) var\(--easing-standard\) infinite;/
    );
    // The busy ring turns from the shared sheet (ui/src/lib/spinner.css, issue
    // 499): Pair keeps the slot class that positions it, never a second ring.
    expect(css).toContain(".sb-screen-pair__spinner");
    expect(css).not.toContain("sb-pair-spin");
    const shared = readCss("src/lib/spinner.css");
    expect(shared).toMatch(
      /\.sb-spinner\s*\{[^}]*animation:\s*sb-spin calc\(var\(--motion-slow\) \* 4\) linear infinite;/
    );
    expect(css).not.toContain(".sb-screen-pair__source-fill");
    // Only one animation declaration is left here: the pairing progress fill.
    expect([...css.matchAll(/animation\s*:/g)]).toHaveLength(1);
    expect(css).toMatch(/@keyframes sb-pair-scan\s*\{\s*from\s*\{\s*transform:\s*translateX\(-100%\);/);
    expect(css).toMatch(/@keyframes sb-pair-scan\s*\{[\s\S]*transform:\s*translateX\(0\);/);
    // A discovered tile shows no success dot; `Pair` is primary text, not an
    // accent text action (issue #19 frame-10).
    expect(css).toMatch(
      /\.sb-screen-pair \.sb-screen-pair__device \.sb-list-tile__dot\s*\{\s*display:\s*none;/
    );
    expect(css).toMatch(
      /\.sb-screen-pair \.sb-screen-pair__device \.sb-list-tile__status\s*\{[^}]*color:\s*var\(--color-text-primary\);/
    );
  });
});
