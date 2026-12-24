// Stylesheet contract for the backup and restore flow (UI-44, DATA-10,
// DSN-08, Q32 = c): no colour literal, every var(--…) resolves in the code
// token set, no width media query and no physical width property; one 406 px
// centred dialog on the dialog family's scrim with the action buttons at the
// NFR-63 floor.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const FLOW_CSS = "src/screens/BackupFlow.css";

describe("backup and restore flow stylesheet (UI-44)", () => {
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
    expect(css).toMatch(/\.sb-backup-flow\s*\{[^}]*position:\s*fixed/);
    expect(css).toMatch(/\.sb-backup-flow\s*\{[^}]*inset:\s*0/);
    expect(css).toMatch(
      /\.sb-backup-flow__scrim\s*\{[^}]*background-color:\s*var\(--color-overlay-scrim\)/
    );
    expect(css).toContain(".sb-backup-flow[hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it("composes one 406 px centred raised card for both Settings layouts", () => {
    expect(css).toMatch(
      /\.sb-backup-flow\s*\{[^}]*align-items:\s*center[^}]*justify-content:\s*center/
    );
    expect(css).toMatch(/\.sb-backup-flow__card\s*\{[^}]*max-inline-size:\s*406px/);
    expect(css).toMatch(
      /\.sb-backup-flow__card\s*\{[^}]*background-color:\s*var\(--color-bg-raised\)/
    );
  });

  it("keeps both actions at the NFR-63 floor and the close control at 44 px", () => {
    expect(css).toMatch(
      /\.sb-backup-flow__actions > sb-button-primary,\s*\.sb-backup-flow__actions > sb-button-secondary\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-backup-flow__close\s*\{[^}]*min-inline-size:\s*var\(--density-target-min\)[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
  });

  it("draws no progress bar and no Share / Show in folder control", () => {
    expect(css).not.toMatch(/progress/i);
    expect(css).not.toMatch(/share/i);
  });
});
