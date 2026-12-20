// Stylesheet and SVG token contract for the workout profile renderer (UI-08):
// the stylesheet carries no colour literal, every var(--…) resolves in the
// code token set and there is no width media query or fixed page width; the
// SVG string the pure renderer produces names only tokens (zone colours via
// the --zone-z* family, the cadence line via --series-cadence, the axis chrome
// via the colour tokens) and carries no font-size attribute — type steps live
// in the stylesheet classes.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { render } from "../src/ride/WorkoutProfile";
import type { WorkoutProfileDto } from "../src/ipc";
import homeStateFixture from "./fixtures/home-state.json";
import {
  codeTokens,
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars,
  varRefs
} from "./css-contract";

const PATH = "src/ride/WorkoutProfile.css";

interface HomeFixtureShape {
  readonly plannedToday: ReadonlyArray<{ readonly profile: WorkoutProfileDto }>;
}

function fixtureProfile(): WorkoutProfileDto {
  const home = homeStateFixture as unknown as HomeFixtureShape;
  const entry = home.plannedToday[0];
  if (entry === undefined) throw new Error("home fixture carries no planned entry");
  return structuredClone(entry.profile);
}

describe("workout profile stylesheet", () => {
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

  it(`${PATH} keeps the repeat count on the 12 px label step and full-only text on caption`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain("var(--type-label)");
    expect(css).toContain("var(--type-caption)");
    // The watts tick labels (ADR-0008) are the only y-axis labels and share
    // the caption step.
    expect(css).toContain(".sb-workout-profile__axis-label-watts");
  });

  it(`${PATH} highlights the 100 % FTP tick in text.primary semibold`, () => {
    const css = stripComments(readCss(PATH));
    const rule =
      /\.sb-workout-profile__axis-label-watts\[data-ftp="true"\]\s*\{([^}]*)\}/.exec(css)?.[1] ??
      "";
    expect(rule).toContain("fill: var(--color-text-primary)");
    expect(rule).toContain("font-weight: 600");
  });
});

describe("workout profile SVG tokens", () => {
  it("names only tokens and no colour literal in either mode", () => {
    for (const mode of ["thumbnail", "full"] as const) {
      const svg = render(fixtureProfile(), mode).svg;
      expect(colourLiterals(svg), mode).toEqual([]);
      expect(unresolvedVars(svg), mode).toEqual([]);
      expect(svg).not.toContain("font-size=");
      expect(svg).not.toContain("style=");
    }
  });

  it("colours the segments from the zone token family and the chrome from the token set", () => {
    const tokens = codeTokens();
    const svg = render(fixtureProfile(), "full").svg;
    const refs = varRefs(svg);
    const zones = [...svg.matchAll(/<g class="sb-workout-profile__segment"[^>]*data-zone="(z[1-7])"/g)].map(
      (match) => `--zone-${match[1] ?? ""}`
    );
    expect(zones).toHaveLength(7);
    for (const zone of zones) {
      expect(tokens.has(zone), zone).toBe(true);
      expect(refs).toContain(zone);
    }
    expect(refs).toContain("--color-text-secondary");
    expect(refs).toContain("--color-border-subtle");
    expect(refs).toContain("--color-data-grid");
  });

  it("sets the text colours from the stylesheet classes", () => {
    const css = stripComments(readCss(PATH));
    const refs = varRefs(css);
    expect(refs).toContain("--color-text-secondary");
    expect(refs).toContain("--color-text-primary");
  });

  it("draws the cadence line in the series cadence token", () => {
    const dto = fixtureProfile();
    const first = dto.blocks[0];
    const second = dto.blocks[1];
    if (first !== undefined) first.cadenceRpm = 85;
    if (second !== undefined) second.cadenceRpm = 95;
    const svg = render(dto, "full").svg;
    expect(varRefs(svg)).toContain("--series-cadence");
    expect(unresolvedVars(svg)).toEqual([]);
  });

  it("the thumbnail scene has no text element and so nothing below the 12 px floor", () => {
    const svg = render(fixtureProfile(), "thumbnail").svg;
    expect(svg).not.toContain("<text");
    expect(svg).not.toContain("font-size");
  });
});
