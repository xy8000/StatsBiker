// cmp / stepper DOM tests (UI-09): the master's regions in fixed order, the
// catalogue defaults, the bounded state (WKT-08: a native disabled control at
// the bound, no error text), one bubbling sb-action per press carrying the
// delta, attribute/property reflection, the hidden lines, and the stylesheet
// contract (tokens only, 44 px hit areas, no colour literal).

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { stepperFixture } from "../../tests/fixtures/stepper";
import { t } from "../copy/strings";
import { Stepper } from "./Stepper";

const css = stripComments(readCss("src/components/Stepper.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
  delta?: number;
}

function create(props: Record<string, unknown> = {}): Stepper {
  const el = document.createElement("sb-stepper") as Stepper;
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

function minus(el: Stepper): HTMLButtonElement {
  const button = el.querySelector<HTMLButtonElement>(".sb-stepper__button-minus");
  if (button === null) throw new Error("minus control missing");
  return button;
}

function plus(el: Stepper): HTMLButtonElement {
  const button = el.querySelector<HTMLButtonElement>(".sb-stepper__button-plus");
  if (button === null) throw new Error("plus control missing");
  return button;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("Stepper rendering", () => {
  it("renders label, control group [− | value unit | +] and bounds in fixed order", async () => {
    const el = create(stepperFixture);
    await flush();

    expect(el.classList.contains("sb-stepper")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-stepper__label",
      "sb-stepper__controls",
      "sb-stepper__bounds"
    ]);
    const controls = el.querySelector(".sb-stepper__controls");
    expect([...(controls?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-stepper__button sb-stepper__button-minus",
      "sb-stepper__value-slot",
      "sb-stepper__button sb-stepper__button-plus"
    ]);

    expect(el.querySelector(".sb-stepper__label")?.textContent).toBe(stepperFixture.label);
    expect(el.querySelector(".sb-stepper__value")?.textContent).toBe(String(stepperFixture.value));
    expect(el.querySelector(".sb-stepper__unit")?.textContent).toBe(stepperFixture.unit);
    expect(el.querySelector(".sb-stepper__bounds")?.textContent).toBe(stepperFixture.bounds);
    expect(el.querySelector(".sb-stepper__button-minus .sb-stepper__glyph")?.textContent).toBe(
      t("components.stepper.glyphMinus")
    );
    expect(el.querySelector(".sb-stepper__button-plus .sb-stepper__glyph")?.textContent).toBe(
      t("components.stepper.glyphPlus")
    );
    expect(el.getAttribute("data-state")).toBe("default");
  });

  it("defaults every text to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.label).toBe("FTP");
    expect(el.unit).toBe("W");
    expect(el.bounds).toBe("150 – 300 W");
    expect(el.value).toBe(225);
    expect(el.querySelector(".sb-stepper__value")?.textContent).toBe("225");
    expect(el.querySelector(".sb-stepper__label")?.textContent).toBe(
      t("components.stepper.label")
    );
    expect(el.getAttribute("data-state")).toBe("default");
  });

  it("renders the two controls as native buttons with accessible names", async () => {
    const el = create(stepperFixture);
    await flush();

    const dec = minus(el);
    const inc = plus(el);
    expect(dec.tagName).toBe("BUTTON");
    expect(inc.tagName).toBe("BUTTON");
    expect(dec.getAttribute("type")).toBe("button");
    expect(inc.getAttribute("type")).toBe("button");
    expect(dec.getAttribute("aria-label")).toBe(
      `${t("components.stepper.decrease")} ${stepperFixture.label}`
    );
    expect(inc.getAttribute("aria-label")).toBe(
      `${t("components.stepper.increase")} ${stepperFixture.label}`
    );
    expect(el.querySelector(".sb-stepper__glyph")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(stepperFixture);
    await flush();

    expect(el.getAttribute("label")).toBe(stepperFixture.label);
    expect(el.getAttribute("value")).toBe(String(stepperFixture.value));
    expect(el.getAttribute("min")).toBe("1");
    expect(el.getAttribute("max")).toBe("99");
    expect(el.getAttribute("decrease-name")).toBe("repeatDown");
    expect(el.getAttribute("increase-name")).toBe("repeatUp");

    el.step = 2;
    await flush();
    expect(el.getAttribute("step")).toBe("2");
    expect(el.step).toBe(2);

    el.setAttribute("value", "7");
    el.setAttribute("label", "FTP");
    await flush();
    expect(el.value).toBe(7);
    expect(el.label).toBe("FTP");
    expect(el.querySelector(".sb-stepper__value")?.textContent).toBe("7");
    expect(el.querySelector(".sb-stepper__label")?.textContent).toBe("FTP");
  });

  it("hides the label, unit and bounds lines when they are cleared", async () => {
    const el = create({ ...stepperFixture, label: "", unit: "", bounds: "" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-stepper__label")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-stepper__unit")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-stepper__bounds")?.hidden).toBe(true);
    // The accessible names fall back to the bare verb with no label.
    expect(minus(el).getAttribute("aria-label")).toBe(t("components.stepper.decrease"));
  });

  it("names the controls from `name` while the label stays hidden (issue 349)", async () => {
    const el = create({ ...stepperFixture, label: "", name: "RESISTANCE" });
    await flush();

    // No label line in the DOM; the subject is the `name` prop's.
    expect(el.querySelector<HTMLElement>(".sb-stepper__label")?.hidden).toBe(true);
    expect(el.getAttribute("name")).toBe("RESISTANCE");
    expect(minus(el).getAttribute("aria-label")).toBe(
      `${t("components.stepper.decrease")} RESISTANCE`
    );
    expect(plus(el).getAttribute("aria-label")).toBe(
      `${t("components.stepper.increase")} RESISTANCE`
    );

    // A visible label still loses to an explicit name; clearing `name` hands
    // the subject back to the label and removes the attribute.
    el.label = "GEAR";
    await flush();
    expect(minus(el).getAttribute("aria-label")).toBe(
      `${t("components.stepper.decrease")} RESISTANCE`
    );
    el.name = "";
    await flush();
    expect(el.name).toBe("");
    expect(el.hasAttribute("name")).toBe(false);
    expect(minus(el).getAttribute("aria-label")).toBe(
      `${t("components.stepper.decrease")} GEAR`
    );

    // The attribute form writes the same prop (no render pass in between).
    el.setAttribute("name", "FTP");
    await flush();
    expect(el.name).toBe("FTP");
    expect(plus(el).getAttribute("aria-label")).toBe(
      `${t("components.stepper.increase")} FTP`
    );
    // A cleared name on an unlabelled stepper reads the bare verb again.
    el.label = "";
    el.name = "";
    await flush();
    expect(minus(el).getAttribute("aria-label")).toBe(t("components.stepper.decrease"));
  });
});

describe("Stepper action", () => {
  it("emits one bubbling sb-action with the delta on each press", async () => {
    const el = create(stepperFixture);
    await flush();
    const events = listen(el.parentElement ?? el);

    minus(el).click();
    plus(el).click();

    expect(events.map((event) => event.detail)).toEqual([
      { name: "repeatDown", delta: -1 },
      { name: "repeatUp", delta: 1 }
    ]);
    expect(events.every((event) => event.bubbles)).toBe(true);
  });

  it("carries the step as the delta and defaults the action names", async () => {
    const el = create({ value: 225, min: 150, max: 300, step: 5 });
    await flush();
    const events = listen(el);

    minus(el).click();
    plus(el).click();

    expect(events.map((event) => event.detail)).toEqual([
      { name: "decrease", delta: -5 },
      { name: "increase", delta: 5 }
    ]);
  });
});

describe("Stepper bounds (WKT-08)", () => {
  it("disables the − control at the lower bound and emits nothing", async () => {
    const el = create({ ...stepperFixture, value: 1 });
    await flush();

    expect(el.canDecrease).toBe(false);
    expect(el.canIncrease).toBe(true);
    expect(el.atBound).toBe(true);
    expect(el.getAttribute("data-state")).toBe("at bound");
    expect(minus(el).disabled).toBe(true);
    expect(plus(el).disabled).toBe(false);

    const events = listen(el);
    minus(el).click();
    expect(events).toHaveLength(0);
    plus(el).click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "repeatUp", delta: 1 }]);
  });

  it("disables the + control at the upper bound and emits nothing", async () => {
    const el = create({ ...stepperFixture, value: 99 });
    await flush();

    expect(el.canDecrease).toBe(true);
    expect(el.canIncrease).toBe(false);
    expect(el.atBound).toBe(true);
    expect(plus(el).disabled).toBe(true);
    expect(minus(el).disabled).toBe(false);

    const events = listen(el);
    plus(el).click();
    expect(events).toHaveLength(0);
    minus(el).click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "repeatDown", delta: -1 }]);
  });

  it("shows no error text at either bound — the disabled control is the whole message", async () => {
    for (const value of [1, 99]) {
      const el = create({ ...stepperFixture, value });
      await flush();
      const text = (el.textContent ?? "").toLowerCase();
      expect(text).not.toContain("error");
      expect(text).not.toContain("must");
      expect(text).not.toContain("invalid");
      el.remove();
    }
  });
});

describe("Stepper stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("draws the master's 44 px hit areas and the 86 px value slot", () => {
    expect(css).toContain("inline-size: 44px");
    expect(css).toContain("block-size: 44px");
    expect(css).toContain("inline-size: 86px");
  });

  it("draws the cells in the segmented control's look (operator report 2026-12-20)", () => {
    const button = css.slice(css.indexOf(".sb-stepper__button {"));
    const rule = button.slice(0, button.indexOf("}"));
    // A filled block on the subtle surface step with radius.md and no rim —
    // the ERG/SIM control's look, not the old outlined 44 px square.
    expect(rule).toContain("border: 0");
    expect(rule).toContain("border-radius: var(--radius-md)");
    expect(rule).toContain("background-color: var(--color-bg-subtle)");
    expect(rule).not.toContain("--color-border-strong");
    expect(rule).not.toContain("--radius-sm");
    // The accent fill of the segmented control's active segment while held.
    const active = css.slice(css.indexOf(":active:not([disabled])"));
    expect(active.slice(0, active.indexOf("}"))).toContain("var(--color-accent-brand)");
    expect(active.slice(0, active.indexOf("}"))).toContain("var(--color-accent-on-brand)");
    // The bound stays unmistakable: the glyph dims to the disabled label
    // colour on the same filled cell (no second fill, no error text).
    const disabled = css.slice(css.indexOf(".sb-stepper__button[disabled] {"));
    expect(disabled.slice(0, disabled.indexOf("}"))).toContain("var(--color-text-disabled)");
    expect(disabled.slice(0, disabled.indexOf("}"))).toContain("cursor: default");
  });

  it("resolves its colours and type steps from tokens", () => {
    for (const token of [
      "--color-bg-subtle",
      "--color-accent-brand",
      "--color-accent-on-brand",
      "--color-text-primary",
      "--color-text-secondary",
      "--color-text-disabled",
      "--radius-md",
      "--type-metric-medium",
      "--type-title-section",
      "--type-caption",
      "--type-small"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).not.toContain("@media");
    expect(css).toContain(".sb-stepper [hidden]");
    // The label is the panel's overline, upper-cased like the DSN-04 REPEATS.
    const label = css.slice(css.indexOf(".sb-stepper__label {"));
    expect(label.slice(0, label.indexOf("}"))).toContain("text-transform: uppercase");
  });
});
