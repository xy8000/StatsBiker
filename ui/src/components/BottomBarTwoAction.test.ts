// cmp / bottom-bar-2 DOM tests (UI-05): the two slots in fixed order with
// their fixed boxes, props and attribute reflection, one `sb-action` per slot
// carrying the slot's action name, the catalogue defaults, a hidden slot, and
// the stylesheet contract (shared bar box + the drawn 132 / 26 / 200 layout).

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { bottomBarTwoActionFixture } from "../../tests/fixtures/bottom-bar-two-action";
import { t } from "../copy/strings";
import { BottomBarTwoAction } from "./BottomBarTwoAction";

const css = stripComments(readCss("src/components/BottomBarTwoAction.css"));
const barCss = stripComments(readCss("src/lib/bottomBar.css"));
const allCss = `${css}\n${barCss}`;

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): BottomBarTwoAction {
  const el = document.createElement("sb-bottom-bar-two-action") as BottomBarTwoAction;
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

function slots(el: BottomBarTwoAction): HTMLButtonElement[] {
  return [...el.children].filter((child): child is HTMLButtonElement =>
    child.classList.contains("sb-bottom-bar__slot")
  );
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("BottomBarTwoAction slots", () => {
  it("renders slot-secondary then slot-primary as native buttons, in fixed order", async () => {
    const el = create(bottomBarTwoActionFixture);
    await flush();

    expect(el.classList.contains("sb-bottom-bar")).toBe(true);
    expect(el.classList.contains("sb-bottom-bar-two-action")).toBe(true);
    const classes = [...el.children].map((child) => child.className);
    expect(classes).toEqual([
      "sb-bottom-bar__slot sb-bottom-bar__slot--secondary sb-bottom-bar-two-action__slot-secondary",
      "sb-bottom-bar__slot sb-bottom-bar__slot--primary sb-bottom-bar-two-action__slot-primary"
    ]);
    for (const slot of slots(el)) {
      expect(slot.tagName).toBe("BUTTON");
      expect(slot.getAttribute("type")).toBe("button");
      expect(slot.hidden).toBe(false);
    }
  });

  it("renders the labels from props and the catalogue defaults", async () => {
    const el = create(bottomBarTwoActionFixture);
    await flush();
    const labels = slots(el).map((slot) => slot.textContent);
    expect(labels).toEqual([
      bottomBarTwoActionFixture.secondaryLabel,
      bottomBarTwoActionFixture.primaryLabel
    ]);
    expect(labels).toEqual([t("common.back"), t("screens.preRideCheck.go")]);

    const fallback = create();
    await flush();
    expect(slots(fallback).map((slot) => slot.textContent)).toEqual([
      t("components.bottomBarTwoAction.secondaryLabel"),
      t("components.bottomBarTwoAction.primaryLabel")
    ]);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ secondaryLabel: "Cancel", secondaryAction: "cancel" });
    await flush();
    expect(el.getAttribute("secondary-label")).toBe("Cancel");
    expect(el.getAttribute("secondary-action")).toBe("cancel");
    expect(el.getAttribute("primary-label")).toBeNull();

    el.setAttribute("primary-label", "Done");
    el.setAttribute("primary-action", "done");
    await flush();
    expect(el.primaryLabel).toBe("Done");
    expect(el.primaryAction).toBe("done");
    expect(slots(el)[1]?.textContent).toBe("Done");
  });

  it("keeps the slots in place and does not re-create them on a label change", async () => {
    const el = create(bottomBarTwoActionFixture);
    await flush();
    const before = slots(el);

    el.secondaryLabel = "Cancel";
    el.primaryLabel = "Continue";
    await flush();

    const after = slots(el);
    expect(after).toHaveLength(2);
    expect(after[0]).toBe(before[0]);
    expect(after[1]).toBe(before[1]);
    expect(after.map((slot) => slot.className)).toEqual(
      before.map((slot) => slot.className)
    );
    expect(after.map((slot) => slot.textContent)).toEqual(["Cancel", "Continue"]);
  });

  it("hides a slot whose label is set to the empty string", async () => {
    const el = create(bottomBarTwoActionFixture);
    await flush();

    el.secondaryLabel = "";
    await flush();
    expect(slots(el)[0]?.hidden).toBe(true);
    expect(el.querySelector(".sb-bottom-bar-two-action__slot-secondary")?.textContent).toBe("");
    expect(slots(el)[1]?.hidden).toBe(false);

    el.secondaryLabel = t("common.back");
    await flush();
    expect(slots(el)[0]?.hidden).toBe(false);
    expect(slots(el)[0]?.textContent).toBe(t("common.back"));
  });
});

describe("BottomBarTwoAction actions", () => {
  it("emits one bubbling sb-action per slot with the slot's action name", async () => {
    const el = create(bottomBarTwoActionFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);
    const [secondary, primary] = slots(el);

    secondary?.click();
    primary?.click();

    expect(events).toHaveLength(2);
    expect(events[0]?.detail).toEqual({ name: "back" });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
    expect(events[1]?.detail).toEqual({ name: "go" });
    expect(events[1]?.target).toBe(el);
  });

  it("names the default actions after the slots", async () => {
    const el = create();
    await flush();
    const { events } = listen(el);
    const [secondary, primary] = slots(el);

    secondary?.click();
    primary?.click();

    expect(events.map((event) => event.detail)).toEqual([
      { name: "secondary" },
      { name: "primary" }
    ]);
  });

  it("follows an action attribute change", async () => {
    const el = create({ secondaryLabel: "Back", secondaryAction: "back" });
    await flush();
    const { events } = listen(el);

    el.setAttribute("secondary-action", "cancel");
    await flush();
    slots(el)[0]?.click();

    expect(events.map((event) => event.detail)).toEqual([{ name: "cancel" }]);
  });

  it("keeps both slots keyboard reachable as native buttons", async () => {
    const el = create(bottomBarTwoActionFixture);
    await flush();

    for (const slot of slots(el)) {
      expect(slot.getAttribute("tabindex")).toBeNull();
      expect(slot.getAttribute("aria-label")).toBeNull();
      slot.focus();
      expect(document.activeElement).toBe(slot);
    }
  });

  it("disables a slot as a visible, non-activatable native button (Next on the last block)", async () => {
    const el = create(bottomBarTwoActionFixture);
    await flush();
    const { events } = listen(el);
    const [secondary, primary] = slots(el);

    el.secondaryDisabled = true;
    await flush();
    expect(el.secondaryDisabled).toBe(true);
    expect(el.hasAttribute("secondary-disabled")).toBe(true);
    expect(secondary?.disabled).toBe(true);
    expect(secondary?.hidden).toBe(false);
    // Same value is a no-op; a click on the disabled slot emits nothing
    // (the guard also catches a synthetic click the native button would refuse).
    el.secondaryDisabled = true;
    secondary?.click();
    secondary
      ?.querySelector(".sb-bottom-bar__label")
      ?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(events).toEqual([]);

    // The primary slot has its own disabled flag and survives a toggle.
    el.primaryDisabled = true;
    await flush();
    expect(el.primaryDisabled).toBe(true);
    expect(el.hasAttribute("primary-disabled")).toBe(true);
    expect(primary?.disabled).toBe(true);
    primary?.click();
    expect(events).toEqual([]);

    el.secondaryDisabled = false;
    el.primaryDisabled = false;
    await flush();
    expect(el.primaryDisabled).toBe(false);
    expect(el.hasAttribute("secondary-disabled")).toBe(false);
    expect(el.hasAttribute("primary-disabled")).toBe(false);
    expect(secondary?.disabled).toBe(false);
    expect(primary?.disabled).toBe(false);
    secondary?.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "back" }]);

    // The boolean attribute writes through to the property.
    el.setAttribute("secondary-disabled", "");
    await flush();
    expect(el.secondaryDisabled).toBe(true);
    expect(secondary?.disabled).toBe(true);
    el.removeAttribute("secondary-disabled");
    await flush();
    expect(el.secondaryDisabled).toBe(false);
    expect(secondary?.disabled).toBe(false);
  });
});

describe("BottomBarTwoAction stylesheet", () => {
  it("carries no colour, type, radius or motion literal; only the master's drawn geometry", () => {
    expect(colourLiterals(allCss)).toEqual([]);
    const withoutDrawnGeometry = allCss
      .replace(/border(?:-[a-z]+)*:\s*[^;]*;/g, "")
      .replace(/gap:\s*26px;/g, "")
      .replace(/max-inline-size:\s*132px;/g, "")
      .replace(/flex:\s*0 0 200px;/g, "");
    expect(withoutDrawnGeometry).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("anchors the drawn pair 132 | 26 | 200 to the right edge", () => {
    expect(css).toContain("justify-content: flex-end;");
    expect(css).toContain("gap: 26px;");
    expect(css).toContain("max-inline-size: 132px;");
    expect(css).toContain("flex: 0 0 200px;");
  });

  it("takes the bar box, slot box and emphasis from lib/bottomBar.css tokens", () => {
    for (const token of [
      "--color-bg-surface",
      "--color-border-subtle",
      "--action-primary-fill",
      "--action-primary-border",
      "--action-primary-label",
      "--action-primary-weight",
      "--action-secondary-fill",
      "--action-secondary-border",
      "--action-secondary-label",
      "--action-secondary-weight",
      "--density-control-height",
      "--density-target-min",
      "--type-title-section",
      "--radius-md",
      "--space-4",
      "--motion-fast",
      "--easing-standard",
      "--color-text-disabled"
    ]) {
      expect(barCss).toContain(`var(${token})`);
    }
    expect(barCss).toContain(".sb-bottom-bar [hidden]");
    expect(barCss).toContain("display: none;");
    expect(barCss).toContain(".sb-bottom-bar__slot[disabled]");
    expect(unresolvedVars(allCss)).toEqual([]);
  });
});
