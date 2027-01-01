// Stylesheet contract for the summary screen (UI-15): Summary.css picks up
// the shared rules (no colour literal, every var(--…) resolves in the code
// token set, no width media query, no fixed page width, font sizes from the
// type tokens only) and the class-level layout assertions of the card: the
// zone distribution bar's 2 px gap and 2 px floor per segment (style-guide
// §13 rule 4), the SS "of which" line drawn in zone.ss with its dashed key,
// the table header rule and the one full-width primary in the footer.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars, varRefs } from "./css-contract";

const SUMMARY_CSS = "src/screens/Summary.css";
const BAR_CSS = "src/ride/ZoneProgressBar.css";

function declarations(css: string, property: string): string[] {
  const pattern = new RegExp(`(?:^|[;{\\s])${property}\\s*:\\s*([^;{}]+)`, "gi");
  return [...css.matchAll(pattern)].map((match) => (match[1] ?? "").trim());
}

describe("summary screen stylesheet", () => {
  it(`${SUMMARY_CSS} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${SUMMARY_CSS} has no width media query and no fixed page width`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${SUMMARY_CSS} has no font-size literal`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it(`${SUMMARY_CSS} honours [hidden] explicitly and pins the footer on a short viewport`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).toContain(".sb-screen-summary [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
    // The viewport height minus the shell's safe-area bands (issue 430).
    expect(css).toContain("min-block-size: var(--sb-viewport-block)");
    expect(css).not.toContain("min-block-size: 100dvh");
    expect(css).toContain("flex-direction: column");
    expect(css).toContain("flex: 1 1 auto");
  });

  it(`${SUMMARY_CSS} drops the viewport height in the wide LaptopShell content column`, () => {
    // The content column is the scroll area inside the window-high shell
    // (operator report 2026-12-20), so the wide screen keeps its natural height.
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).toMatch(/\.sb-screen-summary\[data-layout="wide"\]\s*\{[^}]*min-block-size:\s*0/);
  });

  it(`${SUMMARY_CSS} lays the six statistics one under another (WKT-23)`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).toContain(".sb-screen-summary__stats {");
    expect(css).toContain(".sb-screen-summary__stat {");
    expect(css).toMatch(/\.sb-screen-summary__stat\s*\{[^}]*flex-direction:\s*column/);
    expect(css).toContain(".sb-screen-summary__stat-label {");
    expect(css).toContain(".sb-screen-summary__stat-value {");
    expect(css).toMatch(
      /\.sb-screen-summary__stat-value\s*\{[^}]*font-size:\s*var\(--type-title-screen\)/
    );
    expect(css).toMatch(/\.sb-screen-summary__stat-value\s*\{[^}]*font-weight:\s*600/);
  });

  it(`${SUMMARY_CSS} stacks the zone rows flush and wraps the legend key on the phone pitch`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).toMatch(/\.sb-screen-summary__zone-table\s*\{[^}]*flex-direction:\s*column/);
    expect(css).toMatch(/\.sb-screen-summary__legend\s*\{[^}]*flex-wrap:\s*wrap/);
    expect(css).toMatch(/\.sb-screen-summary__legend\s*\{[^}]*gap:\s*var\(--space-2\)/);
  });

  it(`${SUMMARY_CSS} draws the Sweet Spot line in zone.ss with the dashed key`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(varRefs(css)).toContain("--zone-ss");
    expect(css).toMatch(
      /\.sb-screen-summary__sweet-spot\s*\{[^}]*color:\s*var\(--zone-ss\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__sweet-spot-key\s*\{[^}]*border:\s*1px dashed var\(--zone-ss\)/
    );
  });

  it(`${SUMMARY_CSS} gives the interval table six right-aligned numeric columns`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).toContain(".sb-screen-summary__interval-table thead th");
    expect(css).toContain(
      '.sb-screen-summary__interval-table thead th[data-column]:not([data-column="block"])'
    );
    expect(css).toContain("border-block-end: 1px solid var(--color-border-subtle)");
    expect(css).toMatch(
      /\.sb-screen-summary__interval-table tbody td\s*\{[^}]*text-align:\s*end/
    );
  });

  it(`${SUMMARY_CSS} stretches the one primary Done to the content column`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).toContain(".sb-screen-summary__footer > sb-button-primary");
    expect(css).toContain("inline-size: 100%");
  });

  it(`${SUMMARY_CSS} draws the compact graph and power-curve cards 164 px high in the raised surface (UI-16, #551)`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    // Both chart cards carry the same raised-card anatomy (issue 551): the
    // overline sits in the section above, the card is `__graph-card` /
    // `__power-curve-card`.
    expect(css).toMatch(
      /\.sb-screen-summary__graph-card,\s*\.sb-screen-summary__power-curve-card\s*\{[^}]*background-color:\s*var\(--color-bg-raised\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__graph-card,\s*\.sb-screen-summary__power-curve-card\s*\{[^}]*border-radius:\s*var\(--radius-md\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__graph-card,\s*\.sb-screen-summary__power-curve-card\s*\{[^}]*padding:\s*var\(--space-2\)/
    );
    expect(css).toMatch(/\.sb-screen-summary__plot\s*\{[^}]*block-size:\s*164px/);
    expect(css).toMatch(/\.sb-screen-summary__plot\s*\{[^}]*inline-size:\s*100%/);
    expect(css).toMatch(/\.sb-screen-summary__power-plot\s*\{[^}]*block-size:\s*164px/);
    expect(css).toMatch(/\.sb-screen-summary__power-plot\s*\{[^}]*inline-size:\s*100%/);
    // The laptop plot is 260 px (half the wide ride graph's 520).
    expect(css).toMatch(
      /\.sb-screen-summary\[data-layout="wide"\]\s+\.sb-screen-summary__power-plot\s*\{[^}]*block-size:\s*260px/
    );
    // The power curve's ChartPanel (Wide) drops the contract 460 px floor.
    expect(css).toMatch(
      /\.sb-screen-summary__wide-power-curve\s+\.sb-chart-panel\[data-bp="wide"\]\s*\{[^}]*min-block-size:\s*0/
    );
  });

  it(`${SUMMARY_CSS} wraps the DeviceChip line and lays the ride-log section out as a grid row (issue #550)`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).toMatch(
      /\.sb-screen-summary__device-list\s*\{[^}]*display:\s*flex[^}]*flex-wrap:\s*wrap/
    );
    expect(css).toMatch(/\.sb-screen-summary__device-list\s*\{[^}]*gap:\s*var\(--space-2\)/);
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log\s*\{[^}]*flex-direction:\s*column[^}]*gap:\s*var\(--space-3\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-row\s*\{[^}]*display:\s*grid[^}]*grid-template-columns:\s*minmax\(0,\s*1fr\) auto auto/
    );
    expect(css).toMatch(/"label chip audit"/);
    expect(css).toMatch(/"meta meta audit"/);
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-row\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-row\s*\{[^}]*background-color:\s*var\(--color-bg-subtle\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-row\s*\{[^}]*border-block-end:\s*1px solid var\(--color-border-subtle\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-destination\s*\{[^}]*font-size:\s*var\(--type-small\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-destination\s*\{[^}]*font-weight:\s*600/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-facts\s*\{[^}]*font-size:\s*var\(--type-caption\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-audit\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__ride-log-audit\s*\{[^}]*min-inline-size:\s*var\(--density-target-min\)/
    );
    // The old separate devices / sync / upload blocks are gone.
    expect(css).not.toContain(".sb-screen-summary__sync");
    expect(css).not.toContain(".sb-screen-summary__upload-list");
  });
});

describe("wide L04 Summary stylesheet contract (UI-21)", () => {
  const css = stripComments(readCss(SUMMARY_CSS));

  it("lays the wide block out as two columns inside the 1152 content column", () => {
    expect(css).toContain(".sb-screen-summary__wide-layout {");
    expect(css).toMatch(
      /\.sb-screen-summary__wide-layout\s*\{[^}]*max-inline-size:\s*1152px/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-grid\s*\{[^}]*grid-template-columns:\s*minmax\(0, 368fr\) minmax\(0, 760fr\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-grid\s*\{[^}]*column-gap:\s*var\(--grid-gutter\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-side \.sb-screen-summary__stats\s*\{[^}]*gap:\s*var\(--space-4\)/
    );
  });

  it("draws the wide stat tiles as 96 px surface cards with 32/600 values", () => {
    expect(css).toMatch(
      /\.sb-screen-summary__wide-side \.sb-screen-summary__stat\s*\{[^}]*min-block-size:\s*96px/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-side \.sb-screen-summary__stat\s*\{[^}]*background-color:\s*var\(--color-bg-surface\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-side \.sb-screen-summary__stat-value\s*\{[^}]*font-size:\s*var\(--type-metric-medium\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-side \.sb-screen-summary__stat-value\s*\{[^}]*font-weight:\s*600/
    );
  });

  it("draws no screen-owned wide action row any more: the shared shell footer carries the L04 actions (#416)", () => {
    // #416: the old `__wide-actions` band is gone from the sheet; the wide
    // summary's `Delete…` · `Export` · `Done` are the LaptopShell footer.
    expect(css).not.toContain("__wide-actions");
    const shell = stripComments(readCss("src/components/LaptopShell.css"));
    const bar = stripComments(readCss("src/lib/wideActionBar.css"));
    // The shared footer: 200 x 44 primary at the right end, a 200 x 44
    // leading secondary before it and the danger text action at the 44 floor.
    expect(shell).toMatch(
      /\.sb-laptop-shell__footer\s*>\s*sb-button-primary\s*\{[^}]*inline-size:\s*200px/
    );
    expect(shell).toMatch(
      /\.sb-laptop-shell__footer\s*>\s*sb-button-primary\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(shell).toMatch(
      /\.sb-laptop-shell__footer-leading\s*>\s*sb-button-secondary\s*\{[^}]*inline-size:\s*200px/
    );
    expect(shell).toMatch(
      /\.sb-laptop-shell__footer-leading\s*>\s*sb-button-secondary\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(shell).toMatch(/\.sb-laptop-shell__footer\s*\{[^}]*justify-content:\s*flex-end/);
    expect(bar).toMatch(
      /\.sb-wide-action-bar__footer-danger\s*\{[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    expect(bar).toMatch(
      /\.sb-wide-action-bar__footer-danger\s*\{[^}]*color:\s*var\(--color-status-danger\)/
    );
    expect(bar).toMatch(/\.sb-wide-action-bar__footer-danger\s*\{[^}]*font-weight:\s*600/);
  });
});

describe("wide L04 zone table stylesheet contract (RC follow-up after UI-21)", () => {
  const css = stripComments(readCss(SUMMARY_CSS));
  const shared = stripComments(readCss("src/lib/tableBand.css"));
  const summaryTs = readCss("src/screens/Summary.ts");

  it("draws the five-column zone table fixed-layout with a 40 px header and 36 px rows", () => {
    expect(css).toContain(".sb-screen-summary__wide-zone-table {");
    expect(css).toMatch(/\.sb-screen-summary__wide-zone-table\s*\{[^}]*table-layout:\s*fixed/);
    // The 40 px band is the shared `.sb-table-band` layer (ISSUE-260, #347):
    // the summary sheet no longer carries a copy of it.
    expect(shared).toMatch(/\.sb-table-band\s*\{[^}]*block-size:\s*40px/);
    expect(shared).toMatch(/\.sb-table-band th\s*\{[^}]*block-size:\s*40px/);
    expect(summaryTs).toContain('import "../lib/tableBand.css"');
    expect(summaryTs).toContain('head.className = "sb-table-band"');
    expect(css).not.toMatch(/\.sb-screen-summary__wide-zone-table thead th\s*\{/);
    expect(css).toMatch(
      /\.sb-screen-summary__wide-zone-table tbody th,\s*\.sb-screen-summary__wide-zone-table tbody td\s*\{[^}]*block-size:\s*36px/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-zone-table tbody th,\s*\.sb-screen-summary__wide-zone-table tbody td\s*\{[^}]*font-size:\s*var\(--type-table\)/
    );
  });

  it("right-aligns the numeric columns over their headers and keeps the 16 px inset on the edges", () => {
    expect(css).toMatch(
      /\.sb-screen-summary__wide-zone-table thead th:not\(\[data-column="zone"\]\),\s*\.sb-screen-summary__wide-zone-table tbody td\s*\{[^}]*text-align:\s*end/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-zone-table th\[data-column="zone"\],\s*\.sb-screen-summary__wide-zone-table td\[data-column="zone"\]\s*\{[^}]*padding-inline-start:\s*var\(--space-4\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-zone-table th\[data-column="avgHr"\],\s*\.sb-screen-summary__wide-zone-table td\[data-column="avgHr"\]\s*\{[^}]*padding-inline-end:\s*var\(--space-4\)/
    );
  });

  it("pads the interval table cells on both sides so no value touches the table edge (ISSUE-259)", () => {
    const cellRule =
      /\.sb-screen-summary__interval-table th,\s*\.sb-screen-summary__interval-table td\s*\{[^}]*\}/.exec(
        css
      )?.[0] ?? "";
    expect(cellRule).toContain("padding-inline: var(--space-2)");
    expect(cellRule).not.toContain("padding-inline: var(--space-1) 0");
  });

  it("gives the wide zone table header band the accent fill and the on-brand caption (ISSUE-260)", () => {
    const band = /\.sb-table-band\s*\{([^}]*)\}/.exec(shared)?.[1] ?? "";
    expect(band).toContain("background-color: var(--color-accent-brand)");
    expect(band).toContain("color: var(--color-accent-on-brand)");
    expect(band).not.toContain("var(--color-bg-subtle)");
  });
});

describe("shared table header band layer (ISSUE-260, finding #347)", () => {
  const shared = stripComments(readCss("src/lib/tableBand.css"));
  const css = stripComments(readCss(SUMMARY_CSS));

  it("carries the one band rule set: 40 px, accent.brand fill, on-brand caption, no colour literal", () => {
    const band = /\.sb-table-band\s*\{([^}]*)\}/.exec(shared)?.[1] ?? "";
    expect(band).toContain("block-size: 40px");
    expect(band).toContain("box-sizing: border-box");
    expect(band).toContain("background-color: var(--color-accent-brand)");
    expect(band).toContain("color: var(--color-accent-on-brand)");
    expect(band).toContain("font-size: var(--type-caption)");
    expect(band).toContain("text-transform: uppercase");
    const cells = /\.sb-table-band th\s*\{([^}]*)\}/.exec(shared)?.[1] ?? "";
    expect(cells).toContain("block-size: 40px");
    expect(cells).toContain("padding-block: 0");
    expect(cells).toContain("vertical-align: middle");
    // The band never fixes the column alignment (style-guide §19: the numeric
    // headers stay right-aligned over their values).
    expect(shared).not.toMatch(/\.sb-table-band[^{]*\{[^}]*text-align/);
    expect(colourLiterals(shared)).toEqual([]);
    expect(unresolvedVars(shared)).toEqual([]);
  });

  it("is mounted by the four wide tables and copies no band rule into the screen sheets", () => {
    const summaryTs = readCss("src/screens/Summary.ts");
    const historyTs = readCss("src/screens/History.ts");
    const devicesTs = readCss("src/screens/Devices.ts");
    expect(summaryTs).toContain('import "../lib/tableBand.css"');
    expect(historyTs).toContain('import "../lib/tableBand.css"');
    expect(devicesTs).toContain('import "../lib/tableBand.css"');
    // Summary: the wide zone thead + the interval thead toggled with the layout.
    expect(summaryTs).toContain('head.className = "sb-table-band"');
    expect(summaryTs).toContain(
      'parts.intervalTable.tHead?.classList.toggle("sb-table-band", this.#wide)'
    );
    expect(historyTs).toContain('head.className = "sb-table-band"');
    expect(devicesTs).toContain("sb-screen-devices__header-row sb-table-band");
    // No screen sheet keeps a filled header band rule of its own.
    for (const path of [SUMMARY_CSS, "src/screens/History.css", "src/screens/Devices.css"]) {
      const sheet = stripComments(readCss(path));
      expect(sheet, path).not.toMatch(
        /thead th[^{]*\{[^}]*background-color:\s*var\(--color-accent-brand\)/
      );
    }
  });

  it("pads the wide interval table to the 16 px edges of the zone table above (#347, ISSUE-259)", () => {
    expect(css).toMatch(
      /\.sb-screen-summary\[data-layout="wide"\] \.sb-screen-summary__interval-table thead th\s*\{[^}]*padding-block:\s*0;/
    );
    expect(css).toMatch(
      /\.sb-screen-summary\[data-layout="wide"\] \.sb-screen-summary__interval-table thead th\s*\{[^}]*vertical-align:\s*middle;/
    );
    expect(css).toMatch(
      /\[data-layout="wide"\] \.sb-screen-summary__interval-table th\[data-column="block"\],\s*\.sb-screen-summary\[data-layout="wide"\] \.sb-screen-summary__interval-table td\[data-column="block"\]\s*\{[^}]*padding-inline-start:\s*var\(--space-4\)/
    );
    expect(css).toMatch(
      /\[data-layout="wide"\] \.sb-screen-summary__interval-table th\[data-column="avgHr"\],\s*\.sb-screen-summary\[data-layout="wide"\] \.sb-screen-summary__interval-table td\[data-column="avgHr"\]\s*\{[^}]*padding-inline-end:\s*var\(--space-4\)/
    );
  });

  it("keeps the phone interval header neutral: no fill, color.text.secondary (#347)", () => {
    const compact =
      /\.sb-screen-summary\[data-layout="compact"\] \.sb-screen-summary__interval-table thead th\s*\{[^}]*\}/.exec(
        css
      )?.[0] ?? "";
    expect(compact).toContain("font-size: var(--type-caption)");
    expect(compact).toContain("text-transform: uppercase");
    expect(compact).toContain("color: var(--color-text-secondary)");
    expect(compact).not.toContain("background");
    expect(compact).not.toContain("color-accent-brand");
    // The numeric headers stay right-aligned over their values in both layouts.
    expect(css).toMatch(
      /\.sb-screen-summary__interval-table thead th\[data-column\]:not\(\[data-column="block"\]\)\s*\{[^}]*text-align:\s*end/
    );
  });
});

describe("zone distribution bar — static mode class contract (UI-15)", () => {
  const css = stripComments(readCss(BAR_CSS));

  it("keeps the 2 px gap between the seven segments (style-guide §13 rule 4)", () => {
    expect(declarations(css, "gap")).toContain("2px");
  });

  it("floors every segment at 2 px in static mode so a small zone stays visible", () => {
    expect(css).toMatch(
      /\.sb-zone-progress-bar\[static\]\s+\.sb-zone-progress-bar__segment\s*\{\s*min-inline-size:\s*2px;/
    );
  });

  it("draws the bar 12 px high in radius.sm (style-guide §15)", () => {
    expect(declarations(css, "block-size")).toContain("12px");
    expect(css).toMatch(/border-radius:\s*var\(--radius-sm\)/);
  });
});

describe("heart-rate zone block stylesheet contract (issue 548, 2026-12-29)", () => {
  const css = stripComments(readCss(SUMMARY_CSS));
  const generated = stripComments(readCss("src/theme/tokens.generated.css"));
  const semantic = stripComments(readCss("src/theme/semantic.css"));

  it("shares the power-zone block anatomy instead of a bespoke neutral list", () => {
    expect(css).toMatch(
      /\.sb-screen-summary__zone-block,\s*\.sb-screen-summary__intervals\s*\{[^}]*display:\s*flex/
    );
    expect(css).toMatch(/\.sb-screen-summary__zone-block,\s*\.sb-screen-summary__intervals\s*\{[^}]*gap:\s*var\(--space-3\)/);
    // The old 20 px neutral list (bespoke hr classes) is gone.
    expect(css).not.toContain(".sb-screen-summary__hr-zone {");
    expect(css).not.toContain(".sb-screen-summary__hr-chip {");
    expect(css).not.toContain(".sb-screen-summary__hr-list {");
    // The empty state line stays.
    expect(css).toMatch(/\.sb-screen-summary__hr-empty\s*\{[^}]*color:\s*var\(--color-text-secondary\)/);
    expect(css).toContain("color: var(--color-status-danger)");
  });

  it("draws the wide HR table BAND / BPM / TIME / SHARE with the 16 px edges on BAND and SHARE", () => {
    expect(css).toMatch(
      /\.sb-screen-summary__wide-hr-zone-table thead th\[data-column="band"\],\s*\.sb-screen-summary__wide-hr-zone-table thead th\[data-column="bpm"\],\s*\.sb-screen-summary__wide-hr-zone-table tbody td\[data-column="bpm"\]\s*\{[^}]*text-align:\s*start/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-hr-zone-table th\[data-column="band"\],\s*\.sb-screen-summary__wide-hr-zone-table td\[data-column="band"\]\s*\{[^}]*padding-inline-start:\s*var\(--space-4\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-hr-zone-table th\[data-column="share"\],\s*\.sb-screen-summary__wide-hr-zone-table td\[data-column="share"\]\s*\{[^}]*padding-inline-end:\s*var\(--space-4\)/
    );
  });

  it("defines the five heart-rate band tokens zone.h1 … zone.h5 in both themes (style-guide §13)", () => {
    const dark = {
      h1: "#EBDDAB",
      h2: "#E2BD78",
      h3: "#D8965C",
      h4: "#CA7A5C",
      h5: "#BE5F57"
    };
    const light = {
      h1: "#967E1C",
      h2: "#A26A15",
      h3: "#9E481C",
      h4: "#923122",
      h5: "#7E2129"
    };
    const darkBlock = generated.slice(generated.indexOf('[data-theme="dark"]'), generated.indexOf('[data-theme="light"]'));
    const lightBlock = generated.slice(generated.indexOf('[data-theme="light"]'));
    for (const band of ["h1", "h2", "h3", "h4", "h5"] as const) {
      expect(darkBlock).toContain(`--zone-${band}: ${dark[band]};`);
      expect(lightBlock).toContain(`--zone-${band}: ${light[band]};`);
    }
    // No zone.h*.fill token: no HR fill exists on any chart.
    expect(generated).not.toMatch(/--zone-h\d-fill/);
    expect(semantic).not.toMatch(/--zone-h\d-fill/);
    // The HR band ramp is its own palette, never a value of the power ramp.
    for (const band of ["h1", "h2", "h3", "h4", "h5"] as const) {
      const value = new RegExp(`--zone-${band}:\\s*(#[0-9A-Fa-f]{6});`).exec(darkBlock)?.[1] ?? "";
      expect(value).not.toBe("");
      expect(darkBlock).not.toMatch(new RegExp(`--zone-z[0-9ss]+:\\s*${value};`));
    }
  });
});

describe("ride-details block and L11 actions on the one ride screen (UI-27, v0.1.3)", () => {
  const css = stripComments(readCss(SUMMARY_CSS));

  it("draws the ride-details block in neutral tokens only (no power-zone colour)", () => {
    const details = css.slice(css.indexOf(".sb-screen-summary__details {"));
    expect(details).toContain(".sb-screen-summary__details {");
    expect(details).not.toContain("--zone-");
    expect(details).not.toContain("--color-accent-brand");
    expect(css).toContain("color: var(--color-status-danger)");
  });

  it("hands the L11 actions to the shared shell footer: Delete… danger text, Export secondary (#416)", () => {
    // The screen passes both actions as leading footer descriptors with the
    // L11 class names as their hooks; the shared footer styles them.
    const summaryTs = readCss("src/screens/Summary.ts");
    expect(summaryTs).toContain('className: "sb-screen-summary__delete"');
    expect(summaryTs).toContain('className: "sb-screen-summary__export"');
    expect(summaryTs).toContain('variant: "danger"');
    expect(summaryTs).toContain('variant: "secondary"');
    expect(css).not.toContain(".sb-screen-summary__wide-actions");
    // The delete confirmation's error line stays in the screen sheet.
    expect(css).toMatch(
      /\.sb-screen-summary__delete-error\s*\{[^}]*color:\s*var\(--color-status-danger\)/
    );
  });

  it(`${SUMMARY_CSS} draws the Ride / Max legend and the mean-max caption (issue 788)`, () => {
    const css = stripComments(readCss(SUMMARY_CSS));
    expect(css).toMatch(
      /\.sb-screen-summary__power-legend\s*\{[^}]*display:\s*flex[^}]*gap:\s*var\(--space-4\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__power-legend-item\s*\{[^}]*font-size:\s*var\(--type-caption\)[^}]*color:\s*var\(--color-text-secondary\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__power-legend-swatch\s*\{[^}]*inline-size:\s*16px[^}]*block-size:\s*2px/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__power-legend-swatch\[data-series="ride"\]\s*\{[^}]*background-color:\s*var\(--series-power\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__power-legend-swatch\[data-series="max"\]\s*\{[^}]*repeating-linear-gradient[\s\S]*var\(--series-aux\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__power-caption\s*\{[^}]*font-size:\s*var\(--type-caption\)[^}]*color:\s*var\(--color-text-secondary\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary__wide-power-curve\s*\{[^}]*display:\s*flex[^}]*flex-direction:\s*column[^}]*gap:\s*var\(--space-2\)/
    );
    expect(css).toMatch(
      /\.sb-screen-summary\[data-layout="wide"\]\s+\.sb-screen-summary__power-legend,\s*\.sb-screen-summary\[data-layout="wide"\]\s+\.sb-screen-summary__power-caption\s*\{[^}]*padding-inline:\s*var\(--space-4\)/
    );
  });

  it("mounts the detail graph at the frame's 520 px on the wide ride screen", () => {
    const graphCss = stripComments(readCss("src/ride/RideGraph.css"));
    expect(graphCss).toMatch(
      /\.sb-ride-graph\[data-variant="detail"\]\s+\.sb-ride-graph__plot\s*\{[^}]*block-size:\s*520px/
    );
  });
});
