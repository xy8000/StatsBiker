// <sb-switch> DOM tests (UI-37, SYNC-16): the stateless 44 x 24 switch of the
// toggle rows — the native button with role="switch", the On/Off state, the
// accessible name, the bubbling `sb-action { name, checked }` of a press and
// the stylesheet contract (the master's 44 x 24 track in the 44 x 44 hit
// target, the contract Switch family's four tokens).

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { t } from "../copy/strings";
import { SbSwitch } from "./switch";

const css = stripComments(readCss("src/lib/switch.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
  checked: boolean;
}

function create(props: Record<string, unknown> = {}): SbSwitch {
  const el = document.createElement("sb-switch") as SbSwitch;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("SbSwitch rendering", () => {
  it("renders one native button with role=switch inside the host", async () => {
    const el = create({ checked: true, label: "Ride upload", name: "syncToggle" });
    await flush();

    expect(el.classList.contains("sb-switch")).toBe(true);
    expect(el.children).toHaveLength(1);
    const control = el.querySelector("button");
    expect(control?.getAttribute("type")).toBe("button");
    expect(control?.getAttribute("role")).toBe("switch");
    expect(control?.getAttribute("class")).toBe("sb-switch__control");
    expect(control?.getAttribute("aria-checked")).toBe("true");
    expect(control?.getAttribute("aria-label")).toBe("Ride upload");
    expect(control?.getAttribute("data-state")).toBe("on");
    expect(control?.querySelector(".sb-switch__track .sb-switch__knob")).not.toBeNull();
    expect(
      control?.querySelector(".sb-switch__track")?.getAttribute("aria-hidden")
    ).toBe("true");
  });

  it("defaults to Off and the catalogue sample label with the toggle action name", async () => {
    const el = create();
    await flush();

    const control = el.querySelector("button");
    expect(el.checked).toBe(false);
    expect(control?.getAttribute("aria-checked")).toBe("false");
    expect(control?.getAttribute("data-state")).toBe("off");
    expect(control?.getAttribute("aria-label")).toBe(t("components.switch.label"));
    expect(el.name).toBe("toggle");
  });

  it("reflects checked, label and name into attributes and back", async () => {
    const el = create({ checked: true });
    await flush();
    expect(el.hasAttribute("checked")).toBe(true);
    expect(el.label).toBe(t("components.switch.label"));
    expect(el.hasAttribute("label")).toBe(false);

    el.checked = false;
    await flush();
    expect(el.hasAttribute("checked")).toBe(false);
    expect(el.querySelector("button")?.getAttribute("aria-checked")).toBe("false");

    el.setAttribute("checked", "");
    el.setAttribute("label", "Metadata");
    el.setAttribute("name", "toggleMeta");
    await flush();
    expect(el.checked).toBe(true);
    expect(el.label).toBe("Metadata");
    expect(el.name).toBe("toggleMeta");
    expect(el.querySelector("button")?.getAttribute("aria-label")).toBe("Metadata");

    // An empty name clears the attribute and falls back to `toggle`.
    el.name = "";
    await flush();
    expect(el.hasAttribute("name")).toBe(false);
    expect(el.name).toBe("toggle");
  });

  it("emits one bubbling sb-action with the asked-for value on a press", async () => {
    const el = create({ checked: false, label: "Ride upload", name: "syncToggle" });
    await flush();

    const events: Array<{ detail: ActionDetail; target: EventTarget | null }> = [];
    el.addEventListener("sb-action", (event) => {
      const custom = event as CustomEvent<ActionDetail>;
      events.push({ detail: custom.detail, target: custom.target });
    });

    el.querySelector<HTMLButtonElement>("button")?.click();
    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "syncToggle", checked: true });
    expect(events[0]?.target).toBe(el);

    el.checked = true;
    await flush();
    el.querySelector<HTMLButtonElement>("button")?.click();
    expect(events[1]?.detail).toEqual({ name: "syncToggle", checked: false });

    // The default action name is used when no name was given.
    const plain = create();
    await flush();
    const plainEvents: ActionDetail[] = [];
    plain.addEventListener("sb-action", (event) => {
      plainEvents.push((event as CustomEvent<ActionDetail>).detail);
    });
    plain.querySelector<HTMLButtonElement>("button")?.click();
    expect(plainEvents).toEqual([{ name: "toggle", checked: true }]);
  });
});

describe("SbSwitch stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("paints the contract Switch tokens in the 44 x 44 hit target", () => {
    for (const token of [
      "--color-accent-brand",
      "--color-bg-subtle",
      "--color-text-primary",
      "--color-text-secondary",
      "--color-focus-ring",
      "--radius-pill"
    ]) {
      expect(css).toContain(token);
    }
    // The drawn master track is 44 x 24 inside the 44 x 44 button.
    expect(css).toContain("inline-size: 44px");
    expect(css).toContain("block-size: 44px");
    expect(css).toContain("block-size: 24px");
    expect(css).toContain("inline-size: 20px");
    expect(css).toContain("outline: 2px solid var(--color-focus-ring)");
    expect(css).not.toContain("@media");
  });
});
