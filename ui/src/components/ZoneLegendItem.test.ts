// cmp / zone-legend-item DOM tests (UI-15): the swatch + label order, the
// catalogue defaults, the zone attribute driving the swatch colour, the
// collapsed label (a swatch alone names nothing), attribute reflection and the
// stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { zoneLegendItemFixture } from "../../tests/fixtures/zone-legend-item";
import { t } from "../copy/strings";
import { ZoneLegendItem } from "./ZoneLegendItem";

const css = stripComments(readCss("src/components/ZoneLegendItem.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): ZoneLegendItem {
  const el = document.createElement("sb-zone-legend-item") as ZoneLegendItem;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ZoneLegendItem rendering", () => {
  it("renders the swatch then the label in the master's fixed order", async () => {
    const el = create(zoneLegendItemFixture);
    await flush();

    expect(el.classList.contains("sb-zone-legend-item")).toBe(true);
    expect(el.getAttribute("data-zone")).toBe("z6");
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-zone-legend-item__swatch",
      "sb-zone-legend-item__label"
    ]);
    expect(el.querySelector(".sb-zone-legend-item__swatch")?.getAttribute("aria-hidden")).toBe(
      "true"
    );
    expect(el.querySelector(".sb-zone-legend-item__label")?.textContent).toBe("Z6 Anaerobic");
  });

  it("defaults the zone and label to the master's catalogue sample", async () => {
    const el = create();
    await flush();

    expect(el.zone).toBe("z1");
    expect(el.getAttribute("data-zone")).toBe("z1");
    expect(el.querySelector(".sb-zone-legend-item__label")?.textContent).toBe(
      t("components.zoneLegendItem.label")
    );
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(zoneLegendItemFixture);
    await flush();

    expect(el.getAttribute("zone")).toBe("z6");
    expect(el.getAttribute("label")).toBe("Z6 Anaerobic");

    el.setAttribute("zone", "z2");
    el.setAttribute("label", "Z2 Endurance");
    await flush();
    expect(el.zone).toBe("z2");
    expect(el.label).toBe("Z2 Endurance");
    expect(el.getAttribute("data-zone")).toBe("z2");
    expect(el.querySelector(".sb-zone-legend-item__label")?.textContent).toBe("Z2 Endurance");
  });

  it("hides the swatch and the label together when the label is cleared", async () => {
    const el = create(zoneLegendItemFixture);
    await flush();

    el.label = "";
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-zone-legend-item__label")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-zone-legend-item__swatch")?.hidden).toBe(true);
  });
});

describe("ZoneLegendItem stylesheet", () => {
  it("carries no colour literal and every var() resolves", async () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and all seven zone colours", async () => {
    for (const token of [
      "--color-text-secondary",
      "--zone-z1",
      "--zone-z2",
      "--zone-z3",
      "--zone-z4",
      "--zone-z5",
      "--zone-z6",
      "--zone-z7"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).not.toContain("@media");
  });

  it("draws the master's 140 x 20 item, 8 x 8 swatch and 11 px caption label", async () => {
    expect(css).toContain("inline-size: 140px");
    expect(css).toContain("min-block-size: 20px");
    expect(css).toContain("inline-size: 8px");
    expect(css).toContain("block-size: 8px");
    expect(css).toContain("font-size: var(--type-caption)");
    expect(css).toContain('.sb-zone-legend-item[data-zone="z6"] .sb-zone-legend-item__swatch');
    expect(css).toContain(".sb-zone-legend-item [hidden]");
  });

  it("draws the five heart-rate band swatches on zone.h1 … zone.h5 (issue 548)", async () => {
    for (const band of ["1", "2", "3", "4", "5"]) {
      expect(css).toContain(
        `.sb-zone-legend-item[data-zone="h${band}"] .sb-zone-legend-item__swatch`
      );
      const hrToken = `--zone-h${band}`;
      expect(css).toContain(`var(${hrToken})`);
    }
    expect(css).toContain('background-color: var(--color-border-strong)');
  });
});
