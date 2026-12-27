// Stylesheet contract for the setup screen (UI-47, UI-51, PLT-21, §8.11;
// DSN-08 `08 Setup` / `L06 Setup`): `src/screens/Setup.css` carries no colour
// literal, every var(--…) resolves in the code token set, no font-size
// literal, no width media query, no physical width/height declarations, and
// the screen honours [hidden] explicitly (its own display rules would
// otherwise override the user-agent default).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const SCREEN_PATH = "src/screens/Setup.css";
const SCREEN = "sb-screen-setup";

describe("setup screen stylesheet", () => {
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

  it(`${SCREEN_PATH} draws the state dots, the 44 px controls and the wide frame`, () => {
    const css = stripComments(readCss(SCREEN_PATH));
    // The permission state dots recolour the contract list tile's success dot
    // per state word (the word always stands beside it — style-guide §20
    // rule 3); granted keeps the component's green.
    expect(css).toContain(`.${SCREEN}__permission[data-state="denied"] .sb-list-tile__dot`);
    expect(css).toContain(`.${SCREEN}__permission[data-state="notAsked"] .sb-list-tile__dot`);
    expect(css).toContain("--color-status-danger");
    expect(css).toContain("--color-status-warning");

    for (const token of [
      "--density-target-min",
      "--color-focus-ring",
      "--color-border-strong",
      "--color-border-subtle",
      "--color-text-secondary",
      "--color-status-danger",
      "--radius-md"
    ]) {
      expect(css).toContain(token);
    }
    // Every hand-built control sits on the 44 px target floor.
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__permission-settings,\\s*\\n\\.${SCREEN}__permission-retry\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`
      )
    );
    // UI-51 / issue #431: the denied row is ONE box — the row wrapper itself
    // carries the tile's surface and radius, and the two actions sit inside it
    // (inset by the tile's own 16 px text padding, wrapping on a narrow width).
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__permission\\[data-state="denied"\\]\\s*\\{[^}]*background-color:\\s*var\\(--color-bg-surface\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__permission\\[data-state="denied"\\]\\s*\\{[^}]*border-radius:\\s*var\\(--radius-md\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__permission-actions\\s*\\{[^}]*flex-wrap:\\s*wrap`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__permission-actions\\s*\\{[^}]*gap:\\s*var\\(--space-2\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__permission-actions\\s*\\{[^}]*padding-inline:\\s*var\\(--space-4\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__permission-actions\\s*\\{[^}]*padding-block-end:\\s*var\\(--space-3\\)`)
    );
    // The wide L06 denied row is one flat row: the actions stand at the end of
    // the tile's own row, inside that row, with no tile fill.
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__permission\\[data-state="denied"\\]\\s*\\{[^}]*flex-direction:\\s*row`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__permission\\[data-state="denied"\\]\\s*\\{[^}]*background-color:\\s*transparent`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__permission\\[data-state="denied"\\] \\.${SCREEN}__permission-tile\\s*\\{[^}]*flex:\\s*1 1 0`
      )
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__permission-actions\\s*\\{[^}]*flex:\\s*0 0 auto`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__permission-settings:disabled`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__permission-settings:focus-visible`)
    );
    // Issues #432 / #433: the number blocks are the contract `Stepper` in its
    // editable mode — no screen-drawn max-HR field or Set button any more;
    // the stepper stretches the column and its value/cells come from
    // `Stepper.css` (color.bg.subtle, radius.md, no rim, 32/600 value).
    expect(css).not.toContain("__max-hr-input");
    expect(css).not.toContain("__max-hr-set");
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__stepper\\s*\\.sb-stepper__controls\\s*\\{[^}]*inline-size:\\s*100%`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__stepper\\s*\\.sb-stepper__value-slot\\s*\\{[^}]*flex:\\s*1 1 auto`)
    );
    // The wide L06 frame: the 1152 column, the flat 64 px rows, the rule above
    // YOUR NUMBERS and the two side-by-side steppers.
    expect(css).toContain(`.${SCREEN}[data-layout="wide"]`);
    expect(css).toContain("max-inline-size: 1152px");
    expect(css).toContain("min-block-size: 64px");
    expect(css).toContain("grid-template-columns: repeat(2, minmax(0, 1fr))");
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__numbers\\s*\\{[^}]*border-block-start`)
    );
  });
});
