// <sb-gauge> tests (UI-11; LIVE-01, WKT-26, NFR-59).
//
// The token lint scans this file too (it sits under ui/src): no colour literal
// and no custom-property reference in the source — the stylesheet contract
// lives in ui/tests/ride-instruments-css.test.ts.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import {
  GAUGE_CENTRE_X,
  GAUGE_CENTRE_Y,
  GAUGE_HALF_ARC_DEG,
  GAUGE_HEIGHT,
  GAUGE_RADIUS,
  GAUGE_WIDTH,
  Gauge,
  renderGauge,
  type GaugeInput
} from "./Gauge";

const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function input(overrides: Partial<GaugeInput> = {}): GaugeInput {
  // The 04 Workout (gauge) master's own reading: 218 W against a 203 W
  // target at an effective FTP of 225 W. The tolerance band is an input; the
  // sample figure is deliberately a fractional 10.15 W — the read contract
  // (LiveReadoutDto.toleranceW) supplies whole watts (10 W for 203 W) — so
  // the gauge is shown to draw the figure it is handed, not to derive it.
  return {
    powerW: 218,
    targetW: 203,
    toleranceW: 10.15,
    effectiveFtpW: 225,
    greyed: false,
    ...overrides
  };
}

function create(props: Record<string, unknown> = {}): Gauge {
  const element = document.createElement("sb-gauge") as Gauge;
  element.applyProps(props);
  document.body.appendChild(element);
  return element;
}

function radians(degrees: number): number {
  return (degrees * Math.PI) / 180;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("gauge geometry — the tolerance band (LIVE-01)", () => {
  it("is the middle third of the 240° arc for a ±5 % target", () => {
    // 5 % of 200 W = 10 W: the band spans ±10 W of a ±15 % arc.
    const scene = renderGauge(input({ powerW: 200, targetW: 200, toleranceW: 10 }));

    expect(scene.bandHalfAngleDeg).toBeCloseTo(40, 6);
    expect(scene.bandSweepDeg).toBeCloseTo(80, 6);
    expect(scene.bandSweepDeg / (2 * GAUGE_HALF_ARC_DEG)).toBeCloseTo(1 / 3, 6);
  });

  it("widens for the ±10 W floor on a small target", () => {
    // 100 W target: 5 % is 5 W, so max(10 W, 5 %) = 10 W = ±10 % of target.
    const scene = renderGauge(input({ powerW: 100, targetW: 100, toleranceW: 10 }));

    expect(scene.bandHalfAngleDeg).toBeCloseTo(80, 6);
    expect(scene.bandSweepDeg).toBeCloseTo(160, 6);
    expect(scene.bandSweepDeg / (2 * GAUGE_HALF_ARC_DEG)).toBeCloseTo(2 / 3, 6);
  });

  it("takes the tolerance as an input and never computes max(10 W, 5 %)", () => {
    // A 5 W band on a 200 W target is NOT the ERG-02 tolerance (10 W); the
    // gauge draws what it is handed, so the band rule stays in the core.
    const passed = renderGauge(input({ targetW: 200, toleranceW: 5 }));
    expect(passed.bandSweepDeg).toBeCloseTo((5 / 200 / 0.15) * 240, 6);
    expect(passed.bandSweepDeg).toBeLessThan(80);

    // No tolerance figure at all: the arc is the two warning thirds only.
    const bare = renderGauge(input({ targetW: 200, toleranceW: null }));
    expect(bare.bandHalfAngleDeg).toBe(0);
    expect(bare.bandSweepDeg).toBe(0);
    expect(bare.svg).toContain(`class="sb-gauge__arc sb-gauge__arc-band"`);
    expect(bare.svg).toContain(`class="sb-gauge__arc sb-gauge__arc-band" d="M`);
    // The zero-span band path is hidden, not dropped: the child count holds.
    expect(bare.svg).toMatch(/sb-gauge__arc-band[^>]*visibility="hidden"/);
  });

  it("clamps the band at the full arc", () => {
    const scene = renderGauge(input({ targetW: 100, toleranceW: 100 }));
    expect(scene.bandHalfAngleDeg).toBe(GAUGE_HALF_ARC_DEG);
    expect(scene.bandSweepDeg).toBe(240);
  });
});

describe("gauge dot position (LIVE-01)", () => {
  it("sits at (power − target) / target / 0.15 of the half arc", () => {
    const scene = renderGauge(input({ powerW: 218, targetW: 203 }));

    const expectedRatio = (218 - 203) / 203 / 0.15;
    const expectedAngle = expectedRatio * GAUGE_HALF_ARC_DEG;
    expect(scene.deviationRatio).toBeCloseTo(expectedRatio, 9);
    expect(scene.dotAngleDeg).toBeCloseTo(expectedAngle, 9);
    expect(scene.dotAngleDeg).toBeGreaterThan(0);
    expect(scene.dotX).toBeCloseTo(
      GAUGE_CENTRE_X + GAUGE_RADIUS * Math.sin(radians(expectedAngle)),
      6
    );
    expect(scene.dotY).toBeCloseTo(
      GAUGE_CENTRE_Y - GAUGE_RADIUS * Math.cos(radians(expectedAngle)),
      6
    );
  });

  it("sits at twelve o'clock exactly on target and mirrors below it", () => {
    const onTarget = renderGauge(input({ powerW: 203, targetW: 203 }));
    expect(onTarget.dotAngleDeg).toBeCloseTo(0, 9);
    expect(onTarget.dotX).toBeCloseTo(GAUGE_CENTRE_X, 6);
    expect(onTarget.dotY).toBeCloseTo(GAUGE_CENTRE_Y - GAUGE_RADIUS, 6);

    const under = renderGauge(input({ powerW: 183, targetW: 203 }));
    const over = renderGauge(input({ powerW: 223, targetW: 203 }));
    expect(under.dotAngleDeg ?? 0).toBeLessThan(0);
    expect(over.dotAngleDeg ?? 0).toBeGreaterThan(0);
    expect(Math.abs(under.dotAngleDeg ?? 0)).toBeCloseTo(over.dotAngleDeg ?? 0, 9);
  });

  it("pins the dot at the arc's ends beyond ±15 %", () => {
    const high = renderGauge(input({ powerW: 400, targetW: 203 }));
    expect(high.deviationRatio).toBe(1);
    expect(high.dotAngleDeg).toBe(GAUGE_HALF_ARC_DEG);
    expect(high.dotX).toBeCloseTo(GAUGE_CENTRE_X + GAUGE_RADIUS * Math.sin(radians(120)), 6);
    expect(high.dotY).toBeCloseTo(GAUGE_CENTRE_Y - GAUGE_RADIUS * Math.cos(radians(120)), 6);

    const low = renderGauge(input({ powerW: 20, targetW: 203 }));
    expect(low.deviationRatio).toBe(-1);
    expect(low.dotAngleDeg).toBe(-GAUGE_HALF_ARC_DEG);
    expect(low.dotX).toBeCloseTo(GAUGE_CENTRE_X + GAUGE_RADIUS * Math.sin(radians(-120)), 6);

    // The number still carries the exact value (the dot only pins).
    expect(high.valueText).toBe("400");
    expect(low.valueText).toBe("20");
  });

  it("has no dot without a power reading or a target", () => {
    const noPower = renderGauge(input({ powerW: null }));
    expect(noPower.dotAngleDeg).toBeNull();
    expect(noPower.dotX).toBeNull();
    expect(noPower.dotY).toBeNull();
    expect(noPower.svg).toMatch(/sb-gauge__dot[^>]*visibility="hidden"/);

    const noTarget = renderGauge(input({ targetW: null }));
    expect(noTarget.dotAngleDeg).toBeNull();
    expect(noTarget.svg).toMatch(/sb-gauge__dot[^>]*visibility="hidden"/);

    const zeroTarget = renderGauge(input({ targetW: 0 }));
    expect(zeroTarget.dotAngleDeg).toBeNull();
  });

  it("jumps: the scene holds no declared animation (no needle, no easing)", () => {
    const scene = renderGauge(input());
    expect(scene.svg).not.toContain("<animate");
    expect(scene.svg).not.toContain("transition");
    expect(scene.svg).not.toContain("transform");
  });
});

describe("gauge readout", () => {
  it("renders the value, the unit and the delta line of the master", () => {
    const scene = renderGauge(input());
    expect(scene.valueText).toBe("218");
    expect(scene.unitText).toBe(t("components.gauge.unit"));
    expect(scene.deltaText).toBe("+15 W · effective FTP 225 W");
  });

  it("prints a negative delta with the style guide's minus", () => {
    const scene = renderGauge(input({ powerW: 90, targetW: 203 }));
    expect(scene.deltaText).toBe("−113 W · effective FTP 225 W");
  });

  it("drops the effective FTP words when the figure is absent", () => {
    const scene = renderGauge(input({ effectiveFtpW: null }));
    expect(scene.deltaText).toBe("+15 W");
  });

  it("renders N.A. for a missing power reading and keeps the unit empty", () => {
    const scene = renderGauge(input({ powerW: null }));
    expect(scene.valueText).toBe(t("common.notAvailable"));
    expect(scene.unitText).toBe("");
    expect(scene.deltaText).toBe("");
  });

  it("renders the three texts into the SVG readout group", async () => {
    const element = create({ powerW: 218, targetW: 203, toleranceW: 10.15, effectiveFtpW: 225 });
    await flush();

    const texts = [...element.querySelectorAll("text")];
    expect(texts.map((node) => node.getAttribute("class"))).toEqual([
      "sb-gauge__value",
      "sb-gauge__unit",
      "sb-gauge__delta"
    ]);
    expect(texts.map((node) => node.textContent)).toEqual([
      "218",
      "W",
      "+15 W · effective FTP 225 W"
    ]);
    expect(texts.every((node) => node.getAttribute("text-anchor") === "middle")).toBe(true);
  });
});

describe("gauge greyed state — free ride (WKT-26, NFR-59)", () => {
  it("keeps the SVG box, the child count and the arc paths while greyed", () => {
    const live = renderGauge(input());
    const greyed = renderGauge(input({ greyed: true }));

    expect(greyed.greyed).toBe(true);
    expect(greyed.width).toBe(live.width);
    expect(greyed.height).toBe(live.height);
    expect(greyed.width).toBe(GAUGE_WIDTH);
    expect(greyed.height).toBe(GAUGE_HEIGHT);
    expect(greyed.bandSweepDeg).toBeCloseTo(live.bandSweepDeg, 9);

    const livePaths = [...live.svg.matchAll(/<path[^>]*d="([^"]*)"/g)].map((m) => m[1]);
    const greyedPaths = [...greyed.svg.matchAll(/<path[^>]*d="([^"]*)"/g)].map((m) => m[1]);
    expect(livePaths).toHaveLength(3);
    expect(greyedPaths).toEqual(livePaths);

    const tagCount = (svg: string): number => (svg.match(/<[a-z]+[\s>]/g) ?? []).length;
    expect(tagCount(greyed.svg)).toBe(tagCount(live.svg));
  });

  it("hides the dot and drops the delta line but keeps the value and unit", () => {
    const greyed = renderGauge(input({ greyed: true }));
    expect(greyed.dotAngleDeg).toBeNull();
    expect(greyed.deviationRatio).toBeNull();
    expect(greyed.svg).toMatch(/sb-gauge__dot[^>]*visibility="hidden"/);
    expect(greyed.valueText).toBe("218");
    expect(greyed.unitText).toBe("W");
    expect(greyed.deltaText).toBe("");

    const live = renderGauge(input());
    expect(live.svg).not.toMatch(/sb-gauge__dot[^>]*visibility="hidden"/);
    expect(live.deltaText).not.toBe("");
  });

  it("marks the host greyed and keeps the same three arcs in the DOM", async () => {
    const live = create({ powerW: 218, targetW: 203, toleranceW: 10.15, effectiveFtpW: 225 });
    await flush();
    const liveArcs = [...live.querySelectorAll(".sb-gauge__arc")].map((node) =>
      node.getAttribute("d")
    );

    live.greyed = true;
    await flush();

    expect(live.getAttribute("data-state")).toBe("greyed");
    expect(live.hasAttribute("greyed")).toBe(true);
    expect(live.getAttribute("data-dot")).toBe("hidden");
    const greyedArcs = [...live.querySelectorAll(".sb-gauge__arc")].map((node) =>
      node.getAttribute("d")
    );
    expect(greyedArcs).toEqual(liveArcs);
    expect(live.querySelector(".sb-gauge__delta")?.textContent).toBe("");

    live.greyed = false;
    await flush();
    expect(live.getAttribute("data-state")).toBe("live");
    expect(live.hasAttribute("greyed")).toBe(false);
    expect(live.getAttribute("data-dot")).toBe("shown");
  });
});

describe("<sb-gauge> element", () => {
  it("renders the host class, the SVG box and the three arc classes", async () => {
    const element = create({ powerW: 218, targetW: 203, toleranceW: 10.15, effectiveFtpW: 225 });
    await flush();

    expect(element.classList.contains("sb-gauge")).toBe(true);
    expect(element.getAttribute("data-state")).toBe("live");
    expect(element.getAttribute("data-dot")).toBe("shown");

    const svg = element.querySelector("svg");
    expect(svg?.getAttribute("viewBox")).toBe(`0 0 ${GAUGE_WIDTH} ${GAUGE_HEIGHT}`);
    expect(svg?.getAttribute("role")).toBe("img");
    expect(svg?.getAttribute("aria-label")).toBe(t("components.gauge.label"));
    expect(svg?.children).toHaveLength(3);

    expect(
      [...element.querySelectorAll(".sb-gauge__arc")].map((node) => node.getAttribute("class"))
    ).toEqual([
      "sb-gauge__arc sb-gauge__arc-left",
      "sb-gauge__arc sb-gauge__arc-right",
      "sb-gauge__arc sb-gauge__arc-band"
    ]);
    expect(element.querySelector(".sb-gauge__dot")?.getAttribute("r")).toBe("5");
  });

  it("is pure: identical input yields the identical SVG string", () => {
    const first = renderGauge(input());
    const second = renderGauge(input());
    expect(first.svg).toBe(second.svg);
    expect(first).toEqual(second);
  });

  it("reflects its numeric props into attributes and clears them back", async () => {
    const element = create({ powerW: 218, targetW: 203, toleranceW: 10.15, effectiveFtpW: 225 });
    await flush();
    expect(element.getAttribute("power-w")).toBe("218");
    expect(element.getAttribute("target-w")).toBe("203");
    expect(element.getAttribute("tolerance-w")).toBe("10.15");
    expect(element.getAttribute("effective-ftp-w")).toBe("225");

    element.powerW = 231.4;
    await flush();
    expect(element.getAttribute("power-w")).toBe("231.4");
    expect(element.scene.valueText).toBe("231");

    element.toleranceW = null;
    await flush();
    expect(element.hasAttribute("tolerance-w")).toBe(false);
    expect(element.scene.bandSweepDeg).toBe(0);
  });

  it("clears a figure when the value is not a finite number", async () => {
    const element = create({ powerW: 218, targetW: 203, toleranceW: 10.15 });
    await flush();
    // A NaN number and a non-numeric word clear the figure instead of drawing NaN.
    element.powerW = Number.NaN;
    element.targetW = "high";
    await flush();
    expect(element.powerW).toBeNull();
    expect(element.targetW).toBeNull();
    expect(element.hasAttribute("power-w")).toBe(false);
    expect(element.hasAttribute("target-w")).toBe(false);
    expect(element.scene.svg).not.toContain("NaN");
  });

  it("reads its inputs from attributes set before connection", async () => {
    const element = document.createElement("sb-gauge") as Gauge;
    element.setAttribute("power-w", "205");
    element.setAttribute("target-w", "203");
    element.setAttribute("tolerance-w", "10.15");
    element.setAttribute("effective-ftp-w", "225");
    document.body.appendChild(element);
    await flush();

    expect(element.powerW).toBe(205);
    expect(element.scene.dotAngleDeg).toBeGreaterThan(0);
    expect(element.querySelector(".sb-gauge__delta")?.textContent).toBe(
      "+2 W · effective FTP 225 W"
    );
  });

  it("updates the dot when the sample moves and keeps the band stable", async () => {
    const element = create({ powerW: 203, targetW: 203, toleranceW: 10.15 });
    await flush();
    const before = element.scene.dotAngleDeg;
    const band = [...element.querySelectorAll(".sb-gauge__arc")].map((node) =>
      node.getAttribute("d")
    );

    element.powerW = 233;
    await flush();

    expect(element.scene.dotAngleDeg ?? 0).toBeGreaterThan(before ?? 0);
    expect(
      [...element.querySelectorAll(".sb-gauge__arc")].map((node) => node.getAttribute("d"))
    ).toEqual(band);
  });
});
