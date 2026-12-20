// cmp / segmented DOM tests (UI-10): the two segments in the master's fixed
// order (ERG then SIM), the catalogue defaults, the active segment's state
// (aria-pressed + class + data-mode), one bubbling sb-action on a change and
// silence on the already active segment, attribute/property reflection,
// keyboard reachability of the native buttons and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { segmentedControlFixture } from "../../tests/fixtures/segmented-control";
import { t } from "../copy/strings";
import { SegmentedControl, normaliseMode } from "./SegmentedControl";

const css = stripComments(readCss("src/components/SegmentedControl.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
  mode?: string;
}

function create(props: Record<string, unknown> = {}): SegmentedControl {
  const el = document.createElement("sb-segmented-control") as SegmentedControl;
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

function option(el: SegmentedControl, mode: "erg" | "sim"): HTMLButtonElement {
  const button = el.querySelector<HTMLButtonElement>(
    `.sb-segmented-control__option-${mode}`
  );
  if (button === null) throw new Error(`option ${mode} missing`);
  return button;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("SegmentedControl rendering", () => {
  it("renders the two segments in the fixed order ERG then SIM", async () => {
    const el = create(segmentedControlFixture);
    await flush();

    expect(el.classList.contains("sb-segmented-control")).toBe(true);
    expect(el.getAttribute("role")).toBe("group");
    expect(el.getAttribute("aria-label")).toBe(segmentedControlFixture.label);
    const options = [...el.children];
    expect(options.map((child) => child.getAttribute("data-option"))).toEqual(["erg", "sim"]);
    for (const child of options) {
      expect(child.classList.contains("sb-segmented-control__option")).toBe(true);
    }
    expect(options[0]?.classList.contains("sb-segmented-control__option-erg")).toBe(true);
    expect(options[1]?.classList.contains("sb-segmented-control__option-sim")).toBe(true);
    expect(el.querySelector(".sb-segmented-control__option-erg .sb-segmented-control__label")?.textContent).toBe(
      t("components.segmentedControl.erg")
    );
    expect(el.querySelector(".sb-segmented-control__option-sim .sb-segmented-control__label")?.textContent).toBe(
      t("components.segmentedControl.sim")
    );
  });

  it("defaults to the library variant Mode=ERG and the catalogue samples", async () => {
    const el = create();
    await flush();

    expect(el.mode).toBe("erg");
    expect(el.getAttribute("data-mode")).toBe("erg");
    expect(el.getAttribute("aria-label")).toBe("Control mode");
    expect(option(el, "erg").textContent).toBe("ERG");
    expect(option(el, "sim").textContent).toBe("SIM");
    expect(option(el, "erg").getAttribute("aria-pressed")).toBe("true");
    expect(option(el, "sim").getAttribute("aria-pressed")).toBe("false");
    expect(option(el, "erg").classList.contains("sb-segmented-control__option-active")).toBe(true);
    expect(option(el, "sim").classList.contains("sb-segmented-control__option-active")).toBe(false);
  });

  it("marks the fixture's mode as the active segment", async () => {
    const el = create(segmentedControlFixture);
    await flush();

    expect(el.getAttribute("mode")).toBe("sim");
    expect(el.getAttribute("data-mode")).toBe("sim");
    expect(option(el, "sim").getAttribute("aria-pressed")).toBe("true");
    expect(option(el, "erg").getAttribute("aria-pressed")).toBe("false");
    expect(option(el, "sim").classList.contains("sb-segmented-control__option-active")).toBe(true);
    expect(el.idleMode).toBe("erg");
  });

  it("renders the segments as native keyboard-reachable buttons", async () => {
    const el = create(segmentedControlFixture);
    await flush();

    for (const mode of ["erg", "sim"] as const) {
      const button = option(el, mode);
      expect(button.tagName).toBe("BUTTON");
      expect(button.getAttribute("type")).toBe("button");
      expect(button.hasAttribute("tabindex")).toBe(false);
      button.focus();
      expect(document.activeElement).toBe(button);
    }
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ ...segmentedControlFixture, ergLabel: "Ergometer", simLabel: "Simulator" });
    await flush();

    expect(el.getAttribute("mode")).toBe("sim");
    expect(el.getAttribute("erg-label")).toBe("Ergometer");
    expect(el.getAttribute("sim-label")).toBe("Simulator");
    expect(el.getAttribute("action")).toBe("mode");
    expect(option(el, "erg").textContent).toBe("Ergometer");
    expect(option(el, "sim").textContent).toBe("Simulator");
    expect(el.ergLabel).toBe("Ergometer");
    expect(el.simLabel).toBe("Simulator");

    el.setAttribute("mode", "erg");
    await flush();
    expect(el.mode).toBe("erg");
    expect(el.getAttribute("data-mode")).toBe("erg");
    expect(option(el, "erg").getAttribute("aria-pressed")).toBe("true");

    el.mode = "sim";
    await flush();
    expect(el.getAttribute("mode")).toBe("sim");
    expect(option(el, "sim").getAttribute("aria-pressed")).toBe("true");
  });
});

describe("SegmentedControl action", () => {
  it("emits one bubbling sb-action on the idle segment and nothing on the active one", async () => {
    const el = create(segmentedControlFixture);
    await flush();
    const events = listen(el.parentElement ?? el);

    // The active SIM segment: a press changes nothing and is silent.
    option(el, "sim").click();
    expect(events).toHaveLength(0);

    option(el, "erg").click();
    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "mode", mode: "erg" });
    expect(events[0]?.bubbles).toBe(true);
  });

  it("carries the action prop and defaults it to `mode`", async () => {
    const el = create({ mode: "erg" });
    await flush();
    const events = listen(el);

    option(el, "sim").click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "mode", mode: "sim" }]);

    el.action = "setMode";
    await flush();
    expect(el.getAttribute("action")).toBe("setMode");
    option(el, "sim").click();
    expect(events.map((event) => event.detail)).toEqual([
      { name: "mode", mode: "sim" },
      { name: "setMode", mode: "sim" }
    ]);
  });

  it("normalises every spelling of the two modes", () => {
    expect(normaliseMode("ERG")).toBe("erg");
    expect(normaliseMode(" sim ")).toBe("sim");
    expect(normaliseMode("")).toBe("erg");
    expect(normaliseMode(null)).toBe("erg");
    expect(normaliseMode("bogus")).toBe("erg");
  });
});

describe("SegmentedControl stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the master's geometry", () => {
    for (const token of [
      "--color-accent-brand",
      "--color-accent-on-brand",
      "--color-bg-surface",
      "--color-border-surface",
      "--color-text-secondary",
      "--type-small",
      "--radius-md"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("inline-size: 176px");
    expect(css).toContain("min-block-size: var(--density-control-height)");
    expect(css).not.toContain("@media");
  });

  it("expands the analysis track to the 44 px NFR-63 hit-target floor", () => {
    expect(css).toContain(".sb-segmented-control__option::after");
    expect(css).toContain("--density-target-min");
  });
});
