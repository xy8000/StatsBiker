// Stylesheet contract for the 13 History screen (UI-25): no colour literal,
// every var() resolves in the code token set, no width media query in a screen
// stylesheet (NFR-63: the breakpoints live only in theme/base.css), no
// physical width property, no font-size literal — plus the drawn geometry the
// card pins (the 72 px row rhythm, the sync dot colours, the destructive
// sheet row).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/History.css";

describe("history screen stylesheet (UI-25)", () => {
  it(`${PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${PATH} has no width media query and no physical width property`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${PATH} has no font-size literal`, () => {
    const css = stripComments(readCss(PATH));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it(`${PATH} honours [hidden] explicitly for its own display rules`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(".sb-screen-history [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} keeps the 72 px row master and the 72 px tile rhythm`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain("min-block-size: 72px");
    expect(css).toContain("border-radius: var(--radius-md)");
    expect(css).toContain("background-color: var(--color-bg-surface)");
    // The row grid: text lines left, the sync mark and the chevron right.
    expect(css).toContain('"duration sync chevron"');
    // The 1 px divider in the gap between rows.
    expect(css).toContain("block-size: 1px");
    expect(css).toContain("background-color: var(--color-border-subtle)");
  });

  it(`${PATH} keeps the filter controls at the phone density height, not the frame's 40 px`, () => {
    const css = stripComments(readCss(PATH));
    const chip = /\.sb-screen-history__chip\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(chip).toContain("min-block-size: var(--density-control-height)");
    expect(css).toContain("max-inline-size: 176px");
    expect(css).toContain("min-inline-size: 140px");
  });

  it(`${PATH} draws the sync dot per ride state beside the word`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain('.sb-screen-history__row[data-sync="synced"] .sb-screen-history__sync-dot');
    expect(css).toContain("var(--color-status-success)");
    expect(css).toContain("var(--color-status-warning)");
    expect(css).toContain("inline-size: 8px");
    expect(css).toContain("block-size: 8px");
  });

  it(`${PATH} keeps the destructive sheet row and the 44 px control floor`, () => {
    const css = stripComments(readCss(PATH));
    const sheetRow = /\.sb-screen-history__sheet-row\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(sheetRow).toContain("min-block-size: 48px");
    expect(sheetRow).toContain("color: var(--color-status-danger)");
    expect(sheetRow).not.toContain("var(--color-accent-brand)");
    expect(css).toContain("background-color: var(--color-overlay-scrim)");
    // Clear filters and the sheet's close control reach the NFR-63 floor.
    expect(css).toMatch(/\.sb-screen-history__clear\s*\{[^}]*min-block-size: var\(--density-target-min\)/);
    expect(css).toMatch(
      /\.sb-screen-history__sheet-close\s*\{[^}]*block-size: var\(--density-target-min\)/
    );
  });

  it(`${PATH} binds the row highlight to the hover/focus pseudo-classes, not to a row at rest`, () => {
    const css = stripComments(readCss(PATH));
    // The compact row takes the hover fill only while hovered or focused
    // (style-guide §19: hover on rows is color.bg.subtle).
    expect(css).toMatch(
      /\.sb-screen-history__row:hover,\s*\.sb-screen-history__row:focus-visible\s*\{[^}]*background-color: var\(--color-bg-subtle\)/
    );
    // The wide row likewise: the pointer hover and the keyboard focus are the
    // only row fill; the L12 selected outline stays for the row ↑ / ↓ picked.
    expect(css).toMatch(
      /\.sb-screen-history__wide-row:hover td,\s*\.sb-screen-history__wide-row:focus-visible td\s*\{[^}]*background-color: var\(--color-bg-subtle\)/
    );
    // No row rule highlights a position (`:first-child` / `:first-of-type`) or
    // a row attribute at rest with a fill.
    expect(css).not.toMatch(/:first-(?:child|of-type)[^{]*\{[^}]*background-color/);
    expect(css).not.toMatch(/:nth-child\(1\)[^{]*\{[^}]*background-color/);
  });

  it(`${PATH} draws the wide L12 History table (UI-26)`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain('.sb-screen-history[data-layout="wide"]');
    expect(css).not.toContain(".sb-screen-history__wide-placeholder");
    // One 1152 column with the L12 table geometry.
    expect(css).toContain("max-inline-size: 1152px");
    expect(css).toContain(".sb-screen-history__wide-table");
    expect(css).toContain("table-layout: fixed");
    // The 40 px header band is the shared `.sb-table-band` (ISSUE-260, #347).
    const shared = stripComments(readCss("src/lib/tableBand.css"));
    expect(shared).toMatch(/\.sb-table-band th\s*\{[^}]*block-size: 40px/);
    expect(readCss("src/screens/History.ts")).toContain('head.className = "sb-table-band"');
    expect(css).toMatch(/\.sb-screen-history__wide-table thead th\s*\{[^}]*padding-inline: var\(--space-4\)/);
    expect(css).toMatch(/\.sb-screen-history__wide-cell\s*\{[^}]*block-size: 56px/);
    // The selected row's square 1 px brand outline.
    expect(css).toContain('.sb-screen-history__wide-row[data-selected="true"]');
    expect(css).toContain("var(--color-accent-brand)");
    // The sort chip and the analysis-density controls reach the 44 px floor.
    expect(css).toMatch(/\.sb-screen-history__sort-chip\s*\{[^}]*min-block-size: var\(--density-control-height\)/);
    expect(css).toMatch(
      /\[data-layout="wide"\] \.sb-screen-history__sort-chip\s*\{[^}]*min-block-size: var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\[data-layout="wide"\] \.sb-screen-history__filters > \.sb-screen-history__range\s*\{[^}]*min-block-size: var\(--density-target-min\)/
    );
    // The merged marker and the wide sync dot.
    expect(css).toContain(".sb-screen-history__merged");
    expect(css).toContain("inline-size: 6px");
    expect(css).toContain('.sb-screen-history__wide-row[data-sync="synced"] .sb-screen-history__wide-sync-dot');
  });

  it(`${PATH} pads the wide table cells on both sides and aligns header and row edges (ISSUE-259)`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toMatch(
      /\.sb-screen-history__wide-table thead th\s*\{[^}]*padding-inline:\s*var\(--space-4\);/
    );
    expect(css).toMatch(/\.sb-screen-history__wide-cell\s*\{[^}]*padding-inline:\s*var\(--space-4\);/);
    // The chevron keeps the 16 px outer inset, no glyph-squeezing start inset.
    expect(css).toMatch(
      /\.sb-screen-history__wide-chevron\s*\{[^}]*padding-inline:\s*0 var\(--space-4\);/
    );
    expect(css).not.toContain("padding-inline-end: 8px");
  });

  it(`${PATH} gives the wide table header band the accent fill and the on-brand caption (ISSUE-260, #347)`, () => {
    const css = stripComments(readCss(PATH));
    // The band is the shared `.sb-table-band` layer (ui/src/lib/tableBand.css),
    // mounted by History.ts on the wide table's `thead`; this sheet keeps only
    // the layout (no second copy of the band rule).
    const shared = stripComments(readCss("src/lib/tableBand.css"));
    const band = /\.sb-table-band\s*\{([^}]*)\}/.exec(shared)?.[1] ?? "";
    expect(band).toContain("background-color: var(--color-accent-brand)");
    expect(band).toContain("color: var(--color-accent-on-brand)");
    expect(band).toContain("block-size: 40px");
    expect(band).not.toContain("var(--color-bg-subtle)");
    expect(colourLiterals(shared)).toEqual([]);
    expect(unresolvedVars(shared)).toEqual([]);
    const historyTs = readCss("src/screens/History.ts");
    expect(historyTs).toContain('import "../lib/tableBand.css"');
    expect(historyTs).toContain('head.className = "sb-table-band"');
    const header = /\.sb-screen-history__wide-table thead th\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(header).not.toContain("background-color");
    expect(header).not.toContain("color-accent-brand");
    // The hover fill stays neutral so the band and a hovered row differ.
    expect(css).toMatch(
      /\.sb-screen-history__wide-row:hover td,\s*\.sb-screen-history__wide-row:focus-visible td\s*\{[^}]*background-color:\s*var\(--color-bg-subtle\)/
    );
  });
});
