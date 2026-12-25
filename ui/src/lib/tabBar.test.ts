// <sb-tab-bar> DOM tests (UI-24, Q27 = a): the four fixed slots in the master
// order, the active slot and its aria-current / data-active, the nav action
// every slot emits, and the catalogue copy.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import { SbTabBar, TAB_BAR_ACTION, TAB_BAR_ITEMS } from "./tabBar";

const flush = async (turns = 5): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(active?: string): SbTabBar {
  const bar = document.createElement("sb-tab-bar") as SbTabBar;
  if (active !== undefined) bar.setAttribute("active", active);
  document.body.append(bar);
  return bar;
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("sb-tab-bar", () => {
  it("renders the four slots in the fixed master order with their labels", async () => {
    const bar = create();
    await flush();

    expect(bar.getAttribute("role")).toBe("navigation");
    expect(bar.getAttribute("aria-label")).toBe(t("components.tabBar.label"));
    const slots = [...bar.querySelectorAll<HTMLButtonElement>(".sb-tab-bar__slot")];
    expect(slots).toHaveLength(4);
    expect(slots.map((slot) => slot.type)).toEqual(["button", "button", "button", "button"]);
    expect(slots.map((slot) => slot.getAttribute("data-item"))).toEqual([
      "home",
      "workouts",
      "ride",
      "history"
    ]);
    expect(slots.map((slot) => slot.querySelector(".sb-tab-bar__label")?.textContent)).toEqual([
      "Home",
      "Workouts",
      "Ride",
      "History"
    ]);
    expect(slots.map((slot) => slot.querySelector(".sb-tab-bar__glyph")?.textContent)).toEqual([
      t("components.tabBar.items.home.icon"),
      t("components.tabBar.items.workouts.icon"),
      t("components.tabBar.items.ride.icon"),
      t("components.tabBar.items.history.icon")
    ]);
    // The glyphs are decorative shapes, hidden from the accessible name.
    expect(slots.every((slot) => slot.querySelector(".sb-tab-bar__glyph")?.getAttribute("aria-hidden") === "true")).toBe(true);
    expect([...TAB_BAR_ITEMS]).toEqual(["home", "workouts", "ride", "history"]);
  });

  it("marks the active slot with data-active and aria-current", async () => {
    const bar = create();
    await flush();

    const activeOf = (): string[] =>
      [...bar.querySelectorAll<HTMLButtonElement>(".sb-tab-bar__slot")]
        .filter((slot) => slot.getAttribute("data-active") === "true")
        .map((slot) => slot.getAttribute("data-item") ?? "");

    expect(bar.active).toBe("home");
    expect(activeOf()).toEqual(["home"]);
    expect(
      bar.querySelector(".sb-tab-bar__slot[data-item='home']")?.getAttribute("aria-current")
    ).toBe("page");

    bar.active = "history";
    await flush();
    expect(bar.getAttribute("active")).toBe("history");
    expect(activeOf()).toEqual(["history"]);
    expect(
      bar.querySelector(".sb-tab-bar__slot[data-item='history']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(
      bar.querySelector(".sb-tab-bar__slot[data-item='home']")?.hasAttribute("aria-current")
    ).toBe(false);

    // A nullish assignment through the property normalises to "".
    bar.active = null as unknown as string;
    await flush();
    expect(bar.active).toBe("");
    expect(bar.getAttribute("active")).toBe("");
  });

  it("emits one bubbling nav action with the item on a slot click, never a route", async () => {
    const bar = create("home");
    await flush();

    const seen: Array<{ detail: Record<string, unknown>; target: EventTarget | null }> = [];
    bar.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      seen.push({ detail: { ...detail }, target: event.target });
    });

    click(bar.querySelector(".sb-tab-bar__slot[data-item='history']"));
    click(bar.querySelector(".sb-tab-bar__slot[data-item='workouts']"));
    click(bar.querySelector(".sb-tab-bar__slot[data-item='ride']"));
    click(bar.querySelector(".sb-tab-bar__slot[data-item='home']"));
    await flush();

    expect(seen).toEqual([
      { detail: { name: TAB_BAR_ACTION, item: "history" }, target: bar },
      { detail: { name: TAB_BAR_ACTION, item: "workouts" }, target: bar },
      { detail: { name: TAB_BAR_ACTION, item: "ride" }, target: bar },
      { detail: { name: TAB_BAR_ACTION, item: "home" }, target: bar }
    ]);
    for (const entry of seen) {
      expect(Object.prototype.hasOwnProperty.call(entry.detail, "route")).toBe(false);
    }
  });
});
