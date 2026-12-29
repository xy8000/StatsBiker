// Operator report 2026-12-19, item 1: a box carries no highlighted rim — its
// border is the box's own fill colour ("Rand gleiche Farbe wie die Flaeche").
// This stylesheet contract pins the two semantic border tokens and checks that
// every box container paints its border in the colour of its own surface; the
// structural rules (dividers, table rules) and the interactive action outlines
// keep their own tokens.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

interface BoxCase {
  readonly file: string;
  /** The selector whose declaration block is checked. */
  readonly selector: RegExp;
  readonly fill: "surface" | "raised";
}

const BOXES: readonly BoxCase[] = [
  { file: "src/components/ChartPanel.css", selector: /\.sb-chart-panel\s*\{/, fill: "surface" },
  { file: "src/components/CurrentBlock.css", selector: /\.sb-current-block\s*\{/, fill: "raised" },
  { file: "src/components/DialogForm.css", selector: /\.sb-dialog-form\s*\{/, fill: "raised" },
  { file: "src/components/DialogDanger.css", selector: /\.sb-dialog-danger\s*\{/, fill: "raised" },
  { file: "src/components/NoticeDialog.css", selector: /\.sb-notice-dialog\s*\{/, fill: "raised" },
  { file: "src/components/SegmentedControl.css", selector: /\.sb-segmented-control\s*\{/, fill: "surface" },
  {
    file: "src/components/SegmentedControlThree.css",
    selector: /\.sb-segmented-control-three\s*\{/,
    fill: "surface"
  },
  { file: "src/lib/menu.css", selector: /\.sb-menu__card\s*\{/, fill: "raised" },
  { file: "src/screens/ExportFlow.css", selector: /\.sb-export-flow__card\s*\{/, fill: "raised" },
  { file: "src/screens/BackupFlow.css", selector: /\.sb-backup-flow__card\s*\{/, fill: "raised" },
  { file: "src/screens/History.css", selector: /\.sb-screen-history__chip\s*\{/, fill: "raised" },
  {
    file: "src/screens/History.css",
    selector: /\.sb-screen-history__template-menu\s*\{/,
    fill: "raised"
  },
  { file: "src/lib/unfinishedRideOffer.css", selector: /\.sb-unfinished-offer\s*\{/, fill: "surface" },
  { file: "src/screens/PreRideCheck.css", selector: /\.sb-screen-pre-ride-check__plan\s*\{/, fill: "surface" },
  {
    file: "src/screens/PreRideCheck.css",
    selector: /\.sb-screen-pre-ride-check\[data-layout="wide"\]\s+\.sb-screen-pre-ride-check__devices\s*\{/,
    fill: "surface"
  },
  { file: "src/screens/Settings.css", selector: /\.sb-settings-card\s*\{/, fill: "surface" },
  {
    file: "src/screens/Settings.css",
    selector: /\.sb-screen-settings__input\s*\{/,
    fill: "raised"
  },
  {
    file: "src/screens/Summary.css",
    selector: /\.sb-screen-summary__wide-side\s+\.sb-screen-summary__stat\s*\{/,
    fill: "surface"
  }
];

function blockOf(css: string, selector: RegExp): string {
  const match = selector.exec(css);
  if (match === null) return "";
  return css.slice(match.index, css.indexOf("}", match.index) + 1);
}

describe("box borders take the box's own fill colour (operator report 2026-12-19)", () => {
  it("defines the two border-as-fill tokens in semantic.css", () => {
    const semantic = stripComments(readCss("src/theme/semantic.css"));
    expect(semantic).toContain("--color-border-surface: var(--color-bg-surface);");
    expect(semantic).toContain("--color-border-raised: var(--color-bg-raised);");
    expect(unresolvedVars(semantic)).toEqual([]);
    expect(colourLiterals(semantic).length).toBeGreaterThan(0);
  });

  it("paints every box container with the border token of its own fill", () => {
    for (const box of BOXES) {
      const css = stripComments(readCss(box.file));
      const block = blockOf(css, box.selector);
      expect(block, `${box.file} ${box.selector}`).not.toBe("");
      // A transparent box sits on the surface; its border takes that surface.
      const transparent = block.includes("background-color: transparent;");
      expect(block, `${box.file} ${box.selector}`).toContain(
        transparent ? "background-color: transparent;" : `background-color: var(--color-bg-${box.fill});`
      );
      expect(block, `${box.file} ${box.selector}`).toContain(
        `border: 1px solid var(--color-border-${box.fill});`
      );
      // No contrasting rim in the same box rule.
      expect(block, `${box.file} ${box.selector}`).not.toContain("--color-border-subtle");
      expect(block, `${box.file} ${box.selector}`).not.toContain("--color-border-strong");
    }
  });

  it("keeps the structural rules and the interactive action outlines on their own tokens", () => {
    // Rules between regions stay color.border.subtle (header, rail, bar rule).
    const rideGraph = stripComments(readCss("src/ride/RideGraph.css"));
    expect(rideGraph).toContain("border-block-end: 1px solid var(--color-border-subtle)");
    const topbar = stripComments(readCss("src/components/RideTopbar.css"));
    expect(topbar).toContain("border-block-end: 1px solid var(--color-border-subtle)");
    // Secondary action buttons keep their color.border.strong outline.
    const semantic = stripComments(readCss("src/theme/semantic.css"));
    expect(semantic).toContain("--action-secondary-border: 1px solid var(--color-border-strong);");
    // F4 (#545): the retention policy rows are interactive option outlines,
    // not filled boxes (transparent fill on the raised dialog card): their
    // outline is color.border.subtle, which keeps the label-and-box control
    // visible where border-as-fill would vanish. (#411: the Connection log
    // export options that shared this outline left Settings for Diagnostics.)
    const settings = stripComments(readCss("src/screens/Settings.css"));
    expect(settings).toMatch(
      /\.sb-screen-settings__policy-row\s*\{[^}]*border:\s*1px solid var\(--color-border-subtle\)/
    );
  });
});
