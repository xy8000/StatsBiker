// cmp / pref-row-phone DOM tests (issue 497): the row renders its label, value,
// chevron and 1 px divider in fixed order, hides the value column for an empty
// value (the Diagnostics/Setup rows), is keyboard-activatable as a button when
// it carries an action (role="button", tabindex 0; click, Enter and Space emit
// one bubbling `sb-action`) and is an inert row otherwise; the stylesheet
// resolves from tokens and pins the 48 px master box.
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
import { t } from "../copy/strings";
import { PrefRowPhone } from "./PrefRowPhone";

const css = stripComments(readCss("src/components/PrefRowPhone.css"));

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): PrefRowPhone {
  const el = document.createElement("sb-pref-row-phone") as PrefRowPhone;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): {
  events: Array<{ detail: ActionDetail; bubbles: boolean; target: EventTarget | null }>;
} {
  const events: Array<{
    detail: ActionDetail;
    bubbles: boolean;
    target: EventTarget | null;
  }> = [];
  el.addEventListener("sb-action", (event) => {
    const custom = event as CustomEvent<ActionDetail>;
    events.push({ detail: custom.detail, bubbles: custom.bubbles, target: custom.target });
  });
  return { events };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("PrefRowPhone rendering", () => {
  it("renders the row with label, value, chevron and divider in fixed order", async () => {
    const el = create({ label: "Paired devices", value: "3 paired \u00b7 BLE available", action: "openDevices" });
    await flush();

    expect(el.classList.contains("sb-pref-row-phone")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-pref-row-phone__row",
      "sb-pref-row-phone__rule"
    ]);
    const row = el.querySelector(".sb-pref-row-phone__row");
    expect([...(row?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-pref-row-phone__label",
      "sb-pref-row-phone__value",
      "sb-pref-row-phone__chevron"
    ]);
    expect(el.querySelector(".sb-pref-row-phone__label")?.textContent).toBe("Paired devices");
    expect(el.querySelector(".sb-pref-row-phone__value")?.textContent).toBe(
      "3 paired \u00b7 BLE available"
    );
    expect(el.querySelector(".sb-pref-row-phone__chevron")?.textContent).toBe("\u203a");
    expect(el.querySelector(".sb-pref-row-phone__chevron")?.getAttribute("aria-hidden")).toBe(
      "true"
    );
    expect(el.querySelector(".sb-pref-row-phone__rule")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("renders the master samples by default", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-pref-row-phone__label")?.textContent).toBe(
      t("components.prefRowPhone.label")
    );
    expect(el.querySelector(".sb-pref-row-phone__value")?.textContent).toBe(
      t("components.prefRowPhone.value")
    );
    expect(el.label).toBe(t("components.prefRowPhone.label"));
    expect(el.value).toBe(t("components.prefRowPhone.value"));
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ label: "Retention", value: "12 months", action: "editRetention" });
    await flush();
    expect(el.getAttribute("label")).toBe("Retention");
    expect(el.getAttribute("value")).toBe("12 months");
    expect(el.getAttribute("action")).toBe("editRetention");

    el.setAttribute("label", "Cluster");
    el.setAttribute("value", "No paired devices");
    await flush();
    expect(el.label).toBe("Cluster");
    expect(el.querySelector(".sb-pref-row-phone__label")?.textContent).toBe("Cluster");
    expect(el.querySelector(".sb-pref-row-phone__value")?.textContent).toBe("No paired devices");
  });

  it("hides the value column when the value is empty and the label when empty too", async () => {
    const el = create({ label: "Diagnostics", value: "", action: "openDiagnostics" });
    await flush();
    const value = el.querySelector<HTMLSpanElement>(".sb-pref-row-phone__value");
    const label = el.querySelector<HTMLSpanElement>(".sb-pref-row-phone__label");
    expect(label?.hidden).toBe(false);
    expect(value?.hidden).toBe(true);
    expect(value?.textContent).toBe("");
    // The chevron is the row's affordance and stays visible without a value.
    expect(el.querySelector<HTMLSpanElement>(".sb-pref-row-phone__chevron")?.hidden).toBe(false);

    el.value = "Set up";
    await flush();
    expect(value?.hidden).toBe(false);
    expect(value?.textContent).toBe("Set up");

    el.applyProps({ label: "", value: "" });
    await flush();
    expect(label?.hidden).toBe(true);
    expect(label?.textContent).toBe("");
  });

  it("keeps the regions in place and does not re-create them on a prop change", async () => {
    const el = create({ label: "Retention", value: "Keep raw forever", action: "editRetention" });
    await flush();
    const before = [...el.children];
    const row = el.querySelector(".sb-pref-row-phone__row");

    el.value = "6 months";
    await flush();

    expect([...el.children]).toEqual(before);
    expect(el.querySelector(".sb-pref-row-phone__row")).toBe(row);
  });
});

describe("PrefRowPhone as a button", () => {
  it("is role=button and tabbable when it carries an action", async () => {
    const el = create({ label: "Retention", value: "12 months", action: "editRetention" });
    await flush();

    expect(el.activatable).toBe(true);
    expect(el.getAttribute("role")).toBe("button");
    expect(el.getAttribute("tabindex")).toBe("0");
  });

  it("is an inert row without an action", async () => {
    const el = create({ label: "Retention", value: "12 months" });
    await flush();

    expect(el.activatable).toBe(false);
    expect(el.getAttribute("role")).toBeNull();
    expect(el.hasAttribute("tabindex")).toBe(false);
    const { events } = listen(el);
    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(events).toHaveLength(0);
  });

  it("is keyboard-activatable: Enter and Space emit one bubbling sb-action", async () => {
    const el = create({ label: "Retention", value: "12 months", action: "editRetention" });
    await flush();
    const { events } = listen(el.parentElement ?? el);

    const enter = new KeyboardEvent("keydown", {
      key: "Enter",
      bubbles: true,
      cancelable: true
    });
    el.dispatchEvent(enter);
    expect(enter.defaultPrevented).toBe(true);

    const space = new KeyboardEvent("keydown", {
      key: " ",
      bubbles: true,
      cancelable: true
    });
    el.dispatchEvent(space);
    expect(space.defaultPrevented).toBe(true);

    expect(events.map((event) => event.detail)).toEqual([
      { name: "editRetention" },
      { name: "editRetention" }
    ]);
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("emits the action name on a click, including a click on an inner region", async () => {
    const el = create({ label: "Retention", value: "12 months", action: "editRetention" });
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "editRetention" }]);

    el.querySelector<HTMLSpanElement>(".sb-pref-row-phone__label")?.click();
    expect(events).toHaveLength(2);
    expect(events[1]?.detail).toEqual({ name: "editRetention" });
  });

  it("ignores key repeat and other keys", async () => {
    const el = create({ label: "Retention", value: "12 months", action: "editRetention" });
    await flush();
    const { events } = listen(el);

    el.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    el.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true })
    );
    expect(events).toHaveLength(0);
  });

  it("becomes inert again when the action is cleared", async () => {
    const el = create({ label: "Retention", value: "12 months", action: "editRetention" });
    await flush();
    const { events } = listen(el);

    el.action = "";
    await flush();

    expect(el.hasAttribute("action")).toBe(false);
    expect(el.getAttribute("role")).toBeNull();
    expect(el.hasAttribute("tabindex")).toBe(false);
    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(events).toHaveLength(0);
  });
});

describe("PrefRowPhone stylesheet", () => {
  it("carries no colour literal and no size literal beyond the 1 px divider", () => {
    expect(colourLiterals(css)).toEqual([]);
    const withoutRule = css.replace(/block-size:\s*1px;/g, "");
    expect(withoutRule).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("uses the contract's text, divider and type tokens", () => {
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--color-border-subtle",
      "--color-bg-subtle"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
    for (const token of [
      "--type-body",
      "--type-small",
      "--type-body-small-line-height",
      "--space-2",
      "--space-7",
      "--motion-fast",
      "--easing-standard"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
  });

  it("pins the 48 px master box, the hover fill and the explicit [hidden] rule", () => {
    expect(css).toMatch(
      /\.sb-pref-row-phone\s*\{[^}]*display:\s*flex[^}]*flex-direction:\s*column/
    );
    expect(css).toMatch(/\.sb-pref-row-phone\s*\{[^}]*min-block-size:\s*var\(--space-7\)/);
    expect(css).toContain(".sb-pref-row-phone [hidden]");
    expect(css).toMatch(
      /\.sb-pref-row-phone\[role="button"\]:hover \.sb-pref-row-phone__row\s*\{[^}]*background-color:\s*var\(--color-bg-subtle\)/
    );
    expect(unresolvedVars(css)).toEqual([]);
  });
});
