// cmp / pref-row DOM tests (UI-10): the label / value row and its divider in
// fixed order, the catalogue defaults, attribute / property reflection, the
// collapsed label / value, the display-only contract (no role, no tabindex,
// no action) and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { prefRowFixture } from "../../tests/fixtures/pref-row";
import { t } from "../copy/strings";
import { PrefRow } from "./PrefRow";

const css = stripComments(readCss("src/components/PrefRow.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): PrefRow {
  const el = document.createElement("sb-pref-row") as PrefRow;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("PrefRow rendering", () => {
  it("renders the row (label + value) over the divider in fixed order", async () => {
    const el = create(prefRowFixture);
    await flush();

    expect(el.classList.contains("sb-pref-row")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-pref-row__row",
      "sb-pref-row__divider"
    ]);
    const row = el.querySelector(".sb-pref-row__row");
    expect([...(row?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-pref-row__label",
      "sb-pref-row__value"
    ]);
    expect(el.querySelector(".sb-pref-row__label")?.textContent).toBe(prefRowFixture.label);
    expect(el.querySelector(".sb-pref-row__value")?.textContent).toBe(prefRowFixture.value);
    expect(el.querySelector(".sb-pref-row__divider")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("defaults to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-pref-row__label")?.textContent).toBe(
      t("components.prefRow.label")
    );
    expect(el.querySelector(".sb-pref-row__value")?.textContent).toBe(
      t("components.prefRow.value")
    );
  });

  it("exposes the rendered strings through its display getters", async () => {
    const el = create(prefRowFixture);
    await flush();

    expect(el.displayLabel).toBe(prefRowFixture.label);
    expect(el.displayValue).toBe(prefRowFixture.value);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(prefRowFixture);
    await flush();

    expect(el.getAttribute("label")).toBe(prefRowFixture.label);
    expect(el.getAttribute("value")).toBe(prefRowFixture.value);

    el.setAttribute("label", "FTP");
    el.setAttribute("value", "225 W");
    await flush();
    expect(el.label).toBe("FTP");
    expect(el.value).toBe("225 W");
    expect(el.querySelector(".sb-pref-row__label")?.textContent).toBe("FTP");
    expect(el.querySelector(".sb-pref-row__value")?.textContent).toBe("225 W");

    // A nullish assignment through the property normalises to "".
    el.label = null as unknown as string;
    await flush();
    expect(el.label).toBe("");
    expect(el.getAttribute("label")).toBe("");
  });

  it("collapses the label or the value when cleared", async () => {
    const el = create(prefRowFixture);
    await flush();

    el.label = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-pref-row__label")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-pref-row__value")?.hidden).toBe(false);

    el.label = "FTP";
    el.value = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-pref-row__label")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-pref-row__value")?.hidden).toBe(true);
  });

  it("is display-only: no role, no tabindex, no control and no action", async () => {
    const el = create(prefRowFixture);
    await flush();

    expect(el.hasAttribute("role")).toBe(false);
    expect(el.hasAttribute("tabindex")).toBe(false);
    expect(el.querySelectorAll("button")).toHaveLength(0);
    const events: unknown[] = [];
    el.addEventListener("sb-action", (event) => events.push(event));
    el.click();
    expect(events).toEqual([]);
  });
});

describe("PrefRow stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the flex row geometry", () => {
    for (const token of [
      "--color-border-subtle",
      "--color-text-primary",
      "--color-text-secondary",
      "--type-small",
      "--space-4"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("display: flex");
    expect(css).toContain("flex-direction: column");
    expect(css).toContain(".sb-pref-row [hidden]");
    expect(css).not.toContain("@media");
  });
});
