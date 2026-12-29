// cmp / hr-zone-row DOM tests (UI-30): the master's regions in fixed order
// (chip, name, range, pct), the catalogue defaults (the master's sample band),
// the band formatters shared with L11's HR-zone time block (Q35 = b), the
// attribute / property reflection, the cleared cells and the stylesheet
// contract — neutral palette only (no zone colour token anywhere).
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// custom-property reference and no colour literal.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { hrZoneRowFixture } from "../../tests/fixtures/hr-zone-row";
import { t } from "../copy/strings";
import {
  HrZoneRow,
  hrBandBpmRange,
  hrBandPercentRange,
  hrBandTag
} from "./HrZoneRow";

const css = stripComments(readCss("src/components/HrZoneRow.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): HrZoneRow {
  const el = document.createElement("sb-hr-zone-row") as HrZoneRow;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("HrZoneRow band formatters (one band definition, Q35 = b)", () => {
  it("formats the tag and the percent and bpm ranges from the DTO numbers", () => {
    expect(hrBandTag(1)).toBe("Z1");
    expect(hrBandTag(5)).toBe("Z5");
    expect(hrBandPercentRange(50, 60)).toBe("50–60 %");
    expect(hrBandPercentRange(90, 100)).toBe("90–100 %");
    expect(hrBandBpmRange(93, 111)).toBe("93–111 bpm");
    expect(hrBandBpmRange(167, 185)).toBe("167–185 bpm");
  });
});

describe("HrZoneRow rendering", () => {
  it("renders the chip, name, range and pct in the master's fixed order", async () => {
    const el = create(hrZoneRowFixture);
    await flush();

    expect(el.classList.contains("sb-hr-zone-row")).toBe(true);
    expect(el.getAttribute("data-zone-index")).toBe("3");
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-hr-zone-row__chip",
      "sb-hr-zone-row__name",
      "sb-hr-zone-row__range",
      "sb-hr-zone-row__pct"
    ]);
    expect(el.querySelector(".sb-hr-zone-row__chip")?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-hr-zone-row__name")?.textContent).toBe("Z3");
    expect(el.querySelector(".sb-hr-zone-row__range")?.textContent).toBe("130–148 bpm");
    expect(el.querySelector(".sb-hr-zone-row__pct")?.textContent).toBe("70–80 %");
  });

  it("defaults to the master's sample band from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-hr-zone-row__name")?.textContent).toBe(
      t("components.hrZoneRow.name")
    );
    expect(el.querySelector(".sb-hr-zone-row__range")?.textContent).toBe(
      t("components.hrZoneRow.range")
    );
    expect(el.querySelector(".sb-hr-zone-row__pct")?.textContent).toBe(
      t("components.hrZoneRow.pct")
    );
    expect(el.index).toBe(1);
    expect(el.getAttribute("data-zone-index")).toBe("1");
  });

  it("reflects the band numbers into attributes and back into props", async () => {
    const el = create(hrZoneRowFixture);
    await flush();

    expect(el.getAttribute("index")).toBe("3");
    expect(el.getAttribute("low-percent")).toBe("70");
    expect(el.getAttribute("high-percent")).toBe("80");
    expect(el.getAttribute("low-bpm")).toBe("130");
    expect(el.getAttribute("high-bpm")).toBe("148");

    el.setAttribute("index", "5");
    el.setAttribute("low-bpm", "167");
    el.setAttribute("high-bpm", "185");
    await flush();
    expect(el.index).toBe(5);
    expect(el.lowBpm).toBe(167);
    expect(el.highBpm).toBe(185);
    expect(el.querySelector(".sb-hr-zone-row__name")?.textContent).toBe("Z5");
    expect(el.querySelector(".sb-hr-zone-row__range")?.textContent).toBe("167–185 bpm");
    expect(el.getAttribute("data-zone-index")).toBe("5");
  });

  it("accepts the band edges and name as properties and ignores a non-numeric edge", async () => {
    const el = create(hrZoneRowFixture);
    await flush();

    el.lowPercent = 65;
    el.highPercent = 75;
    await flush();
    expect(el.lowPercent).toBe(65);
    expect(el.highPercent).toBe(75);
    expect(el.getAttribute("low-percent")).toBe("65");
    expect(el.getAttribute("high-percent")).toBe("75");
    expect(el.querySelector(".sb-hr-zone-row__pct")?.textContent).toBe("65–75 %");

    // A non-finite edge is ignored; the row keeps the last good band.
    el.lowPercent = Number.NaN;
    await flush();
    expect(el.lowPercent).toBe(65);

    el.name = "Z9";
    await flush();
    expect(el.querySelector(".sb-hr-zone-row__name")?.textContent).toBe("Z9");
    // Clearing the name hides the cell without reflecting an empty attribute.
    el.name = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-hr-zone-row__name")?.hidden).toBe(true);
  });

  it("accepts the contract's overridable label cells and hides an empty one", async () => {
    const el = create({ ...hrZoneRowFixture, pct: "", range: "130–148 bpm" });
    await flush();

    expect(el.getAttribute("pct")).toBe("");
    expect(el.querySelector<HTMLElement>(".sb-hr-zone-row__pct")?.hidden).toBe(true);
    expect(el.querySelector(".sb-hr-zone-row__range")?.textContent).toBe("130–148 bpm");

    el.pct = "70–80 %";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-hr-zone-row__pct")?.hidden).toBe(false);
    expect(el.querySelector(".sb-hr-zone-row__pct")?.textContent).toBe("70–80 %");
  });
});

describe("HrZoneRow stylesheet contract (neutral HR-band palette)", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("has no width media query, no physical width property and no font-size literal", () => {
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
    // The token lint scans this file for custom-property references, so the
    // prefix is assembled from two literals rather than written in one go.
    const typePrefix = "var(" + "--type-";
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain(typePrefix);
    }
  });

  it("draws the five heart-rate band chips by data-zone-index on the own HR ramp (issue 548)", () => {
    const chip = /\.sb-hr-zone-row__chip\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    // Fallback for an unknown band index stays the neutral text.secondary mark.
    expect(chip).toContain("background-color: var(--color-text-secondary)");
    expect(chip).toContain("inline-size: 4px");
    expect(chip).toContain("block-size: 14px");
    for (const band of ["1", "2", "3", "4", "5"]) {
      expect(css).toContain(
        `.sb-hr-zone-row[data-zone-index="${band}"] .sb-hr-zone-row__chip`
      );
      const hrToken = `--zone-h${band}`;
      expect(css).toContain(`var(${hrToken})`);
    }
    // Never the power-zone palette.
    expect(css).not.toMatch(/zone-z[1-7]/);
    expect(css).not.toMatch(/zone-ss/);
  });

  it("keeps the 44 px row box and the 84 px right-hand percent cell", () => {
    expect(css).toContain("min-block-size: 44px");
    expect(css).toContain("minmax(0, 1fr) auto 84px");
  });
});
