// cmp / stat-target DOM tests (UI-12): label over the value + zone block, the
// catalogue defaults (Z3), the zone word mapping (z4 -> Z4, data-zone), the
// zone block hidden on "" and the stylesheet contract (tokens
// color.text.primary, color.text.secondary and the seven zone rules).

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { statTargetFixture } from "../../tests/fixtures/stat-target";
import { t } from "../copy/strings";
import { StatTarget } from "./StatTarget";

const css = stripComments(readCss("src/components/StatTarget.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): StatTarget {
  const el = document.createElement("sb-stat-target") as StatTarget;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("StatTarget rendering", () => {
  it("renders the label, the 32/600 value and the zone block", async () => {
    const el = create(statTargetFixture);
    await flush();

    expect(el.classList.contains("sb-stat-target")).toBe(true);
    expect(el.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z4 · NOT ENFORCED"
    );
    expect(el.querySelector(".sb-stat-target__value")?.textContent).toBe("268 W");
    expect(el.querySelector(".sb-stat-target__zone-label")?.textContent).toBe("Z4");
    expect(el.getAttribute("data-zone")).toBe("z4");
    expect(el.querySelector<HTMLElement>(".sb-stat-target__zone")?.hidden).toBe(false);
  });

  it("defaults every text to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-stat-target__label")?.textContent).toBe(
      t("components.statTarget.label")
    );
    expect(el.querySelector(".sb-stat-target__value")?.textContent).toBe(
      t("components.statTarget.value")
    );
    expect(el.querySelector(".sb-stat-target__zone-label")?.textContent).toBe(
      t("components.statTarget.zone")
    );
    expect(el.getAttribute("data-zone")).toBe("z3");
  });

  it("prints the ANA-11 zone word in its drawn uppercase form", async () => {
    const el = create({ zone: "z6" });
    await flush();
    expect(el.querySelector(".sb-stat-target__zone-label")?.textContent).toBe("Z6");
    expect(el.getAttribute("data-zone")).toBe("z6");

    el.zone = "z9";
    await flush();
    expect(el.querySelector(".sb-stat-target__zone-label")?.textContent).toBe("z9");
    expect(el.getAttribute("data-zone")).toBe("z9");
  });

  it("hides the zone block when the zone word is cleared", async () => {
    const el = create({ ...statTargetFixture, zone: "" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-stat-target__zone")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-stat-target__label")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-stat-target__value")?.hidden).toBe(false);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(statTargetFixture);
    await flush();

    expect(el.getAttribute("label")).toBe("TARGET · Z4 · NOT ENFORCED");
    expect(el.getAttribute("value")).toBe("268 W");
    expect(el.getAttribute("zone")).toBe("z4");

    el.setAttribute("zone", "z5");
    el.setAttribute("value", "300 W");
    await flush();
    expect(el.zone).toBe("z5");
    expect(el.value).toBe("300 W");
    expect(el.querySelector(".sb-stat-target__zone-label")?.textContent).toBe("Z5");
  });
});

describe("StatTarget stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and all seven zone chip rules", () => {
    for (const token of ["--color-text-primary", "--color-text-secondary", "--color-border-strong"]) {
      expect(css).toContain(token);
    }
    for (let zone = 1; zone <= 7; zone += 1) {
      expect(css).toContain(`data-zone="z${zone}"`);
      expect(css).toContain(`--zone-z${zone}`);
    }
    expect(css).not.toContain("@media");
  });

  it("draws the 32/600 value and the 4 x 40 zone chip", () => {
    expect(css).toContain("font-size: var(--type-metric-medium)");
    expect(css).toContain("inline-size: 4px");
    expect(css).toContain("block-size: 40px");
    expect(css).toContain(".sb-stat-target [hidden]");
  });
});
