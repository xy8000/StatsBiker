// cmp / nav-rail DOM tests (UI-18): the five nav items in the master's fixed
// order, the active marker and aria-current, the rail-foot caption and device
// rows (no athlete line since v0.1.6), the collapsed icon-rail class (labels
// hidden, accessible names kept), one bubbling sb-action per item press and the
// stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { navRailFixture, navRailSampleDevices } from "../../tests/fixtures/nav-rail";
import { t } from "../copy/strings";
import { NAV_RAIL_ACTION, NAV_RAIL_ITEMS, NavRail, defaultNavDevices } from "./NavRail";

const css = stripComments(readCss("src/components/NavRail.css"));

const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
  item?: string;
}

function create(props: Record<string, unknown> = {}): NavRail {
  const el = document.createElement("sb-nav-rail") as NavRail;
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

describe("NavRail structure", () => {
  it("renders the five nav items in the master's fixed order", async () => {
    const el = create();
    await flush();

    expect(el.classList.contains("sb-nav-rail")).toBe(true);
    expect(el.getAttribute("role")).toBe("navigation");
    expect(el.getAttribute("aria-label")).toBe(t("components.navRail.label"));

    const items = [...el.querySelectorAll<HTMLButtonElement>(".sb-nav-rail__button")];
    expect(items.map((button) => button.getAttribute("data-item"))).toEqual([...NAV_RAIL_ITEMS]);
    expect(items.map((button) => button.querySelector(".sb-nav-rail__label")?.textContent)).toEqual([
      "Ride",
      "Workouts",
      "History",
      "Devices",
      "Settings"
    ]);
    expect(items.map((button) => button.querySelector(".sb-nav-rail__icon")?.textContent)).toEqual([
      "▮",
      "≡",
      "◷",
      "◈",
      "⚙"
    ]);
    for (const button of items) {
      expect(button.tagName).toBe("BUTTON");
      expect(button.type).toBe("button");
      expect(button.getAttribute("aria-label")).not.toBe("");
    }
  });

  it("marks the active item with the brand bar and aria-current (master default: History)", async () => {
    const el = create();
    await flush();

    const buttons = [...el.querySelectorAll<HTMLButtonElement>(".sb-nav-rail__button")];
    const active = buttons.filter((button) => button.getAttribute("data-active") === "true");
    expect(active.map((button) => button.getAttribute("data-item"))).toEqual(["history"]);
    expect(active[0]?.getAttribute("aria-current")).toBe("page");
    for (const button of buttons) {
      if (button === active[0]) continue;
      expect(button.getAttribute("aria-current")).toBeNull();
    }

    el.active = navRailFixture.active;
    await flush();
    const nextActive = el
      .querySelectorAll<HTMLButtonElement>(".sb-nav-rail__button[data-active='true']");
    expect([...nextActive].map((button) => button.getAttribute("data-item"))).toEqual(["workouts"]);
    expect(el.getAttribute("active")).toBe("workouts");
  });

  it("renders the rail-foot caption and the three sample device rows only", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-nav-rail__caption")?.textContent).toBe("Devices");
    expect(defaultNavDevices()).toEqual(navRailSampleDevices);
    expect(defaultNavDevices().map((row) => row.label)).toEqual([
      "Trainer · Kickr",
      "Power · Assioma",
      "Heart rate · HRM"
    ]);
    const sampleLabels = navRailSampleDevices.map((row) => row.label);
    const rows = [...el.querySelectorAll(".sb-nav-rail__device-label")];
    expect(rows.map((row) => row.textContent)).toEqual(sampleLabels);
    expect(el.querySelectorAll(".sb-nav-rail__dot")).toHaveLength(3);
    expect(
      [...el.querySelectorAll(".sb-nav-rail__device")].map((row) =>
        row.getAttribute("data-tone")
      )
    ).toEqual(["success", "success", "success"]);
    // The athlete line and its divider are gone (v0.1.6): the foot is caption
    // plus device rows, so no placeholder name sits in the DOM.
    expect(el.querySelector(".sb-nav-rail__athlete")).toBeNull();
    expect(el.querySelector(".sb-nav-rail__divider")).toBeNull();
    const foot = el.querySelector(".sb-nav-rail__foot");
    expect([...(foot?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-nav-rail__caption",
      "sb-nav-rail__devices"
    ]);
    expect(foot?.textContent).toBe(`Devices${sampleLabels.join("")}`);
  });

  it("takes device rows from its props, carries their tones and hides the strip when empty", async () => {
    const el = create({ ...navRailFixture });
    await flush();

    const labels = () =>
      [...el.querySelectorAll(".sb-nav-rail__device-label")].map((row) => row.textContent);
    const tones = () =>
      [...el.querySelectorAll(".sb-nav-rail__device")].map((row) =>
        row.getAttribute("data-tone")
      );
    expect(labels()).toEqual(navRailFixture.devices.map((row) => row.label));
    expect(tones()).toEqual(["success", "warning"]);
    // No name set: neither the line nor its divider is attached (the foot is
    // caption + device rows — there is no placeholder default).
    expect(el.querySelector(".sb-nav-rail__athlete")).toBeNull();
    expect(el.querySelector(".sb-nav-rail__divider")).toBeNull();
    expect(el.getAttribute("athlete")).toBeNull();
    expect(el.textContent).not.toContain("Xy8000");

    // An empty list hides the whole strip: caption and rows both (ISSUE-234),
    // never a sample row and never a caption above nothing.
    el.devices = [];
    await flush();
    expect(el.querySelectorAll(".sb-nav-rail__device")).toHaveLength(0);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__caption")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(true);
  });

  it("shows an athlete name alone without a divider while the strip is empty", async () => {
    const el = document.createElement("sb-nav-rail") as NavRail;
    el.applyProps({ devices: [], athlete: "A. Rider" });
    document.body.appendChild(el);
    await flush();

    const foot = el.querySelector(".sb-nav-rail__foot");
    const childClasses = () =>
      [...(foot?.children ?? [])].map((child) => child.className);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__caption")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(true);
    expect(el.querySelector(".sb-nav-rail__divider")).toBeNull();
    expect(el.querySelector(".sb-nav-rail__athlete")?.textContent).toBe("A. Rider");
    expect(childClasses()).toEqual([
      "sb-nav-rail__caption",
      "sb-nav-rail__devices",
      "sb-nav-rail__athlete"
    ]);

    // A row arriving brings the caption, the strip and the divider back in
    // the foot's fixed order: caption, rows, divider, athlete.
    el.devices = [{ label: "Trainer · Tacx · Ready", tone: "success" }];
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__caption")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(false);
    expect(el.querySelector(".sb-nav-rail__divider")).not.toBeNull();
    expect(el.querySelector(".sb-nav-rail__athlete")?.textContent).toBe("A. Rider");
    expect(childClasses()).toEqual([
      "sb-nav-rail__caption",
      "sb-nav-rail__devices",
      "sb-nav-rail__divider",
      "sb-nav-rail__athlete"
    ]);

    // The row going away again keeps the athlete line in place (no divider)
    // without appending it a second time.
    el.devices = [];
    await flush();
    expect(el.querySelector(".sb-nav-rail__divider")).toBeNull();
    expect(el.querySelectorAll(".sb-nav-rail__athlete")).toHaveLength(1);
    expect(el.querySelector(".sb-nav-rail__athlete")?.textContent).toBe("A. Rider");
  });

  it("shows the athlete name under a divider only while it is set", async () => {
    const el = document.createElement("sb-nav-rail") as NavRail;
    document.body.append(el);
    await flush();
    expect(el.querySelector(".sb-nav-rail__athlete")).toBeNull();

    el.athlete = "A. Rider";
    await flush();
    const foot = el.querySelector(".sb-nav-rail__foot");
    const athlete = el.querySelector<HTMLElement>(".sb-nav-rail__athlete");
    expect(athlete?.textContent).toBe("A. Rider");
    expect(el.querySelector(".sb-nav-rail__divider")).not.toBeNull();
    expect(el.getAttribute("athlete")).toBe("A. Rider");
    // Order inside the foot: caption, device rows, divider, athlete.
    expect([...(foot?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-nav-rail__caption",
      "sb-nav-rail__devices",
      "sb-nav-rail__divider",
      "sb-nav-rail__athlete"
    ]);

    // Re-rendering (other props changing) keeps exactly one athlete line.
    el.active = "workouts";
    await flush();
    expect(el.querySelectorAll(".sb-nav-rail__athlete")).toHaveLength(1);

    // Whitespace-only and empty names detach the line and the divider again.
    el.athlete = "   ";
    await flush();
    expect(el.querySelector(".sb-nav-rail__athlete")).toBeNull();
    expect(el.querySelector(".sb-nav-rail__divider")).toBeNull();
    expect([...(foot?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-nav-rail__caption",
      "sb-nav-rail__devices"
    ]);

    // Setting the same value again is a no-op (no re-render, no duplicate).
    el.athlete = "";
    await flush();
    expect(el.athlete).toBe("");
  });

  it("hides the athlete line on the collapsed icon rail", async () => {
    const el = create({ collapsed: true });
    await flush();
    el.athlete = "A. Rider";
    await flush();
    expect(el.querySelector(".sb-nav-rail__athlete")).toBeNull();
    expect(el.querySelector(".sb-nav-rail__divider")).toBeNull();

    el.collapsed = false;
    await flush();
    expect(el.querySelector(".sb-nav-rail__athlete")?.textContent).toBe("A. Rider");
  });
});

describe("NavRail actions and collapse", () => {
  it("emits one bubbling sb-action carrying the item on a press", async () => {
    const el = create();
    await flush();
    const { events } = listen(el);

    el.querySelector<HTMLButtonElement>(".sb-nav-rail__button[data-item='workouts']")?.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: NAV_RAIL_ACTION, item: "workouts" });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("collapses to the 64 px icon rail by class with hidden labels and kept aria-labels", async () => {
    const el = create({ active: "workouts", collapsed: true });
    await flush();

    expect(el.collapsed).toBe(true);
    expect(el.hasAttribute("collapsed")).toBe(true);
    expect(el.classList.contains("sb-nav-rail-collapsed")).toBe(true);

    const labels = [...el.querySelectorAll<HTMLElement>(".sb-nav-rail__label")];
    expect(labels).toHaveLength(5);
    for (const label of labels) expect(label.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__caption")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(true);
    expect(el.querySelector(".sb-nav-rail__athlete")).toBeNull();

    const buttons = [...el.querySelectorAll<HTMLButtonElement>(".sb-nav-rail__button")];
    expect(buttons).toHaveLength(5);
    for (const button of buttons) expect(button.getAttribute("aria-label")).not.toBe("");

    el.collapsed = false;
    await flush();
    expect(el.classList.contains("sb-nav-rail-collapsed")).toBe(false);
    for (const label of labels) expect(label.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__caption")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(false);
  });

  it("renders connecting and reconnecting rail rows with the shared busy ring and keeps the strip visible", async () => {
    const el = document.createElement("sb-nav-rail") as NavRail;
    el.applyProps({
      active: "devices",
      devices: [
        { label: "Trainer · Wahoo Kickr · Connecting", tone: "warning", state: "connecting" },
        { label: "Heart rate · Polar H10 · Reconnecting", tone: "warning", state: "reconnecting" }
      ]
    });
    document.body.appendChild(el);
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-nav-rail__caption")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(false);
    const rows = [...el.querySelectorAll(".sb-nav-rail__device")];
    expect(rows).toHaveLength(2);
    expect(rows.map((row) => row.querySelector(".sb-spinner")?.className)).toEqual([
      "sb-spinner sb-device-status__ring",
      "sb-spinner sb-device-status__ring"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-spinner")?.getAttribute("aria-hidden"))).toEqual([
      "true",
      "true"
    ]);
    expect(
      rows.map((row) => row.querySelector(".sb-nav-rail__device-label")?.textContent)
    ).toEqual([
      "Trainer · Wahoo Kickr · Connecting",
      "Heart rate · Polar H10 · Reconnecting"
    ]);
    expect(el.devices).toEqual([
      { label: "Trainer · Wahoo Kickr · Connecting", tone: "warning", state: "connecting" },
      { label: "Heart rate · Polar H10 · Reconnecting", tone: "warning", state: "reconnecting" }
    ]);

    // A ready row carries the state key but draws no ring.
    el.devices = [{ label: "Trainer · Wahoo Kickr · Ready", tone: "success", state: "ready" }];
    await flush();
    expect(el.querySelector(".sb-nav-rail__device .sb-spinner")).toBeNull();
    expect(el.querySelector(".sb-nav-rail__device-label")?.textContent).toBe(
      "Trainer · Wahoo Kickr · Ready"
    );
  });

  it("treats equal prop writes as no-ops and coerces nullish / non-array / unknown tones", async () => {
    const el = create({ ...navRailFixture });
    await flush();

    const labels = () =>
      [...el.querySelectorAll(".sb-nav-rail__device-label")].map((row) => row.textContent);
    const tones = () =>
      [...el.querySelectorAll(".sb-nav-rail__device")].map((row) =>
        row.getAttribute("data-tone")
      );
    expect(el.devices).toEqual(navRailFixture.devices);
    // Same list again: the setter early-returns and the rows stay.
    el.devices = [...navRailFixture.devices];
    await flush();
    expect(labels()).toEqual(navRailFixture.devices.map((row) => row.label));
    // Same length, different text: not equal, the rows rebuild.
    el.devices = [
      { label: "Trainer · X", tone: "success" },
      { label: "Power · Y", tone: "warning" }
    ];
    await flush();
    expect(labels()).toEqual(["Trainer · X", "Power · Y"]);
    // Same labels, one tone changed: still not equal, the tones rebuild.
    el.devices = [
      { label: "Trainer · X", tone: "danger" },
      { label: "Power · Y", tone: "warning" }
    ];
    await flush();
    expect(tones()).toEqual(["danger", "warning"]);
    // An unknown tone falls back to the master's success.
    el.devices = [
      { label: "Trainer · X", tone: "bogus" as unknown as "success" }
    ];
    await flush();
    expect(el.devices).toEqual([{ label: "Trainer · X", tone: "success" }]);
    // An empty state key is dropped (a plain row with no busy presentation).
    el.devices = [
      { label: "Trainer · X", tone: "success", state: "" }
    ];
    await flush();
    expect(el.devices).toEqual([{ label: "Trainer · X", tone: "success" }]);
    // Non-array input clears the rows.
    el.devices = null as unknown as readonly { label: string; tone: "success" }[];
    await flush();
    expect(el.devices).toEqual([]);
    expect(el.querySelectorAll(".sb-nav-rail__device")).toHaveLength(0);

    // Equal active write is a no-op; nullish clears the active item.
    el.active = navRailFixture.active;
    expect(el.getAttribute("active")).toBe("workouts");
    el.active = null as unknown as string;
    await flush();
    expect(el.active).toBe("");
    expect(el.querySelectorAll(".sb-nav-rail__button[data-active='true']")).toHaveLength(0);
  });

  it("takes props from its attributes", async () => {
    const el = document.createElement("sb-nav-rail") as NavRail;
    el.setAttribute("active", "devices");
    document.body.appendChild(el);
    await flush();

    expect(el.active).toBe("devices");
    expect(
      el.querySelector<HTMLButtonElement>(".sb-nav-rail__button[data-item='devices']")?.getAttribute(
        "data-active"
      )
    ).toBe("true");
  });
});

describe("NavRail stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the rail geometry", () => {
    for (const token of [
      "--color-accent-brand",
      "--color-bg-subtle",
      "--color-bg-surface",
      "--color-border-subtle",
      "--color-status-success",
      "--color-status-warning",
      "--color-status-danger",
      "--color-text-secondary"
    ]) {
      expect(css).toContain(token);
    }
    // The three tone rules of the rail foot's device dot (ISSUE-234).
    expect(css).toContain('.sb-nav-rail__device[data-tone="success"] .sb-nav-rail__dot');
    expect(css).toContain('.sb-nav-rail__device[data-tone="warning"] .sb-nav-rail__dot');
    expect(css).toContain('.sb-nav-rail__device[data-tone="danger"] .sb-nav-rail__dot');
    expect(css).toContain("inline-size: 240px");
    expect(css).toContain("inline-size: 64px");
    expect(css).toContain(".sb-nav-rail.sb-nav-rail-collapsed");
    expect(css).toContain('.sb-nav-rail__button[data-active="true"]::before');
    expect(css).not.toContain("@media");
    expect(css).toContain(".sb-nav-rail [hidden]");
  });

  it("is exactly the shell height and keeps the foot inside the window", () => {
    // Operator report 2026-12-20: `min-block-size: 100%` let the rail grow
    // with the shell's content; the foot now pins to the window box.
    expect(css).toContain("block-size: 100%");
    expect(css).not.toContain("min-block-size: 100%");
    expect(css).toMatch(/\.sb-nav-rail\s*\{[^}]*overflow-block:\s*auto/);
    expect(css).toMatch(/\.sb-nav-rail__body\s*\{[^}]*min-block-size:\s*0/);
    expect(css).toMatch(/\.sb-nav-rail__foot\s*\{[^}]*flex:\s*0 0 auto/);
    expect(css).toMatch(/\.sb-nav-rail__foot\s*\{[^}]*margin-block-start:\s*auto/);
  });
});

describe("NavRail ring node identity (issue 731)", () => {
  it("keeps the rail ring node across an active change and a one-row state flip", async () => {
    const el = create({
      devices: [
        { label: "Trainer · Kickr · Connecting", tone: "warning", state: "connecting" },
        { label: "Power · Assioma · Ready", tone: "success", state: "ready" }
      ]
    });
    await flush();
    const ring = el.querySelector(".sb-nav-rail__device .sb-spinner");
    expect(ring).not.toBeNull();

    // A nav change re-renders the rail but leaves every device row alone.
    el.active = "devices";
    await flush();
    expect(el.querySelector(".sb-nav-rail__device .sb-spinner")).toBe(ring);

    // Re-assigning equal devices renders nothing.
    el.devices = [...el.devices];
    await flush();
    expect(el.querySelector(".sb-nav-rail__device .sb-spinner")).toBe(ring);

    // Flipping the second row rebuilds only that row; the busy row keeps its ring.
    el.devices = [
      { label: "Trainer · Kickr · Connecting", tone: "warning", state: "connecting" },
      { label: "Power · Assioma · Reconnecting", tone: "warning", state: "reconnecting" }
    ];
    await flush();
    expect(el.querySelector(".sb-nav-rail__device .sb-spinner")).toBe(ring);

    // An empty strip removes every row.
    el.devices = [];
    await flush();
    expect(el.querySelectorAll(".sb-nav-rail__device")).toHaveLength(0);
  });
});
