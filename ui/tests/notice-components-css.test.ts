// Stylesheet contract for the three notice components that land with UI-14:
// Notice (cmp / notice-row), NoticeDialog (cmp / notice-dialog) and
// DialogShell (cmp / dialog-shell). Same rules as every component stylesheet
// test (ui/tests/ lives outside src/, so the token lint does not scan this
// file — fixtures rule of the plan §2.4): no colour literal, every var()
// resolves in the code token set, no width media query, no fixed page width,
// font sizes and radii from tokens only.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const NOTICE = "src/components/Notice.css";
const NOTICE_DIALOG = "src/components/NoticeDialog.css";
const DIALOG_SHELL = "src/components/DialogShell.css";

const sheets: Array<[string, string]> = [
  ["Notice", NOTICE],
  ["NoticeDialog", NOTICE_DIALOG],
  ["DialogShell", DIALOG_SHELL]
];

describe("notice component stylesheets", () => {
  for (const [name, path] of sheets) {
    it(`${name} (${path}) carries no colour literal and every var() resolves`, () => {
      const css = stripComments(readCss(path));
      expect(colourLiterals(css)).toEqual([]);
      expect(unresolvedVars(css)).toEqual([]);
    });

    it(`${name} (${path}) has no width media query and no fixed page width`, () => {
      const css = stripComments(readCss(path));
      expect(css).not.toMatch(/@media/);
      expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
    });

    it(`${name} (${path}) has no font-size or radius literal`, () => {
      const css = stripComments(readCss(path));
      for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
        expect(match[1], "font-size").toContain("var(--type-");
      }
      for (const match of css.matchAll(/border-radius\s*:\s*([^;]+)/g)) {
        expect(match[1], "border-radius").toContain("var(--radius-");
      }
    });
  }

  it("Notice draws the 44 px row in radius.none with the tone dot at 8, 18", () => {
    const css = stripComments(readCss(NOTICE));
    expect(css).toContain("min-block-size: 44px");
    expect(css).toContain("border-radius: var(--radius-none)");
    expect(css).toContain("inset-inline-start: 8px");
    expect(css).toContain("inset-block-start: 18px");
    expect(css).toContain("padding-inline-start: 24px");
    expect(css).toContain('.sb-notice[data-tone="info"] .sb-notice__dot');
  });

  it("NoticeDialog resolves slot emphasis from the action tokens only (NTC-04)", () => {
    const css = stripComments(readCss(NOTICE_DIALOG));
    for (const token of [
      "--action-primary-fill",
      "--action-primary-border",
      "--action-primary-label",
      "--action-primary-weight",
      "--action-secondary-fill",
      "--action-secondary-border",
      "--action-secondary-label",
      "--action-secondary-weight"
    ]) {
      expect(css).toContain(token);
    }
    // No hard-coded primary styling in the component.
    expect(css).not.toContain("--color-accent-brand");
  });

  it("NoticeDialog draws the two equal slots and the 2 px cooldown track", () => {
    const css = stripComments(readCss(NOTICE_DIALOG));
    expect(css).toContain("grid-template-columns: repeat(2, minmax(0, 1fr))");
    // NTC-04: one slot (SIM, Pause alone) takes the full width of the same row.
    expect(css).toContain('.sb-notice-dialog__actions[data-count="1"]');
    expect(css).toContain("grid-template-columns: minmax(0, 1fr)");
    expect(css).toContain("gap: var(--space-2)");
    expect(css).toContain("min-block-size: 44px");
    expect(css).toContain("border-radius: var(--radius-md)");
    expect(css).toContain("block-size: 2px");
    expect(css).toContain("box-shadow: var(--elevation-3)");
    expect(css).toContain(".sb-notice-dialog__triangle-path");
    expect(css).toContain('.sb-notice-dialog[data-tone="danger"]');
    expect(css).toContain(".sb-notice-dialog [hidden]");
  });

  it("DialogShell is a fixed full-frame scrim with the master's 16 px padding and 406 px card cap", () => {
    const css = stripComments(readCss(DIALOG_SHELL));
    expect(css).toContain("position: fixed");
    expect(css).toContain("inset: 0");
    expect(css).toContain("display: flex");
    expect(css).toContain("align-items: center");
    expect(css).toContain("justify-content: center");
    expect(css).toContain("padding: var(--space-4)");
    expect(css).toContain("background-color: var(--color-overlay-scrim)");
    expect(css).toContain("max-inline-size: 406px");
    expect(css).toContain(".sb-dialog-shell[hidden]");
    expect(css).toContain(".sb-dialog-shell [hidden]");
  });
});
