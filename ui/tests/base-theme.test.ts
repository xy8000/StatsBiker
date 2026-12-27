// Base-theme contract test (UI-02: PLT-14, NFR-63, NFR-23).
//
// `ui/src/theme/base.css` is the one hand-written stylesheet that carries the
// layout contract; the token lint (`scripts/check-token-usage.py`) proves that
// every `var(--…)` resolves and that no literal colour/radius/shadow sits in a
// hand-written file. This test proves the three rules the lint cannot see:
//
//   1. the only width media queries are the two NFR-63 breakpoints —
//      `(min-width: 600px)` and `(min-width: 1200px)`; the third @media block
//      is the reduced-motion rule of style-guide §11 rule 4;
//   2. no page container carries a fixed width in px;
//   3. every `font-size` is a `var(--type-*)` token, never a literal.
//
// It also evaluates the grid cascade documented in ui/README.md
// ("Theme contract — base.css"): 4 / 8 / 12 columns with gutter 16/24/24 and
// margin 16/24/24 at 390 / 768 / 1440 viewport px.
//
// Tests under `ui/tests/` live outside `src/`, so the token lint does not scan
// this file (fixtures rule of the plan, §2.4).

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const readCss = (relativePath: string): string =>
  readFileSync(fileURLToPath(new URL(relativePath, import.meta.url)), "utf8");

// Read from disk: Vitest stubs plain CSS imports, and this test is about the
// stylesheet text itself, not a rendered cascade.
const baseCss = readCss("../src/theme/base.css");
const semanticCss = readCss("../src/theme/semantic.css");
const tokensCss = readCss("../src/theme/tokens.generated.css");

interface Decl {
  prop: string;
  value: string;
}

interface Rule {
  prelude: string;
  /** Condition of the enclosing @media, or null for a top-level rule. */
  media: string | null;
  decls: Decl[];
}

const ALLOWED_MEDIA = new Set([
  "(min-width: 600px)",
  "(min-width: 1200px)",
  "(prefers-reduced-motion: reduce)"
]);

const PAGE_WIDTH_PROPS = new Set([
  "width",
  "min-width",
  "max-width",
  "inline-size",
  "min-inline-size",
  "max-inline-size"
]);

function stripComments(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//g, "");
}

function parseDecls(body: string): Decl[] {
  const decls: Decl[] = [];
  for (const part of body.split(";")) {
    const trimmed = part.trim();
    if (!trimmed) continue;
    const colon = trimmed.indexOf(":");
    if (colon === -1) continue;
    decls.push({
      prop: trimmed.slice(0, colon).trim(),
      value: trimmed.slice(colon + 1).trim()
    });
  }
  return decls;
}

function parseRules(css: string, media: string | null = null): Rule[] {
  const clean = stripComments(css);
  const rules: Rule[] = [];
  let index = 0;
  while (index < clean.length) {
    while (index < clean.length && /\s/.test(clean[index] ?? "")) index++;
    if (index >= clean.length) break;
    const open = clean.indexOf("{", index);
    if (open === -1) break;
    const prelude = clean.slice(index, open).trim();
    if (prelude.startsWith("@media")) {
      let depth = 0;
      let cursor = open;
      for (; cursor < clean.length; cursor++) {
        if (clean[cursor] === "{") depth++;
        else if (clean[cursor] === "}") {
          depth--;
          if (depth === 0) break;
        }
      }
      const inner = clean.slice(open + 1, cursor);
      const condition = prelude.slice("@media".length).replace(/\s+/g, " ").trim();
      rules.push(...parseRules(inner, condition));
      index = cursor + 1;
    } else {
      const close = clean.indexOf("}", open);
      if (close === -1) break;
      rules.push({
        prelude,
        media,
        decls: parseDecls(clean.slice(open + 1, close))
      });
      index = close + 1;
    }
  }
  return rules;
}

function withoutImportant(value: string): string {
  return value.replace(/\s*!important\s*$/, "").trim();
}

function declMap(rules: Rule[]): Map<string, string> {
  const map = new Map<string, string>();
  for (const rule of rules) {
    for (const decl of rule.decls) {
      map.set(decl.prop, withoutImportant(decl.value));
    }
  }
  return map;
}

/**
 * The base.css guard: returns one message per contract violation
 * (empty array for a contract-conforming stylesheet).
 */
function checkBaseCss(css: string): string[] {
  const errors: string[] = [];
  const rules = parseRules(css);

  for (const rule of rules) {
    if (rule.media === null) continue;
    if (!ALLOWED_MEDIA.has(rule.media)) {
      errors.push(
        `@media ${rule.media}: only (min-width: 600px), (min-width: 1200px) and ` +
          `(prefers-reduced-motion: reduce) are allowed`
      );
    }
  }

  for (const rule of rules) {
    for (const decl of rule.decls) {
      const value = withoutImportant(decl.value);
      if (PAGE_WIDTH_PROPS.has(decl.prop) && /\d(?:\.\d+)?(?:px|rem|em)\b/.test(value)) {
        errors.push(`${rule.prelude}: fixed page width ${decl.prop}: ${value}`);
      }
      if (decl.prop === "font-size" && !/^var\(--type-[a-z0-9-]+\)$/.test(value)) {
        errors.push(`${rule.prelude}: font-size must be a --type-* token, got ${value}`);
      }
    }
  }

  return errors;
}

/** First definition of a design token in tokens.generated.css (dark theme). */
function tokenValue(name: string): string | undefined {
  for (const rule of parseRules(tokensCss)) {
    for (const decl of rule.decls) {
      if (decl.prop === name) return withoutImportant(decl.value);
    }
  }
  return undefined;
}

/** Resolve a single `var(--name)` hop against the generated token file. */
function resolveValue(value: string): string {
  const match = /^var\((--[a-z0-9-]+)\)$/.exec(value.trim());
  if (!match) return value.trim();
  return tokenValue(match[1] ?? "") ?? value.trim();
}

function pxValue(value: string): number {
  const resolved = resolveValue(value);
  const match = /^(\d+(?:\.\d+)?)px$/.exec(resolved);
  if (!match) throw new Error(`expected a px value, got \`${value}\` -> \`${resolved}\``);
  return Number(match[1]);
}

/** Apply base.css :root / html custom properties at a viewport width. */
function rootVarsAt(rules: Rule[], viewport: number): Map<string, string> {
  const values = new Map<string, string>();
  for (const rule of rules) {
    if (rule.media !== null) {
      const minWidth = /^\(min-width: (\d+)px\)$/.exec(rule.media);
      if (!minWidth) continue; // not a width query (reduced motion)
      if (viewport < Number(minWidth[1])) continue;
    }
    const selectors = rule.prelude.split(",").map((selector) => selector.trim());
    if (!selectors.includes(":root") && !selectors.includes("html")) continue;
    for (const decl of rule.decls) {
      if (decl.prop.startsWith("--")) values.set(decl.prop, withoutImportant(decl.value));
    }
  }
  return values;
}

interface GridAt {
  columns: number;
  gutter: number;
  margin: number;
  content: number;
  columnWidth: number;
}

function gridAt(viewport: number): GridAt {
  const vars = rootVarsAt(parseRules(baseCss), viewport);
  const columnsRaw = vars.get("--grid-columns");
  const gutterRaw = vars.get("--grid-gutter");
  const marginRaw = vars.get("--grid-margin");
  if (columnsRaw === undefined || gutterRaw === undefined || marginRaw === undefined) {
    throw new Error(`grid tokens missing at ${viewport}px`);
  }
  const columns = Number(columnsRaw);
  const gutter = pxValue(gutterRaw);
  const margin = pxValue(marginRaw);
  const content = viewport - 2 * margin;
  const columnWidth = (content - (columns - 1) * gutter) / columns;
  return { columns, gutter, margin, content, columnWidth };
}

function semanticRulesFor(selector: string): Map<string, string> {
  const matching = parseRules(semanticCss).filter((rule) =>
    rule.prelude
      .split(",")
      .map((part) => part.trim())
      .includes(selector)
  );
  return declMap(matching);
}

describe("base.css contract", () => {
  it("conforms to the base-theme guard (breakpoints, widths, type sizes)", () => {
    expect(checkBaseCss(baseCss)).toEqual([]);
  });

  it("has exactly the two width media queries plus the reduced-motion rule", () => {
    const media = new Set(
      parseRules(baseCss)
        .map((rule) => rule.media)
        .filter((condition): condition is string => condition !== null)
    );
    expect([...media].sort()).toEqual([
      "(min-width: 1200px)",
      "(min-width: 600px)",
      "(prefers-reduced-motion: reduce)"
    ]);
  });

  it("rejects any other width media query", () => {
    const errors = checkBaseCss(
      ":root { --grid-columns: 4; }\n@media (min-width: 900px) { :root { --grid-columns: 6; } }\n"
    );
    expect(errors.join("\n")).toContain("min-width: 900px");
  });

  it("rejects a max-width media query", () => {
    const errors = checkBaseCss(
      "@media (max-width: 599px) { :root { --grid-columns: 2; } }\n"
    );
    expect(errors.join("\n")).toContain("max-width: 599px");
  });

  it("rejects a fixed page width in px", () => {
    const errors = checkBaseCss(".sb-grid { width: 1200px; }\n");
    expect(errors.join("\n")).toContain("width: 1200px");
  });

  it("rejects a font-size literal", () => {
    const errors = checkBaseCss("body { font-size: 16px; }\n");
    expect(errors.join("\n")).toContain("font-size must be a --type-* token");
  });

  it("accepts a font-size that references a --type-* token", () => {
    expect(checkBaseCss("body { font-size: var(--type-body); }\n")).toEqual([]);
  });
});

describe("NFR-63 layout grid — 4 / 8 / 12 columns", () => {
  it("produces 4 columns at 390 px (compact)", () => {
    const grid = gridAt(390);
    expect(grid.columns).toBe(4);
    expect(grid.gutter).toBe(16);
    expect(grid.margin).toBe(16);
    expect(grid.content).toBe(358);
    expect(grid.columnWidth).toBeCloseTo(77.5, 4);
  });

  it("produces 8 columns at 768 px (medium)", () => {
    const grid = gridAt(768);
    expect(grid.columns).toBe(8);
    expect(grid.gutter).toBe(24);
    expect(grid.margin).toBe(24);
    expect(grid.content).toBe(720);
    expect(grid.columnWidth).toBeCloseTo(69, 4);
  });

  it("produces 12 columns at 1440 px (wide)", () => {
    const grid = gridAt(1440);
    expect(grid.columns).toBe(12);
    expect(grid.gutter).toBe(24);
    expect(grid.margin).toBe(24);
    expect(grid.content).toBe(1392);
    expect(grid.columnWidth).toBeCloseTo(94, 4);
  });

  it("switches exactly at 600 px and 1200 px", () => {
    expect(gridAt(599).columns).toBe(4);
    expect(gridAt(600).columns).toBe(8);
    expect(gridAt(1199).columns).toBe(8);
    expect(gridAt(1200).columns).toBe(12);
    expect(gridAt(600).gutter).toBe(24);
    expect(gridAt(1200).gutter).toBe(24);
  });

  it("keeps the 1920 px TV margin reserved, not applied by a media query", () => {
    const vars = rootVarsAt(parseRules(baseCss), 1920);
    expect(vars.get("--grid-margin-tv")).toBe("calc(var(--space-7) * 2)");
    expect(gridAt(1920).margin).toBe(24);
  });

  it("drives .sb-grid from the grid custom properties", () => {
    const rule = parseRules(baseCss).find((candidate) => candidate.prelude === ".sb-grid");
    expect(rule).toBeDefined();
    const decls = declMap(rule ? [rule] : []);
    expect(decls.get("display")).toBe("grid");
    expect(decls.get("width")).toBe("100%");
    expect(decls.get("grid-template-columns")).toBe(
      "repeat(var(--grid-columns), minmax(0, 1fr))"
    );
    expect(decls.get("column-gap")).toBe("var(--grid-gutter)");
    expect(decls.get("row-gap")).toBe("var(--grid-gutter)");
    expect(decls.get("padding-inline")).toBe("var(--grid-margin)");
  });
});

describe("safe-area inset contract (issue 430, issue 457)", () => {
  it("defines the two system-bar insets as max(env(), android bridge) in :root", () => {
    const vars = rootVarsAt(parseRules(baseCss), 390);
    expect(vars.get("--sb-android-inset-top")).toBe("0px");
    expect(vars.get("--sb-android-inset-bottom")).toBe("0px");
    expect(vars.get("--sb-inset-top")).toBe(
      "max(env(safe-area-inset-top, 0px), var(--sb-android-inset-top))"
    );
    expect(vars.get("--sb-inset-bottom")).toBe(
      "max(env(safe-area-inset-bottom, 0px), var(--sb-android-inset-bottom))"
    );
  });

  it("derives --sb-viewport-block from the viewport minus both insets", () => {
    const vars = rootVarsAt(parseRules(baseCss), 390);
    expect(vars.get("--sb-viewport-block")).toBe(
      "calc(100dvh - var(--sb-inset-top) - var(--sb-inset-bottom))"
    );
  });
});

describe("focus, motion and density tokens", () => {
  it("draws :focus-visible with --color-focus-ring at 2 px, 2 px offset", () => {
    const rule = parseRules(baseCss).find((candidate) => candidate.prelude === ":focus-visible");
    expect(rule).toBeDefined();
    const decls = declMap(rule ? [rule] : []);
    expect(decls.get("outline")).toBe("2px solid var(--color-focus-ring)");
    expect(decls.get("outline-offset")).toBe("2px");
  });

  it("collapses motion to --motion-instant under prefers-reduced-motion", () => {
    const reduced = parseRules(baseCss).filter(
      (rule) => rule.media === "(prefers-reduced-motion: reduce)"
    );
    expect(reduced.length).toBeGreaterThan(0);
    const universal = reduced.find((rule) => rule.prelude.includes("*"));
    expect(universal).toBeDefined();
    const decls = declMap(universal ? [universal] : []);
    expect(decls.get("animation-duration")).toBe("var(--motion-instant)");
    expect(decls.get("animation-iteration-count")).toBe("1");
    expect(decls.get("transition-duration")).toBe("var(--motion-instant)");
    expect(decls.get("scroll-behavior")).toBe("auto");
  });

  it("keeps the single motion.fast opacity fade exception", () => {
    const reduced = parseRules(baseCss).filter(
      (rule) => rule.media === "(prefers-reduced-motion: reduce)"
    );
    const fade = reduced.find((rule) => rule.prelude.startsWith(".sb-motion-fade"));
    expect(fade).toBeDefined();
    const decls = declMap(fade ? [fade] : []);
    expect(decls.get("transition-property")).toBe("opacity");
    expect(decls.get("transition-duration")).toBe("var(--motion-fast)");
  });

  it("exposes 56 px touch / 40 px pointer control heights with a 44 px floor", () => {
    const workout = semanticRulesFor('[data-density="workout"]');
    const analysis = semanticRulesFor('[data-density="analysis"]');
    const fallback = semanticRulesFor(":root");
    expect(pxValue(workout.get("--density-control-height") ?? "")).toBe(56);
    expect(pxValue(workout.get("--density-target-min") ?? "")).toBe(56);
    expect(pxValue(analysis.get("--density-control-height") ?? "")).toBe(40);
    expect(pxValue(analysis.get("--density-target-min") ?? "")).toBe(44);
    // A screen without a data-density attribute falls back to the workout set.
    expect(pxValue(fallback.get("--density-control-height") ?? "")).toBe(56);
    expect(pxValue(workout.get("--density-target-min") ?? "")).toBeGreaterThanOrEqual(44);
    expect(pxValue(analysis.get("--density-target-min") ?? "")).toBeGreaterThanOrEqual(44);
  });
});
