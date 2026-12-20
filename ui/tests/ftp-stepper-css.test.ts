// Stylesheet contract for the shared four-button FTP stepper
// (`ui/src/lib/ftpStepper.css`; the wide pre-ride check and the Settings FTP
// dialog mount the one component — operator report 2026-12-20): no colour
// literal, every var() resolves in the token set, no width media query, no
// font-size literal, the full-width controls row with a clean wrap, the
// NFR-63 target floor on the step buttons and the full-card-width editable
// field.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/lib/ftpStepper.css";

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

  it(`${PATH} spans the card width and wraps the controls cleanly`, () => {
    expect(css).toMatch(/\.sb-ftp-stepper\s*\{[^}]*inline-size:\s*100%/);
    expect(css).toMatch(
      /\.sb-ftp-stepper__controls\s*\{[^}]*display:\s*flex[^}]*flex-wrap:\s*wrap[^}]*justify-content:\s*space-between/
    );
    expect(css).toMatch(/\.sb-ftp-stepper__controls\s*\{[^}]*inline-size:\s*100%/);
    expect(css).toContain(".sb-ftp-stepper__group-plus");
  });

  it(`${PATH} keeps the step buttons at the NFR-63 target floor`, () => {
    expect(css).toMatch(
      /\.sb-ftp-stepper__step\s*\{[^}]*inline-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-ftp-stepper__step\s*\{[^}]*block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-ftp-stepper__input\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toContain(".sb-ftp-stepper__step[disabled]");
  });

  it(`${PATH} grows the editable field across the card between the button pairs`, () => {
    expect(css).toMatch(
      /\.sb-ftp-stepper\[editable\] \.sb-ftp-stepper__value-slot\s*\{[^}]*flex:\s*1 1 96px/
    );
    expect(css).toMatch(/\.sb-ftp-stepper__input\s*\{[^}]*inline-size:\s*100%/);
    expect(css).toContain(".sb-ftp-stepper [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });
});
