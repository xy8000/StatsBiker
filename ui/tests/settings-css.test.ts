// Stylesheet contract for the Settings screen (UI-30, UI-31, v0.1.6 read-only
// cards + dialogs, issue 497 sections): no colour literal, every var() resolves
// in the token set, no width media query and no physical width property, no
// font-size literal — plus the geometry the screen pins: five labelled sections
// (`space.6` apart, label -> content `space.2`), the ATHLETE card grid (one
// column compact, two columns wide with `align-items: stretch` and
// `grid-auto-rows: auto`, Athlete name across the full raster), the pref-row
// groups with their last-row divider rule, the card title as an h3 15/600, the
// dialog controls at the 44 px floor, the destructive status.danger emphasis,
// the power-zone palette on the power rows (z1..z7 + zone.ss for the Sweet Spot
// band) and the neutral HR palette of the HrZoneRow component.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/Settings.css";

describe("settings screen stylesheet (UI-30, UI-31, v0.1.6, issue 497)", () => {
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

  it(`${PATH} sets the card title as an h3 in the body step 15/600 (issue 497)`, () => {
    expect(css).toMatch(/\.sb-settings-card__label\s*\{[^}]*font-size:\s*var\(--type-body\)/);
    expect(css).toMatch(/\.sb-settings-card__label\s*\{[^}]*font-weight:\s*600/);
    expect(css).toMatch(/\.sb-settings-card__label\s*\{[^}]*line-height:\s*1\.4667/);
    expect(css).toMatch(
      /\.sb-settings-card__label\s*\{[^}]*color:\s*var\(--color-text-primary\)/
    );
    // The old sync-card line props are gone with the Sync card.
    expect(css).not.toContain("sb-settings-card__value--lines");
    expect(css).not.toContain("sb-settings-card__line");
    expect(css).not.toContain("text-wrap: balance");
  });

  it(`${PATH} lays the hub out in five sections, one SectionLabel over its items`, () => {
    expect(css).toMatch(
      /\.sb-screen-settings__sections\s*\{[^}]*display:\s*flex[^}]*flex-direction:\s*column[^}]*gap:\s*var\(--space-6\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__section\s*\{[^}]*display:\s*flex[^}]*flex-direction:\s*column[^}]*gap:\s*var\(--space-2\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__cards\s*\{[^}]*display:\s*grid[^}]*grid-template-columns:\s*minmax\(0,\s*1fr\)[^}]*align-items:\s*stretch[^}]*gap:\s*var\(--space-4\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__rows\s*\{[^}]*display:\s*flex[^}]*flex-direction:\s*column/
    );
    // The last visible row of a group drops its divider (`data-last`).
    expect(css).toMatch(
      /\.sb-screen-settings__rows > \[data-last\] \.sb-pref-row-phone__rule,[^{]*\{[^}]*display:\s*none/
    );
    expect(css).toContain(".sb-pref-row-wide__rule");
    expect(css).toMatch(/\.sb-screen-settings__note\s*\{[^}]*font-size:\s*var\(--type-small\)/);
    expect(css).toMatch(
      /\.sb-screen-settings__note\s*\{[^}]*color:\s*var\(--color-text-secondary\)/
    );
  });

  it(`${PATH} stretches the ATHLETE cards of one row to one height, keeps rows at their own height and caps the wide column at 1152`, () => {
    const wideAthlete = new RegExp(
      '\\.sb-screen-settings\\[data-layout="wide"\\] \\.sb-screen-settings__section\\[data-section="athlete"\\] \\.sb-screen-settings__cards\\s*\\{[^}]*grid-template-columns:\\s*repeat\\(2,\\s*minmax\\(0,\\s*1fr\\)\\)'
    );
    expect(css).toMatch(wideAthlete);
    // Each row keeps its own content height (operator report 2026-12-20: no
    // free space in the other rows from the taller zones row).
    const wideAthleteRule = css.slice(css.search(wideAthlete));
    const block = wideAthleteRule.slice(0, wideAthleteRule.indexOf("}"));
    expect(block).toContain("grid-auto-rows: auto");
    expect(block).not.toContain("grid-auto-rows: 1fr");
    expect(block).toContain("align-items: stretch");
    // The zones row is two half-width cards now, no longer one full-width card.
    expect(css).not.toMatch(/\.sb-screen-settings__zones\s*\{[^}]*grid-column:\s*1 \/ -1/);
    // The athlete-name card is the wide identity row above the FTP | Max-HR
    // pair and the zones row (operator request 2026-12-20); compact stays one
    // column.
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__athlete-name\s*\{[^}]*grid-column:\s*1 \/ -1/
    );
    // #411: the pairing is set once here, never left to grid auto-flow —
    // Athlete name (row 1, full raster), FTP | Max heart rate (row 2),
    // Power zones | Heart-rate zones (row 3).
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__ftp\s*\{[^}]*grid-column:\s*1;\s*grid-row:\s*2/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__max-hr\s*\{[^}]*grid-column:\s*2;\s*grid-row:\s*2/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__power-zones\s*\{[^}]*grid-column:\s*1;\s*grid-row:\s*3/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__zones\s*\{[^}]*grid-column:\s*2;\s*grid-row:\s*3/
    );
    expect(css).toMatch(
      /\.sb-screen-settings\[data-layout="wide"\] \.sb-screen-settings__body\s*\{[^}]*max-inline-size:\s*1152px/
    );
    // The flat-grid full-raster rules for Backup/Cluster/Diagnostics/Setup are
    // gone with the flat grid.
    for (const region of ["backup", "cluster", "diagnostics", "setup"]) {
      expect(css).not.toMatch(
        new RegExp(
          `\\.sb-screen-settings\\[data-layout="wide"\\] \\.sb-screen-settings__${region}\\s*\\{[^}]*grid-column`
        )
      );
    }
  });

  it(`${PATH} keeps the card action and every dialog control at the NFR-63 floor`, () => {
    expect(css).toMatch(
      /\.sb-settings-card__action > sb-button-secondary\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__input\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toContain('.sb-screen-settings__policy-row[data-selected="true"]');
    expect(css).toContain("border-color: var(--color-accent-brand)");
    // F4 (#545): the destructive row spans the field column and carries the
    // danger label only while enabled, so the disabled state resolves from
    // --action-disabled-label through the shared button variant.
    expect(css).toMatch(
      /\.sb-screen-settings__retention-actions > \.sb-screen-settings__delete-old\s*\{[^}]*inline-size:\s*100%/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__retention-actions > \.sb-screen-settings__delete-old:not\(\[disabled\]\)\s*\{[^}]*color:\s*var\(--color-status-danger\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__dialog-form sb-button-primary,\s*\.sb-screen-settings__dialog-form sb-button-secondary\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toContain(".sb-screen-settings__delete-error");
    // #411: the Connection log export dialog (and its option-row box, file
    // name and full-path styles) left Settings for Diagnostics; the policy row
    // keeps the 44 px floor and the border.subtle outline.
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row\s*\{[^}]*border:\s*1px solid var\(--color-border-subtle\)/
    );
    expect(css).not.toContain("__export-option");
    expect(css).not.toContain("__export-result");
    expect(css).not.toContain("__connection-log");
    // F4 (#545): the policy row lays a 16 px radio column beside the
    // label-over-caption text column; the selected row paints the brand ring
    // and the 8 px brand dot.
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row\s*\{[^}]*flex-direction:\s*row[^}]*justify-content:\s*flex-start/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__policy-radio\s*\{[^}]*border:\s*1px solid var\(--color-border-strong\)/
    );
    expect(css).toContain(".sb-screen-settings__policy-text");
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row\[data-selected="true"\] \.sb-screen-settings__policy-radio\s*\{[^}]*border:\s*1\.5px solid var\(--color-accent-brand\)/
    );
    expect(css).toMatch(
      /\.sb-screen-settings__policy-row\[data-selected="true"\] \.sb-screen-settings__policy-radio::after\s*\{[^}]*background-color:\s*var\(--color-accent-brand\)/
    );
    expect(css).toContain(".sb-screen-settings__policy-label");
    expect(css).toContain(".sb-screen-settings__policy-caption");
  });

  it(`${PATH} lays both zone lists out vertically, power zones with their palette and HR on its own band ramp`, () => {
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
    // The HR list uses the HrZoneRow component (Q35 = b) on its own five-colour
    // heart-rate ramp h1 … h5 by data-zone-index (issue 548, style-guide §13
    // "Heart-rate zones"); never a power-zone token.
    const hrRowCss = readCss("src/components/HrZoneRow.css");
    for (const band of ["1", "2", "3", "4", "5"]) {
      expect(hrRowCss).toContain(`background-color: var(--zone-h${band})`);
    }
    expect(hrRowCss).not.toMatch(/--zone-z[1-7]/);
    expect(hrRowCss).not.toMatch(/--zone-ss/);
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

  it(`${PATH} draws the issue 677 Backup & restore dialog body column at the floor`, () => {
    // The two body actions stack in one column (the Retention delete slot).
    expect(css).toMatch(
      /\.sb-screen-settings__backup-actions\s*\{[^}]*display:\s*flex[^}]*flex-direction:\s*column/
    );
    expect(css).toMatch(/\.sb-screen-settings__backup-actions\s*\{[^}]*gap:\s*var\(--space-2\)/);
    // Full width and at the NFR-63 floor at analysis density too.
    expect(css).toMatch(
      /\.sb-screen-settings__backup-actions > \.sb-screen-settings__backup-action\s*\{[^}]*inline-size:\s*100%[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    // The `Restore starter workouts` counts line and its one-line error.
    expect(css).toMatch(/\.sb-screen-settings__starter-status\s*\{[^}]*color:\s*var\(--color-text-primary\)/);
    expect(css).toMatch(/\.sb-screen-settings__starter-error\s*\{/);
  });
});
