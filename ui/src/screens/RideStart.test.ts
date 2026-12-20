// <sb-screen-ride-start> DOM tests (v0.1.6): the two options behind the Ride
// nav item — `Choose workout` routes to the library, `Free ride` opens the
// free-ride start step (the same destination Home's entry reaches) — the
// compact composition (phone header + tab
// bar with the ride slot active), the wide composition (LaptopShell chrome,
// no phone header / tab bar) and the module lifecycle.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { RIDE_START_ACTIONS, ScreenRideStart } from "./RideStart";
import * as RideStart from "./RideStart";
import type { ScreenContext } from "./screen";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenRideStart;
  /** Every sb-action re-emitted on the screen host itself. */
  own: Array<Record<string, unknown>>;
}

function mountRideStart(wide = false): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = { route: "rideStart", navigate: vi.fn(), wide };
  RideStart.mount(root, ctx);
  const screen = root.querySelector("sb-screen-ride-start") as ScreenRideStart;
  const own: Array<Record<string, unknown>> = [];
  screen.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    // Only the routed re-emits the screen dispatches on its own host; the
    // inner button's original action bubbles through with a different target
    // and no route.
    if (
      event.target === screen &&
      detail !== null &&
      typeof detail === "object" &&
      "route" in detail
    ) {
      own.push({ ...detail, target: event.target });
    }
  });
  return { root, screen, own };
}

afterEach(() => {
  RideStart.unmount();
  document.body.replaceChildren();
});

describe("ride start screen (v0.1.6)", () => {
  it("mounts compact with the Ride header, both options in order and the ride tab active", async () => {
    const { screen } = mountRideStart();
    await flush();

    expect(screen.getAttribute("data-route")).toBe("rideStart");
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.rideStart.title")
    );

    const actions = screen.querySelector(".sb-screen-ride-start__actions");
    const buttons = [...(actions?.children ?? [])];
    expect(buttons.map((node) => node.tagName.toLowerCase())).toEqual([
      "sb-button-primary",
      "sb-button-secondary"
    ]);
    expect(buttons[0]?.textContent?.trim()).toBe(t("screens.rideStart.chooseWorkout"));
    expect(buttons[1]?.textContent?.trim()).toBe(t("screens.rideStart.freeRide"));

    const bar = screen.querySelector("sb-tab-bar");
    expect(bar).not.toBeNull();
    expect(bar?.getAttribute("active")).toBe("ride");
    expect(bar?.querySelectorAll(".sb-tab-bar__slot")).toHaveLength(4);
  });

  it("routes Choose workout to the library", async () => {
    const { screen, own } = mountRideStart();
    await flush();

    click(screen.querySelector(".sb-screen-ride-start__actions > sb-button-primary"));
    await flush();

    expect(own).toHaveLength(1);
    expect(own[0]).toMatchObject({
      name: RIDE_START_ACTIONS.chooseWorkout,
      route: "choose",
      target: screen
    });
  });

  it("emits the free-ride action Home's entry uses — the start step, not a start", async () => {
    const { screen, own } = mountRideStart();
    await flush();

    click(screen.querySelector(".sb-screen-ride-start__actions > sb-button-secondary"));
    await flush();

    expect(own).toHaveLength(1);
    expect(own[0]).toMatchObject({
      name: RIDE_START_ACTIONS.freeRide,
      route: "freeRideStart",
      target: screen
    });
  });

  it("ignores its own re-emit, malformed details and unknown action names", async () => {
    const { screen, own } = mountRideStart();
    await flush();

    // Its own re-emit bubbles back to the host and must not loop.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: RIDE_START_ACTIONS.chooseWorkout }, bubbles: true })
    );
    screen.querySelector(".sb-screen-ride-start__actions")?.dispatchEvent(
      new CustomEvent("sb-action", { detail: null, bubbles: true })
    );
    screen.querySelector(".sb-screen-ride-start__actions")?.dispatchEvent(
      new CustomEvent("sb-action", { detail: "not an object", bubbles: true })
    );
    screen.querySelector(".sb-screen-ride-start__actions")?.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "somethingElse" }, bubbles: true })
    );
    await flush();

    expect(own).toHaveLength(0);
  });

  it("draws the wide composition without the phone header or tab bar", async () => {
    const { screen } = mountRideStart(true);
    await flush();

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.hasAttribute("wide")).toBe(true);
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-tab-bar")).toBeNull();
    expect(screen.querySelectorAll("sb-button-primary")).toHaveLength(1);
    expect(screen.querySelectorAll("sb-button-secondary")).toHaveLength(1);

    // Switching back compact carries the same action nodes (one element, two
    // layouts) and re-attaches the phone header and tab bar.
    const primary = screen.querySelector("sb-button-primary");
    screen.wide = false;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.hasAttribute("wide")).toBe(false);
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(screen.querySelector("sb-tab-bar")).not.toBeNull();
    expect(screen.querySelectorAll("sb-button-primary")[0]).toBe(primary);
    // Setting the same value again is a no-op; a render on the current layout
    // keeps the already-attached nodes in place.
    screen.wide = false;
    screen.applyProps({ wide: false });
    await flush();
    expect(screen.querySelector("sb-button-primary")).toBe(primary);
    expect(screen.querySelectorAll("sb-tab-bar")).toHaveLength(1);
    screen.applyProps({ wide: true });
    await flush();
    screen.applyProps({ wide: true });
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-button-primary")).toBe(primary);
  });

  it("keeps a fresh element compact and ignores a shell update without a DTO", async () => {
    const screen = document.createElement("sb-screen-ride-start") as ScreenRideStart;
    document.body.append(screen);
    await flush();
    expect(screen.wide).toBe(false);
    expect(screen.hasAttribute("wide")).toBe(false);

    const { root, screen: mounted } = mountRideStart();
    await flush();
    RideStart.update({ ignored: true });
    RideStart.update(null);
    expect(root.querySelector("sb-screen-ride-start")).toBe(mounted);

    RideStart.unmount();
    expect(root.querySelector("sb-screen-ride-start")).toBeNull();
  });
});
