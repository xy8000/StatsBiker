// Stylesheet contract for the Settings screen (UI-30, UI-31): no colour
// literal, every var() resolves in the code token set, no width media query
// and no physical width property, no font-size literal — plus the retention
// block's geometry the card pins (the 44 px floor of the policy rows and the
// retention actions, the destructive status.danger emphasis, the selected
// row's brand outline, and the neutral HR palette with no power-zone colour).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/Settings.css";

describe("settings screen stylesheet (UI-30, UI-31)", () => {
  const css = stripComments(readCss(PATH));

  it(`${PATH} carries no colour literal and every var() resolves`, () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${PATH} has no width media query and no physical width property`, () => {
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${PATH} has no font-size literal`, () => {
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it(`${PATH} honours [hidden] explicitly for its own display rules`, () => {
    expect(css).toContain(".sb-screen-settings [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} draws the retention radiogroup and its 44 px floor`, () => {
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toContain('.sb-screen-settings__policy-row[data-selected="true"]');
    expect(css).toContain("border-color: var(--color-accent-brand)");
    expect(css).toContain(".sb-screen-settings__policy-caption");
    expect(css).toContain(".sb-screen-settings__consequence");
    expect(css).toContain(".sb-screen-settings__retention-rule");
  });

  it(`${PATH} keeps the retention actions at the floor and marks the delete action danger`, () => {
    expect(css).toMatch(
      /\.sb-screen-settings__retention-actions > \.sb-screen-settings__retention-action\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__retention-actions > \.sb-screen-settings__delete-old\s*\{[^}]*color:\s*var\(--color-status-danger\)/
    );
    expect(css).toContain(".sb-screen-settings__delete-error");
  });

  it(`${PATH} uses the neutral palette only — no power-zone colour token`, () => {
    expect(css).not.toContain("var(--zone-");
    expect(css).not.toContain('--zone-');
  });

  it(`${PATH} gives all four sections the one card shape`, () => {
    expect(css).toMatch(
      /\.sb-screen-settings__card\s*\{[^}]*background-color:\s*var\(--color-bg-surface\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__card\s*\{[^}]*border:\s*1px solid var\(--color-border-surface\)/
    );
    expect(css).toMatch(/\.sb-screen-settings__card\s*\{[^}]*border-radius:\s*var\(--radius-md\)/)
    expect(css).toMatch(/\.sb-screen-settings__card\s*\{[^}]*gap:\s*var\(--space-3\)/)
    expect(css).toMatch(/\.sb-screen-settings__card\s*\{[^}]*padding:\s*var\(--space-4\)/)
  });

  it(`${PATH} styles the FTP value button and its input at the NFR-63 floor`, () => {
    expect(css).toMatch(
      /\.sb-screen-settings__ftp-value\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__ftp-value\s*\{[^}]*min-inline-size:\s*96px/
    );
    expect(css).toContain(".sb-screen-settings__ftp-input");
    expect(css).toMatch(
      /\.sb-screen-settings__input,\s*\.sb-screen-settings__ftp-input\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toContain(".sb-screen-settings__ftp-error");
    expect(css).toContain(".sb-screen-settings__ftp-bounds");
  });

  it(`${PATH} closes the screen with the version footer`, () => {
    expect(css).toContain(".sb-screen-settings__footer");
    expect(css).toMatch(
      /\.sb-screen-settings__footer\s*\{[^}]*margin-block-start:\s*auto/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__footer\s*\{[^}]*border-block-start:\s*1px solid var\(--color-border-subtle\)/
    );
    expect(css).toContain(".sb-screen-settings__app-name");
    expect(css).toContain(".sb-screen-settings__version");
  });

  it(`${PATH} keeps the wide L07 column and its two-card grid`, () => {
    expect(css).toContain('.sb-screen-settings[data-layout="wide"] .sb-screen-settings__body');
    expect(css).toContain("max-inline-size: 1152px");
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*display:\s*grid/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*grid-template-columns:\s*repeat\(2,\s*minmax\(0,\s*1fr\)\)/
    );
  });
});
