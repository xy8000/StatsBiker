// cmp / pref-row-wide DOM tests (issue 497): the laptop row renders its label
// block and value block over the 1 px divider, never renders the master's
// hidden meta/chevron layers, hides the value column for an empty value, is
// keyboard-activatable as a button when it carries an action and is an inert
// row otherwise; the stylesheet resolves from tokens and pins the 56 px master
// box.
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
import { PrefRowWide } from "./PrefRowWide";

const css = stripComments(readCss("src/components/PrefRowWide.css"));

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): PrefRowWide {
  const el = document.createElement("sb-pref-row-wide") as PrefRowWide;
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

describe("PrefRowWide rendering", () => {
  it("renders the label block, the value block and the divider in fixed order", async () => {
    const el = create({ label: "Retention", value: "6 months", action: "editRetention" });
    await flush();

    expect(el.classList.contains("sb-pref-row-wide")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-pref-row-wide__row",
      "sb-pref-row-wide__rule"
    ]);
    const row = el.querySelector(".sb-pref-row-wide__row");
    expect([...(row?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-pref-row-wide__label-block",
      "sb-pref-row-wide__value-block"
    ]);
    expect(el.querySelector(".sb-pref-row-wide__label")?.textContent).toBe("Retention");
    expect(el.querySelector(".sb-pref-row-wide__value")?.textContent).toBe("6 months");
    // The master hides its meta and chevron layers: they are never rendered.
    expect(el.querySelector(".sb-pref-row-wide__meta")).toBeNull();
    expect(el.querySelector(".sb-pref-row-wide__chevron")).toBeNull();
    expect(el.querySelector(".sb-pref-row-wide__rule")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("renders the master samples by default", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-pref-row-wide__label")?.textContent).toBe(
      t("components.prefRowWide.label")
    );
    expect(el.querySelector(".sb-pref-row-wide__value")?.textContent).toBe(
      t("components.prefRowWide.value")
    );
    expect(el.label).toBe(t("components.prefRowWide.label"));
    expect(el.value).toBe(t("components.prefRowWide.value"));
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ label: "Cluster", value: "2 paired \u00b7 1 connected", action: "openCluster" });
    await flush();
    expect(el.getAttribute("label")).toBe("Cluster");
    expect(el.getAttribute("value")).toBe("2 paired \u00b7 1 connected");
    expect(el.getAttribute("action")).toBe("openCluster");

    el.setAttribute("label", "Connection log");
    el.setAttribute("value", "14 entries \u00b7 16 Dec");
    await flush();
    expect(el.label).toBe("Connection log");
    expect(el.querySelector(".sb-pref-row-wide__label")?.textContent).toBe("Connection log");
    expect(el.querySelector(".sb-pref-row-wide__value")?.textContent).toBe("14 entries \u00b7 16 Dec");
  });

  it("hides the value column when the value is empty (the entry rows)", async () => {
    const el = create({ label: "Diagnostics", value: "", action: "openDiagnostics" });
    await flush();
    const value = el.querySelector<HTMLSpanElement>(".sb-pref-row-wide__value");
    expect(value?.hidden).toBe(true);
    expect(value?.textContent).toBe("");

    el.value = "Set up";
    await flush();
    expect(value?.hidden).toBe(false);
    expect(value?.textContent).toBe("Set up");
  });

  it("keeps the regions in place and does not re-create them on a prop change", async () => {
    const el = create({ label: "Retention", value: "Keep raw forever", action: "editRetention" });
    await flush();
    const before = [...el.children];
    const row = el.querySelector(".sb-pref-row-wide__row");

    el.value = "6 months";
    await flush();

    expect([...el.children]).toEqual(before);
    expect(el.querySelector(".sb-pref-row-wide__row")).toBe(row);
  });
});

describe("PrefRowWide as a button", () => {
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
      key: "Spacebar",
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

    el.querySelector<HTMLSpanElement>(".sb-pref-row-wide__value")?.click();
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

describe("PrefRowWide stylesheet", () => {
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
      "--space-4",
      "--space-7",
      "--motion-fast",
      "--easing-standard"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
  });

  it("pins the 56 px master box, the hover fill and the explicit [hidden] rule", () => {
    expect(css).toMatch(
      /\.sb-pref-row-wide\s*\{[^}]*display:\s*flex[^}]*flex-direction:\s*column/
    );
    expect(css).toMatch(
      /\.sb-pref-row-wide\s*\{[^}]*min-block-size:\s*calc\(var\(--space-7\) \+ var\(--space-2\)\)/
    );
    expect(css).toContain(".sb-pref-row-wide [hidden]");
    expect(css).toMatch(
      /\.sb-pref-row-wide\[role="button"\]:hover \.sb-pref-row-wide__row\s*\{[^}]*background-color:\s*var\(--color-bg-subtle\)/
    );
    // No meta or chevron rules exist for the wide row.
    expect(css).not.toContain("__meta");
    expect(css).not.toContain("__chevron");
    expect(unresolvedVars(css)).toEqual([]);
  });
});
