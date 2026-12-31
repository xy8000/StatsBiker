// CSS contract of the shared one-line device-name cell (issue 732, NFR-63):
// no colour literal, every var() resolves, no @media, and the four
// declarations that turn a wrapping name cell into a one-line ellipsis.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

describe("nameCell CSS contract", () => {
  const css = stripComments(readCss("src/lib/nameCell.css"));

  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("defines the one-line ellipsis cell", () => {
    expect(css).toContain(".sb-name-cell");
    expect(css).toContain("min-inline-size: 0");
    expect(css).toContain("overflow: hidden");
    expect(css).toContain("text-overflow: ellipsis");
    expect(css).toContain("white-space: nowrap");
    expect(css).not.toContain("@media");
  });
});
