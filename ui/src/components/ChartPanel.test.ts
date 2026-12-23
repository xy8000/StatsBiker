// cmp / chart-panel DOM tests (UI-20): the chart furniture family BP = Compact
// | Medium | Wide — panel label, panel meta, axis unit, the plot slot that
// survives re-renders, the catalogue defaults, prop reflection and the
// stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { t } from "../copy/strings";
import { ChartPanel } from "./ChartPanel";

const css = stripComments(readCss("src/components/ChartPanel.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): ChartPanel {
  const el = document.createElement("sb-chart-panel") as ChartPanel;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ChartPanel rendering", () => {
  it("defaults to the master's sample furniture and the library default BP=Compact", async () => {
    const el = create();
    await flush();

    expect(el.classList.contains("sb-chart-panel")).toBe(true);
    expect(el.getAttribute("data-bp")).toBe("compact");
    expect(el.querySelector(".sb-chart-panel__label")?.textContent).toBe(
      t("components.chartPanel.label")
    );
    expect(el.querySelector(".sb-chart-panel__meta")?.textContent).toBe(
      t("components.chartPanel.meta")
    );
    expect(el.querySelector(".sb-chart-panel__axis-unit")?.textContent).toBe(
      t("components.chartPanel.axisUnit")
    );
  });

  it("selects the Wide variant and overrides the three text lines", async () => {
    const el = create({
      bp: "wide",
      label: "Live ride graph",
      meta: "10 MIN · 27:30 – 37:30",
      axisUnit: "Power (W)"
    });
    await flush();

    expect(el.getAttribute("data-bp")).toBe("wide");
    expect(el.querySelector(".sb-chart-panel__label")?.textContent).toBe("Live ride graph");
    expect(el.querySelector(".sb-chart-panel__meta")?.textContent).toBe("10 MIN · 27:30 – 37:30");
    expect(el.querySelector(".sb-chart-panel__axis-unit")?.textContent).toBe("Power (W)");

    el.bp = "medium";
    await flush();
    expect(el.getAttribute("data-bp")).toBe("medium");

    el.bp = "nonsense";
    await flush();
    expect(el.getAttribute("data-bp")).toBe("compact");
  });

  it("hides a cleared text line", async () => {
    const el = create({ meta: "", axisUnit: "" });
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-chart-panel__meta")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-chart-panel__axis-unit")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-chart-panel__label")?.hidden).toBe(false);
  });

  it("keeps the plot slot's content across re-renders", async () => {
    const el = create({ bp: "wide" });
    await flush();
    const chart = document.createElement("div");
    chart.className = "a-chart";
    el.plotSlot.append(chart);

    el.label = "Another chart";
    await flush();
    expect(el.plotSlot.contains(chart)).toBe(true);
    expect(el.querySelector(".sb-chart-panel__plot")?.contains(chart)).toBe(true);
  });

  it("reads back the axis unit prop it was given", async () => {
    const el = create({ axisUnit: "Power (W)" });
    await flush();
    expect(el.axisUnit).toBe("Power (W)");
  });
});

describe("ChartPanel stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens, the three BP heights and no media query", () => {
    for (const token of ["--color-bg-surface", "--color-border-surface", "--color-text-secondary"]) {
      expect(css).toContain(token);
    }
    expect(css).toContain('.sb-chart-panel[data-bp="compact"]');
    expect(css).toContain('.sb-chart-panel[data-bp="wide"]');
    expect(css).toContain("min-block-size: 240px");
    expect(css).toContain("min-block-size: 460px");
    expect(css).toContain("border-radius: var(--radius-lg)");
    expect(css).toContain(".sb-chart-panel [hidden]");
    expect(css).not.toContain("@media");
  });

  it("closes the card with one step less bottom padding than the top (ISSUE-327)", () => {
    const panel = /\.sb-chart-panel\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    // The plot's own x-axis label band closes the box, so the bottom strip is
    // --space-3 while the sides and top keep --space-4.
    expect(panel).toContain("padding: var(--space-3) var(--space-4) var(--space-3)");
  });
});
