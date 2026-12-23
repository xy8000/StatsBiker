// Stylesheet contract for the credential surface (UI-38, SYNC-09, Q41 = a):
// `src/lib/credentialDialog.css` and the credential block of
// `src/screens/Sync.css` carry no colour literal, every var(--…) resolves in
// the code token set, no font-size literal, no width media query, no fixed
// page width, and the dialog honours [hidden] explicitly (its own display
// rules would otherwise override the user-agent default).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const DIALOG_PATH = "src/lib/credentialDialog.css";
const SCREEN_PATH = "src/screens/Sync.css";
const DIALOG = "sb-credential-dialog";
const SCREEN = "sb-screen-sync";

describe("credential dialog stylesheet", () => {
  it(`${DIALOG_PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(DIALOG_PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${DIALOG_PATH} has no font-size literal and no width media query`, () => {
    const css = stripComments(readCss(DIALOG_PATH));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${DIALOG_PATH} honours [hidden] explicitly`, () => {
    const css = stripComments(readCss(DIALOG_PATH));
    expect(css).toContain(`.${DIALOG} [hidden]`);
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${DIALOG_PATH} draws the masked key, the rejected tone and the field`, () => {
    const css = stripComments(readCss(DIALOG_PATH));
    // The masked last four is the section-title step (the dialog title's own).
    expect(css).toMatch(
      new RegExp(
        `\\.${DIALOG}__masked\\s*\\{[^}]*font-size:\\s*var\\(--type-title-section\\)`
      )
    );
    // HTTP 401 is the danger tone; Paused and the purpose line secondary.
    expect(css).toMatch(
      new RegExp(
        `\\.${DIALOG}__rejected-http\\s*\\{[^}]*color:\\s*var\\(--color-status-danger\\)`
      )
    );
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--color-status-danger",
      "--color-bg-surface",
      "--color-border-strong",
      "--color-focus-ring",
      "--radius-sm",
      "--density-target-min"
    ]) {
      expect(css).toContain(token);
    }
    // The field is one column-filling masked input on the 44 px target floor.
    expect(css).toMatch(
      new RegExp(`\\.${DIALOG}__field\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`)
    );
    expect(css).toMatch(new RegExp(`\\.${DIALOG}__field\\s*\\{[^}]*inline-size:\\s*100%`));
  });
});

describe("sync screen credential trigger stylesheet", () => {
  it(`the ${SCREEN} credential block has no colour literal or unresolved var()`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`the ${SCREEN} credential block draws the tone and the 44 px action`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__credential-value\\[data-credential-state="rejected"\\]\\s*\\{[^}]*color:\\s*var\\(--color-status-danger\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__credential-action\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__credential-action\\s*\\{[^}]*min-inline-size:\\s*var\\(--density-target-min\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__credential-action:focus-visible\\s*\\{[^}]*outline:\\s*2px solid var\\(--color-focus-ring\\)`
      )
    );
    expect(css).toContain(`.${SCREEN}__credential-label`);
  });
});
