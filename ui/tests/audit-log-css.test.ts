// Stylesheet contract for the sync audit log view (UI-39, SYNC-07, DSN-07
// `Audit log — laptop`): `src/screens/AuditLog.css` carries no colour literal,
// every var(--…) resolves in the code token set, no font-size literal, no
// width media query, no physical width declarations, and the screen honours
// [hidden] explicitly (its own display rules would otherwise override the
// user-agent default).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const SCREEN_PATH = "src/screens/AuditLog.css";
const SCREEN = "sb-screen-audit-log";

describe("audit log screen stylesheet", () => {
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
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width|height|min-height|max-height)\s*:/);
  });

  it(`${SCREEN_PATH} honours [hidden] explicitly`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    expect(css).toContain(`.${SCREEN} [hidden]`);
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${SCREEN_PATH} draws the wide frame table and the 44 px controls`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    // The wide frame: `data-layout="wide"` picks the table composition, the
    // 1152 content column, the 48 px rows, the 40 px header band and the
    // trailing 38 px gap before RESULT (responsive.md Audit log measure).
    expect(css).toContain(`.${SCREEN}[data-layout="wide"]`);
    expect(css).toContain("max-inline-size: 1152px");
    expect(css).toContain("block-size: 48px");
    expect(css).toContain("block-size: 40px");
    expect(css).toContain("padding-inline-end: 38px");
    // issue 414: the compact flex-column row must not hit the wide `<tr>`; the
    // rule is scoped to the compact list and no bare `__row` rule exists.
    expect(css).toContain(`.${SCREEN}__list .${SCREEN}__row`);
    expect(css).not.toMatch(new RegExp(`(?:^|\\})\\s*\\.${SCREEN}__row\\s*\\{`));
    // The load-more control, the export Retry and the per-row link sit on
    // the 44 px target floor.
    for (const token of [
      "--density-target-min",
      "--color-focus-ring",
      "--color-border-subtle",
      "--color-accent-brand",
      "--color-status-danger",
      "--color-text-secondary",
      "--type-caption",
      "--type-small"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__more,[\\s\\S]*?\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`
      )
    );
    // The wide Export log button is the frame's 200 px secondary action.
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__export\\s*\\{[^}]*inline-size:\\s*200px`
      )
    );
    // `manual` is drawn distinctly from the automatic actor.
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__row\\[data-actor="manual"\\] \\.${SCREEN}__actor\\s*\\{[^}]*color:\\s*var\\(--color-accent-brand\\)`
      )
    );
  });
});
