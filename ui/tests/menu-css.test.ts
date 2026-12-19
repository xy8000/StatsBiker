// Stylesheet contract for the phone overflow menu (UI-28, menu-overlay.md):
// no colour literal, every var(--…) resolves, no width media query, and the
// surface's own geometry — fixed scrim + the 190 px card right-aligned under
// the header slot, the row at the NFR-63 floor.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const MENU_CSS = "src/lib/menu.css";
const SUMMARY_CSS = "src/screens/Summary.css";

describe("phone overflow menu stylesheet (UI-28)", () => {
  const css = stripComments(readCss(MENU_CSS));

  it(`${MENU_CSS} carries no colour literal and every var() resolves`, () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${MENU_CSS} has no width media query and no font-size literal`, () => {
    expect(css).not.toMatch(/@media/);
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it("draws the scrim over the screen and the 190 px card right-aligned under the slot", () => {
    expect(css).toMatch(/\.sb-menu\s*\{[^}]*position:\s*fixed/);
    expect(css).toMatch(/\.sb-menu\s*\{[^}]*inset:\s*0/);
    expect(css).toMatch(
      /\.sb-menu__scrim\s*\{[^}]*background-color:\s*var\(--color-overlay-scrim\)/
    );
    expect(css).toMatch(/\.sb-menu__card\s*\{[^}]*inset-block-start:\s*66px/);
    expect(css).toMatch(/\.sb-menu__card\s*\{[^}]*inset-inline-end:\s*var\(--grid-margin\)/);
    expect(css).toMatch(/\.sb-menu__card\s*\{[^}]*inline-size:\s*190px/);
    expect(css).toMatch(/\.sb-menu__card\s*\{[^}]*background-color:\s*var\(--color-bg-raised\)/);
    expect(css).toMatch(/\.sb-menu__card\s*\{[^}]*border-radius:\s*var\(--radius-md\)/);
  });

  it("keeps each row at the NFR-63 target floor (the master's 40 px is raised)", () => {
    expect(css).toMatch(/\.sb-menu__row\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/);
    expect(css).toMatch(/\.sb-menu__row\s*\{[^}]*font-size:\s*var\(--type-body-small\)/);
    expect(css).toMatch(/\.sb-menu__row\s*\{[^}]*font-weight:\s*600/);
  });

  it("honours [hidden] explicitly so a closed menu takes no hit area", () => {
    expect(css).toContain(".sb-menu[hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });
});

describe("summary screen — UI-28 additions", () => {
  const css = stripComments(readCss(SUMMARY_CSS));

  it("lays the compact header row out as ScreenHeaderPhone + the ⋯ trigger", () => {
    expect(css).toMatch(/\.sb-screen-summary__header\s*\{[^}]*display:\s*flex/);
    expect(css).toContain(".sb-screen-summary__header > sb-screen-header-phone");
    expect(css).toContain(".sb-screen-summary__header > sb-menu-button");
  });

  it("sizes the historical Back control to the frame's 132 px secondary slot", () => {
    expect(css).toMatch(
      /\.sb-screen-summary__footer\s*>\s*sb-button-secondary\s*\{[^}]*inline-size:\s*132px/
    );
  });
});
