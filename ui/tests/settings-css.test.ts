// Stylesheet contract for the Settings screen (UI-30, UI-31, v0.1.6 read-only
// cards + dialogs): no colour literal, every var() resolves in the token set,
// no width media query and no physical width property, no font-size literal —
// plus the v0.1.6 geometry the card pins: one card template with one
// min-height token and one padding, the wide two-column grid with
// `align-items: stretch` / `grid-auto-rows: 1fr` (equal card heights), the
// full-width zones card, the dialog controls at the 44 px floor, the
// destructive status.danger emphasis and the neutral HR palette (no
// power-zone colour).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/Settings.css";

describe("settings screen stylesheet (UI-30, UI-31, v0.1.6)", () => {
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
    expect(css).toContain(".sb-settings-card [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} draws the one card template with one shape, one padding and one min-height token`, () => {
    expect(css).toMatch(
      /\.sb-settings-card\s*\{[^}]*display:\s*flex[^}]*flex-direction:\s*column/
    );
    expect(css).toMatch(/\.sb-settings-card\s*\{[^}]*gap:\s*var\(--space-2\)/);
    expect(css).toMatch(
      /\.sb-settings-card\s*\{[^}]*min-block-size:\s*calc\(var\(--space-5\) \* 7\)/
    );
    expect(css).toMatch(/\.sb-settings-card\s*\{[^}]*padding:\s*var\(--space-4\)/);
    expect(css).toMatch(
      /\.sb-settings-card\s*\{[^}]*background-color:\s*var\(--color-bg-surface\)/
    );
    expect(css).toMatch(
      /\.sb-settings-card\s*\{[^}]*border:\s*1px solid var\(--color-border-surface\)/
    );
    expect(css).toMatch(/\.sb-settings-card\s*\{[^}]*border-radius:\s*var\(--radius-md\)/);
    expect(css).toContain(".sb-settings-card__value");
    expect(css).toContain(".sb-settings-card__caption");
    expect(css).toContain(".sb-settings-card__slot");
    expect(css).toContain(".sb-settings-card__action");
  });

  it(`${PATH} stretches every card row to one height and caps the wide column at 1152`, () => {
    expect(css).toMatch(
      /\.sb-screen-settings__sections\s*\{[^}]*display:\s*grid[^}]*align-items:\s*stretch/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*grid-template-columns:\s*repeat\(2,\s*minmax\(0,\s*1fr\)\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*grid-auto-rows:\s*1fr/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*align-items:\s*stretch/
    );
    expect(css).toMatch(/\.sb-screen-settings__zones\s*\{[^}]*grid-column:\s*1 \/ -1/);
    // The athlete-name card is the wide identity row above the FTP | Max-HR
    // pair (operator request 2026-12-20); compact stays one column.
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__athlete-name\s*\{[^}]*grid-column:\s*1 \/ -1/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__body\s*\{[^}]*max-inline-size:\s*1152px/
    );
  });

  it(`${PATH} keeps the card action and every dialog control at the NFR-63 floor`, () => {
    expect(css).toMatch(
      /\.sb-settings-card__action > sb-button-secondary\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__step\s*\{[^}]*inline-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__step\s*\{[^}]*block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__input\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toContain('.sb-screen-settings__policy-row[data-selected="true"]');
    expect(css).toContain("border-color: var(--color-accent-brand)");
    expect(css).toMatch(
      /\.sb-screen-settings__retention-actions > \.sb-screen-settings__delete-old\s*\{[^}]*color:\s*var\(--color-status-danger\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__dialog-form sb-button-primary,\s*\.sb-screen-settings__dialog-form sb-button-secondary\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toContain(".sb-screen-settings__delete-error");
  });

  it(`${PATH} lays the wide zones out as five neutral band columns`, () => {
    expect(css).toMatch(
      /\.sb-screen-settings__bands\s*\{[^}]*grid-template-columns:\s*repeat\(5,\s*minmax\(0,\s*1fr\)\)/
    );
    expect(css).toContain(".sb-screen-settings__band-tag");
    expect(css).toContain(".sb-screen-settings__band-bpm");
    expect(css).toContain(".sb-screen-settings__band-pct");
    expect(css).not.toContain("var(--zone-");
    expect(css).not.toContain("--zone-");
  });

  it(`${PATH} closes the screen with the version footer`, () => {
    expect(css).toContain(".sb-screen-settings__footer");
    expect(css).toMatch(/\.sb-screen-settings__footer\s*\{[^}]*margin-block-start:\s*auto/);
    expect(css).toMatch(
      /\.sb-screen-settings__footer\s*\{[^}]*border-block-start:\s*1px solid var\(--color-border-subtle\)/
    );
    expect(css).toContain(".sb-screen-settings__app-name");
    expect(css).toContain(".sb-screen-settings__version");
  });
});
