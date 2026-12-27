// Stylesheet contract for the Settings screen (UI-30, UI-31, v0.1.6 read-only
// cards + dialogs): no colour literal, every var() resolves in the token set,
// no width media query and no physical width property, no font-size literal —
// plus the geometry the card pins: one card template with one min-height token
// and one padding, the wide two-column grid with `align-items: stretch` and
// `grid-auto-rows: auto` (each row at its own content height, the cards of a
// row sharing one height), the Power zones | Heart-rate zones row of two
// equal-height cards with vertical band lists, the dialog controls at the
// 44 px floor, the destructive status.danger emphasis, the power-zone palette
// on the power rows (z1..z7 + zone.ss for the Sweet Spot band) and the neutral
// HR palette of the HrZoneRow component.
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

  it(`${PATH} stretches the cards of one row to one height, keeps rows at their own height and caps the wide column at 1152`, () => {
    expect(css).toMatch(
      /\.sb-screen-settings__sections\s*\{[^}]*display:\s*grid[^}]*align-items:\s*stretch/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*grid-template-columns:\s*repeat\(2,\s*minmax\(0,\s*1fr\)\)/
    );
    // Each row keeps its own content height (operator report 2026-12-20: no
    // free space in the other rows from the taller zones row).
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*grid-auto-rows:\s*auto/
    );
    expect(css).not.toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*grid-auto-rows:\s*1fr/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__sections\s*\{[^}]*align-items:\s*stretch/
    );
    // The zones row is two half-width cards now, no longer one full-width card.
    expect(css).not.toMatch(/\.sb-screen-settings__zones\s*\{[^}]*grid-column:\s*1 \/ -1/);
    // The athlete-name card is the wide identity row above the FTP | Max-HR
    // pair and the zones row (operator request 2026-12-20); compact stays one
    // column.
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
      /\.sb-screen-settings__input\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row,\s*\.sb-screen-settings__export-option\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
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
    // UI-35: the Connection log export dialog option rows share the card's
    // option-row box at the 44 px floor; the written state has its own file
    // name and full-path styles (the path wraps anywhere, never clipped).
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row,\s*\.sb-screen-settings__export-option\s*\{[^}]*border:\s*1px solid var\(--color-border-surface\)/
    );
    expect(css).toContain(".sb-screen-settings__export-options");
    expect(css).toContain(".sb-screen-settings__export-option-label");
    expect(css).toContain(".sb-screen-settings__export-option-caption");
    expect(css).toMatch(
      /\.sb-screen-settings__export-result\s*\{[^}]*display:\s*flex/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__export-place\s*\{[^}]*overflow-wrap:\s*anywhere/
    );
    // The sentence-value cards balance their line wrap (the date in
    // `last ride 2026-12-16` is never broken after a hyphen on the laptop; the
    // Sync card's per-destination lines wrap at their separators).
    expect(css).toMatch(
      /\.sb-screen-settings__devices \.sb-settings-card__value,\s*\.sb-screen-settings__connection-log \.sb-settings-card__value,\s*\.sb-screen-settings__sync \.sb-settings-card__value,\s*\.sb-screen-settings__cluster \.sb-settings-card__value\s*\{[^}]*text-wrap:\s*balance/
    );
  });

  it(`${PATH} stacks the Sync card's per-destination lines in the body step (issue 456)`, () => {
    // One line per destination (Intervals.icu, Strava, Garmin Connect): the
    // value row becomes a column in the body step, so three provider lines fit
    // the one card without outgrowing the single-metric cards.
    expect(css).toMatch(/\.sb-settings-card__value--lines\s*\{[^}]*flex-direction:\s*column/);
    expect(css).toMatch(/\.sb-settings-card__value--lines\s*\{[^}]*font-size:\s*var\(--type-body\)/);
    expect(css).toMatch(/\.sb-settings-card__value--lines\s*\{[^}]*font-weight:\s*400/);
    expect(css).toMatch(/\.sb-settings-card__line\s*\{[^}]*display:\s*block/);
    // The muted state keeps its colour step over the same lines.
    expect(css).toMatch(
      /\.sb-settings-card\[muted\] \.sb-settings-card__value\s*\{[^}]*color:\s*var\(--color-text-secondary\)/
    );
  });

  it(`${PATH} lays both zone lists out vertically, power zones with their palette and HR neutral`, () => {
    expect(css).toMatch(/\.sb-screen-settings__power-list\s*\{[^}]*display:\s*grid/);
    expect(css).toMatch(/\.sb-screen-settings__power-row\s*\{[^}]*grid-template-columns:\s*subgrid/);
    expect(css).toMatch(/\.sb-screen-settings__zone-list\s*\{[^}]*flex-direction:\s*column/);
    // The old five-column wide band grid is gone.
    expect(css).not.toContain(".sb-screen-settings__bands");
    expect(css).not.toContain(".sb-screen-settings__band-tag");
    // The power rows carry the seven zone tokens and the dashed Sweet Spot
    // band line in zone.ss (style guide §13).
    for (const zone of ["z1", "z2", "z3", "z4", "z5", "z6", "z7"]) {
      expect(css).toContain(`background-color: var(--zone-${zone})`);
    }
    expect(css).toContain("color: var(--zone-ss)");
    expect(css).toContain("border: 1px dashed var(--zone-ss)");
    // The HR list uses the neutral HrZoneRow component (Q35 = b): its own
    // stylesheet never names a zone token.
    expect(readCss("src/components/HrZoneRow.css")).not.toContain("--zone-");
  });

  it(`${PATH} keeps both zone lists at a fixed 44 px row pitch — no row grows with the card`, () => {
    // Operator report 2026-12-20: Power zones (7 rows) and Heart-rate zones
    // (5 rows) are an equal-height card pair, but the rows keep the same 44 px
    // pitch — the spare card height stays below the shorter list.
    expect(css).not.toMatch(/\.sb-screen-settings__power-list\s*\{[^}]*grid-auto-rows:\s*minmax/);
    expect(css).toMatch(/\.sb-screen-settings__power-list\s*\{[^}]*grid-auto-rows:\s*44px/);
    expect(css).toMatch(/\.sb-screen-settings__power-list\s*\{[^}]*flex:\s*0 0 auto/);
    expect(css).toMatch(/\.sb-screen-settings__zone-list\s*\{[^}]*flex:\s*0 0 auto/);
    expect(css).toMatch(/\.sb-screen-settings__zone-item\s*\{[^}]*flex:\s*0 0 auto/);
    expect(css).toMatch(/\.sb-screen-settings__zone-item\s*\{[^}]*min-block-size:\s*44px/);
    expect(css).not.toMatch(/\.sb-screen-settings__zone-item\s*\{[^}]*flex:\s*1 1 0/);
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

  it(`${PATH} draws the UI-42 Backup & restore card: one full-width wide row, three actions at the floor`, () => {
    // The wide card spans the whole raster under the Sync | Privacy & data
    // pair — one Backup & restore entry, never a second column.
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__backup\s*\{[^}]*grid-column:\s*1 \/ -1/
    );
    // The three actions wrap inside the card body slot.
    expect(css).toMatch(
      /\.sb-screen-settings__backup-actions\s*\{[^}]*display:\s*flex[^}]*flex-wrap:\s*wrap/
    );
    // They reach the NFR-63 floor at analysis density too.
    expect(css).toMatch(
      /\.sb-screen-settings__backup-actions > \.sb-screen-settings__backup-action\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    // The `Restore starter workouts` counts line and its one-line error.
    expect(css).toMatch(/\.sb-screen-settings__starter-status\s*\{[^}]*color:\s*var\(--color-text-primary\)/);
    expect(css).toMatch(/\.sb-screen-settings__starter-error\s*\{/);
  });
});
