// cmp / stat-power DOM tests (UI-12): the master's regions in fixed order
// (label, figure = value + unit, delta), the catalogue defaults, the stale
// override family (LIVE-06), the collapsed regions on "" and the stylesheet
// contract (tokens color.status.success, color.text.primary,
// color.text.secondary; 64/700 value; tabular figures).

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { statPowerFixture } from "../../tests/fixtures/stat-power";
import { t } from "../copy/strings";
import { StatPower } from "./StatPower";

const css = stripComments(readCss("src/components/StatPower.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): StatPower {
  const el = document.createElement("sb-stat-power") as StatPower;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("StatPower rendering", () => {
  it("renders label, value, unit and delta in the master's fixed order", async () => {
    const el = create(statPowerFixture);
    await flush();

    expect(el.classList.contains("sb-stat-power")).toBe(true);
    expect(el.querySelector(".sb-stat-power__label")?.textContent).toBe("POWER · 3 s AVG");
    expect(el.querySelector(".sb-stat-power__value")?.textContent).toBe("214");
    expect(el.querySelector(".sb-stat-power__unit")?.textContent).toBe("W");
    expect(el.querySelector(".sb-stat-power__delta")?.textContent).toBe(
      "+11 W · effective FTP 225 W"
    );
    expect(el.getAttribute("data-stale")).toBe("true");
  });

  it("defaults every text to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-stat-power__label")?.textContent).toBe(
      t("components.statPower.label")
    );
    expect(el.querySelector(".sb-stat-power__value")?.textContent).toBe(
      t("components.statPower.value")
    );
    expect(el.querySelector(".sb-stat-power__unit")?.textContent).toBe(
      t("components.statPower.unit")
    );
    expect(el.querySelector(".sb-stat-power__delta")?.textContent).toBe(
      t("components.statPower.delta")
    );
    expect(el.stale).toBe(false);
    expect(el.getAttribute("data-stale")).toBe("false");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(statPowerFixture);
    await flush();

    expect(el.getAttribute("label")).toBe("POWER · 3 s AVG");
    expect(el.getAttribute("value")).toBe("214");
    expect(el.getAttribute("delta")).toBe("+11 W · effective FTP 225 W");
    expect(el.hasAttribute("stale")).toBe(true);

    el.setAttribute("value", "219");
    el.setAttribute("stale", "");
    await flush();
    expect(el.value).toBe("219");
    expect(el.stale).toBe(true);
    expect(el.querySelector(".sb-stat-power__value")?.textContent).toBe("219");
  });

  it("hides a cleared label, value, unit or delta", async () => {
    const el = create({ ...statPowerFixture, delta: "", stale: false });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-stat-power__delta")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-stat-power__label")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-stat-power__value")?.hidden).toBe(false);
    expect(el.getAttribute("data-stale")).toBe("false");
  });
});

describe("StatPower stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the stale override", () => {
    for (const token of ["--color-status-success", "--color-text-primary", "--color-text-secondary"]) {
      expect(css).toContain(token);
    }
    expect(css).toContain('data-stale="true"');
    expect(css).not.toContain("@media");
  });

  it("draws the 64/700 value and the tabular figures", () => {
    expect(css).toContain("font-size: var(--type-display-metric)");
    expect(css).toContain("font-weight: 700");
    expect(css).toContain("font-variant-numeric: tabular-nums");
    expect(css).toContain(".sb-stat-power [hidden]");
  });
});
