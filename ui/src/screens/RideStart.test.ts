// <sb-screen-ride-start> DOM tests (v0.1.6; design pass v0.1.7): the two
// choices behind the Ride nav item — `Choose workout` routes to the library,
// `Free ride` opens the free-ride start step (the same destination Home's
// entry reaches) — the compact composition (phone header with title +
// subtitle, option cards, tab bar with the ride slot active), the wide
// composition (LaptopShell chrome + reported header subtitle, no phone
// header / tab bar), the option-builder contract and the module lifecycle.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type HomeDto } from "../ipc";
import { RIDE_START_ACTIONS, ScreenRideStart, rideStartOptions } from "./RideStart";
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
  /** The (title, subtitle) pairs reported through ScreenContext.setHeader. */
  headers: Array<[string, string]>;
}

function mountRideStart(wide = false): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const headers: Array<[string, string]> = [];
  const ctx: ScreenContext = {
    route: "rideStart",
    navigate: vi.fn(),
    wide,
    setHeader: (title, subtitle) => headers.push([title, subtitle])
  };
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
  return { root, screen, own, headers };
}

const option = (screen: ScreenRideStart, id: string): HTMLElement => {
  const element = screen.querySelector<HTMLElement>(
    `.sb-screen-ride-start__option[data-option="${id}"]`
  );
  if (element === null) throw new Error(`option ${id} missing`);
  return element;
};

afterEach(() => {
  RideStart.unmount();
  document.body.replaceChildren();
  setTransport(null);
});

describe("ride start options helper", () => {
  it("describes the two choices in order: planned workout first, free ride second", () => {
    const options = rideStartOptions();
    expect(options.map((entry) => entry.id)).toEqual(["chooseWorkout", "freeRide"]);
    expect(options.map((entry) => entry.primary)).toEqual([true, false]);
    expect(options[0]).toMatchObject({
      title: t("screens.rideStart.workoutTitle"),
      caption: t("screens.rideStart.workoutCaption"),
      actionLabel: t("screens.rideStart.chooseWorkout"),
      actionName: RIDE_START_ACTIONS.chooseWorkout
    });
    expect(options[1]).toMatchObject({
      title: t("screens.rideStart.freeRideTitle"),
      caption: t("screens.rideStart.freeRideCaption"),
      actionLabel: t("screens.rideStart.freeRide"),
      actionName: RIDE_START_ACTIONS.freeRide
    });
  });
});

describe("ride start screen (v0.1.6, design pass v0.1.7)", () => {
  it("mounts compact with the Ride header + subtitle, two option cards and the ride tab active", async () => {
    const { screen } = mountRideStart();
    await flush();

    expect(screen.getAttribute("data-route")).toBe("rideStart");
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.rideStart.title")
    );
    // The phone header keeps the title alone (the contract's subtitle slot is
    // a row beside the title); the explanation sits under it as body copy.
    expect(
      screen.querySelector<HTMLElement>("sb-screen-header-phone .sb-screen-header-phone__subtitle")
        ?.hidden
    ).toBe(true);
    expect(screen.querySelector(".sb-screen-ride-start__intro")?.textContent).toBe(
      t("screens.rideStart.subtitle")
    );

    // Two choice cards, each a heading, a caption and its one contract button.
    const options = screen.querySelector(".sb-screen-ride-start__options");
    const cards = [...(options?.children ?? [])];
    expect(cards.map((node) => node.getAttribute("data-option"))).toEqual([
      "chooseWorkout",
      "freeRide"
    ]);
    // The card geometry is the shared `.sb-option-card` (lib/optionCard.css);
    // the screen keeps its own `__option` hook on the card.
    for (const card of cards) expect(card.classList.contains("sb-option-card")).toBe(true);
    for (const [index, id] of (["chooseWorkout", "freeRide"] as const).entries()) {
      const card = option(screen, id);
      expect(card.querySelector("h2")?.textContent).toBe(
        t(index === 0 ? "screens.rideStart.workoutTitle" : "screens.rideStart.freeRideTitle")
      );
      expect(card.querySelector(".sb-option-card__caption")?.textContent).toBe(
        t(index === 0 ? "screens.rideStart.workoutCaption" : "screens.rideStart.freeRideCaption")
      );
    }
    const buttons = [...screen.querySelectorAll(".sb-option-card__action > *")];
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

    click(option(screen, "chooseWorkout").querySelector("sb-button-primary"));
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

    click(option(screen, "freeRide").querySelector("sb-button-secondary"));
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
    const host = option(screen, "chooseWorkout");
    host.dispatchEvent(new CustomEvent("sb-action", { detail: null, bubbles: true }));
    host.dispatchEvent(
      new CustomEvent("sb-action", { detail: "not an object", bubbles: true })
    );
    host.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "somethingElse" }, bubbles: true })
    );
    await flush();

    expect(own).toHaveLength(0);
  });

  it("draws the wide composition with the shell header subtitle and no phone chrome", async () => {
    const { screen, headers } = mountRideStart(true);
    await flush();

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.hasAttribute("wide")).toBe(true);
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-tab-bar")).toBeNull();
    expect(screen.querySelectorAll(".sb-screen-ride-start__option")).toHaveLength(2);
    expect(screen.querySelectorAll("sb-button-primary")).toHaveLength(1);
    expect(screen.querySelectorAll("sb-button-secondary")).toHaveLength(1);
    // The LaptopShell header carries the same title + subtitle as the phone.
    expect(headers).toEqual([
      [t("screens.rideStart.title"), t("screens.rideStart.subtitle")]
    ]);

    // Switching back compact carries the same option nodes (one element, two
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

  it("keeps a fresh element compact, works without a setHeader hook and ignores an update", async () => {
    const screen = document.createElement("sb-screen-ride-start") as ScreenRideStart;
    document.body.append(screen);
    await flush();
    expect(screen.wide).toBe(false);
    expect(screen.hasAttribute("wide")).toBe(false);
    // A standalone element has no wide header hook; toggling wide is safe.
    screen.wide = true;
    await flush();
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-tab-bar")).toBeNull();

    const { root, screen: mounted } = mountRideStart();
    await flush();
    RideStart.update({ ignored: true });
    RideStart.update(null);
    expect(root.querySelector("sb-screen-ride-start")).toBe(mounted);

    RideStart.unmount();
    expect(root.querySelector("sb-screen-ride-start")).toBeNull();
    // A second unmount without an active screen is a no-op.
    RideStart.unmount();
  });
});

describe("ride start unfinished-ride gate (issue 462 finding 11)", () => {
  it("shows the offer instead of the two option cards while a ride waits, and emits no start route", async () => {
    setTransport(createFixtureTransport("unfinished"));
    const { screen, own } = mountRideStart();
    await flush();
    await flush();

    expect(screen.unfinishedRideId).toBe("ride-2026-12-15-01");
    const offer = screen.querySelector("sb-unfinished-ride-offer");
    expect(offer).not.toBeNull();
    expect(offer?.getAttribute("ride-id")).toBe("ride-2026-12-15-01");
    expect(screen.querySelectorAll("[data-option]")).toHaveLength(0);
    // The tab bar stays: the screen is a nav destination.
    expect(screen.querySelector("sb-tab-bar")?.getAttribute("active")).toBe("ride");

    // A stray chooseWorkout / freeRide action emits nothing.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: RIDE_START_ACTIONS.chooseWorkout } })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: RIDE_START_ACTIONS.freeRide } })
    );
    await flush();
    expect(own).toEqual([]);

    // The offer's two buttons route to the shell's Resume / Start fresh handler.
    const buttons = [...(offer?.querySelectorAll("sb-button-secondary") ?? [])];
    expect(buttons.map((button) => button.textContent?.trim())).toEqual([
      t("components.unfinishedRideOffer.resume"),
      t("components.unfinishedRideOffer.startFresh")
    ]);
    click(buttons[0]);
    await flush();
    click(buttons[1]);
    await flush();
    expect(own.map((detail) => ({ name: detail.name, route: detail.route, rideId: detail.rideId }))).toEqual([
      { name: "resume", route: "workout", rideId: "ride-2026-12-15-01" },
      { name: "startFresh", route: "choose", rideId: undefined }
    ]);
  });

  it("gates the wide composition too: the offer replaces the option grid", async () => {
    setTransport(createFixtureTransport("unfinished"));
    const { screen, headers } = mountRideStart(true);
    await flush();
    await flush();

    expect(screen.querySelector("sb-unfinished-ride-offer")).not.toBeNull();
    expect(screen.querySelectorAll("[data-option]")).toHaveLength(0);
    expect(screen.querySelector("sb-tab-bar")).toBeNull();
    expect(headers[headers.length - 1]).toEqual([
      t("screens.rideStart.title"),
      t("screens.rideStart.subtitle")
    ]);
  });

  it("shows the two option cards normally when no ride waits", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountRideStart();
    await flush();
    await flush();

    expect(screen.querySelector("sb-unfinished-ride-offer")).toBeNull();
    expect(screen.querySelectorAll("[data-option]")).toHaveLength(2);
  });
});

describe("ride start gate transitions and late answers (issue 462 finding 11)", () => {
  it("swaps between the option cards and the offer as the gate appears and clears", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountRideStart();
    await flush();
    await flush();
    expect(screen.querySelectorAll("[data-option]")).toHaveLength(2);

    screen.unfinishedRideId = "ride-2026-12-15-01";
    await flush();
    expect(screen.querySelector("sb-unfinished-ride-offer")).not.toBeNull();
    expect(screen.querySelectorAll("[data-option]")).toHaveLength(0);

    // A stray chooseWorkout / freeRide action from inside the offer is dropped.
    const offer = screen.querySelector("sb-unfinished-ride-offer");
    const emitted: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (event.target === screen && detail !== null && typeof detail === "object") {
        emitted.push({ ...detail });
      }
    });
    offer?.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: RIDE_START_ACTIONS.chooseWorkout }
      })
    );
    offer?.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: RIDE_START_ACTIONS.freeRide }
      })
    );
    await flush();
    expect(emitted).toEqual([]);

    // A second render while blocked keeps the offer (and its ride id).
    screen.wide = true;
    await flush();
    expect(screen.querySelector("sb-unfinished-ride-offer")?.getAttribute("ride-id")).toBe(
      "ride-2026-12-15-01"
    );
    screen.wide = false;
    await flush();

    screen.unfinishedRideId = null;
    await flush();
    expect(screen.querySelector("sb-unfinished-ride-offer")).toBeNull();
    expect(screen.querySelectorAll("[data-option]")).toHaveLength(2);
  });

  it("ignores a late home_state answer after unmount", async () => {
    let resolveHome: (value: unknown) => void = () => undefined;
    setTransport((command) => {
      if (command === "home_state") {
        return new Promise((resolve) => {
          resolveHome = resolve;
        });
      }
      return Promise.reject({ message: `no fixture for command: ${command}`, retryable: false });
    });
    const { screen } = mountRideStart();
    await flush();
    RideStart.unmount();
    resolveHome({ unfinishedRideId: "ride-late" } as unknown as HomeDto);
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.unfinishedRideId).toBeNull();
  });
});
