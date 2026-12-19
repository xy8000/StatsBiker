// Stylesheet contract for the export flow (UI-29, DSN-11, Q32 = c): no colour
// literal, every var(--…) resolves in the code token set, no width media query
// and no physical width property; one surface in two compositions — the 406 px
// centred dialog and the 390 px bottom sheet — with the scrim in the dialog
// family's token and the action buttons at the NFR-63 floor.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const FLOW_CSS = "src/screens/ExportFlow.css";

describe("export flow stylesheet (UI-29)", () => {
  const css = stripComments(readCss(FLOW_CSS));

  it(`${FLOW_CSS} carries no colour literal and every var() resolves`, () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${FLOW_CSS} has no width media query and no physical width property`, () => {
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${FLOW_CSS} has no font-size literal`, () => {
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it("draws the fixed overlay with the dialog-family scrim and honours [hidden]", () => {
    expect(css).toMatch(/\.sb-export-flow\s*\{[^}]*position:\s*fixed/);
    expect(css).toMatch(/\.sb-export-flow\s*\{[^}]*inset:\s*0/);
    expect(css).toMatch(
      /\.sb-export-flow__scrim\s*\{[^}]*background-color:\s*var\(--color-overlay-scrim\)/
    );
    expect(css).toContain(".sb-export-flow[hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it("composes the laptop dialog (406 px, centred, raised) and the phone bottom sheet (390 px)", () => {
    expect(css).toMatch(
      /\.sb-export-flow\s*\{[^}]*align-items:\s*center[^}]*justify-content:\s*center/
    );
    expect(css).toMatch(
      /\.sb-export-flow\[data-layout="sheet"\]\s*\{[^}]*align-items:\s*flex-end/
    );
    expect(css).toMatch(/\.sb-export-flow__card\s*\{[^}]*max-inline-size:\s*406px/);
    expect(css).toMatch(
      /\.sb-export-flow__card\s*\{[^}]*background-color:\s*var\(--color-bg-raised\)/
    );
    expect(css).toMatch(
      /\.sb-export-flow\[data-layout="sheet"\] \.sb-export-flow__card\s*\{[^}]*max-inline-size:\s*390px/
    );
  });

  it("keeps both actions at the NFR-63 floor and the sheet's action full width", () => {
    expect(css).toMatch(
      /\.sb-export-flow__actions > sb-button-primary,\s*\.sb-export-flow__actions > sb-button-secondary\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-export-flow\[data-layout="sheet"\] \.sb-export-flow__actions\s*\{[^}]*flex-direction:\s*column/
    );
  });
});
