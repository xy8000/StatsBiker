// CSS contract for the one shared rounded table block (`src/lib/tableSurface.css`):
// no colour literal, every var() resolves in the code token set, the card
// radius / fill / rim / clip owned by the component, and the five screens
// mounting it instead of carrying per-screen corner or border copies.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const SURFACE_CSS = "src/lib/tableSurface.css";

const SCREENS = [
  {
    file: "src/screens/History.ts",
    css: "src/screens/History.css",
    classes: ["sb-screen-history__wide-table sb-table-surface"],
    selectors: [".sb-screen-history__wide-table"]
  },
  {
    file: "src/screens/Summary.ts",
    css: "src/screens/Summary.css",
    classes: [
      "sb-screen-summary__wide-zone-table sb-table-surface sb-table-surface-lg",
      "sb-screen-summary__interval-table sb-table-surface sb-table-surface-lg",
      "wide-hr-zone-table sb-table-surface sb-table-surface-lg"
    ],
    selectors: [".sb-screen-summary__interval-table", ".sb-screen-summary__wide-zone-table"]
  },
  {
    file: "src/screens/Devices.ts",
    css: "src/screens/Devices.css",
    classes: ["sb-screen-devices__table sb-table-surface"],
    selectors: [".sb-screen-devices__table"]
  },
  {
    file: "src/screens/Cluster.ts",
    css: "src/screens/Cluster.css",
    classes: [
      "sb-screen-cluster__devices-table sb-table-surface",
      "sb-screen-cluster__leases-table sb-table-surface"
    ],
    selectors: [".sb-screen-cluster__devices-table", ".sb-screen-cluster__leases-table"]
  },
  {
    file: "src/screens/AuditLog.ts",
    css: "src/screens/AuditLog.css",
    classes: ["sb-screen-audit-log__table sb-table-surface"],
    selectors: [".sb-screen-audit-log__table"]
  }
] as const;

describe("shared table surface stylesheet", () => {
  it(`${SURFACE_CSS} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(SURFACE_CSS));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${SURFACE_CSS} owns the card radius, the fill, the rim and the clip`, () => {
    const css = stripComments(readCss(SURFACE_CSS));
    const block = /\.sb-table-surface\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    // Card radius (md) with the lg opt-in beside a lg panel.
    expect(block).toContain("border-radius: var(--radius-md)");
    expect(/\.sb-table-surface-lg\s*\{([^}]*)\}/.exec(css)?.[1] ?? "").toContain(
      "border-radius: var(--radius-lg)"
    );
    // Surface fill with the rim in the box's own fill token (no highlighted rim).
    expect(block).toContain("background-color: var(--color-bg-surface)");
    expect(block).toContain("outline: 1px solid var(--color-border-surface)");
    expect(block).toContain("outline-offset: -1px");
    expect(block).not.toContain("border: 1px");
    // The clip follows the radius for the band corners, rows and hover fills.
    expect(block).toContain("overflow: hidden");
    // Border-box full column width so the outer edge stays on the cards' x.
    expect(block).toContain("box-sizing: border-box");
    expect(block).toContain("inline-size: 100%");
    // No size literal in the radius/colour declarations (tokens only).
    expect(css).not.toMatch(/border-radius:\s*\d/);
  });

  it("every screen imports the surface sheet and puts the class on its tables", () => {
    for (const screen of SCREENS) {
      const source = readCss(screen.file);
      expect(source, screen.file).toContain('import "../lib/tableSurface.css"');
      for (const className of screen.classes) {
        expect(source, `${screen.file}: ${className}`).toContain(className);
      }
    }
  });

  it("no screen stylesheet keeps a corner, rim or clip copy of a table block", () => {
    for (const screen of SCREENS) {
      const css = stripComments(readCss(screen.css));
      expect(css, screen.css).not.toContain("sb-table-surface");
      for (const selector of screen.selectors) {
        const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
        const rule = new RegExp(`${escaped}(?:,[^{]*)?\\s*\\{([^}]*)\\}`).exec(css)?.[1];
        if (rule === undefined) continue;
        expect(rule, `${screen.css}: ${selector}`).not.toContain("border-radius");
        expect(rule, `${screen.css}: ${selector}`).not.toContain("outline");
        expect(rule, `${screen.css}: ${selector}`).not.toContain("overflow");
        expect(rule, `${screen.css}: ${selector}`).not.toContain("background-color");
        expect(rule, `${screen.css}: ${selector}`).not.toContain("box-sizing");
      }
    }
  });
});
