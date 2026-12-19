// cmp / segmented-3 DOM tests (UI-29): the three segments in the master's
// fixed order opt-1, opt-2, opt-3, the catalogue sample labels, the active
// segment's state (aria-pressed + class + data-selected), one bubbling
// sb-action on a change and silence on the active segment, attribute/property
// reflection, native keyboard-reachable buttons and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { segmentedControlThreeFixture } from "../../tests/fixtures/segmented-control-three";
import { t } from "../copy/strings";
import { SegmentedControlThree, normaliseSelected } from "./SegmentedControlThree";

const css = stripComments(readCss("src/components/SegmentedControlThree.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
  index?: number;
}

function create(props: Record<string, unknown> = {}): SegmentedControlThree {
  const el = document.createElement("sb-segmented-control-three") as SegmentedControlThree;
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

function options(el: SegmentedControlThree): HTMLButtonElement[] {
  return [...el.querySelectorAll<HTMLButtonElement>(".sb-segmented-control-three__option")];
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("SegmentedControlThree rendering", () => {
  it("renders three native buttons in the fixed order opt-1, opt-2, opt-3", async () => {
    const el = create(segmentedControlThreeFixture);
    await flush();

    expect(el.classList.contains("sb-segmented-control-three")).toBe(true);
    expect(el.getAttribute("role")).toBe("group");
    expect(el.getAttribute("aria-label")).toBe(segmentedControlThreeFixture.label);

    const buttons = options(el);
    expect(buttons).toHaveLength(3);
    expect(buttons.map((button) => button.getAttribute("data-option"))).toEqual(["0", "1", "2"]);
    for (const button of buttons) {
      expect(button.tagName).toBe("BUTTON");
      expect(button.getAttribute("type")).toBe("button");
      expect(button.hasAttribute("tabindex")).toBe(false);
    }
    expect(buttons.map((button) => button.textContent)).toEqual(["FIT", "TCX", "CSV"]);
  });

  it("defaults to segment 0 and the catalogue samples Off / Download / Two-way", async () => {
    const el = create();
    await flush();

    expect(el.selected).toBe(0);
    expect(el.getAttribute("data-selected")).toBe("0");
    expect(el.getAttribute("aria-label")).toBe("Options");
    const buttons = options(el);
    expect(buttons.map((button) => button.textContent)).toEqual(["Off", "Download", "Two-way"]);
    expect(buttons[0]?.getAttribute("aria-pressed")).toBe("true");
    expect(buttons[1]?.getAttribute("aria-pressed")).toBe("false");
    expect(buttons[2]?.getAttribute("aria-pressed")).toBe("false");
    expect(buttons[0]?.classList.contains("sb-segmented-control-three__option-active")).toBe(true);
  });

  it("marks the fixture's selected segment active", async () => {
    const el = create(segmentedControlThreeFixture);
    await flush();

    expect(el.selected).toBe(1);
    expect(el.getAttribute("selected")).toBe("1");
    expect(el.getAttribute("data-selected")).toBe("1");
    const buttons = options(el);
    expect(buttons[1]?.getAttribute("aria-pressed")).toBe("true");
    expect(buttons[1]?.classList.contains("sb-segmented-control-three__option-active")).toBe(true);
    expect(buttons[0]?.getAttribute("aria-pressed")).toBe("false");
    expect(buttons[2]?.getAttribute("aria-pressed")).toBe("false");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(segmentedControlThreeFixture);
    await flush();
    expect(el.getAttribute("action")).toBe("exportFlowFormat");

    el.setAttribute("selected", "2");
    await flush();
    expect(el.selected).toBe(2);
    expect(el.getAttribute("data-selected")).toBe("2");

    el.selected = 1;
    await flush();
    expect(el.getAttribute("selected")).toBe("1");
    expect(el.selected).toBe(1);

    el.setAttribute("second-label", "From markup");
    await flush();
    expect(el.secondLabel).toBe("From markup");
    expect(options(el)[1]?.textContent).toBe("From markup");
  });

  it("emits one bubbling sb-action with the option index on an idle segment only", async () => {
    const el = create(segmentedControlThreeFixture);
    await flush();
    const events = listen(el);
    const buttons = options(el);

    buttons[1]?.click();
    await flush();
    expect(events).toEqual([]);

    buttons[2]?.click();
    await flush();
    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "exportFlowFormat", index: 2 });
    expect(events[0]?.bubbles).toBe(true);

    buttons[0]?.click();
    await flush();
    expect(events[1]?.detail).toEqual({ name: "exportFlowFormat", index: 0 });
  });

  it("normalises selected values and keeps the default catalogue label", async () => {
    expect(normaliseSelected("2")).toBe(2);
    expect(normaliseSelected(1)).toBe(1);
    expect(normaliseSelected("nope")).toBe(0);
    expect(normaliseSelected(9)).toBe(0);

    const el = create({ action: "" });
    await flush();
    expect(el.action).toBe("segment");
    expect(el.displayLabel).toBe(t("components.segmentedControlThree.label"));
    expect(el.displayLabels).toEqual(["Off", "Download", "Two-way"]);
    expect(el.firstLabel).toBe("");
    expect(el.secondLabel).toBe("");
    expect(el.thirdLabel).toBe("");
  });
});

describe("SegmentedControlThree stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("draws the master's track and three equal segments from tokens", () => {
    expect(css).toMatch(
      /\.sb-segmented-control-three\s*\{[^}]*background-color:\s*var\(--color-bg-surface\)/
    );
    expect(css).toMatch(
      /\.sb-segmented-control-three\s*\{[^}]*border-radius:\s*var\(--radius-md\)/
    );
    expect(css).toMatch(/\.sb-segmented-control-three__option\s*\{[^}]*flex:\s*1 1 0/);
    expect(css).toMatch(
      /\.sb-segmented-control-three__option-active\s*\{[^}]*background-color:\s*var\(--color-accent-brand\)/
    );
    expect(css).toMatch(
      /\.sb-segmented-control-three__option-active\s*\{[^}]*color:\s*var\(--color-accent-on-brand\)/
    );
  });
});
