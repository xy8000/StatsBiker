// Stylesheet contract for the wide L08 Devices screen (UI-34): no colour
// literal, every var(--…) resolves in the code token set, no width media
// query (NFR-63: the breakpoints live only in theme/base.css), no physical
// width property, no font-size literal, no local custom property — plus the
// measured `L08 Devices` column plan (capped fill 260/300/auto/220/72), the
// DSN-01 two-column composition (table | 320 px panel) and the 44 px target
// floor on every wide control.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/Devices.css";

function css(): string {
  return stripComments(readCss(PATH));
}

describe("Devices screen stylesheet (UI-34)", () => {
  it("carries no colour literal and every var() resolves", () => {
    const source = css();
    expect(colourLiterals(source)).toEqual([]);
    expect(unresolvedVars(source)).toEqual([]);
  });

  it("has no width media query, no physical width property and no font-size literal", () => {
    const source = css();
    expect(source).not.toMatch(/@media/);
    expect(source).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
    for (const match of source.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it("defines no local custom properties and honours [hidden] explicitly", () => {
    const source = css();
    expect(source).not.toMatch(/(?:^|[;{\s])--[a-z0-9-]+\s*:/);
    expect(source).toContain(".sb-screen-devices [hidden]");
    expect(source).toMatch(/display\s*:\s*none/);
  });

  it("keeps the wide 1152 content column and no compact placeholder header", () => {
    const source = css();
    // ISSUE-234: the compact placeholder header and its branch are gone —
    // the screen is wide-only (the shell mounts Pair below 1200 px).
    expect(source).not.toMatch(/\.sb-screen-devices__header\s*\{/);
    expect(source).toMatch(
      /\.sb-screen-devices__body\s*\{[^}]*padding-inline:\s*var\(--grid-margin\)/
    );
    expect(source).toContain('.sb-screen-devices[data-layout="wide"] {');
    expect(source).toContain("min-block-size: 0");
    expect(source).toContain("max-inline-size: 1152px");
  });

  it("carries the measured capped-fill column plan (216 / 252 / 152 / auto / 220 / 72)", () => {
    const source = css();
    expect(source).toMatch(
      /\.sb-screen-devices__cell\[data-column="category"\]\s*\{[^}]*flex:\s*1 1 0;[^}]*max-inline-size:\s*216px;/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__cell\[data-column="device"\]\s*\{[^}]*flex:\s*1 1 0;[^}]*max-inline-size:\s*252px;/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__cell\[data-column="live"\]\s*\{[^}]*flex:\s*0 0 152px;/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__cell\[data-column="connection"\]\s*\{[^}]*flex:\s*1 1 0;/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__cell\[data-column="signal"\]\s*\{[^}]*flex:\s*0 0 220px;/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__header-cell\[data-column="priority"\],\s*\.sb-screen-devices__cell\[data-column="priority"\]\s*\{[^}]*flex:\s*0 0 84px;/
    );
    // The header cells share the same rule so every column edge lines up.
    expect(source).toMatch(
      /\.sb-screen-devices__header-cell\[data-column="category"\],\s*\.sb-screen-devices__cell\[data-column="category"\]\s*\{/
    );
    // The drawn 40 px header band is the shared `.sb-table-band` (ISSUE-260,
    // finding #347); the screen keeps the 56 px row rhythm (L12).
    expect(source).toMatch(/\.sb-screen-devices__row\s*\{[^}]*min-block-size:\s*56px;/);
  });

  it("pads the table cells on both sides so no text touches the table edge (ISSUE-259)", () => {
    const source = css();
    expect(source).toMatch(
      /\.sb-screen-devices__header-cell\s*\{[^}]*padding-inline:\s*var\(--space-1\);/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__cell\s*\{[^}]*padding-inline:\s*var\(--space-1\);/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__header-cell:first-child,\s*\.sb-screen-devices__cell:first-child\s*\{[^}]*padding-inline-start:\s*var\(--space-4\);/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__header-cell:last-child,\s*\.sb-screen-devices__cell:last-child\s*\{[^}]*padding-inline-end:\s*var\(--space-4\);/
    );
    // The last column keeps the outer inset (no `padding-inline-end: 0`).
    expect(source).not.toContain("padding-inline-end: 0");
  });

  it("gives the header band the accent fill and the on-brand caption (ISSUE-260, #347)", () => {
    const source = css();
    // The band is the shared `.sb-table-band` layer (ui/src/lib/tableBand.css),
    // mounted by Devices.ts on the flex header row; the screen sheet keeps only
    // the layout (no second copy of the band rule).
    const shared = stripComments(readCss("src/lib/tableBand.css"));
    const band = /\.sb-table-band\s*\{([^}]*)\}/.exec(shared)?.[1] ?? "";
    expect(band).toContain("background-color: var(--color-accent-brand)");
    expect(band).toContain("color: var(--color-accent-on-brand)");
    expect(band).toContain("block-size: 40px");
    expect(band).not.toContain("var(--color-bg-subtle)");
    expect(colourLiterals(shared)).toEqual([]);
    expect(unresolvedVars(shared)).toEqual([]);
    const devicesTs = readCss("src/screens/Devices.ts");
    expect(devicesTs).toContain('import "../lib/tableBand.css"');
    expect(devicesTs).toContain("sb-screen-devices__header-row sb-table-band");
    const header = /\.sb-screen-devices__header-row\s*\{[^}]*\}/.exec(source)?.[0] ?? "";
    expect(header).not.toContain("background-color");
    expect(header).not.toContain("color-accent-brand");
    // The hover fill stays neutral so the band and a hovered row differ.
    expect(source).toMatch(
      /\.sb-screen-devices__row:hover,\s*\.sb-screen-devices__row:focus-visible\s*\{[^}]*background-color:\s*var\(--color-bg-subtle\)/
    );
  });

  it("draws the value-type strip and the live markers from the token layer (ISSUE-238)", () => {
    const source = css();
    expect(source).toMatch(
      /\.sb-screen-devices__value-grid\s*\{[^}]*grid-template-columns:\s*repeat\(5,\s*minmax\(0,\s*1fr\)\);[^}]*gap:\s*var\(--space-4\);/s
    );
    expect(source).toMatch(
      /\.sb-screen-devices__value-cell\s*\{[^}]*min-block-size:\s*128px;[^}]*padding:\s*var\(--space-4\);[^}]*background-color:\s*var\(--color-bg-surface\);[^}]*border:\s*1px solid var\(--color-border-surface\);[^}]*border-radius:\s*var\(--radius-md\);/s
    );
    expect(source).toMatch(
      /\.sb-screen-devices__value-number\s*\{[^}]*font-size:\s*var\(--type-metric-medium\);[^}]*font-weight:\s*600;/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__value-label\s*\{[^}]*text-transform:\s*uppercase;/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__stale-dot\s*\{[^}]*inline-size:\s*6px;[^}]*background-color:\s*var\(--color-status-warning\);/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__stale\s*\{[^}]*color:\s*var\(--color-status-warning\);/
    );
    // No green for nothing: the live and value surfaces never reference the
    // success tone (only the signal bars do).
    const liveRules = source
      .split(/(?=\.sb-screen-devices__)/)
      .filter((rule) => /__live|__value|__stale/.test(rule) && rule.includes("success"));
    expect(liveRules).toEqual([]);
  });

  it("draws the DSN-01 detail panel beside the table and the tone / signal tokens", () => {
    const source = css();
    expect(source).toMatch(
      /\.sb-screen-devices__layout\[data-detail="true"\]\s*\{[^}]*grid-template-columns:\s*minmax\(0, 1fr\) 320px;/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__panel\s*\{[^}]*border-inline-start:\s*1px solid var\(--color-border-subtle\)/
    );
    expect(source).toContain(
      '.sb-screen-devices__connection-cell[data-tone="success"] .sb-screen-devices__connection-dot'
    );
    expect(source).toContain(
      '.sb-screen-devices__connection-cell[data-tone="warning"] .sb-screen-devices__connection-dot'
    );
    expect(source).toContain(
      '.sb-screen-devices__connection-cell[data-tone="danger"] .sb-screen-devices__connection-dot'
    );
    expect(source).toMatch(
      /\.sb-screen-devices__signal-bar\[data-lit="true"\]\s*\{[^}]*background-color:\s*var\(--color-status-success\)/
    );
    expect(source).toMatch(
      /\.sb-screen-devices__characteristic\[data-verdict="missing"\]\s+\.sb-screen-devices__characteristic-verdict\s*\{[^}]*color:\s*var\(--color-status-danger\)/
    );
  });

  it("keeps the no-highlight-at-rest rule and the sheet / panel action floor", () => {
    const source = css();
    expect(source).toMatch(
      /\.sb-screen-devices__row:hover,\s*\.sb-screen-devices__row:focus-visible\s*\{[^}]*background-color:\s*var\(--color-bg-subtle\)/
    );
    expect(source).toContain('.sb-screen-devices__row[data-selected="true"] .sb-screen-devices__cell');
    expect(source).toContain("var(--color-accent-brand)");
    // ISSUE-249: `Add device` moved to the LaptopShell footer — no top-row
    // toolbar or primary button remains in the screen stylesheet.
    expect(source).not.toContain(".sb-screen-devices__toolbar");
    expect(source).not.toContain(".sb-screen-devices__add");
    expect(source).toMatch(
      /\.sb-screen-devices__role-option\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(source).toContain(".sb-screen-devices__role-sheet {");
    expect(source).toContain("max-inline-size: 406px");
    expect(source).toContain(".sb-screen-devices__role-option[data-selected=\"true\"]");
  });
});
