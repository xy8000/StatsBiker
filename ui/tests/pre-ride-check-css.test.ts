// Stylesheet contract for the pre-ride check screen (UI-10): no colour
// literal, every var(--…) resolves in the code token set, no width media query
// in a screen stylesheet (NFR-63: the breakpoints live only in
// theme/base.css) and no fixed page width. Font sizes come from the type
// tokens like every other hand-written stylesheet.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/PreRideCheck.css";

describe("pre-ride check screen stylesheet", () => {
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
    expect(css).toContain(".sb-screen-pre-ride-check [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} lays the CLUSTER section out as one wrapping flex line (issue 736)`, () => {
    const css = stripComments(readCss(PATH));
    // One flex line keeps the mark centred on the word's line in every state;
    // the grid variant added 4 px to the session row and overflowed 844 px.
    expect(css).toMatch(
      /\.sb-screen-pre-ride-check__cluster-line\s*\{[^}]*display:\s*flex[^}]*flex-wrap:\s*wrap/
    );
    // The drawn 6 px dot (cmp / device-row master — same size as the device dot).
    expect(css).toMatch(
      /\.sb-screen-pre-ride-check__cluster-dot\s*\{[^}]*inline-size:\s*6px[^}]*block-size:\s*6px/
    );
    expect(css).toContain("white-space: pre");
    // The old top-of-body negative-margin hack is gone.
    expect(css).not.toContain(
      ".sb-screen-pre-ride-check__body > .sb-screen-pre-ride-check__cluster"
    );
    // The busy ring is the shared .sb-spinner — no local animation/keyframes.
    expect(css).not.toContain("@keyframes");
    expect(css).not.toContain("animation");
    expect(css).toContain(".sb-screen-pre-ride-check__cluster[data-tone=\"success\"]");
    expect(css).toContain(".sb-screen-pre-ride-check__cluster[data-tone=\"warning\"]");
    expect(css).toContain(".sb-screen-pre-ride-check__cluster[data-tone=\"danger\"]");
  });

  it(`${PATH} stretches the one control-mode switch and GO to the content column`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(".sb-screen-pre-ride-check__control");
    expect(css).toContain(".sb-screen-pre-ride-check__footer > sb-button-primary");
    expect(css).toContain("inline-size: 100%");
  });

  it(`${PATH} keeps GO pinned to the bottom of a short viewport`, () => {
    const css = stripComments(readCss(PATH));
    // The viewport height minus the shell's safe-area bands (issue 430);
    // equals 100dvh wherever the insets are 0 px.
    expect(css).toContain("min-block-size: var(--sb-viewport-block)");
    expect(css).not.toContain("min-block-size: 100dvh");
    expect(css).toContain("flex-direction: column");
    expect(css).toContain("flex: 1 1 auto");
  });

  it(`${PATH} drops the viewport height in the wide LaptopShell content column`, () => {
    // The content column is the scroll area inside the window-high shell
    // (operator report 2026-12-20), so the wide screen keeps its natural height.
    const css = stripComments(readCss(PATH));
    expect(css).toMatch(/\.sb-screen-pre-ride-check\[data-layout="wide"\]\s*\{[^}]*min-block-size:\s*0/);
  });

  it(`${PATH} keeps the 3 + 1 missing-metric line at the 44 px target floor (UI-33)`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toMatch(
      /\.sb-screen-pre-ride-check__missing-line\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
  });

  it(`${PATH} carries the wide L02 columns (UI-19) without a width media query`, () => {
    const css = stripComments(readCss(PATH));
    // One 1152 column capped by the responsive R2 wide cap, 640 / 488 columns.
    expect(css).toContain(".sb-screen-pre-ride-check__wide-layout");
    expect(css).toContain("max-inline-size: 1152px");
    expect(css).toContain("grid-template-columns: minmax(0, 640fr) minmax(0, 488fr)");
    // The four-button FTP control is the shared <sb-ftp-stepper> component
    // (ui/src/lib/ftpStepper.ts / ftpStepper.css), so its styles no longer
    // live here; the wide check column still carries its inline save error.
    expect(css).not.toContain("__wide-ftp");
    expect(css).not.toContain("__ftp-step");
    expect(css).not.toContain("__ftp-controls");
    expect(css).not.toContain("__ftp-value-slot");
    expect(css).not.toContain("__ftp-label");
    expect(css).toContain(".sb-screen-pre-ride-check__save-error");
    expect(css).not.toContain("wide-scale");
    expect(css).not.toContain(".sb-stepper__");
    // The mode switch and GO meet the 44 px analysis target floor.
    expect(css).toContain('.sb-screen-pre-ride-check[data-layout="wide"] .sb-segmented-control');
    expect(css).toContain("min-block-size: var(--density-target-min)");
    // ISSUE-271: the wide GO lives in the LaptopShell footer bar now — the
    // in-body wide action row and its wide footer overrides are gone.
    expect(css).not.toContain("__wide-actions");
    expect(css).not.toContain(
      '.sb-screen-pre-ride-check[data-layout="wide"]\n  .sb-screen-pre-ride-check__footer'
    );
    const ts = readCss("src/screens/PreRideCheck.ts");
    expect(ts).toContain('setFooterAction?.(t("screens.preRideCheck.go"), PRE_RIDE_ACTIONS.go, false)');
  });
});
