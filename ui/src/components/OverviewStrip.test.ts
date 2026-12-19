// cmp / overview DOM tests (UI-12): one time-proportional item per block with
// its label and zone word, the neutral fallback for an unknown zone, the
// position cursor (hidden without a progress figure), the accessible name and
// the stylesheet contract (tokens color.text.primary, color.text.secondary,
// the seven zone rules).

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { overviewStripFixture } from "../../tests/fixtures/overview-strip";
import { t } from "../copy/strings";
import { OverviewStrip } from "./OverviewStrip";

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
