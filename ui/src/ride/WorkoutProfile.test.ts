// WorkoutProfile renderer and <sb-workout-profile> tests (UI-08; WKT-03,
// WKT-04, WKT-05, NFR-11).
//
// The token lint scans this file too (it sits under ui/src): no colour literal
// and no custom-property reference in the source — the scene's zone tokens are
// asserted by their name family only (the stylesheet/SVG token contract lives
// in ui/tests/workout-profile-css.test.ts).

import { afterEach, describe, expect, it, vi } from "vitest";
import homeStateFixture from "../../tests/fixtures/home-state.json";
import { t } from "../copy/strings";
import type { ProfileBlockDto, WorkoutProfileDto } from "../ipc";
import { WorkoutProfile, render } from "./WorkoutProfile";

const flush = async (turns = 12): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface HomeFixtureShape {
  readonly plannedToday: ReadonlyArray<{ readonly profile: WorkoutProfileDto }>;
}

function fixtureProfile(): WorkoutProfileDto {
  const home = homeStateFixture as unknown as HomeFixtureShape;
  const entry = home.plannedToday[0];
  if (entry === undefined) throw new Error("home fixture carries no planned entry");
  return structuredClone(entry.profile);
}

function block(overrides: Partial<ProfileBlockDto>): ProfileBlockDto {
  return {
    index: 0,
    label: "Block",
    kind: "steady",
    durationS: 600,
    heightPermille: 700,
    fromPermille: 700,
    toPermille: 700,
    zone: "z2",
    cadenceRpm: null,
    ...overrides
  };
}

function profile(overrides: Partial<WorkoutProfileDto>): WorkoutProfileDto {
  return { blocks: [], repeat: null, ftpW: 200, ...overrides };
}

/** Attribute value of one rendered block rect. */
function rectAttribute(svg: string, index: number, attribute: string): string {
  const pattern = new RegExp(
    `<rect class="sb-workout-profile__block" data-index="${index}"[^>]*?\\s${attribute}="([^"]*)"`
  );
  const match = pattern.exec(svg);
  if (match === null) throw new Error(`no rect ${attribute} for block ${index}`);
  return match[1] ?? "";
}

/** Attribute value of one rendered segment group (e.g. its zone word). */
function segmentAttribute(svg: string, index: number, attribute: string): string {
  const pattern = new RegExp(
    `<g class="sb-workout-profile__segment" data-index="${index}"[^>]*?\\s${attribute}="([^"]*)"`
  );
  const match = pattern.exec(svg);
  if (match === null) throw new Error(`no segment ${attribute} for block ${index}`);
  return match[1] ?? "";
}

/** Text content of every <text> of one class, in document order (tags stripped). */
function textContents(svg: string, className: string): string[] {
  const pattern = new RegExp(`<text class="${className}"[^>]*>([\\s\\S]*?)</text>`, "g");
  return [...svg.matchAll(pattern)].map((match) =>
    (match[1] ?? "")
      .replace(/<[^>]*>/g, " ")
      .replace(/\s+/g, " ")
      .trim()
  );
}

/** Full <text> elements of one class (attributes and inner markup). */
function textElements(svg: string, className: string): string[] {
  const pattern = new RegExp(`<text class="${className}"[^>]*>[\\s\\S]*?</text>`, "g");
  return [...svg.matchAll(pattern)].map((match) => match[0]);
}

/** The watts tick label marked as the 100 % FTP tick, if any. */
function ftpTickText(svg: string): string | null {
  const match =
    /<text class="sb-workout-profile__axis-label-watts" data-ftp="true"[^>]*>([^<]*)<\/text>/.exec(
      svg
    );
  return match?.[1] ?? null;
}

/** Estimated boxes of the time-axis labels (baseline 204), parsed from the SVG. */
function timeAxisLabels(svg: string): Array<{ text: string; left: number; right: number }> {
  const pattern =
    /<text class="sb-workout-profile__axis-label" x="([^"]*)" y="204" text-anchor="([^"]*)">([^<]*)<\/text>/g;
  const labels: Array<{ text: string; left: number; right: number }> = [];
  for (const match of svg.matchAll(pattern)) {
    const x = Number(match[1]);
    const anchor = match[2] ?? "start";
    const text = match[3] ?? "";
    const width = text.length * 7.2;
    const left = anchor === "start" ? x : anchor === "end" ? x - width : x - width / 2;
    labels.push({ text, left, right: left + width });
  }
  return labels;
}

/** The horizontal extent (left x, width) of one rendered block, rect or ramp polygon. */
function blockExtent(svg: string, index: number): { x: number; width: number } {
  if (new RegExp(`<rect class="sb-workout-profile__block" data-index="${index}"`).test(svg)) {
    return {
      x: Number(rectAttribute(svg, index, "x")),
      width: Number(rectAttribute(svg, index, "width"))
    };
  }
  const match = new RegExp(
    `<polygon class="sb-workout-profile__block" data-index="${index}"[^>]*?\\spoints="([^"]*)"`
  ).exec(svg);
  if (match === null) throw new Error(`no block shape for block ${index}`);
  const xs = (match[1] ?? "")
    .trim()
    .split(/\s+/)
    .map((pair) => Number(pair.split(",")[0]));
  const left = Math.min(...xs);
  return { x: left, width: Math.max(...xs) - left };
}

/** The points attribute of one rendered ramp polygon. */
function rampPoints(svg: string, index: number): string {
  const match = new RegExp(
    `<polygon class="sb-workout-profile__block" data-index="${index}"[^>]*?\\spoints="([^"]*)"`
  ).exec(svg);
  if (match === null) throw new Error(`no ramp polygon for block ${index}`);
  return match[1] ?? "";
}

/** The full <title> text of one rendered segment group. */
function segmentTitle(svg: string, index: number): string {
  const pattern = new RegExp(
    `<g class="sb-workout-profile__segment" data-index="${index}"[^>]*><title>([\\s\\S]*?)</title>`
  );
  const match = pattern.exec(svg);
  if (match === null) throw new Error(`no segment title for block ${index}`);
  return (match[1] ?? "")
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'");
}

function countOf(haystack: string, needle: string): number {
  return haystack.split(needle).length - 1;
}

afterEach(() => {
  document.body.replaceChildren();
  vi.unstubAllGlobals();
});

describe("workout profile renderer — purity (WKT-05)", () => {
  it("returns the identical SVG string for the same input", () => {
    const input = fixtureProfile();
    const thumbA = render(input, "thumbnail");
    const thumbB = render(structuredClone(input), "thumbnail");
    const fullA = render(input, "full");
    const fullB = render(structuredClone(input), "full");

    expect(thumbA.svg).toBe(thumbB.svg);
    expect(fullA.svg).toBe(fullB.svg);
    expect(thumbA.mode).toBe("thumbnail");
    expect(fullA.mode).toBe("full");
    expect(thumbA.width).toBe(326);
    expect(thumbA.height).toBe(72);
    // No measured width -> the 358 px phone panel.
    expect(fullA.width).toBe(358);
    expect(fullA.height).toBe(240);
  });

  it("draws the full profile at the measured CSS width, one user unit per pixel", () => {
    const input = fixtureProfile();
    for (const width of [392, 456, 640, 1168] as const) {
      const scene = render(input, "full", width);
      expect(scene.width).toBe(width);
      expect(scene.height).toBe(240);
      expect(scene.svg).toContain(`viewBox="0 0 ${width} 240"`);
      // The plot grows with the panel: the last bar ends on the 8 px right inset.
      const last = input.blocks.length - 1;
      const right =
        Number(rectAttribute(scene.svg, last, "x")) +
        Number(rectAttribute(scene.svg, last, "width"));
      expect(right).toBeCloseTo(width - 8, 2);
    }
  });

  it("renders identically for a repeated width and is pure across widths", () => {
    const input = fixtureProfile();
    expect(render(input, "full", 640).svg).toBe(render(structuredClone(input), "full", 640).svg);
    expect(render(input, "full", 640).svg).not.toBe(render(input, "full", 358).svg);
    // The thumbnail ignores a width argument (fixed 326 x 72 pre-render).
    expect(render(input, "thumbnail", 640)).toEqual(render(input, "thumbnail"));
  });

  it("falls back to the 358 px panel for a missing, zero or non-finite width", () => {
    const input = fixtureProfile();
    for (const width of [undefined, 0, -20, Number.NaN, Number.POSITIVE_INFINITY]) {
      const scene = render(input, "full", width);
      expect(scene.width).toBe(358);
      expect(scene.svg).toContain('viewBox="0 0 358 240"');
    }
  });

  it("does not mutate the DTO it is given", () => {
    const blocks = fixtureProfile().blocks.map((entry) => Object.freeze({ ...entry }));
    const frozen = Object.freeze({
      blocks: Object.freeze(blocks),
      repeat: Object.freeze({ firstIndex: 1, blockCount: 5, times: 3 }),
      ftpW: 200
    }) as unknown as WorkoutProfileDto;

    expect(() => render(frozen, "thumbnail")).not.toThrow();
    expect(() => render(frozen, "full")).not.toThrow();
    expect(() => render(frozen, "full", 640)).not.toThrow();
  });

  it("changes the output when one block's duration changes", () => {
    const base = fixtureProfile();
    const longer = fixtureProfile();
    const target = longer.blocks[0];
    if (target === undefined) throw new Error("fixture block missing");
    target.durationS = 1200;

    const before = render(base, "full").svg;
    const after = render(longer, "full").svg;
    expect(after).not.toBe(before);
    expect(blockExtent(after, 0).width).toBeGreaterThan(blockExtent(before, 0).width);
    // The neighbouring block starts later because the width is proportional.
    expect(blockExtent(after, 1).x).toBeGreaterThan(blockExtent(before, 1).x);
  });

  it("changes the output when one block's target changes", () => {
    const base = fixtureProfile();
    const harder = fixtureProfile();
    const target = harder.blocks[1];
    if (target === undefined) throw new Error("fixture block missing");
    target.heightPermille = 1000;

    const before = render(base, "thumbnail").svg;
    const after = render(harder, "thumbnail").svg;
    expect(after).not.toBe(before);
    expect(Number(rectAttribute(after, 1, "height"))).toBeGreaterThan(
      Number(rectAttribute(before, 1, "height"))
    );
    expect(Number(rectAttribute(after, 1, "y"))).toBeLessThan(
      Number(rectAttribute(before, 1, "y"))
    );
    // Height is geometry only: the block keeps its DTO zone word and colour.
    expect(segmentAttribute(before, 1, "data-zone")).toBe("z3");
    expect(segmentAttribute(after, 1, "data-zone")).toBe("z3");
    expect(rectAttribute(after, 1, "fill")).toBe(rectAttribute(before, 1, "fill"));
  });

  it("stays inside 100 ms for a large profile (NFR-11 render-cost check)", () => {
    const blocks: ProfileBlockDto[] = [];
    for (let i = 0; i < 60; i += 1) {
      blocks.push(
        block({
          index: i,
          label: `Block ${i + 1}`,
          kind: i % 2 === 0 ? "work" : "recovery",
          durationS: 60 + (i % 5) * 30,
          heightPermille: 500 + (i % 7) * 100,
          cadenceRpm: i % 3 === 0 ? 90 : null
        })
      );
    }
    const big = profile({ blocks });
    render(big, "full", 1168); // warm up the JIT

    const started = performance.now();
    const scene = render(big, "full", 1168);
    const elapsed = performance.now() - started;

    expect(scene.svg.length).toBeGreaterThan(0);
    expect(elapsed).toBeLessThan(100);
  });
});

describe("workout profile renderer — thumbnail (WKT-03, §8.3)", () => {
  it("carries no axis or legend text at all", () => {
    const svg = render(fixtureProfile(), "thumbnail").svg;

    expect(svg).toContain("<svg");
    expect(svg).not.toContain("<text");
    expect(svg).not.toContain("axis-label");
    expect(svg).not.toContain("segment-label");
    expect(svg).not.toContain("legend");
    expect(svg).not.toContain("00:00");
    // Block labels may live in <title> (accessible name), never as drawn text.
    expect(textContents(svg, "sb-workout-profile__segment-label")).toEqual([]);
  });

  it("draws one block per DTO block in its zone token and the repeat grouping", () => {
    const svg = render(fixtureProfile(), "thumbnail").svg;

    expect(countOf(svg, 'class="sb-workout-profile__block"')).toBe(7);
    // The fixture blocks' contracted zone words: z2 / z3 / z2 / z3 / z2 / z3 / z1.
    expect(svg).toContain('data-zone="z2"');
    expect(svg).toContain('data-zone="z3"');
    expect(svg).toContain('data-zone="z1"');
    expect(svg).toContain("--zone-z");
    expect(countOf(svg, "sb-workout-profile__repeat-bracket")).toBe(1);
    // The count text belongs to the full profile, not the thumbnail.
    expect(svg).not.toContain(t("components.workoutProfile.repeatPrefix"));
  });

  it("omits the repeat bracket when the profile has no repeat group", () => {
    const svg = render(profile({ blocks: [block({ index: 0 })] }), "thumbnail").svg;
    expect(countOf(svg, "sb-workout-profile__repeat-bracket")).toBe(0);
    expect(svg).toContain('class="sb-workout-profile__block"');
  });
});

describe("workout profile renderer — full profile (WKT-04)", () => {
  it("draws a vertical rule at every internal interval boundary behind the bars and no x tick marks", () => {
    const fixture = fixtureProfile();
    const svg = render(fixture, "full").svg;
    // Operator report 2026-12-20: the interval rules are back; the short
    // white ticks at every workout change on the x axis are gone.
    expect(countOf(svg, "sb-workout-profile__boundary")).toBe(fixture.blocks.length - 1);
    expect(countOf(svg, "sb-workout-profile__tick")).toBe(0);
    expect(svg).not.toContain('class="sb-workout-profile__tick');
    // The rules sit behind the bars (the first boundary precedes the first bar).
    expect(svg.indexOf("sb-workout-profile__boundary")).toBeLessThan(
      svg.indexOf('class="sb-workout-profile__block"')
    );

    const single = render(profile({ blocks: [block({ index: 0 })] }), "full").svg;
    expect(countOf(single, "sb-workout-profile__boundary")).toBe(0);
    expect(countOf(single, "sb-workout-profile__tick")).toBe(0);
  });

  it("carries the repeat bracket over exactly the DTO's span, with its count", () => {
    const svg = render(fixtureProfile(), "full").svg;
    const x1 = rectAttribute(svg, 1, "x");
    const lastX = rectAttribute(svg, 5, "x");
    const lastWidth = rectAttribute(svg, 5, "width");
    const x2 = String(Math.round((Number(lastX) + Number(lastWidth)) * 100) / 100);

    expect(svg).toContain(
      `class="sb-workout-profile__repeat-bracket" d="M ${x1} 25 V 18 H ${x2} V 25"`
    );
    expect(textContents(svg, "sb-workout-profile__repeat-count")).toEqual([
      `${t("components.workoutProfile.repeatPrefix")}3`
    ]);

    const changed = fixtureProfile();
    if (changed.repeat !== null) changed.repeat.times = 4;
    expect(render(changed, "full").svg).toContain(
      `>${t("components.workoutProfile.repeatPrefix")}4<`
    );
  });

  it("carries the time axis, the watts axis and the segment labels", () => {
    const svg = render(fixtureProfile(), "full").svg;

    const timeLabels = textContents(svg, "sb-workout-profile__axis-label");
    expect(timeLabels).toContain("00:00");
    expect(timeLabels).toContain("50:00");
    // Crowded interior boundaries are stripped instead of touching.
    expect(timeLabels).not.toContain("10:00");
    expect(timeLabels).not.toContain("44:00");
    // Only time labels use the axis-label class now — no % FTP text anywhere.
    for (const label of timeLabels) expect(label).not.toContain("%");

    // Watts only on the left; no percentage column.
    expect(textContents(svg, "sb-workout-profile__axis-label-watts")).toEqual([
      "0 W",
      "50 W",
      "100 W",
      "150 W",
      "200 W"
    ]);
    expect(svg).not.toMatch(/<text[^>]*>[^<]*%[^<]*<\/text>/);

    // Gridlines are horizontal only: one per tick above the baseline (4).
    expect(countOf(svg, "sb-workout-profile__gridline")).toBe(4);
    expect(countOf(svg, "sb-workout-profile__boundary")).toBe(6);
    expect(countOf(svg, "sb-workout-profile__tick")).toBe(0);

    // A label that fits (wrapped to two lines) prints; a narrow block keeps
    // its label as the segment <title>.
    const segmentLabels = textContents(svg, "sb-workout-profile__segment-label");
    expect(segmentLabels).toContain("Warm-up");
    expect(segmentLabels).toContain("10 min at 90 %");
    expect(segmentLabels).not.toContain("Cool-down");
    expect(svg).toContain("<title>Cool-down</title>");
  });

  it("marks the 100 % FTP tick on the watts axis and highlights only that one", () => {
    const svg = render(fixtureProfile(), "full").svg;
    expect(ftpTickText(svg)).toBe("200 W");
    expect(countOf(svg, 'data-ftp="true"')).toBe(1);

    // A changed FTP moves the highlight to the new 100 % value.
    const raised = fixtureProfile();
    raised.ftpW = 300;
    const raisedSvg = render(raised, "full").svg;
    expect(ftpTickText(raisedSvg)).toBe("300 W");
    expect(countOf(raisedSvg, 'data-ftp="true"')).toBe(1);

    // A raised ceiling keeps the 100 % tick marked at its own height.
    const above = render(
      profile({ ftpW: 225, blocks: [block({ index: 0, durationS: 600, heightPermille: 1300 })] }),
      "full"
    ).svg;
    expect(ftpTickText(above)).toBe("225 W");
  });

  it("places time labels greedily so none touch or leave the plot", () => {
    // A dense plan of 12 short blocks: every boundary is a candidate, only
    // the ones that fit are labelled.
    const blocks: ProfileBlockDto[] = [];
    for (let i = 0; i < 12; i += 1) {
      blocks.push(block({ index: i, label: `Block ${i + 1}`, durationS: 30 }));
    }
    const svg = render(profile({ blocks }), "full").svg;
    const labels = timeAxisLabels(svg);

    expect(labels.length).toBeGreaterThanOrEqual(2);
    expect(labels[0]?.text).toBe("00:00");
    expect(labels.at(-1)?.text).toBe("06:00");
    // Estimated boxes keep a gap to their neighbour and stay inside the plot
    // (56 .. 350 user units at the 358 px panel).
    for (let i = 1; i < labels.length; i += 1) {
      const previous = labels[i - 1];
      const current = labels[i];
      if (previous === undefined || current === undefined) continue;
      expect(current.left - previous.right).toBeGreaterThanOrEqual(10);
    }
    for (const label of labels) {
      expect(label.left).toBeGreaterThanOrEqual(56);
      expect(label.right).toBeLessThanOrEqual(350);
    }
  });

  it("keeps one label for a degenerate single block without duration", () => {
    const svg = render(
      profile({ blocks: [block({ index: 0, durationS: 0 })] }),
      "full"
    ).svg;
    const labels = timeAxisLabels(svg);
    expect(labels.map((label) => label.text)).toEqual(["00:00"]);
    expect(svg).not.toContain("NaN");
  });

  it("raises the watts ceiling to the next 25 % step for a target above 100 %", () => {
    const onRaster = render(
      profile({ blocks: [block({ index: 0, durationS: 600, heightPermille: 1250 })] }),
      "full"
    ).svg;
    // 125 % is already a 25 % multiple: the ceiling stays at 125 %.
    expect(textContents(onRaster, "sb-workout-profile__axis-label-watts")).toEqual([
      "0 W",
      "50 W",
      "100 W",
      "150 W",
      "200 W",
      "250 W"
    ]);
    expect(ftpTickText(onRaster)).toBe("200 W");
    expect(textContents(onRaster, "sb-workout-profile__axis-label")).toEqual([
      "00:00",
      "10:00"
    ]);

    const above = render(
      profile({ blocks: [block({ index: 0, durationS: 600, heightPermille: 1300 })] }),
      "full"
    ).svg;
    // 130 % rounds up to a 150 % ceiling: ticks every 25 % up to 150 %.
    expect(textContents(above, "sb-workout-profile__axis-label-watts")).toEqual([
      "0 W",
      "50 W",
      "100 W",
      "150 W",
      "200 W",
      "250 W",
      "300 W"
    ]);
    expect(textContents(above, "sb-workout-profile__axis-label")).toEqual(["00:00", "10:00"]);
  });

  it("labels the tick heights in watts only from the DTO's ftpW (ADR-0008)", () => {
    const svg = render(fixtureProfile(), "full").svg;
    // Fixture ftpW is 200; ceiling 100 % -> ticks every 250 per-mille.
    expect(textContents(svg, "sb-workout-profile__axis-label-watts")).toEqual([
      "0 W",
      "50 W",
      "100 W",
      "150 W",
      "200 W"
    ]);
    // The single watts column is right-anchored 6 px left of the 56 px axis.
    for (const element of textElements(svg, "sb-workout-profile__axis-label-watts")) {
      expect(element).toContain('x="50"');
      expect(element).toContain('text-anchor="end"');
    }
    // No % FTP labels beside it any more.
    expect(svg).not.toContain(">0 %<");
    expect(svg).not.toContain(">100 %<");
    expect(svg).not.toMatch(/<text class="sb-workout-profile__axis-label-watts"[^>]*>[^<]*%[^<]*<\/text>/);
  });

  it("labels a 150 W FTP in 25 % steps with 100 % always present and highlighted", () => {
    const svg = render(
      profile({ ftpW: 150, blocks: [block({ index: 0, durationS: 600, heightPermille: 800 })] }),
      "full"
    ).svg;
    expect(textContents(svg, "sb-workout-profile__axis-label-watts")).toEqual([
      "0 W",
      "38 W",
      "75 W",
      "113 W",
      "150 W"
    ]);
    expect(ftpTickText(svg)).toBe("150 W");
    expect(textContents(svg, "sb-workout-profile__axis-label")).toEqual([
      "00:00",
      "10:00"
    ]);
  });

  it("relabels watts for a changed FTP without moving the heights", () => {
    const base = fixtureProfile();
    const raised = fixtureProfile();
    raised.ftpW = 300;

    const before = render(base, "full").svg;
    const after = render(raised, "full").svg;

    expect(textContents(before, "sb-workout-profile__axis-label-watts")).toEqual([
      "0 W",
      "50 W",
      "100 W",
      "150 W",
      "200 W"
    ]);
    expect(textContents(after, "sb-workout-profile__axis-label-watts")).toEqual([
      "0 W",
      "75 W",
      "150 W",
      "225 W",
      "300 W"
    ]);
    // Heights and the time labels are unchanged: the FTP only relabels watts.
    expect(textContents(after, "sb-workout-profile__axis-label")).toEqual(
      textContents(before, "sb-workout-profile__axis-label")
    );
    expect(rectAttribute(after, 1, "height")).toBe(rectAttribute(before, 1, "height"));
    expect(ftpTickText(before)).toBe("200 W");
    expect(ftpTickText(after)).toBe("300 W");
  });

  it("rounds watts half-up and scales with a raised ceiling", () => {
    const svg = render(
      profile({
        ftpW: 225,
        blocks: [block({ index: 0, durationS: 600, heightPermille: 1250 })]
      }),
      "full"
    ).svg;
    // Ceiling 1250 per-mille -> ticks every 250: 56.25 -> 56 W, 112.5 -> 113 W,
    // 168.75 -> 169 W, 225 W, 281.25 -> 281 W.
    expect(textContents(svg, "sb-workout-profile__axis-label-watts")).toEqual([
      "0 W",
      "56 W",
      "113 W",
      "169 W",
      "225 W",
      "281 W"
    ]);
    expect(ftpTickText(svg)).toBe("225 W");
  });

  it("omits the y labels when ftpW is zero or non-finite and keeps the axis rules", () => {
    const svg = render(
      profile({ ftpW: 0, blocks: [block({ index: 0, heightPermille: 900 })] }),
      "full"
    ).svg;
    expect(textContents(svg, "sb-workout-profile__axis-label-watts")).toEqual([]);
    expect(svg).not.toContain("0 W");
    expect(svg).not.toContain("W</text>");
    expect(svg).not.toContain("data-ftp");
    expect(textContents(svg, "sb-workout-profile__axis-label")).toEqual(["00:00", "10:00"]);
    expect(countOf(svg, 'class="sb-workout-profile__axis"')).toBe(2);
    expect(countOf(svg, "sb-workout-profile__gridline")).toBe(4);

    // A non-finite / missing ftpW is treated the same way.
    for (const ftpW of [Number.NaN, undefined as unknown as number]) {
      const defensive = render(
        profile({ ftpW, blocks: [block({ index: 0 })] }),
        "full"
      ).svg;
      expect(textContents(defensive, "sb-workout-profile__axis-label-watts")).toEqual([]);
      expect(defensive).not.toContain("data-ftp");
    }
  });

  it("draws no W axis in the thumbnail", () => {
    const svg = render(fixtureProfile(), "thumbnail").svg;
    expect(svg).not.toContain("axis-label-watts");
    expect(svg).not.toContain(" W<");
  });

  it("renders an empty profile without NaN or text-axis errors", () => {
    const empty = profile({ blocks: [] });
    for (const mode of ["thumbnail", "full"] as const) {
      const svg = render(empty, mode).svg;
      expect(svg).toContain("<svg");
      expect(svg).not.toContain("NaN");
      expect(svg).not.toContain("undefined");
      expect(countOf(svg, 'class="sb-workout-profile__block"')).toBe(0);
    }
  });

  it("escapes DTO text in labels and titles", () => {
    const svg = render(
      profile({
        blocks: [block({ index: 0, label: 'A <B> & "C"', durationS: 3600 })]
      }),
      "full"
    ).svg;
    expect(svg).toContain("<title>A &lt;B&gt; &amp; &quot;C&quot;</title>");
    expect(svg).toContain(">A &lt;B&gt; &amp; &quot;C&quot;</tspan>");
  });

  it("ignores an out-of-range repeat span instead of drawing a broken bracket", () => {
    const svg = render(
      profile({
        blocks: [block({ index: 0 })],
        repeat: { firstIndex: 5, blockCount: 2, times: 3 }
      }),
      "full"
    ).svg;
    expect(countOf(svg, "sb-workout-profile__repeat-bracket")).toBe(0);
    expect(svg).not.toContain("NaN");
  });
});

describe("workout profile renderer — segment labels on one line", () => {
  it("puts two narrow single-word labels ('Duration', 'Trapez') side by side on one line", () => {
    // Two 200 s blocks in a 172 px panel: 54 px bars, narrower than "Duration"
    // (57.6 estimated), so the first label overhangs and the second one shifts
    // inside its block to keep the 6 px gap — both stay on one line.
    const svg = render(
      profile({
        blocks: [
          block({ index: 0, label: "Duration", durationS: 200 }),
          block({ index: 1, label: "Trapez", durationS: 200 })
        ]
      }),
      "full",
      172
    ).svg;
    const labels = textContents(svg, "sb-workout-profile__segment-label");
    expect(labels).toEqual(["Duration", "Trapez"]);
    const elements = textElements(svg, "sb-workout-profile__segment-label");
    expect(elements).toHaveLength(2);
    for (const element of elements) {
      // One line: no second wrapped tspan (dy 12).
      expect(element).not.toContain('dy="12"');
      expect(countOf(element, "<tspan")).toBe(1);
    }
  });

  it("wraps a multi-word label inside its block and drops what still does not fit", () => {
    const svg = render(fixtureProfile(), "full").svg;
    const wrapped = textElements(svg, "sb-workout-profile__segment-label").filter((element) =>
      element.includes('dy="12"')
    );
    expect(wrapped.length).toBeGreaterThan(0);
    // The narrow 10 % cool-down block keeps its label as <title>.
    expect(textContents(svg, "sb-workout-profile__segment-label")).not.toContain("Cool-down");
    expect(svg).toContain("<title>Cool-down</title>");
  });

  it("widens the labels' fit with the panel (single line at a 1200 px panel)", () => {
    const svg = render(fixtureProfile(), "full", 1168).svg;
    const elements = textElements(svg, "sb-workout-profile__segment-label");
    // Every printed label sits on one line when the plot is 1104 px wide; the
    // two 120 s blocks still keep their label as <title> (86.4 px of text in a
    // 44 px bar).
    expect(elements.every((element) => !element.includes('dy="12"'))).toBe(true);
    expect(textContents(svg, "sb-workout-profile__segment-label")).toEqual([
      "Warm-up",
      "10 min at 90 %",
      "10 min at 90 %",
      "10 min at 90 %",
      "Cool-down"
    ]);
  });
});

describe("workout profile renderer — cadence line", () => {
  it("draws no cadence element when no block carries a cadence", () => {
    const svg = render(fixtureProfile(), "full").svg;
    expect(svg).not.toContain("sb-workout-profile__cadence");
  });

  it("connects a run of cadence blocks as one polyline in the cadence token", () => {
    const dto = fixtureProfile();
    for (const position of [1, 2, 3]) {
      const entry = dto.blocks[position];
      if (entry !== undefined) entry.cadenceRpm = position === 2 ? 60 : 90;
    }
    const svg = render(dto, "full").svg;

    expect(countOf(svg, '<polyline class="sb-workout-profile__cadence"')).toBe(1);
    expect(svg).toContain("--series-cadence");
    expect(countOf(svg, "sb-workout-profile__cadence-point")).toBe(0);

    const points =
      /<polyline class="sb-workout-profile__cadence"[^>]*?\spoints="([^"]*)"/.exec(svg)?.[1] ?? "";
    expect(points.split(" ")).toHaveLength(3);
    // 60 rpm sits lower on the plot than 90 rpm.
    const ys = points.split(" ").map((pair) => Number(pair.split(",")[1] ?? NaN));
    expect(ys[1]).toBeGreaterThan(ys[0] ?? NaN);
  });

  it("breaks the line at a block without a cadence and marks a lone one with a dot", () => {
    const dto = fixtureProfile();
    const first = dto.blocks[0];
    const third = dto.blocks[2];
    if (first !== undefined) first.cadenceRpm = 90;
    if (third !== undefined) third.cadenceRpm = 95;
    const svg = render(dto, "full").svg;

    expect(countOf(svg, "sb-workout-profile__cadence\"")).toBe(0);
    expect(countOf(svg, "sb-workout-profile__cadence-point")).toBe(2);
  });
});

describe("workout profile renderer — zone colours from the DTO (ANA-11)", () => {
  it("colours one block per zone from its DTO zone word and zone token", () => {
    const zones = ["z1", "z2", "z3", "z4", "z5", "z6", "z7"] as const;
    const blocks = zones.map((zone, index) =>
      block({ index, label: `Zone ${index + 1}`, zone, durationS: 600, heightPermille: 700 })
    );
    const svg = render(profile({ blocks }), "thumbnail").svg;

    zones.forEach((zone, index) => {
      const token = `--zone-${zone}`;
      expect(segmentAttribute(svg, index, "data-zone")).toBe(zone);
      expect(rectAttribute(svg, index, "fill")).toContain(token);
      expect(rectAttribute(svg, index, "fill-opacity")).toBe("0.4");
      // No rim in a second colour: the bar is its fill alone (operator report
      // 2026-12-19 — a contrasting stroke overlaid itself across red bars).
      expect(rectAttribute(svg, index, "stroke")).toBe("none");
    });
  });

  it("takes the zone word from the DTO instead of deriving it from heightPermille", () => {
    const cases: ReadonlyArray<readonly [number, string]> = [
      [100, "z7"],
      [900, "z1"],
      [1500, "z2"]
    ];
    for (const [heightPermille, zone] of cases) {
      const svg = render(
        profile({ blocks: [block({ index: 0, heightPermille, zone })] }),
        "thumbnail"
      ).svg;
      expect(segmentAttribute(svg, 0, "data-zone")).toBe(zone);
      expect(rectAttribute(svg, 0, "fill")).toContain(`--zone-${zone}`);
    }
  });

  it("falls back to the neutral border token for an unknown zone word", () => {
    const svg = render(
      profile({ blocks: [block({ index: 0, zone: "z9" })] }),
      "thumbnail"
    ).svg;
    expect(segmentAttribute(svg, 0, "data-zone")).toBe("z9");
    expect(rectAttribute(svg, 0, "fill")).toContain("--color-border-strong");
    expect(rectAttribute(svg, 0, "stroke")).toBe("none");
    expect(svg).not.toContain("undefined");
  });
});

describe("<sb-workout-profile> element", () => {
  it("renders the thumbnail by default and re-renders on mode and profile changes", async () => {
    const element = document.createElement("sb-workout-profile") as WorkoutProfile;
    document.body.append(element);

    element.profile = fixtureProfile();
    await flush();

    expect(element.classList.contains("sb-workout-profile")).toBe(true);
    expect(element.getAttribute("data-mode")).toBe("thumbnail");
    expect(element.profile.blocks).toHaveLength(7);
    expect(element.profile.ftpW).toBe(200);
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 326 72");
    expect(element.querySelectorAll(".sb-workout-profile__block")).toHaveLength(7);
    expect(element.querySelectorAll("text")).toHaveLength(0);

    element.mode = "full";
    await flush();

    expect(element.getAttribute("data-mode")).toBe("full");
    expect(element.getAttribute("mode")).toBe("full");
    // No layout in the test DOM (clientWidth 0) -> the 358 px panel fallback.
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 358 240");
    expect(element.querySelectorAll(".sb-workout-profile__block")).toHaveLength(7);
    expect(element.querySelectorAll("text").length).toBeGreaterThan(0);
    expect(element.querySelector(".sb-workout-profile__repeat-count")?.textContent).toBe(
      `${t("components.workoutProfile.repeatPrefix")}3`
    );

    const changed = fixtureProfile();
    const target = changed.blocks[1];
    if (target !== undefined) target.zone = "z5";
    element.profile = changed;
    await flush();
    expect(element.querySelectorAll('.sb-workout-profile__segment[data-zone="z5"]')).toHaveLength(
      1
    );

    element.mode = "thumbnail";
    await flush();
    expect(element.querySelectorAll("text")).toHaveLength(0);
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 326 72");
  });

  it("draws the full profile at the measured host width", async () => {
    const element = document.createElement("sb-workout-profile") as WorkoutProfile;
    Object.defineProperty(element, "clientWidth", { configurable: true, get: () => 640 });
    element.mode = "full";
    element.profile = fixtureProfile();
    document.body.append(element);
    await flush();

    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 640 240");
    // Wider plot: the last bar ends on the 632 px right inset.
    const rects = element.querySelectorAll(".sb-workout-profile__block");
    const last = rects[rects.length - 1] as SVGRectElement;
    expect(Number(last.getAttribute("x")) + Number(last.getAttribute("width"))).toBeCloseTo(632, 2);

    // The thumbnail stays the fixed 326 x 72 scene regardless of the host.
    element.mode = "thumbnail";
    await flush();
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 326 72");
  });

  it("re-renders the full profile when the ResizeObserver reports a new width", async () => {
    const callbacks: Array<() => void> = [];
    class StubResizeObserver {
      private readonly callback: () => void;
      constructor(callback: () => void) {
        this.callback = callback;
        callbacks.push(callback);
      }
      observe(): void {
        // The browser fires the initial size right after observe.
        this.callback();
      }
      disconnect(): void {
        /* nothing to release in the stub */
      }
      unobserve(): void {
        /* nothing to release in the stub */
      }
    }
    vi.stubGlobal("ResizeObserver", StubResizeObserver);

    let width = 488;
    const element = document.createElement("sb-workout-profile") as WorkoutProfile;
    Object.defineProperty(element, "clientWidth", { configurable: true, get: () => width });
    element.mode = "full";
    element.profile = fixtureProfile();
    document.body.append(element);
    await flush();

    expect(callbacks).toHaveLength(1);
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 488 240");

    width = 1168;
    for (const callback of callbacks) callback();
    await flush();
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 1168 240");

    // The same width again is a no-op (no needless re-render).
    const before = element.innerHTML;
    width = 1168;
    for (const callback of callbacks) callback();
    await flush();
    expect(element.innerHTML).toBe(before);

    // A resize while the element is in thumbnail mode does not re-render the
    // text-free scene; the next switch to full picks up the new width.
    element.mode = "thumbnail";
    await flush();
    width = 640;
    for (const callback of callbacks) callback();
    await flush();
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 326 72");
    element.mode = "full";
    await flush();
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 640 240");
  });

  it("falls back to an empty profile when assigned null", async () => {
    const element = document.createElement("sb-workout-profile") as WorkoutProfile;
    element.profile = fixtureProfile();
    document.body.append(element);
    await flush();
    expect(element.querySelectorAll(".sb-workout-profile__block")).toHaveLength(7);

    element.profile = null as unknown as WorkoutProfileDto;
    await flush();
    expect(element.profile).toEqual({ blocks: [], repeat: null, ftpW: 0 });
    expect(element.querySelectorAll(".sb-workout-profile__block")).toHaveLength(0);
  });

  it("draws without a ResizeObserver where the runtime has none", async () => {
    vi.stubGlobal("ResizeObserver", undefined);
    const element = document.createElement("sb-workout-profile") as WorkoutProfile;
    element.mode = "full";
    element.profile = fixtureProfile();
    document.body.append(element);
    await flush();
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 358 240");
  });

  it("takes mode from the attribute when it is set before connection", async () => {
    const element = document.createElement("sb-workout-profile") as WorkoutProfile;
    element.setAttribute("mode", "full");
    element.profile = fixtureProfile();
    document.body.append(element);
    await flush();

    expect(element.mode).toBe("full");
    expect(element.getAttribute("data-mode")).toBe("full");
    expect(element.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 358 240");
    expect(element.querySelector(".sb-workout-profile__repeat-bracket")).not.toBeNull();
  });

  it("renders two hosts with the same profile identically", async () => {
    const first = document.createElement("sb-workout-profile") as WorkoutProfile;
    const second = document.createElement("sb-workout-profile") as WorkoutProfile;
    first.mode = "full";
    second.mode = "full";
    first.profile = fixtureProfile();
    second.profile = fixtureProfile();
    document.body.append(first, second);
    await flush();

    expect(first.innerHTML).toBe(second.innerHTML);
    expect(first.innerHTML).toContain("sb-workout-profile__repeat-bracket");
  });
});

describe("workout profile renderer — ramps (ISSUE-324)", () => {
  // A 55 → 70 % warm-up (600 s) beside a 90 % steady block (600 s), FTP 225 W:
  // the profile draws the ramp as a slanted polygon from 550 to 700 per-mille
  // and keeps the steady block the stepped rect at its height.
  function rampProfile(): WorkoutProfileDto {
    return profile({
      ftpW: 225,
      blocks: [
        block({
          index: 0,
          label: "Warm-up",
          kind: "warmup",
          durationS: 600,
          heightPermille: 625,
          fromPermille: 550,
          toPermille: 700,
          zone: "z2"
        }),
        block({
          index: 1,
          label: "Work",
          kind: "work",
          durationS: 600,
          heightPermille: 900,
          fromPermille: 900,
          toPermille: 900,
          zone: "z3"
        })
      ]
    });
  }

  it("draws a ramp as a polygon from its start height to its end height, not as a flat mean step", () => {
    const svg = render(rampProfile(), "full").svg;
    // Full 358 px panel: plotLeft 56, plotRight 350 (width 294), plotTop 28,
    // plotBottom 190 (height 162), 1000 ‰ ceiling. Each 600 s block is 147 px
    // wide: block 0 spans x 56 … 203. 55 % = 89.1 px → top 100.9; 70 % =
    // 113.4 px → top 76.6. The mean 625 ‰ (101.25 px) is NOT drawn.
    expect(rampPoints(svg, 0)).toBe("56,190 56,100.9 203,76.6 203,190");
    expect(segmentAttribute(svg, 0, "data-ramp")).toBe("true");
    // The steady block stays the stepped rect at its 90 % height.
    expect(svg).toContain('<rect class="sb-workout-profile__block" data-index="1"');
    expect(rectAttribute(svg, 1, "y")).toBe("44.2");
    expect(rectAttribute(svg, 1, "height")).toBe("145.8");
    // The ramp's mean height is not drawn as a bar.
    expect(svg).not.toContain('<rect class="sb-workout-profile__block" data-index="0"');
  });

  it("names a ramp's endpoints in its accessible title and keeps a steady block's plain label", () => {
    const svg = render(rampProfile(), "full").svg;
    expect(segmentTitle(svg, 0)).toBe("Warm-up · 55–70 %");
    expect(segmentTitle(svg, 1)).toBe("Work");
  });

  it("draws the same ramp geometry in the thumbnail (geometry only, no text)", () => {
    const svg = render(rampProfile(), "thumbnail").svg;
    // Thumbnail 326 x 72: plotLeft 2, plotRight 324 (width 322), plotTop 8,
    // plotBottom 68 (height 60). Each 600 s block is 161 px: block 0 spans
    // x 2 … 163. 55 % = 33 px → top 35; 70 % = 42 px → top 26.
    expect(rampPoints(svg, 0)).toBe("2,68 2,35 163,26 163,68");
    expect(svg).not.toContain("<text");
  });

  it("keeps a descending ramp's direction", () => {
    const descending = profile({
      blocks: [
        block({
          index: 0,
          label: "Recovery",
          kind: "recovery",
          heightPermille: 625,
          fromPermille: 700,
          toPermille: 550,
          zone: "z2"
        })
      ]
    });
    const points = rampPoints(render(descending, "full").svg, 0)
      .split(" ")
      .map((pair) => pair.split(",").map(Number));
    // Left top (index 1) sits higher on the chart (smaller y) than the right top.
    expect(points[1]?.[1]).toBeLessThan(points[2]?.[1] ?? NaN);
  });

  it("raises the watts axis ceiling to a ramp's end height", () => {
    const rising = profile({
      ftpW: 200,
      blocks: [
        block({
          index: 0,
          label: "Sprint ramp",
          kind: "work",
          heightPermille: 1200,
          fromPermille: 1100,
          toPermille: 1300,
          zone: "z5"
        })
      ]
    });
    const labels = textContents(render(rising, "full").svg, "sb-workout-profile__axis-label-watts");
    // The 1300 ‰ end needs the 1500 ‰ ceiling: at FTP 200 the ticks run to
    // 300 W. With the mean (1200 ‰) alone the ceiling would stop at 1250 ‰.
    expect(labels).toEqual(["0 W", "50 W", "100 W", "150 W", "200 W", "250 W", "300 W"]);
  });

  it("renders the home fixture's Sweet Spot warm-up as a ramp (the starter's 60 → 72 %)", () => {
    const svg = render(fixtureProfile(), "full").svg;
    expect(segmentAttribute(svg, 0, "data-ramp")).toBe("true");
    expect(segmentTitle(svg, 0)).toBe("Warm-up · 60–72 %");
    expect(rampPoints(svg, 0).startsWith("56,190 ")).toBe(true);
  });
});

describe("WorkoutProfile edge paths", () => {
  it("renders a profile without a block array as an empty scene", () => {
    const scene = render({ blocks: null } as unknown as WorkoutProfileDto, "full");
    expect(scene.svg).toContain("<svg");
    expect(scene.svg).not.toContain("sb-workout-profile__block");
  });

  it("tolerates missing block fields, a zero-duration block and a blank label", () => {
    const odd: ProfileBlockDto[] = [
      block({
        index: 0,
        label: null as unknown as string,
        kind: null as unknown as string,
        zone: null as unknown as string,
        durationS: 600,
        heightPermille: Number.NaN,
        fromPermille: Number.NaN,
        toPermille: Number.NaN
      }),
      block({
        index: 1,
        label: "   ",
        durationS: 0,
        heightPermille: 800,
        fromPermille: 800,
        toPermille: 800
      }),
      block({
        index: 2,
        label: "",
        durationS: "x" as unknown as number,
        heightPermille: 800,
        fromPermille: 800,
        toPermille: 800
      })
    ];
    const scene = render(profile({ blocks: odd }), "full");
    expect(scene.svg).toContain("sb-workout-profile__block");
    expect(scene.svg).not.toContain("znull");
  });

  it("drops a repeat bracket with a non-integer span and wraps a long single-word label", () => {
    const blocks = [
      block({ index: 0, label: "Warm-up", durationS: 300 }),
      block({ index: 1, label: "Supercalifragilistic", durationS: 1200 }),
      block({ index: 2, label: "Recovery spin", durationS: 120 })
    ];
    const broken = render(
      profile({ blocks, repeat: { firstIndex: 0.5, blockCount: 2, times: 3 } as unknown as WorkoutProfileDto["repeat"] }),
      "full"
    );
    expect(broken.svg).toContain("sb-workout-profile__block");
    const misplaced = render(
      profile({ blocks, repeat: { firstIndex: 9, blockCount: 2, times: 3 } as unknown as WorkoutProfileDto["repeat"] }),
      "full"
    );
    expect(misplaced.svg).not.toContain("sb-workout-profile__bracket");
    const wrapped = render(profile({ blocks, repeat: null }), "full");
    expect(wrapped.svg).toContain("sb-workout-profile__block");
  });
});
