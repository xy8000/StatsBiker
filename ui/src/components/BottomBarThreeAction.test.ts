// cmp / bottom-bar-3 DOM tests (UI-05): the three slots in fixed order with
// their even layout, props and attribute reflection, one `sb-action` per slot
// carrying the slot's action name, the hidden slot-prev of the phone ride bar,
// and the stylesheet contract (shared bar box + even thirds).

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { bottomBarThreeActionFixture } from "../../tests/fixtures/bottom-bar-three-action";
import { t } from "../copy/strings";
import { SbBottomBar, type BarSlotSpec } from "../lib/bottomBar";
import { BottomBarThreeAction } from "./BottomBarThreeAction";

const css = stripComments(readCss("src/components/BottomBarThreeAction.css"));
const barCss = stripComments(readCss("src/lib/bottomBar.css"));
const allCss = `${css}\n${barCss}`;

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): BottomBarThreeAction {
  const el = document.createElement("sb-bottom-bar-three-action") as BottomBarThreeAction;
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

function slots(el: BottomBarThreeAction): HTMLButtonElement[] {
  return [...el.children].filter((child): child is HTMLButtonElement =>
    child.classList.contains("sb-bottom-bar__slot")
  );
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("BottomBarThreeAction slots", () => {
  it("renders slot-prev, slot-primary, slot-next in fixed order as native buttons", async () => {
    const el = create({ prevLabel: "Back", primaryLabel: "Start", nextLabel: "Next" });
    await flush();

    expect(el.classList.contains("sb-bottom-bar")).toBe(true);
    expect(el.classList.contains("sb-bottom-bar-three-action")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-bottom-bar__slot sb-bottom-bar__slot--secondary sb-bottom-bar-three-action__slot-prev",
      "sb-bottom-bar__slot sb-bottom-bar__slot--primary sb-bottom-bar-three-action__slot-primary",
      "sb-bottom-bar__slot sb-bottom-bar__slot--secondary sb-bottom-bar-three-action__slot-next"
    ]);
    for (const slot of slots(el)) {
      expect(slot.tagName).toBe("BUTTON");
      expect(slot.getAttribute("type")).toBe("button");
    }
  });

  it("renders the labels from props and the catalogue samples", async () => {
    const el = create(bottomBarThreeActionFixture);
    await flush();
    expect(slots(el).map((slot) => slot.textContent)).toEqual([
      "",
      bottomBarThreeActionFixture.primaryLabel,
      bottomBarThreeActionFixture.nextLabel
    ]);
    expect(bottomBarThreeActionFixture.primaryLabel).toBe(t("common.pause"));
    expect(bottomBarThreeActionFixture.nextLabel).toBe(t("common.next"));

    const fallback = create();
    await flush();
    expect(slots(fallback).map((slot) => slot.textContent)).toEqual([
      t("components.bottomBarThreeAction.prevLabel"),
      t("components.bottomBarThreeAction.primaryLabel"),
      t("components.bottomBarThreeAction.nextLabel")
    ]);
    expect(slots(fallback).map((slot) => slot.textContent)).toEqual([
      "Back",
      "Start",
      "Next"
    ]);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ primaryLabel: "Pause", primaryAction: "pause" });
    await flush();
    expect(el.getAttribute("primary-label")).toBe("Pause");
    expect(el.getAttribute("primary-action")).toBe("pause");

    el.setAttribute("next-label", "Skip");
    el.setAttribute("next-action", "next-block");
    el.setAttribute("prev-label", "Exit");
    await flush();
    expect(el.nextLabel).toBe("Skip");
    expect(el.nextAction).toBe("next-block");
    expect(el.prevLabel).toBe("Exit");
    expect(slots(el).map((slot) => slot.textContent)).toEqual(["Exit", "Pause", "Skip"]);
  });

  it("hides slot-prev when its label is the empty string, as the ride bar does", async () => {
    const el = create(bottomBarThreeActionFixture);
    await flush();

    expect(slots(el)[0]?.hidden).toBe(true);
    expect(slots(el)[1]?.hidden).toBe(false);
    expect(slots(el)[2]?.hidden).toBe(false);

    el.prevLabel = t("common.back");
    await flush();
    expect(slots(el)[0]?.hidden).toBe(false);
    expect(slots(el)[0]?.textContent).toBe(t("common.back"));
  });

  it("keeps the slots in place and does not re-create them on a label change", async () => {
    const el = create({ prevLabel: "Back", primaryLabel: "Start", nextLabel: "Next" });
    await flush();
    const before = slots(el);

    el.primaryLabel = "Pause";
    el.nextLabel = "Skip";
    await flush();

    const after = slots(el);
    expect(after).toHaveLength(3);
    expect(after[0]).toBe(before[0]);
    expect(after[1]).toBe(before[1]);
    expect(after[2]).toBe(before[2]);
    expect(after.map((slot) => slot.className)).toEqual(
      before.map((slot) => slot.className)
    );
  });
});

describe("BottomBarThreeAction actions", () => {
  it("emits one bubbling sb-action per slot with the slot's action name", async () => {
    const el = create(bottomBarThreeActionFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);
    const [prev, primary, next] = slots(el);

    primary?.click();
    next?.click();
    expect(events.map((event) => event.detail)).toEqual([
      { name: "pause" },
      { name: "next" }
    ]);
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
    expect(events[1]?.target).toBe(el);

    // A hidden slot is out of the row; the native button still exists.
    prev?.click();
    expect(events).toHaveLength(3);
    expect(events[2]?.detail).toEqual({ name: "prev" });
  });

  it("names the default actions after the slots", async () => {
    const el = create();
    await flush();
    const { events } = listen(el);

    for (const slot of slots(el)) slot.click();

    expect(events.map((event) => event.detail)).toEqual([
      { name: "prev" },
      { name: "primary" },
      { name: "next" }
    ]);
  });

  it("keeps every slot keyboard reachable as a native button", async () => {
    const el = create(bottomBarThreeActionFixture);
    await flush();

    for (const slot of slots(el)) {
      expect(slot.getAttribute("tabindex")).toBeNull();
      slot.focus();
      expect(document.activeElement).toBe(slot);
    }
  });

  it("covers the shared bar's slot getters and its clear-to-default fallback arms", async () => {
    const el = create({
      prevLabel: "Back",
      prevAction: "cancel",
      primaryLabel: "Start",
      primaryAction: "go",
      nextLabel: "Next",
      nextAction: "skip"
    });
    await flush();
    expect(el.prevAction).toBe("cancel");
    expect(el.primaryLabel).toBe("Start");
    expect(el.primaryAction).toBe("go");
    expect(el.nextLabel).toBe("Next");
    expect(el.nextAction).toBe("skip");

    // Clearing an action ("") drops the override back to the slot's own name
    // and removes the attribute; a null value clears it like "".
    el.primaryAction = "";
    await flush();
    expect(el.primaryAction).toBe("primary");
    expect(el.hasAttribute("primary-action")).toBe(false);
    el.nextAction = null as unknown as string;
    await flush();
    expect(el.nextAction).toBe("next");
    expect(el.hasAttribute("next-action")).toBe(false);

    // Re-setting the current value is a no-op; a null label clears to "".
    el.prevAction = "cancel";
    el.prevAction = "cancel";
    await flush();
    el.prevLabel = null as unknown as string;
    await flush();
    expect(el.prevLabel).toBe("");
    expect(el.getAttribute("prev-label")).toBe("");
  });

  it("throws on an unknown slot name of the shared bar", async () => {
    class OddBar extends SbBottomBar {
      readonly baseClass = "sb-odd-bar";
      readonly slotSpecs: readonly BarSlotSpec[] = [];
      breakWith(attr: string): void {
        this.setLabel(attr, "x");
      }
    }
    if (!customElements.get("sb-odd-bar")) customElements.define("sb-odd-bar", OddBar);
    const odd = document.createElement("sb-odd-bar") as OddBar;
    document.body.appendChild(odd);
    expect(() => odd.breakWith("missing")).toThrow(/sb-odd-bar: unknown slot missing/);
    odd.remove();
  });
});

describe("BottomBarThreeAction stylesheet", () => {
  it("resolves every value from a token (no literal colour, size or duration)", () => {
    expect(colourLiterals(allCss)).toEqual([]);
    const withoutBorders = allCss.replace(/border(?:-[a-z]+)*:\s*[^;]*;/g, "");
    expect(withoutBorders).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("gives all three slots the same share of the row", () => {
    expect(css).toContain("gap: var(--space-2);");
    expect(css).toContain("flex: 1 1 0;");
    expect(css).toContain("min-inline-size: 0;");
  });

  it("takes the bar box, slot box and emphasis from lib/bottomBar.css tokens", () => {
    for (const token of [
      "--color-bg-surface",
      "--color-border-subtle",
      "--action-primary-fill",
      "--action-secondary-border",
      "--density-control-height",
      "--type-title-section",
      "--radius-md",
      "--space-4"
    ]) {
      expect(barCss).toContain(`var(${token})`);
    }
    expect(barCss).toContain(".sb-bottom-bar [hidden]");
    expect(unresolvedVars(allCss)).toEqual([]);
  });
});
