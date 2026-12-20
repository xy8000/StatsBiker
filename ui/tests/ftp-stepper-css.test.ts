// Stylesheet contract for the shared four-button FTP stepper
// (`ui/src/lib/ftpStepper.css`; the wide pre-ride check and the Settings FTP
// dialog mount the one component — operator report 2026-12-20): no colour
// literal, every var() resolves in the token set, no width media query, no
// font-size literal, the full-width controls row with the display value slot
// centred between the two equal button pairs (the auto margin belongs to the
// editable wrap only), the ERG/SIM segmented-control typography and cell look
// on the four step buttons (13/600, text.secondary, bg.subtle fill,
// radius.md, no rim, accent while pressed, dimmed at a bound), the 44 px
// NFR-63 target floor and the full-card-width editable field.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/lib/ftpStepper.css";

/** The declaration block of one rule, matched by its exact selector. */
function rule(css: string, selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = new RegExp(`(?:^|\\})\\s*${escaped}\\s*\\{([^}]*)\\}`).exec(css);
  if (match === null) throw new Error(`rule ${selector} missing`);
  return match[1] ?? "";
}

describe("shared FTP stepper stylesheet", () => {
  const css = stripComments(readCss(PATH));

  it(`${PATH} carries no colour literal and every var() resolves`, () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${PATH} has no width media query and no font-size literal`, () => {
    expect(css).not.toMatch(/@media/);
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it(`${PATH} spans the card width and centres the value slot with space-between alone`, () => {
    expect(rule(css, ".sb-ftp-stepper")).toMatch(/inline-size:\s*100%/);
    const controls = rule(css, ".sb-ftp-stepper__controls");
    expect(controls).toMatch(/display:\s*flex/);
    expect(controls).toMatch(/flex-wrap:\s*wrap/);
    expect(controls).toMatch(/justify-content:\s*space-between/);
    expect(controls).toMatch(/inline-size:\s*100%/);
    // The plus pair's auto margin is scoped to the editable wrap: on the
    // display row it pulled the value slot over to the minus pair.
    expect(rule(css, ".sb-ftp-stepper[editable] .sb-ftp-stepper__group-plus")).toMatch(
      /margin-inline-start:\s*auto/
    );
    expect(css).not.toMatch(/(?:^|\})\s*\.sb-ftp-stepper__group-plus\s*\{/);
  });

  it(`${PATH} draws the step cells in the ERG/SIM segmented-control typography and look`, () => {
    const step = rule(css, ".sb-ftp-stepper__step");
    expect(step).toMatch(/inline-size:\s*44px/);
    expect(step).toMatch(/block-size:\s*44px/);
    expect(step).toMatch(/border:\s*0(?:;|\s)/);
    expect(step).toMatch(/border-radius:\s*var\(--radius-md\)/);
    expect(step).toMatch(/background-color:\s*var\(--color-bg-subtle\)/);
    expect(step).toMatch(/color:\s*var\(--color-text-secondary\)/);
    expect(step).toMatch(/font-family:\s*inherit/);
    expect(step).toMatch(/font-size:\s*var\(--type-small\)/);
    expect(step).toMatch(/font-weight:\s*600/);
    expect(step).toMatch(/line-height:\s*var\(--type-body-small-line-height\)/);
    // The old 18 px title-section glyph on the border.strong rim is gone.
    expect(css).not.toContain("--type-title-section");
    expect(css).not.toContain("--color-border-strong");

    const active = rule(css, ".sb-ftp-stepper__step:active:not([disabled])");
    expect(active).toMatch(/background-color:\s*var\(--color-accent-brand\)/);
    expect(active).toMatch(/color:\s*var\(--color-accent-on-brand\)/);
    expect(rule(css, ".sb-ftp-stepper__step[disabled]")).toMatch(
      /color:\s*var\(--color-text-disabled\)/
    );
  });

  it(`${PATH} keeps the 86 px display slot and the 44 px field beside the cells`, () => {
    const slot = rule(css, ".sb-ftp-stepper__value-slot");
    expect(slot).toMatch(/inline-size:\s*86px/);
    expect(slot).toMatch(/min-block-size:\s*44px/);
    expect(rule(css, ".sb-ftp-stepper__value")).toMatch(/font-size:\s*var\(--type-metric-medium\)/);
    const input = rule(css, ".sb-ftp-stepper__input");
    expect(input).toMatch(/inline-size:\s*100%/);
    expect(input).toMatch(/min-block-size:\s*44px/);
  });

  it(`${PATH} grows the editable field across the card between the button pairs`, () => {
    expect(rule(css, ".sb-ftp-stepper[editable] .sb-ftp-stepper__value-slot")).toMatch(
      /flex:\s*1 1 96px/
    );
    expect(css).toContain(".sb-ftp-stepper [hidden]");
    expect(rule(css, ".sb-ftp-stepper [hidden]")).toMatch(/display:\s*none/);
  });
});
