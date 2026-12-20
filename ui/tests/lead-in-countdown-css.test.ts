// Stylesheet contract for the one shared DSN-14 lead-in countdown
// (v0.1.7 operator report 2026-12-20: the countdown existed twice, in
// Workout.css and FreeRideStart.css; both now mount <sb-lead-in-countdown>
// from ui/src/lib/leadInCountdown.css). Besides the usual token rules this
// file proves the de-duplication itself: the old screen-local lead-in
// selectors are gone and only the shared component defines the lead-in DOM
// and styles.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const COMPONENT_CSS = "src/lib/leadInCountdown.css";
const COMPONENT_TS = "src/lib/leadInCountdown.ts";

function sourceFiles(dir: string): string[] {
  const root = resolve(process.cwd(), dir);
  const out: string[] = [];
  const walk = (current: string): void => {
    for (const entry of readdirSync(current)) {
      const full = join(current, entry);
      if (statSync(full).isDirectory()) {
        walk(full);
      } else if (
        (entry.endsWith(".css") || entry.endsWith(".ts")) &&
        !entry.endsWith(".test.ts") &&
        !entry.endsWith(".generated.ts")
      ) {
        out.push(relative(process.cwd(), full).split("\\").join("/"));
      }
    }
  };
  walk(root);
  return out.sort();
}

describe("shared lead-in countdown stylesheet", () => {
  it(`${COMPONENT_CSS} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(COMPONENT_CSS));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${COMPONENT_CSS} has no width media query and no fixed page width`, () => {
    const css = stripComments(readCss(COMPONENT_CSS));
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${COMPONENT_CSS} has no font-size literal`, () => {
    const css = stripComments(readCss(COMPONENT_CSS));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it(`${COMPONENT_CSS} honours [hidden] explicitly for the host and the track`, () => {
    const css = stripComments(readCss(COMPONENT_CSS));
    expect(css).toContain(".sb-lead-in-countdown[hidden]");
    expect(css).toContain(".sb-lead-in-countdown [hidden]");
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${COMPONENT_CSS} draws the DSN-14 anatomy: caption, 44/600 figure, context, five-segment track`, () => {
    const css = stripComments(readCss(COMPONENT_CSS));
    expect(css).toContain(".sb-lead-in-countdown__caption");
    expect(css).toMatch(/\.sb-lead-in-countdown__caption\s*\{[^}]*font-size:\s*var\(--type-label\)/);
    expect(css).toContain(".sb-lead-in-countdown__figure");
    expect(css).toMatch(
      /\.sb-lead-in-countdown__figure\s*\{[^}]*font-size:\s*var\(--type-metric-large\)/
    );
    expect(css).toMatch(/\.sb-lead-in-countdown__figure\s*\{[^}]*line-height:\s*1\.0909/);
    expect(css).toContain(".sb-lead-in-countdown__context");
    expect(css).toContain(".sb-lead-in-countdown__track");
    expect(css).toContain("grid-template-columns: repeat(5, minmax(0, 1fr))");
    expect(css).toContain('.sb-lead-in-countdown__segment[data-lit="true"]');
    expect(css).toContain("var(--color-accent-brand)");
  });

  it(`${COMPONENT_CSS} carries the surface variant for the free-ride start step`, () => {
    const css = stripComments(readCss(COMPONENT_CSS));
    expect(css).toContain(".sb-lead-in-countdown[surface]");
    expect(css).toMatch(
      /\.sb-lead-in-countdown\[surface\]\s*\{[^}]*background-color:\s*var\(--color-bg-surface\)/
    );
    expect(css).toMatch(
      /\.sb-lead-in-countdown\[surface\]\s*\{[^}]*border-radius:\s*var\(--radius-md\)/
    );
  });

  it(`${COMPONENT_CSS} centres the readout only under the opt-in centered attribute`, () => {
    const css = stripComments(readCss(COMPONENT_CSS));
    // v0.1.8 operator report: "die Zahl bitte zentrieren, nicht linksbuendig".
    expect(css).toMatch(/\.sb-lead-in-countdown\[centered\]\s*\{[^}]*text-align:\s*center/);
    // The default (the paused dialog card) keeps the DSN-14 start alignment:
    // the figure rule itself carries no text-align.
    const figure = /\.sb-lead-in-countdown__figure\s*\{([^}]*)\}/.exec(css);
    if (figure === null) throw new Error("no figure rule");
    expect(figure[1] ?? "").not.toMatch(/text-align/);
    expect(css.match(/text-align\s*:/g) ?? []).toHaveLength(1);
  });

  it("only the free-ride start step opts into the centred countdown", () => {
    const files = sourceFiles("src");
    const withCentered = files.filter((file) => {
      if (!file.endsWith(".ts") || file === COMPONENT_TS) return false;
      return readFileSync(resolve(process.cwd(), file), "utf8").includes("centered: true");
    });
    expect(withCentered).toEqual(["src/screens/FreeRideStart.ts"]);
    const workoutTs = readFileSync(resolve(process.cwd(), "src/screens/Workout.ts"), "utf8");
    expect(workoutTs).not.toContain("centered");
  });
});

describe("one lead-in definition in the component library", () => {
  const files = sourceFiles("src");

  it("no screen keeps the old duplicated lead-in / paused-card selectors", () => {
    const legacy = [
      "sb-screen-workout__paused",
      "sb-screen-workout__lead-in",
      "sb-screen-free-ride-start__lead-in",
      "sb-screen-free-ride-start__countdown-caption",
      "sb-screen-free-ride-start__countdown-figure"
    ];
    for (const file of files) {
      const text = readFileSync(resolve(process.cwd(), file), "utf8");
      for (const fragment of legacy) {
        expect(text.includes(fragment), `${file} still carries ${fragment}`).toBe(false);
      }
    }
  });

  it("only the shared component defines and creates the lead-in track and segments", () => {
    const cssWithTrack = files.filter((file) => {
      if (!file.endsWith(".css")) return false;
      return stripComments(readFileSync(resolve(process.cwd(), file), "utf8")).includes(
        ".sb-lead-in-countdown__track"
      );
    });
    expect(cssWithTrack).toEqual([COMPONENT_CSS]);

    const cssWithSegment = files.filter((file) => {
      if (!file.endsWith(".css")) return false;
      return stripComments(readFileSync(resolve(process.cwd(), file), "utf8")).includes(
        ".sb-lead-in-countdown__segment"
      );
    });
    expect(cssWithSegment).toEqual([COMPONENT_CSS]);

    const tsWithSegment = files.filter((file) => {
      if (!file.endsWith(".ts")) return false;
      return readFileSync(resolve(process.cwd(), file), "utf8").includes(
        "sb-lead-in-countdown__segment"
      );
    });
    expect(tsWithSegment).toEqual([COMPONENT_TS]);
  });

  it("both usage sites mount the shared element, never a local copy", () => {
    const workoutTs = readFileSync(resolve(process.cwd(), "src/screens/Workout.ts"), "utf8");
    const freeRideTs = readFileSync(resolve(process.cwd(), "src/screens/FreeRideStart.ts"), "utf8");
    expect(workoutTs).toContain('document.createElement("sb-lead-in-countdown")');
    expect(freeRideTs).toContain('document.createElement("sb-lead-in-countdown")');
    expect(workoutTs).not.toContain("leadInLit");
    expect(freeRideTs).not.toContain("setInterval");
  });
});
