// cmp / scale-stepper DOM tests (UI-13; WKT-29, WKT-19, WKT-08): the master's
// regions in fixed order, the catalogue defaults, the 50–200 % bounds and the
// explicit canScaleDown / canScaleUp flags the ride screen passes, one bubbling
// sb-action per press carrying the delta, attribute / property reflection, the
// hidden label and unit, and the stylesheet contract (tokens only, 44 px hit
// areas, no colour literal).
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { scaleStepperFixture } from "../../tests/fixtures/scale-stepper";
import { t } from "../copy/strings";
import { ScaleStepper } from "./ScaleStepper";

const css = stripComments(readCss("src/components/ScaleStepper.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
  delta?: number;
}

function create(props: Record<string, unknown> = {}): ScaleStepper {
  const el = document.createElement("sb-scale-stepper") as ScaleStepper;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): Array<{ detail: ActionDetail; bubbles: boolean }> {
  const events: Array<{ detail: ActionDetail; bubbles: boolean }> = [];
  el.addEventListener("sb-action", (event) => {
    const custom = event as CustomEvent<ActionDetail>;
    events.push({ detail: custom.detail, bubbles: custom.bubbles });
  });
  return events;
}

function minus(el: ScaleStepper): HTMLButtonElement {
  const button = el.querySelector<HTMLButtonElement>(".sb-scale-stepper__button-minus");
  if (button === null) throw new Error("minus control missing");
  return button;
}

function plus(el: ScaleStepper): HTMLButtonElement {
  const button = el.querySelector<HTMLButtonElement>(".sb-scale-stepper__button-plus");
  if (button === null) throw new Error("plus control missing");
  return button;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ScaleStepper rendering", () => {
  it("renders the label over the [− | value % | +] group, with no bounds line", async () => {
    const el = create(scaleStepperFixture);
    await flush();

    expect(el.classList.contains("sb-scale-stepper")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-scale-stepper__label",
      "sb-scale-stepper__controls"
    ]);
    const controls = el.querySelector(".sb-scale-stepper__controls");
    expect([...(controls?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-scale-stepper__button sb-scale-stepper__button-minus",
      "sb-scale-stepper__value-slot",
      "sb-scale-stepper__button sb-scale-stepper__button-plus"
    ]);

    expect(el.querySelector(".sb-scale-stepper__label")?.textContent).toBe("RIDE SCALE");
    expect(el.querySelector(".sb-scale-stepper__value")?.textContent).toBe("125");
    expect(el.querySelector(".sb-scale-stepper__unit")?.textContent).toBe("%");
    expect(el.querySelector(".sb-scale-stepper__button-minus .sb-scale-stepper__glyph")?.textContent).toBe(
      t("components.scaleStepper.glyphMinus")
    );
    expect(el.querySelector(".sb-scale-stepper__button-plus .sb-scale-stepper__glyph")?.textContent).toBe(
      t("components.scaleStepper.glyphPlus")
    );
    expect(el.getAttribute("data-state")).toBe("default");
    // No bounds caption: the ride band has no second line of air (master).
    expect(el.querySelector(".sb-scale-stepper__bounds")).toBeNull();
  });

  it("defaults every text and the value to the master's sample from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.label).toBe("SCALE");
    expect(el.unit).toBe("%");
    expect(el.value).toBe(100);
    expect(el.querySelector(".sb-scale-stepper__label")?.textContent).toBe(
      t("components.scaleStepper.label")
    );
    expect(el.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    expect(el.getAttribute("data-state")).toBe("default");
  });

  it("renders the two controls as native buttons with accessible names", async () => {
    const el = create(scaleStepperFixture);
    await flush();

    expect(minus(el).tagName).toBe("BUTTON");
    expect(plus(el).tagName).toBe("BUTTON");
    expect(minus(el).getAttribute("type")).toBe("button");
    expect(plus(el).getAttribute("type")).toBe("button");
    expect(minus(el).getAttribute("aria-label")).toBe(
      `${t("components.scaleStepper.decrease")} RIDE SCALE`
    );
    expect(plus(el).getAttribute("aria-label")).toBe(
      `${t("components.scaleStepper.increase")} RIDE SCALE`
    );
    expect(el.querySelector(".sb-scale-stepper__glyph")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(scaleStepperFixture);
    await flush();

    expect(el.getAttribute("label")).toBe("RIDE SCALE");
    expect(el.getAttribute("value")).toBe("125");
    expect(el.getAttribute("can-decrease")).toBe("true");
    expect(el.getAttribute("can-increase")).toBe("true");
    expect(el.getAttribute("decrease-name")).toBe("scaleDown");
    expect(el.getAttribute("increase-name")).toBe("scaleUp");

    // min 50 / max 200 are the master's defaults, so the fixture reflects no
    // attribute for them; a non-default bound does.
    expect(el.hasAttribute("min")).toBe(false);
    expect(el.hasAttribute("max")).toBe(false);
    el.min = 60;
    el.max = 180;
    await flush();
    expect(el.getAttribute("min")).toBe("60");
    expect(el.getAttribute("max")).toBe("180");

    el.step = 5;
    await flush();
    expect(el.getAttribute("step")).toBe("5");
    expect(el.step).toBe(5);

    el.setAttribute("value", "80");
    el.setAttribute("can-increase", "false");
    await flush();
    expect(el.value).toBe(80);
    expect(el.canIncrease).toBe(false);
    expect(el.querySelector(".sb-scale-stepper__value")?.textContent).toBe("80");
    expect(el.getAttribute("data-state")).toBe("at max");
  });

  it("hides the label and the unit when they are cleared", async () => {
    const el = create({ ...scaleStepperFixture, label: "", unit: "" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-scale-stepper__label")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-scale-stepper__unit")?.hidden).toBe(true);
    expect(minus(el).getAttribute("aria-label")).toBe(t("components.scaleStepper.decrease"));
  });
});

describe("ScaleStepper action", () => {
  it("emits one bubbling sb-action with the delta on each press", async () => {
    const el = create(scaleStepperFixture);
    await flush();
    const events = listen(el.parentElement ?? el);

    minus(el).click();
    plus(el).click();

    expect(events.map((event) => event.detail)).toEqual([
      { name: "scaleDown", delta: -1 },
      { name: "scaleUp", delta: 1 }
    ]);
    expect(events.every((event) => event.bubbles)).toBe(true);
  });

  it("carries the step as the delta and defaults the action names", async () => {
    const el = create({ value: 100, step: 1 });
    await flush();
    const events = listen(el);

    minus(el).click();
    plus(el).click();

    expect(events.map((event) => event.detail)).toEqual([
      { name: "decrease", delta: -1 },
      { name: "increase", delta: 1 }
    ]);
  });
});

describe("ScaleStepper bounds (WKT-29, WKT-08)", () => {
  it("takes the + bound from the explicit canScaleUp flag and stays silent", async () => {
    const el = create({ ...scaleStepperFixture, canIncrease: false });
    await flush();

    expect(el.canIncrease).toBe(false);
    expect(el.canDecrease).toBe(true);
    expect(el.getAttribute("data-state")).toBe("at max");
    expect(plus(el).disabled).toBe(true);
    expect(minus(el).disabled).toBe(false);

    const events = listen(el);
    plus(el).click();
    expect(events).toHaveLength(0);
    minus(el).click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "scaleDown", delta: -1 }]);
  });

  it("takes the − bound from the explicit canScaleDown flag and stays silent", async () => {
    const el = create({ ...scaleStepperFixture, canDecrease: false });
    await flush();

    expect(el.canDecrease).toBe(false);
    expect(el.canIncrease).toBe(true);
    expect(el.getAttribute("data-state")).toBe("at min");
    expect(minus(el).disabled).toBe(true);
    expect(plus(el).disabled).toBe(false);

    const events = listen(el);
    minus(el).click();
    expect(events).toHaveLength(0);
    plus(el).click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "scaleUp", delta: 1 }]);
  });

  it("derives the bound from value vs min/max when no flag is set", async () => {
    const high = create({ value: 200 });
    await flush();
    expect(high.getAttribute("data-state")).toBe("at max");
    expect(plus(high).disabled).toBe(true);
    expect(minus(high).disabled).toBe(false);

    const low = create({ value: 50 });
    await flush();
    expect(low.getAttribute("data-state")).toBe("at min");
    expect(minus(low).disabled).toBe(true);
    expect(plus(low).disabled).toBe(false);

    const mid = create({ value: 100 });
    await flush();
    expect(mid.getAttribute("data-state")).toBe("default");
    expect(minus(mid).disabled).toBe(false);
    expect(plus(mid).disabled).toBe(false);
  });

  it("shows no error text at either bound — the disabled control is the whole message", async () => {
    for (const props of [{ canIncrease: false }, { canDecrease: false }]) {
      const el = create({ ...scaleStepperFixture, ...props });
      await flush();
      const text = `${el.textContent ?? ""} ${el.getAttribute("data-state") ?? ""}`.toLowerCase();
      expect(text).not.toContain("error");
      expect(text).not.toContain("must");
      expect(text).not.toContain("invalid");
      el.remove();
    }
  });
});

describe("ScaleStepper stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("draws the master's 44 px hit areas and the 86 px value slot", () => {
    expect(css).toContain("inline-size: 44px");
    expect(css).toContain("block-size: 44px");
    expect(css).toContain("inline-size: 86px");
  });

  it("centres the value row on the − / + boxes (operator report 2026-12-19)", () => {
    // A block-level host (no inline line box offset) and a value slot whose
    // 35 px value box sits 4 px from the top of the 44 px row instead of 8.
    expect(css).toMatch(/\.sb-scale-stepper\s*\{[^}]*display:\s*flex/);
    expect(css).not.toContain("display: inline-flex;\n  flex-direction: column");
    const slot = /\.sb-scale-stepper__value-slot\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(slot).toContain("align-items: baseline");
    expect(slot).toContain("padding-block-start: var(--space-1)");
    expect(slot).not.toContain("var(--space-2)");
  });

  it("resolves its colours and type steps from tokens", () => {
    for (const token of [
      "--color-border-strong",
      "--color-text-primary",
      "--color-text-secondary",
      "--color-text-disabled",
      "--radius-sm",
      "--type-metric-medium",
      "--type-title-section",
      "--type-caption",
      "--type-small"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).not.toContain("@media");
    expect(css).toContain(".sb-scale-stepper [hidden]");
  });
});
