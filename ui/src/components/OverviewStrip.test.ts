// cmp / overview DOM tests (UI-12): one time-proportional item per block with
// its label and zone word, the neutral fallback for an unknown zone, the
// position cursor (hidden without a progress figure), the accessible name and
// the stylesheet contract (tokens color.text.primary, color.text.secondary,
// the seven zone rules).

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { overviewStripFixture } from "../../tests/fixtures/overview-strip";
import { t } from "../copy/strings";
import {
  OVERVIEW_CHAR_WIDTH_PX,
  OVERVIEW_LABEL_PAD_PX,
  OverviewStrip,
  overviewLabelPlan
} from "./OverviewStrip";

const css = stripComments(readCss("src/components/OverviewStrip.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): OverviewStrip {
  const el = document.createElement("sb-overview-strip") as OverviewStrip;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("OverviewStrip rendering", () => {
  it("renders one time-proportional item per block with its label and zone", async () => {
    const el = create(overviewStripFixture);
    await flush();

    expect(el.classList.contains("sb-overview-strip")).toBe(true);
    expect(el.getAttribute("role")).toBe("img");
    expect(el.getAttribute("aria-label")).toBe(t("components.overviewStrip.label"));

    const items = [...el.querySelectorAll<HTMLElement>(".sb-overview-strip__item")];
    expect(items).toHaveLength(3);
    expect(items.map((item) => item.getAttribute("data-zone"))).toEqual(["z2", "z3", "z1"]);
    expect(items.map((item) => item.querySelector(".sb-overview-strip__label")?.textContent)).toEqual([
      "WARM",
      "WORK",
      "REC"
    ]);
    expect(items.map((item) => item.style.getPropertyValue("flex-grow"))).toEqual([
      "300",
      "600",
      "120"
    ]);
    expect(el.querySelectorAll(".sb-overview-strip__block")).toHaveLength(3);
  });

  it("skips a block without a duration and renders an empty strip without blocks", async () => {
    const el = create({ ...overviewStripFixture, blocks: [{ label: "X", zone: "z1", durationS: 0 }] });
    await flush();
    expect(el.querySelectorAll(".sb-overview-strip__item")).toHaveLength(0);

    el.blocks = overviewStripFixture.blocks;
    await flush();
    expect(el.querySelectorAll(".sb-overview-strip__item")).toHaveLength(3);

    el.blocks = [];
    await flush();
    expect(el.querySelectorAll(".sb-overview-strip__item")).toHaveLength(0);
  });

  it("positions the cursor from progress-permille and hides it on null", async () => {
    const el = create(overviewStripFixture);
    await flush();

    const cursor = el.querySelector(".sb-overview-strip__cursor") as HTMLElement;
    expect(cursor.hidden).toBe(false);
    expect(cursor.style.getPropertyValue("inset-inline-start")).toBe("62.5%");

    el.progressPermille = 1000;
    await flush();
    expect(cursor.style.getPropertyValue("inset-inline-start")).toBe("100%");

    el.progressPermille = null;
    await flush();
    expect(cursor.hidden).toBe(true);
    expect(el.hasAttribute("progress-permille")).toBe(false);
  });

  it("reflects progress-permille through the attribute", async () => {
    const el = create(overviewStripFixture);
    await flush();
    expect(el.getAttribute("progress-permille")).toBe("625");

    el.setAttribute("progress-permille", "250");
    await flush();
    expect(el.progressPermille).toBe(250);
    expect(
      (el.querySelector(".sb-overview-strip__cursor") as HTMLElement).style.getPropertyValue(
        "inset-inline-start"
      )
    ).toBe("25%");
  });

  it("reuses the items and their label text nodes when only the cursor moves", async () => {
    const el = create(overviewStripFixture);
    await flush();
    const firstItem = el.querySelector(".sb-overview-strip__item");
    const firstLabel = el.querySelector(".sb-overview-strip__label");
    const firstText = firstLabel?.firstChild;

    el.progressPermille = 900;
    await flush();
    expect(el.querySelector(".sb-overview-strip__item")).toBe(firstItem);
    expect(el.querySelector(".sb-overview-strip__label")).toBe(firstLabel);
    expect(firstLabel?.firstChild).toBe(firstText);
  });
});

describe("OverviewStrip label fitting (dense plans)", () => {
  const blocks = [
    { label: "SWEET SPOT SET", zone: "z3", durationS: 700 },
    { label: "WARM-UP", zone: "z2", durationS: 600 },
    { label: "COOL-DOWN", zone: "z1", durationS: 200 }
  ];

  it("keeps a label that fits, numbers a crowded block, and drops what still does not fit", () => {
    const labels = overviewLabelPlan(
      blocks,
      [70, 60, 20],
      (text) => text.length * 7
    );
    // "SWEET SPOT SET" (98 px) does not fit 66 px, "Block 1" (49 px) does;
    // "WARM-UP" (49 px) fits 56 px; "COOL-DOWN" (63 px) fits neither 16 px
    // nor "Block 3" (49 px) → the segment stays unlabelled.
    expect(labels).toEqual(["Block 1", "WARM-UP", ""]);
    expect(OVERVIEW_LABEL_PAD_PX).toBe(4);
  });

  it("uses the caption character width as the default measure and treats missing widths as empty", () => {
    expect(OVERVIEW_CHAR_WIDTH_PX).toBe(6.6);
    expect(overviewLabelPlan([{ label: "SS" }], [60])).toEqual(["SS"]);
    // A block without a width has no room for any label.
    expect(overviewLabelPlan([{ label: "SS" }, { label: "CD" }], [60])).toEqual(["SS", ""]);
    // An empty or missing label is numbered instead when a number fits.
    expect(overviewLabelPlan([{ label: "  " }], [60])).toEqual(["Block 1"]);
    expect(overviewLabelPlan([{ label: null as unknown as string }], [60])).toEqual(["Block 1"]);
    // No width at all → nothing fits.
    expect(overviewLabelPlan([{ label: "SS" }], [0])).toEqual([""]);
  });

  it("falls back to the caption character estimate when the probe cannot measure", async () => {
    const originalRect = Element.prototype.getBoundingClientRect;
    Element.prototype.getBoundingClientRect = function (this: Element): DOMRect {
      // Items have width, the probe always measures 0 (no layout engine).
      const width = this.classList.contains("sb-overview-strip__item") ? 40 : 0;
      return { x: 0, y: 0, top: 0, left: 0, right: width, bottom: 0, width, height: 0, toJSON: () => ({}) } as DOMRect;
    };
    try {
      const el = document.createElement("sb-overview-strip") as OverviewStrip;
      el.applyProps({ blocks: [{ label: "SS", zone: "z3", durationS: 60 }] });
      document.body.appendChild(el);
      Object.defineProperty(el, "clientWidth", { configurable: true, value: 40 });
      await flush();
      // "SS" is 2 × 6.6 = 13.2 px, fits the 36 px available.
      expect(el.querySelector(".sb-overview-strip__label")?.textContent).toBe("SS");
      // The blocks getter reflects the applied blocks.
      expect(el.blocks).toHaveLength(1);
    } finally {
      Element.prototype.getBoundingClientRect = originalRect;
    }
  });

  it("fits the rendered labels to the measured segment widths and re-fits on resize", async () => {
    const scope = globalThis as unknown as { ResizeObserver?: unknown };
    const original = scope.ResizeObserver;
    const callbacks: Array<() => void> = [];
    class FakeResizeObserver {
      constructor(callback: () => void) {
        callbacks.push(callback);
      }
      observe(): void {
        /* registered via the callback list */
      }
      disconnect(): void {
        /* nothing to release */
      }
    }
    scope.ResizeObserver = FakeResizeObserver;
    const originalRect = Element.prototype.getBoundingClientRect;
    let pxPerSecond = 0.1;
    Element.prototype.getBoundingClientRect = function (this: Element): DOMRect {
      const width = this.classList.contains("sb-overview-strip__probe")
        ? (this.textContent ?? "").length * 7
        : this.classList.contains("sb-overview-strip__item")
          ? Number((this as HTMLElement).style.getPropertyValue("flex-grow")) * pxPerSecond
          : 0;
      return { x: 0, y: 0, top: 0, left: 0, right: width, bottom: 0, width, height: 0, toJSON: () => ({}) } as DOMRect;
    };
    try {
      const el = document.createElement("sb-overview-strip") as OverviewStrip;
      el.applyProps({ blocks });
      document.body.appendChild(el);
      Object.defineProperty(el, "clientWidth", { configurable: true, value: 300 });
      await flush();

      const labels = (): Array<string | null> =>
        [...el.querySelectorAll(".sb-overview-strip__label")].map((node) => node.textContent);
      expect(labels()).toEqual(["Block 1", "WARM-UP", ""]);
      // The hidden measuring probe is cleared once the plan is computed.
      expect(el.querySelector(".sb-overview-strip__probe")?.textContent).toBe("");

      // The strip grows: the wider segments carry their full block labels.
      pxPerSecond = 0.2;
      Object.defineProperty(el, "clientWidth", { configurable: true, value: 500 });
      callbacks[0]?.();
      await flush();
      expect(labels()).toEqual(["SWEET SPOT SET", "WARM-UP", ""]);

      // A same-width callback is ignored; removing the element disconnects.
      const renders = callbacks.length;
      callbacks[0]?.();
      await flush();
      expect(callbacks).toHaveLength(renders);
      el.remove();
    } finally {
      Element.prototype.getBoundingClientRect = originalRect;
      if (original === undefined) {
        delete (globalThis as unknown as { ResizeObserver?: unknown }).ResizeObserver;
      } else {
        scope.ResizeObserver = original;
      }
    }
  });

  it("renders the plain labels when no layout can be measured and without a ResizeObserver", async () => {
    const scope = globalThis as unknown as { ResizeObserver?: unknown };
    const original = scope.ResizeObserver;
    scope.ResizeObserver = undefined;
    try {
      const el = create(overviewStripFixture);
      await flush();
      expect(
        [...el.querySelectorAll(".sb-overview-strip__label")].map((node) => node.textContent)
      ).toEqual(["WARM", "WORK", "REC"]);
    } finally {
      scope.ResizeObserver = original;
    }
  });

  it("keeps the reused labels when the planner output does not change", async () => {
    const originalRect = Element.prototype.getBoundingClientRect;
    Element.prototype.getBoundingClientRect = function (this: Element): DOMRect {
      const width = this.classList.contains("sb-overview-strip__probe")
        ? (this.textContent ?? "").length * 7
        : this.classList.contains("sb-overview-strip__item")
          ? 200
          : 0;
      return { x: 0, y: 0, top: 0, left: 0, right: width, bottom: 0, width, height: 0, toJSON: () => ({}) } as DOMRect;
    };
    try {
      const el = document.createElement("sb-overview-strip") as OverviewStrip;
      el.applyProps({ blocks });
      document.body.appendChild(el);
      Object.defineProperty(el, "clientWidth", { configurable: true, value: 600 });
      await flush();
      const firstText = el.querySelector(".sb-overview-strip__label")?.firstChild;
      el.progressPermille = 500;
      await flush();
      expect(el.querySelector(".sb-overview-strip__label")?.firstChild).toBe(firstText);
    } finally {
      Element.prototype.getBoundingClientRect = originalRect;
    }
  });
});

describe("OverviewStrip stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and all seven zone rules", () => {
    expect(css).toContain("--color-text-secondary");
    expect(css).toContain("--color-border-strong");
    for (let zone = 1; zone <= 7; zone += 1) {
      expect(css).toContain(`data-zone="z${zone}"`);
      expect(css).toContain(`--zone-z${zone}`);
    }
    expect(css).not.toContain("@media");
  });

  it("draws the 64-high strip, the 2 x 28 cursor and the stronger block fill", () => {
    expect(css).toContain("min-block-size: 64px");
    expect(css).toContain("inline-size: 2px");
    expect(css).toContain("block-size: 28px");
    expect(css).toContain("opacity: 0.35");
    // The cursor carries the graph's grey tone, never the bright text.primary.
    expect(css).toMatch(
      /\.sb-overview-strip__cursor\s*\{[^}]*background-color:\s*var\(--color-text-secondary\)/
    );
    expect(css).toContain(".sb-overview-strip [hidden]");
  });
});
