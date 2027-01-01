// Stylesheet contract for the diagnostics screen (UI-45, PLT-10, PLT-12,
// DSN-09 `Diagnostics — phone` / `— laptop`): `src/screens/Diagnostics.css`
// carries no colour literal, every var(--…) resolves in the code token set,
// no font-size literal, no width media query, no physical width/height
// declarations, and the screen honours [hidden] explicitly (its own display
// rules would otherwise override the user-agent default).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const SCREEN_PATH = "src/screens/Diagnostics.css";
const SCREEN = "sb-screen-diagnostics";

describe("diagnostics screen stylesheet", () => {
  it(`${SCREEN_PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${SCREEN_PATH} has no font-size literal, no width media query and no physical width`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(
      /(?:^|[;{\s])(?:width|min-width|max-width|height|min-height|max-height)\s*:/
    );
  });

  it(`${SCREEN_PATH} honours [hidden] explicitly`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    expect(css).toContain(`.${SCREEN} [hidden]`);
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${SCREEN_PATH} draws the wide two-column frame, the dot states and the 44 px controls`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    // The wide frame: `data-layout="wide"` picks the 1152 two-column block
    // with the 32 px column gap and the 56 px rows (responsive.md measure).
    expect(css).toContain(`.${SCREEN}[data-layout="wide"]`);
    expect(css).toContain("max-inline-size: 1152px");
    expect(css).toContain("column-gap: var(--space-6)");
    expect(css).toContain("min-block-size: 56px");
    expect(css).toContain("grid-template-columns: repeat(2, minmax(0, 1fr))");
    // The capability dot is coloured per state word, never a colour literal;
    // the state word itself stands beside the dot in every row.
    for (const state of ["available", "allowed", "notOnThisDevice", "denied", "notAsked"]) {
      expect(css).toContain(`.${SCREEN}__cap[data-state="${state}"] .${SCREEN}__dot`);
    }
    expect(css).toContain("--color-status-success");
    expect(css).toContain("--color-status-warning");
    expect(css).toContain("--color-status-danger");
    expect(css).toContain("--color-text-disabled");
    // The controls sit on the 44 px target floor and the focus ring is the
    // base theme's pair.
    for (const token of [
      "--density-target-min",
      "--density-row-height",
      "--color-focus-ring",
      "--color-border-subtle",
      "--color-border-surface",
      "--color-border-raised",
      "--color-bg-raised",
      "--color-bg-surface",
      "--color-accent-brand",
      "--color-text-secondary",
      "--radius-pill"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__log-row\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__export-option\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`)
    );
    // #410: the EXPORT block fills the row content box — the actions row is
    // 100 % wide and the two buttons share it (`flex: 1 1 0`) down to the
    // 200 px button-master floor; the fixed 200 px width is gone.
    expect(css).toMatch(new RegExp(`\\.${SCREEN}__export-actions\\s*\\{[^}]*inline-size:\\s*100%`));
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__export-actions > \\.${SCREEN}__export-json[\\s\\S]*?\\{[^}]*flex:\\s*1 1 0[^}]*min-inline-size:\\s*200px`
      )
    );
    // The old fixed 200 px width of each button is gone (the floor is now a
    // `min-inline-size`, never the width).
    expect(css).not.toContain("  inline-size: 200px;");
    // The compact format choice is bottom-anchored inside the dialog shell.
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN} \\.${SCREEN}__sheet\\s*\\{[^}]*align-items:\\s*flex-end`)
    );
    // The preview box is monospaced; its lines are tokens-only type steps.
    expect(css).toContain("font-family: monospace");
    expect(css).toMatch(new RegExp(`\\.${SCREEN}__preview-box\\s*\\{[^}]*min-block-size|min-block-size: 200px`));
  });

  it(`${SCREEN_PATH} caps the cluster-log dialog to the frame and scrolls its list (issue 765)`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__cluster-log-shell \\.${SCREEN}__dialog-form\\s*\\{[^}]*max-block-size:\\s*calc\\(var\\(--sb-viewport-block\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__cluster-log-shell \\.sb-dialog-form__slot\\s*\\{[^}]*min-block-size:\\s*0`)
    );
    expect(css).toMatch(new RegExp(`\\.${SCREEN}__cluster-log-list\\s*\\{[^}]*overflow-y:\\s*auto`));
    expect(css).toContain("--sb-inset-top");
    expect(css).toContain("--sb-inset-bottom");
  });
});
