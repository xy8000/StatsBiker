// Shared helpers for the component stylesheet tests (UI-04 onward).
//
// Vitest stubs plain CSS imports, so a component test reads its stylesheet
// from disk. They all prove the same two contract facts the token lint enforces
// in CI, at component granularity:
//   - no colour literal (#hex / rgb() / hsl()) in a hand-written stylesheet —
//     every colour resolves from a token;
//   - every var(--name) reference resolves in the code token set
//     (tokens.generated.css + semantic.css + the base.css layout properties).
//
// This file lives under ui/tests/ (outside src/, so the token lint does not
// scan it — the fixtures rule of the plan §2.4).

import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const TOKEN_FILES = [
  "src/theme/tokens.generated.css",
  "src/theme/semantic.css",
  "src/theme/base.css"
];

const NAME_RE = /(--[a-z0-9]+(?:-[a-z0-9]+)*)\s*:/g;
const VAR_RE = /var\(\s*(--[a-z0-9]+(?:-[a-z0-9]+)*)/g;
const COLOUR_LITERAL_RE = /#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/;

/** Read a stylesheet relative to ui/ (tests run from the package root). */
export function readCss(relativePath: string): string {
  return readFileSync(resolve(process.cwd(), relativePath), "utf8");
}

/** Strip CSS block comments so assertions read declarations only. */
export function stripComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, "");
}

/** Every custom-property name defined in the code token set. */
export function codeTokens(): Set<string> {
  const names = new Set<string>();
  for (const file of TOKEN_FILES) {
    for (const match of stripComments(readCss(file)).matchAll(NAME_RE)) {
      if (match[1]) names.add(match[1]);
    }
  }
  return names;
}

/** `var(--…)` references of a stylesheet in source order. */
export function varRefs(css: string): string[] {
  return [...stripComments(css).matchAll(VAR_RE)]
    .map((match) => match[1] ?? "")
    .filter((name) => name !== "");
}

/** References of a stylesheet that are not in the code token set. */
export function unresolvedVars(css: string): string[] {
  const tokens = codeTokens();
  return varRefs(css).filter((name) => !tokens.has(name));
}

/** Colour literals of a stylesheet, in source order. */
export function colourLiterals(css: string): string[] {
  return [...stripComments(css).matchAll(new RegExp(COLOUR_LITERAL_RE, "g"))].map(
    (match) => match[0]
  );
}
