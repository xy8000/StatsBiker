// One-component guard for the section heading (#758): `sb-section-label` is
// styled only by `src/components/SectionLabel.css`. No screen or lib
// stylesheet mentions the component, and the screen-local section-head /
// section-label wrappers stay layout only — they never declare a font-size,
// font-weight, colour, tracking or text-transform for the heading
// (style-guide §20 rules 5 and 7).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { readdirSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { readCss, stripComments } from "./css-contract";

const SHEET_DIRS = ["src/screens", "src/lib"];

function sheetPaths(): string[] {
  return SHEET_DIRS.flatMap((dir) =>
    readdirSync(resolve(process.cwd(), dir))
      .filter((name) => name.endsWith(".css"))
      .sort()
      .map((name) => `${dir}/${name}`)
  );
}

const TYPOGRAPHY = [
  "font-size",
  "font-weight",
  "color",
  "letter-spacing",
  "text-transform",
  "--type-label"
];

describe("section heading stylesheet contract", () => {
  const sheets = sheetPaths();

  it("finds the screen and lib stylesheets", () => {
    expect(sheets.length).toBeGreaterThan(20);
  });

  for (const path of sheets) {
    it(`${path} never styles sb-section-label`, () => {
      expect(stripComments(readCss(path))).not.toContain("sb-section-label");
    });
  }

  it("section-head wrappers stay layout only", () => {
    let checked = 0;
    for (const path of sheets) {
      const css = stripComments(readCss(path));
      for (const match of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
        const selector = match[1] ?? "";
        const body = match[2] ?? "";
        if (!/__section-head|__section-label/.test(selector)) continue;
        checked += 1;
        for (const declaration of TYPOGRAPHY) {
          const hit =
            declaration === "--type-label"
              ? body.includes(declaration)
              : new RegExp(`(?:^|[;\\s])${declaration}\\s*:`).test(body);
          expect(
            hit,
            `${path} ${selector.trim()} declares ${declaration}`
          ).toBe(false);
        }
      }
    }
    expect(checked).toBeGreaterThanOrEqual(5);
  });
});
