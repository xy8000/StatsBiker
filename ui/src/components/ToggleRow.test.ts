// cmp / toggle-row DOM tests (UI-37): the label block and the nested switch in
// fixed order, the catalogue default label, the hidden meta / state layers,
// the checked state and action name the switch receives, the bubbling
// `sb-action { name, checked }` a press emits and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { toggleRowFixture } from "../../tests/fixtures/toggle-row";
import { t } from "../copy/strings";
import { ToggleRow } from "./ToggleRow";

const css = stripComments(readCss("src/components/ToggleRow.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
  checked: boolean;
}

function create(props: Record<string, unknown> = {}): ToggleRow {
  const el = document.createElement("sb-toggle-row") as ToggleRow;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ToggleRow rendering", () => {
  it("renders the label block and the switch in fixed order", async () => {
    const el = create(toggleRowFixture);
    await flush();

    expect(el.classList.contains("sb-toggle-row")).toBe(true);
    expect([...el.children].map((child) => child.tagName.toLowerCase())).toEqual([
      "div",
      "sb-switch"
    ]);
    const text = el.querySelector(".sb-toggle-row__text");
    expect([...(text?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-toggle-row__label",
      "sb-toggle-row__meta",
      "sb-toggle-row__state"
    ]);
    expect(el.querySelector(".sb-toggle-row__label")?.textContent).toBe(
      t("screens.sync.switch.rideUpload")
    );
  });

  it("defaults to the master's sample label with meta and state hidden", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-toggle-row__label")?.textContent).toBe(
      t("components.toggleRow.label")
    );
    expect(el.querySelector<HTMLElement>(".sb-toggle-row__meta")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-toggle-row__state")?.hidden).toBe(true);
    expect(el.querySelector(".sb-toggle-row__meta")?.textContent).toBe("");
    expect(el.querySelector(".sb-toggle-row__state")?.textContent).toBe("");
    expect(el.checked).toBe(false);
  });

  it("shows the meta and state lines when a screen passes them", async () => {
    const el = create({ label: "Ride upload", meta: "Meta line", state: "On" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-toggle-row__meta")?.hidden).toBe(false);
    expect(el.querySelector(".sb-toggle-row__meta")?.textContent).toBe("Meta line");
    expect(el.querySelector<HTMLElement>(".sb-toggle-row__state")?.hidden).toBe(false);
    expect(el.querySelector(".sb-toggle-row__state")?.textContent).toBe("On");

    el.meta = "";
    el.state = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-toggle-row__meta")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-toggle-row__state")?.hidden).toBe(true);
  });

  it("passes the checked state and the action name to the nested switch", async () => {
    const el = create(toggleRowFixture);
    await flush();

    const control = el.querySelector("sb-switch .sb-switch__control");
    expect(control?.getAttribute("role")).toBe("switch");
    expect(control?.getAttribute("aria-checked")).toBe("true");
    expect(control?.getAttribute("data-state")).toBe("on");
    expect(control?.getAttribute("aria-label")).toBe(t("screens.sync.switch.rideUpload"));

    el.checked = false;
    await flush();
    expect(el.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")).toBe(
      "false"
    );
    expect(el.hasAttribute("checked")).toBe(false);

    // Attribute round trip reflects into the props.
    el.setAttribute("label", "Interval signals");
    el.setAttribute("action", "toggleSignals");
    el.setAttribute("checked", "");
    await flush();
    expect(el.label).toBe("Interval signals");
    expect(el.action).toBe("toggleSignals");
    expect(el.checked).toBe(true);
    expect(el.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-label")).toBe(
      "Interval signals"
    );

    el.removeAttribute("action");
    await flush();
    expect(el.action).toBe("");
  });

  it("lets the switch's bubbling sb-action out with the asked-for value", async () => {
    const el = create(toggleRowFixture);
    await flush();

    const events: Array<{ detail: ActionDetail; target: EventTarget | null }> = [];
    el.addEventListener("sb-action", (event) => {
      const custom = event as CustomEvent<ActionDetail>;
      events.push({ detail: custom.detail, target: custom.target });
    });

    const control = el.querySelector<HTMLButtonElement>("sb-switch .sb-switch__control");
    control?.click();
    await flush();
    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "syncToggle", checked: false });
    // The press happened on the nested switch, not on the row itself.
    expect(events[0]?.target).not.toBe(el);

    el.checked = true;
    await flush();
    control?.click();
    await flush();
    expect(events[1]?.detail).toEqual({ name: "syncToggle", checked: false });

    el.checked = false;
    await flush();
    control?.click();
    await flush();
    expect(events[2]?.detail).toEqual({ name: "syncToggle", checked: true });
  });
});

describe("ToggleRow stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the 56 px row geometry", () => {
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--type-body",
      "--type-small",
      "--space-4"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("display: flex");
    expect(css).toContain("min-block-size: 56px");
    expect(css).toContain(".sb-toggle-row [hidden]");
    expect(css).not.toContain("@media");
  });
});
