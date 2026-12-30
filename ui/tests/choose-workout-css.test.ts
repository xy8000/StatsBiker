// Stylesheet contract for the choose screen (UI-09): no colour literal, every
// var(--…) resolves in the code token set, no width media query in a screen
// stylesheet (NFR-63: the breakpoints live only in theme/base.css) and no
// fixed page width. Font sizes come from the type tokens like every other
// hand-written stylesheet.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4). The Stepper and DialogForm
// stylesheets are covered by their own component tests.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/ChooseWorkout.css";

describe("choose workout screen stylesheet", () => {
  it(`${PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${PATH} has no width media query and no fixed page width`, () => {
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
    expect(css).toContain(".sb-screen-choose-workout [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} marks only the opened row with the accent bar, never the pre-selected one`, () => {
    const css = stripComments(readCss(PATH));
    // Operator decision 2026-12-20: preference alone sets no mark — the
    // `Preselected` word on the tile is the only cue (PLT-15 §8.6 amended).
    expect(css).not.toContain("data-preselected");
    // Compact: the open row's ListTile carries the 3 px leading bar.
    expect(css).toContain(
      '.sb-screen-choose-workout__row[data-open="true"] sb-list-tile'
    );
    // Wide: the open row button carries the 1 px brand rim plus the bar.
    expect(css).toContain(
      '.sb-screen-choose-workout__row[data-open="true"]\n  .sb-screen-choose-workout__wide-row'
    );
    const openRule = css.slice(css.indexOf('[data-open="true"] sb-list-tile'));
    expect(openRule.slice(0, openRule.indexOf("}"))).toContain("var(--color-accent-brand)");
  });

  it(`${PATH} draws the dialog scrim from the overlay token over the live library`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain("var(--color-overlay-scrim)");
    expect(css).toMatch(/position\s*:\s*fixed/);
    expect(css).toContain("inset: 0");
  });

  it(`${PATH} gives the estimate its own surface step on the canvas token`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain("var(--color-bg-canvas)");
    expect(css).toContain("var(--color-bg-surface)");
    expect(css).toContain("var(--color-border-subtle)");
  });

  it(`${PATH} insets the estimate card on the content column and keeps its compact inner padding`, () => {
    const css = stripComments(readCss(PATH));
    const rule = css.slice(css.indexOf(".sb-screen-choose-workout__estimate {"));
    const block = rule.slice(0, rule.indexOf("}"));
    expect(block).toContain("margin-inline: var(--space-4)");
    // Issue #656: no caption row any more, so the card shrinks to the 8 px
    // spacing step and drops the stacked gap the label used to fill.
    expect(block).toContain("padding: var(--space-2)");
    expect(block).not.toContain("gap:");
    // The wide panel keeps the card's 8 px inner padding instead of
    // cancelling the inline padding with the `> *` rule (v0.1.7 report).
    const wide = css.slice(
      css.indexOf(".sb-screen-choose-workout__wide-detail .sb-screen-choose-workout__estimate {")
    );
    expect(wide).not.toBe("");
    expect(wide.slice(0, wide.indexOf("}"))).toContain("padding: var(--space-2)");
  });

  it(`${PATH} sets the repeat stepper and the derived duration in one row with no caption`, () => {
    const css = stripComments(readCss(PATH));
    const setupRule = css.slice(css.indexOf(".sb-screen-choose-workout__setup {"));
    const setupBlock = setupRule.slice(0, setupRule.indexOf("}"));
    expect(setupBlock).toContain("display: flex");
    expect(setupBlock).toContain("flex-wrap: wrap");
    expect(setupBlock).toContain("align-items: flex-start");
    expect(setupBlock).toContain("justify-content: space-between");
    expect(setupBlock).toContain("min-inline-size: 0");
    // The duration sits at the right edge with its text right-aligned; the
    // caption node and rule are gone (operator decision 2026-12-20).
    const derivedRule = css.slice(css.indexOf(".sb-screen-choose-workout__derived {"));
    const derivedBlock = derivedRule.slice(0, derivedRule.indexOf("}"));
    expect(derivedBlock).toContain("margin-inline-start: auto");
    expect(derivedBlock).toContain("text-align: end");
    expect(css).not.toContain("derived-caption");
    // Compact (phone/tablet) uses the screen-title step so the figure stays
    // beside the 190 px Stepper at 390 px; the wide panel uses the metric step.
    const valueRule = css.slice(css.indexOf(".sb-screen-choose-workout__derived-value {"));
    expect(valueRule.slice(0, valueRule.indexOf("}"))).toContain(
      "font-size: var(--type-title-screen)"
    );
    expect(valueRule).toContain(
      '.sb-screen-choose-workout[data-layout="wide"] .sb-screen-choose-workout__derived-value {'
    );
    expect(valueRule.slice(valueRule.indexOf('[data-layout="wide"]'))).toContain(
      "font-size: var(--type-metric-medium)"
    );
  });

  it(`${PATH} gives the wide L01 layout the full width with the 640 px list and a growing detail panel`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(".sb-screen-choose-workout__wide-layout {");
    expect(css).toContain('.sb-screen-choose-workout__wide-layout[data-detail="true"]');
    // v0.1.6 report: the 1152 px cap left ~384 px empty at 1920 on each side.
    // The list keeps its 640 px column; the whole extra width goes to detail.
    expect(css).toContain("grid-template-columns: minmax(0, 640px) minmax(0, 1fr)");
    expect(css).not.toContain("1152px");
    expect(css).not.toContain("margin-inline: auto");
    // The row carries 72 px (v0.1.3: 56 px before) so the thumbnail can sit
    // at the profile's own 326 x 72 aspect instead of a 40 px strip.
    expect(css).toContain("min-block-size: 72px");
    // The analysis 40 px primary grows to the 44 px NFR-63 target floor in
    // the wide detail panel (the PW-01 gate measures the button rect).
    expect(css).toContain("min-block-size: var(--density-target-min)");
  });

  it(`${PATH} has no compact footer bar: the primary sits in the detail block (ISSUE-439)`, () => {
    const css = stripComments(readCss(PATH));
    // The compact/medium footer bar and its full-width primary rule are gone.
    expect(css).not.toContain("choose-workout__footer");
    // The detail's last block: inset on the 16 px content column, full width,
    // on the 44 px target floor.
    const rule = css.slice(css.indexOf(".sb-screen-choose-workout__detail-choose {"));
    const block = rule.slice(0, rule.indexOf("}"));
    expect(block).toContain("margin-inline: var(--space-4)");
    expect(block).toContain("min-block-size: var(--density-target-min)");
    // The compact row is the whole-card tap target (cursor only; the tile
    // contract is untouched).
    const row = css.slice(css.indexOf(".sb-screen-choose-workout__row {"));
    expect(row.slice(0, row.indexOf("}"))).toContain("cursor: pointer");
  });

  it(`${PATH} sizes the wide L01 thumbnail at the profile's own 326 x 72 aspect`, () => {
    const css = stripComments(readCss(PATH));
    const rule = css.slice(css.indexOf(".sb-screen-choose-workout__wide-thumb {"));
    expect(rule).toContain("inline-size: 240px");
    expect(rule).toContain("block-size: auto");
    expect(rule).toContain("aspect-ratio: 326 / 72");
    // The fixed 40 px strip that letterboxed the 326 x 72 scene to 181 x 40
    // is gone.
    expect(rule.slice(0, rule.indexOf("}"))).not.toContain("block-size: 40px");
  });
});
