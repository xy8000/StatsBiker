// <sb-zone-progress-bar> tests (UI-11; LIVE-11, WKT-26, style-guide §15).
//
// The token lint scans this file too (it sits under ui/src): no colour literal
// and no custom-property reference in the source — the stylesheet contract
// lives in ui/tests/ride-instruments-css.test.ts.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import {
  ZoneProgressBar,
  barGeometry,
  type ZoneBarInput
} from "./ZoneProgressBar";

const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

// The 04 Workout (gauge) master's bar: alternating work and recovery blocks.
interface MutableSegment {
  zone: string;
  durationS: number;
}

function segments(): MutableSegment[] {
  return [
    { zone: "z2", durationS: 600 },
    { zone: "z4", durationS: 600 },
    { zone: "z2", durationS: 180 },
    { zone: "z4", durationS: 600 },
    { zone: "z2", durationS: 180 },
    { zone: "z4", durationS: 600 },
    { zone: "z1", durationS: 300 }
  ];
}

function input(overrides: Partial<ZoneBarInput> = {}): ZoneBarInput {
  return {
    segments: segments(),
    progressPermille: 0,
    ...overrides
  };
}

function create(props: Record<string, unknown> = {}): ZoneProgressBar {
  const element = document.createElement("sb-zone-progress-bar") as ZoneProgressBar;
  element.applyProps(props);
  document.body.appendChild(element);
  return element;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ZoneProgressBar segments getter", () => {
  it("returns the normalised segments of the last assignment", async () => {
    const element = create({ segments: segments() });
    await flush();
    expect(element.segments).toHaveLength(7);
    expect(element.segments[0]?.zone).toBe("z2");
  });
});

describe("zone progress bar geometry (LIVE-11)", () => {
  it("normalises a segment without a zone word to an empty zone", () => {
    // The DTO always carries the zone word; a hand-built input must not print
    // "undefined" into the bar.
    const geometry = barGeometry({
      segments: [{ durationS: 600 } as unknown as ZoneBarInput["segments"][number]],
      progressPermille: 500,
      static: true
    });
    expect(geometry.segments.map((segment) => segment.zone)).toEqual([""]);
    // The ridden bar walks the same input the same way.
    const ridden = barGeometry({
      segments: [{ durationS: 600 } as unknown as ZoneBarInput["segments"][number]],
      progressPermille: 500
    });
    expect(ridden.segments.map((segment) => segment.zone)).toEqual([""]);
  });

  it("normalises a segment without a zone word in the element prop", async () => {
    const element = document.createElement("sb-zone-progress-bar") as ZoneProgressBar;
    element.applyProps({
      segments: [{ durationS: 600 } as unknown as ZoneBarInput["segments"][number]]
    });
    document.body.appendChild(element);
    await flush();
    expect(element.segments).toEqual([{ zone: "", durationS: 600 }]);
  });

  it("makes segment widths proportional to durationS", () => {
    const geometry = barGeometry(
      input({
        segments: [
          { zone: "z2", durationS: 300 },
          { zone: "z4", durationS: 600 },
          { zone: "z1", durationS: 1200 }
        ]
      })
    );

    expect(geometry.segments.map((segment) => segment.durationS)).toEqual([300, 600, 1200]);
    expect(geometry.segments.map((segment) => segment.sharePermille)).toEqual([
      142.9, 285.7, 571.4
    ]);
    // A 20-minute block is four times as wide as a 5-minute one (LIVE-11).
    const wide = geometry.segments[2];
    const narrow = geometry.segments[0];
    expect((wide?.sharePermille ?? 0) / (narrow?.sharePermille ?? 1)).toBeCloseTo(4, 2);
  });

  it("shares the plan's per-mille in plan order and skips zero-length blocks", () => {
    const geometry = barGeometry(
      input({
        segments: [
          { zone: "z2", durationS: 600 },
          { zone: "z3", durationS: 0 },
          { zone: "z4", durationS: 600 }
        ]
      })
    );

    expect(geometry.segments).toHaveLength(2);
    expect(geometry.segments.map((segment) => segment.index)).toEqual([0, 1]);
    expect(geometry.segments.map((segment) => segment.zone)).toEqual(["z2", "z4"]);
    expect(geometry.segments.map((segment) => segment.sharePermille)).toEqual([500, 500]);
  });

  it("whitens the completed share of each segment only", () => {
    const geometry = barGeometry(
      input({
        segments: [
          { zone: "z2", durationS: 300 },
          { zone: "z4", durationS: 600 },
          { zone: "z1", durationS: 900 }
        ],
        // 30 % of 1800 s = 540 s: the first block is done, 240 s of the second.
        progressPermille: 300
      })
    );

    expect(geometry.segments.map((segment) => segment.completedPermille)).toEqual([
      1000, 400, 0
    ]);
  });

  it("holds the completed share at the ends of the plan", () => {
    const none = barGeometry(input({ progressPermille: 0 }));
    expect(none.segments.every((segment) => segment.completedPermille === 0)).toBe(true);

    const all = barGeometry(input({ progressPermille: 1000 }));
    expect(all.segments.every((segment) => segment.completedPermille === 1000)).toBe(true);

    const overflow = barGeometry(input({ progressPermille: 1400 }));
    expect(overflow.progressPermille).toBe(1000);
    expect(overflow.segments.every((segment) => segment.completedPermille === 1000)).toBe(true);
  });

  it("renders nothing for an empty or zero-length plan", () => {
    expect(barGeometry(input({ segments: [] })).segments).toEqual([]);
    expect(
      barGeometry(input({ segments: [{ zone: "z2", durationS: 0 }] })).segments
    ).toEqual([]);
  });
});

describe("zone progress bar static mode (UI-15, WKT-23)", () => {
  // The 05 Summary distribution: the seven zones Z1 → Z7, two with no time.
  function distribution(): MutableSegment[] {
    return [
      { zone: "z1", durationS: 360 },
      { zone: "z2", durationS: 840 },
      { zone: "z3", durationS: 1620 },
      { zone: "z4", durationS: 120 },
      { zone: "z5", durationS: 48 },
      { zone: "z6", durationS: 0 },
      { zone: "z7", durationS: 12 }
    ];
  }

  it("keeps every input zone in order, zero-time zones included, with no completed share", () => {
    const geometry = barGeometry(
      input({ segments: distribution(), progressPermille: 750, static: true })
    );

    expect(geometry.static).toBe(true);
    expect(geometry.segments).toHaveLength(7);
    expect(geometry.segments.map((segment) => segment.zone)).toEqual([
      "z1",
      "z2",
      "z3",
      "z4",
      "z5",
      "z6",
      "z7"
    ]);
    expect(geometry.segments.map((segment) => segment.durationS)).toEqual([
      360, 840, 1620, 120, 48, 0, 12
    ]);
    expect(geometry.segments.map((segment) => segment.index)).toEqual([0, 1, 2, 3, 4, 5, 6]);
    // The shares are the zone's duration share of the zoned time.
    expect(geometry.segments.map((segment) => segment.sharePermille)).toEqual([
      120, 280, 540, 40, 16, 0, 4
    ]);
    // A distribution is not progress: nothing is whitened.
    expect(geometry.segments.every((segment) => segment.completedPermille === 0)).toBe(true);
  });

  it("draws nothing when no zone has any time", () => {
    const geometry = barGeometry(
      input({
        segments: [
          { zone: "z1", durationS: 0 },
          { zone: "z2", durationS: 0 }
        ],
        static: true
      })
    );
    expect(geometry.static).toBe(true);
    expect(geometry.segments).toEqual([]);
  });

  it("renders one segment per zone with no completed overlay and data-state static", async () => {
    const element = create({ segments: distribution(), static: true });
    await flush();

    expect(element.getAttribute("data-state")).toBe("static");
    expect(element.hasAttribute("static")).toBe(true);
    expect(element.geometry.static).toBe(true);
    expect(element.querySelectorAll(".sb-zone-progress-bar__segment")).toHaveLength(7);
    // No whitened completed sheet anywhere: the bar is a distribution.
    expect(element.querySelectorAll(".sb-zone-progress-bar__completed")).toHaveLength(0);
    expect([...element.children].map((child) => child.getAttribute("data-zone"))).toEqual([
      "z1",
      "z2",
      "z3",
      "z4",
      "z5",
      "z6",
      "z7"
    ]);
    // The widths stay time-proportional (flex-grow = seconds); the stylesheet
    // floors every segment at 2 px.
    expect(
      [...element.children].map((child) =>
        (child as HTMLElement).style.getPropertyValue("flex-grow")
      )
    ).toEqual(["360", "840", "1620", "120", "48", "0", "12"]);
  });

  it("draws the five heart-rate bands as h1 … h5 segments, a zero-duration band included (issue 548)", async () => {
    const element = create({
      segments: [
        { zone: "h1", durationS: 120 },
        { zone: "h2", durationS: 300 },
        { zone: "h3", durationS: 0 },
        { zone: "h4", durationS: 240 },
        { zone: "h5", durationS: 60 }
      ],
      static: true
    });
    await flush();

    expect([...element.children].map((child) => child.getAttribute("data-zone"))).toEqual([
      "h1",
      "h2",
      "h3",
      "h4",
      "h5"
    ]);
    // The zero-duration band keeps its segment node (flex-grow 0); the
    // stylesheet's 2 px floor keeps it visible in static mode.
    expect(
      [...element.children].map((child) =>
        (child as HTMLElement).style.getPropertyValue("flex-grow")
      )
    ).toEqual(["120", "300", "0", "240", "60"]);
    expect(element.querySelectorAll(".sb-zone-progress-bar__completed")).toHaveLength(0);
  });

  it("reads the static attribute and clears it again", async () => {
    const element = document.createElement("sb-zone-progress-bar") as ZoneProgressBar;
    element.setAttribute("static", "");
    document.body.appendChild(element);
    await flush();

    expect(element.static).toBe(true);
    expect(element.getAttribute("data-state")).toBe("static");

    element.static = false;
    await flush();
    expect(element.hasAttribute("static")).toBe(false);
    expect(element.getAttribute("data-state")).toBe("workout");
  });
});

describe("<sb-zone-progress-bar> element", () => {
  it("renders one segment per plan block, coloured by its zone word", async () => {
    const element = create({ segments: segments(), progressPermille: 0 });
    await flush();

    expect(element.classList.contains("sb-zone-progress-bar")).toBe(true);
    expect(element.getAttribute("role")).toBe("img");
    expect(element.getAttribute("aria-label")).toBe(t("components.zoneProgressBar.label"));
    expect(element.getAttribute("data-state")).toBe("workout");

    const children = [...element.children];
    expect(children.map((child) => child.className)).toEqual(
      segments().map(() => "sb-zone-progress-bar__segment")
    );
    expect(children.map((child) => child.getAttribute("data-zone"))).toEqual([
      "z2",
      "z4",
      "z2",
      "z4",
      "z2",
      "z4",
      "z1"
    ]);
    expect(children.map((child) => child.getAttribute("data-index"))).toEqual([
      "0",
      "1",
      "2",
      "3",
      "4",
      "5",
      "6"
    ]);
  });

  it("carries the duration as the segment's flex-grow (time-proportional)", async () => {
    const element = create({ segments: segments() });
    await flush();

    const grows = [...element.children].map((child) =>
      (child as HTMLElement).style.getPropertyValue("flex-grow")
    );
    expect(grows).toEqual(["600", "600", "180", "600", "180", "600", "300"]);
  });

  it("recolours only the segment whose zone changed", async () => {
    const element = create({ segments: segments() });
    await flush();
    const before = [...element.children].map((child) => ({
      zone: child.getAttribute("data-zone"),
      grow: (child as HTMLElement).style.getPropertyValue("flex-grow")
    }));

    const changed = segments();
    const target = changed[3];
    if (target !== undefined) target.zone = "z5";
    element.segments = changed;
    await flush();

    const after = [...element.children].map((child) => ({
      zone: child.getAttribute("data-zone"),
      grow: (child as HTMLElement).style.getPropertyValue("flex-grow")
    }));
    expect(after).toHaveLength(before.length);
    expect(after[3]?.zone).toBe("z5");
    expect(after.filter((_entry, position) => position !== 3)).toEqual(
      before.filter((_entry, position) => position !== 3)
    );
  });

  it("draws the completed overlay inside each segment with the ridden share", async () => {
    const element = create({
      segments: [
        { zone: "z2", durationS: 300 },
        { zone: "z4", durationS: 600 },
        { zone: "z1", durationS: 900 }
      ],
      progressPermille: 300
    });
    await flush();

    const overlays = [...element.querySelectorAll(".sb-zone-progress-bar__completed")];
    expect(overlays).toHaveLength(3);
    expect(overlays.map((node) => (node as HTMLElement).style.getPropertyValue("width"))).toEqual([
      "100%",
      "40%",
      "0%"
    ]);
    // One overlay per segment, inside it.
    expect(overlays.map((node) => node.parentElement?.getAttribute("data-zone"))).toEqual([
      "z2",
      "z4",
      "z1"
    ]);
  });

  it("draws no text of its own (style-guide §15: no labels, no ticks)", async () => {
    const element = create({ segments: segments(), progressPermille: 500 });
    await flush();
    expect(element.textContent).toBe("");
  });

  it("reads its progress attribute", async () => {
    const element = document.createElement("sb-zone-progress-bar") as ZoneProgressBar;
    element.setAttribute("progress-permille", "250");
    document.body.appendChild(element);
    await flush();

    expect(element.progressPermille).toBe(250);
    expect(element.getAttribute("progress-permille")).toBe("250");
    expect(element.getAttribute("data-state")).toBe("workout");
  });
});

describe("ZoneProgressBar edge paths", () => {
  it("treats a missing segment list, a non-numeric duration and a missing zone as empty", () => {
    const empty = barGeometry({
      segments: null as unknown as ZoneBarInput["segments"],
      progressPermille: 0
    });
    expect(empty.segments).toEqual([]);
    const odd = barGeometry({
      segments: [
        { zone: null as unknown as string, durationS: "x" as unknown as number },
        { zone: "z3", durationS: 600 }
      ],
      progressPermille: 0
    });
    expect(odd.segments).toHaveLength(1);
    expect(odd.segments[0]?.zone).toBe("z3");
    const staticOdd = barGeometry({
      segments: [{ zone: null as unknown as string, durationS: 600 }],
      progressPermille: 0,
      static: true
    });
    expect(staticOdd.segments[0]?.zone).toBe("");
    expect(staticOdd.segments[0]?.durationS).toBe(600);
  });

  it("ignores a non-numeric progress attribute and a non-array segment assignment", async () => {
    const element = create({ segments: segments(), progressPermille: 500 });
    await flush();
    element.progressPermille = "abc";
    element.progressPermille = Number.NaN;
    element.progressPermille = "  ";
    element.progressPermille = null as unknown as number;
    await flush();
    expect(element.progressPermille).toBe(500);
    element.segments = null as unknown as ReadonlyArray<{ zone: string; durationS: number }>;
    await flush();
    expect(element.segments).toEqual([]);
    element.static = false;
    await flush();
    expect(element.static).toBe(false);
  });
});
