// <sb-screen-free-ride-start> DOM tests (v0.1.6 operator report 2026-12-20):
// the step a Free ride tap opens — the mode line, the one `Start` primary, the
// visible 5 s countdown (5 … 1 over the DSN-14 five-segment track), the
// launch emitted exactly at t = 5 000 ms once, the aborted countdown on leave,
// the compact/wide compositions and the module lifecycle.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport } from "../ipc";
import { LEAD_IN_COMPLETE, LEAD_IN_TICK_MS } from "../lib/leadInCountdown";
import {
  FREE_RIDE_COUNTDOWN_SECONDS,
  FREE_RIDE_START_ACTIONS,
  ScreenFreeRideStart
} from "./FreeRideStart";
import * as FreeRideStart from "./FreeRideStart";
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
  screen: ScreenFreeRideStart;
  /** Every sb-action the screen itself emitted on the host (the launch). */
  own: Array<Record<string, unknown>>;
}

function mountFreeRideStart(wide = false): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = { route: "freeRideStart", navigate: vi.fn(), wide };
  FreeRideStart.mount(root, ctx);
  const screen = root.querySelector("sb-screen-free-ride-start") as ScreenFreeRideStart;
  const own: Array<Record<string, unknown>> = [];
  screen.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (
      event.target === screen &&
      detail !== null &&
      typeof detail === "object"
    ) {
      own.push({ ...detail, target: event.target });
    }
  });
  return { root, screen, own };
}

const startButton = (screen: ScreenFreeRideStart): Element | null =>
  screen.querySelector(".sb-screen-free-ride-start__actions > sb-button-primary");

const figure = (screen: ScreenFreeRideStart): string | null | undefined =>
  screen.querySelector(".sb-lead-in-countdown__figure")?.textContent;

const litSegments = (screen: ScreenFreeRideStart): string[] =>
  [...screen.querySelectorAll(".sb-lead-in-countdown__segment")].map(
    (segment) => segment.getAttribute("data-lit") ?? ""
  );

afterEach(() => {
  FreeRideStart.unmount();
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("free-ride start step (v0.1.6)", () => {
  it("mounts compact with the Free ride header, the mode line and one Start primary", async () => {
    const { screen } = mountFreeRideStart();
    await flush();

    expect(screen.getAttribute("data-route")).toBe("freeRideStart");
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.getAttribute("data-state")).toBe("idle");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.freeRideStart.title")
    );
    // The step carries the back chevron (Rückweg) …
    expect(
      screen.querySelector("sb-screen-header-phone .sb-screen-header-phone__back")
    ).not.toBeNull();
    // … and no tab bar: it is a flow step, not a nav destination.
    expect(screen.querySelector("sb-tab-bar")).toBeNull();

    expect(screen.querySelector(".sb-screen-free-ride-start__mode")?.textContent).toBe(
      `${t("screens.workout.freeRide")} · ${t("screens.workout.manualResistance")}`
    );
    expect(screen.querySelector(".sb-screen-free-ride-start__hint")?.textContent).toBe(
      t("screens.freeRideStart.hint")
    );

    // Exactly one action, the primary `Start`.
    const actions = screen.querySelector(".sb-screen-free-ride-start__actions");
    expect([...(actions?.children ?? [])].map((node) => node.tagName.toLowerCase())).toEqual([
      "sb-button-primary"
    ]);
    expect(startButton(screen)?.textContent?.trim()).toBe(t("screens.freeRideStart.start"));

    // At rest the countdown is hidden, nothing is counting.
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-free-ride-start__countdown")?.hidden
    ).toBe(true);
    expect(screen.state).toBe("idle");
    expect(screen.seconds).toBe(FREE_RIDE_COUNTDOWN_SECONDS);

    // Compact stays the direct column: no wide card, no second title (the
    // phone header carries `Free ride`).
    expect(screen.querySelector(".sb-screen-free-ride-start__card")).toBeNull();
    expect(screen.querySelector(".sb-option-card")).toBeNull();
    expect(screen.querySelector(".sb-screen-free-ride-start__body h2")).toBeNull();
    const bodyChildren = [
      ...(screen.querySelector(".sb-screen-free-ride-start__body")?.children ?? [])
    ];
    expect(
      bodyChildren.map((node) => (node as HTMLElement).className.split(/\s+/)[0])
    ).toEqual([
      "sb-screen-free-ride-start__mode",
      "sb-screen-free-ride-start__hint",
      "sb-screen-free-ride-start__countdown",
      "sb-screen-free-ride-start__actions"
    ]);
  });

  it("restores the fixed compact order when the body children were reordered", async () => {
    const { screen } = mountFreeRideStart();
    await flush();
    const body = screen.querySelector(".sb-screen-free-ride-start__body");
    if (body === null) throw new Error("body missing");
    const first = body.children[0];
    if (first === undefined) throw new Error("body empty");
    // Same child count, different order: one render pass puts them back.
    body.append(first);
    expect(
      [...body.children].map((node) => (node as HTMLElement).className.split(/\s+/)[0])
    ).toEqual([
      "sb-screen-free-ride-start__hint",
      "sb-screen-free-ride-start__countdown",
      "sb-screen-free-ride-start__actions",
      "sb-screen-free-ride-start__mode"
    ]);
    screen.applyProps({ wide: true });
    await flush();
    screen.applyProps({ wide: false });
    await flush();
    expect(
      [...body.children].map((node) => (node as HTMLElement).className.split(/\s+/)[0])
    ).toEqual([
      "sb-screen-free-ride-start__mode",
      "sb-screen-free-ride-start__hint",
      "sb-screen-free-ride-start__countdown",
      "sb-screen-free-ride-start__actions"
    ]);
  });

  it("runs the visible 5 … 1 countdown and launches exactly at t = 5 000 ms, once", async () => {
    vi.useFakeTimers();
    const { screen, own } = mountFreeRideStart();
    await flush();

    click(startButton(screen));
    await flush();
    expect(screen.state).toBe("counting");
    expect(screen.getAttribute("data-state")).toBe("counting");
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-free-ride-start__countdown")?.hidden
    ).toBe(false);
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-free-ride-start__hint")?.hidden
    ).toBe(true);
    expect(startButton(screen)?.hasAttribute("disabled")).toBe(true);
    expect(figure(screen)).toBe("5");
    expect(litSegments(screen)).toEqual(["true", "true", "true", "true", "true"]);

    // 5 stays the whole first second; nothing launches before the full 5 s.
    await vi.advanceTimersByTimeAsync(999);
    await flush();
    expect(figure(screen)).toBe("5");
    expect(own).toHaveLength(0);

    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(figure(screen)).toBe("4");
    expect(litSegments(screen)).toEqual(["true", "true", "true", "true", "false"]);

    await vi.advanceTimersByTimeAsync(1000);
    await flush();
    expect(figure(screen)).toBe("3");

    await vi.advanceTimersByTimeAsync(1000);
    await flush();
    expect(figure(screen)).toBe("2");

    await vi.advanceTimersByTimeAsync(1000);
    await flush();
    expect(figure(screen)).toBe("1");
    expect(litSegments(screen)).toEqual(["true", "false", "false", "false", "false"]);

    // 4 999 ms is still one millisecond short: no launch yet.
    await vi.advanceTimersByTimeAsync(999);
    await flush();
    expect(own).toHaveLength(0);
    expect(screen.state).toBe("counting");

    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(own).toEqual([
      { name: FREE_RIDE_START_ACTIONS.launch, target: screen }
    ]);
    expect(screen.state).toBe("launching");
    expect(screen.getAttribute("data-state")).toBe("launching");

    // The timer is gone: later seconds launch nothing more.
    await vi.advanceTimersByTimeAsync(10_000);
    await flush();
    expect(own).toHaveLength(1);
  });

  it("ignores a second Start action while the countdown runs", async () => {
    vi.useFakeTimers();
    const { screen, own } = mountFreeRideStart();
    await flush();

    click(startButton(screen));
    await flush();
    await vi.advanceTimersByTimeAsync(LEAD_IN_TICK_MS);
    // A synthetic second start action (a disabled Start emits nothing itself).
    startButton(screen)?.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: FREE_RIDE_START_ACTIONS.countdown },
        bubbles: true
      })
    );
    await flush();
    expect(screen.state).toBe("counting");

    await vi.advanceTimersByTimeAsync(5000);
    await flush();
    // One countdown, one launch — the second press did not restart the timer.
    expect(own).toHaveLength(1);
  });

  it("cancels the countdown when the screen is left: no ride starts", async () => {
    vi.useFakeTimers();
    const { screen, own } = mountFreeRideStart();
    await flush();

    click(startButton(screen));
    await flush();
    await vi.advanceTimersByTimeAsync(2000);
    await flush();
    expect(figure(screen)).toBe("3");

    // The back chevron emits the shell's `back` action; the screen ignores
    // its own unknown action and the shell unmounts the step.
    click(screen.querySelector("sb-screen-header-phone .sb-screen-header-phone__back"));
    await flush();
    expect(own).toHaveLength(0);

    FreeRideStart.unmount();
    await vi.advanceTimersByTimeAsync(10_000);
    await flush();
    expect(own).toHaveLength(0);
  });

  it("resets an aborted countdown to idle when the element disconnects and is re-attached", async () => {
    vi.useFakeTimers();
    const { root, screen } = mountFreeRideStart();
    await flush();

    click(startButton(screen));
    await flush();
    expect(screen.state).toBe("counting");

    screen.remove();
    await flush();
    expect(screen.state).toBe("idle");
    expect(startButton(screen)?.hasAttribute("disabled")).toBe(false);

    // A fresh start works again after the reconnect.
    root.append(screen);
    await flush();
    click(startButton(screen));
    await flush();
    expect(screen.state).toBe("counting");
  });

  it("mounts the shared <sb-lead-in-countdown> in self-running surface mode", async () => {
    const { screen } = mountFreeRideStart();
    await flush();

    const countdown = screen.querySelector("sb-lead-in-countdown");
    expect(countdown).not.toBeNull();
    expect(countdown?.classList.contains("sb-screen-free-ride-start__countdown")).toBe(true);
    expect(countdown?.hasAttribute("self-running")).toBe(true);
    expect(countdown?.hasAttribute("surface")).toBe(true);
    // v0.1.8: the free-ride step centres the countdown figure (the paused
    // dialog card keeps its DSN-14 start alignment).
    expect(countdown?.hasAttribute("centered")).toBe(true);
    expect(countdown?.getAttribute("caption")).toBe(t("screens.freeRideStart.startingIn"));
    expect(countdown?.getAttribute("seconds")).toBe(String(FREE_RIDE_COUNTDOWN_SECONDS));
    expect(countdown?.querySelectorAll(".sb-lead-in-countdown__segment")).toHaveLength(5);
  });

  it("ignores a repeated completion event: one countdown, one launch", async () => {
    vi.useFakeTimers();
    const { screen, own } = mountFreeRideStart();
    await flush();

    click(startButton(screen));
    await flush();
    await vi.advanceTimersByTimeAsync(5000);
    await flush();
    expect(own).toHaveLength(1);

    // A synthetic repeat of the completion event is ignored once launching.
    screen
      .querySelector("sb-lead-in-countdown")
      ?.dispatchEvent(new CustomEvent(LEAD_IN_COMPLETE, { bubbles: true }));
    await flush();
    expect(own).toHaveLength(1);
    expect(screen.state).toBe("launching");
  });

  it("ignores its own re-emit, malformed details and unknown action names", async () => {
    const { screen, own } = mountFreeRideStart();
    await flush();

    // An action whose target is the screen itself (a bubble-back of its own
    // emit) must not start a countdown, even when it names the button action.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: FREE_RIDE_START_ACTIONS.countdown },
        bubbles: true
      })
    );
    own.length = 0;
    const actions = screen.querySelector(".sb-screen-free-ride-start__actions");
    actions?.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: FREE_RIDE_START_ACTIONS.launch },
        bubbles: true
      })
    );
    actions?.dispatchEvent(
      new CustomEvent("sb-action", { detail: null, bubbles: true })
    );
    actions?.dispatchEvent(
      new CustomEvent("sb-action", { detail: "not an object", bubbles: true })
    );
    actions?.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "somethingElse" }, bubbles: true })
    );
    await flush();

    expect(own).toHaveLength(0);
    expect(screen.state).toBe("idle");
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-free-ride-start__countdown")?.hidden
    ).toBe(true);
  });

  it("draws the wide composition as the shared full-width choice card and keeps the nodes across switches", async () => {
    const { screen } = mountFreeRideStart(true);
    await flush();

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.hasAttribute("wide")).toBe(true);
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelectorAll("sb-button-primary")).toHaveLength(1);

    // v0.1.8: the wide step is the shared `.sb-option-card` (same card look
    // as the RideStart options), the body's only child, with the title `Free
    // ride`, the mode line, the hint, the countdown and the one action.
    const body = screen.querySelector(".sb-screen-free-ride-start__body");
    const card = screen.querySelector(".sb-screen-free-ride-start__card");
    expect(card).not.toBeNull();
    expect(card?.classList.contains("sb-option-card")).toBe(true);
    expect([...(body?.children ?? [])]).toEqual([card]);
    expect(card?.querySelector("h2")?.className).toBe("sb-option-card__title");
    expect(card?.querySelector("h2")?.textContent).toBe(t("screens.freeRideStart.title"));
    const cardChildren = [...(card?.children ?? [])];
    expect(
      cardChildren.map(
        (node) =>
          node.tagName.toLowerCase() + "." + (node as HTMLElement).className.split(/\s+/)[0]
      )
    ).toEqual([
      "h2.sb-option-card__title",
      "p.sb-screen-free-ride-start__mode",
      "p.sb-screen-free-ride-start__hint",
      "sb-lead-in-countdown.sb-screen-free-ride-start__countdown",
      "div.sb-screen-free-ride-start__actions"
    ]);
    expect(
      card?.querySelector(".sb-screen-free-ride-start__mode")?.textContent
    ).toBe(`${t("screens.workout.freeRide")} · ${t("screens.workout.manualResistance")}`);
    expect(card?.querySelector(".sb-screen-free-ride-start__hint")?.textContent).toBe(
      t("screens.freeRideStart.hint")
    );
    const countdown = card?.querySelector("sb-lead-in-countdown");
    expect(countdown?.hasAttribute("centered")).toBe(true);
    expect(startButton(screen)).toBe(card?.querySelector(".sb-screen-free-ride-start__actions > *"));

    const primary = startButton(screen);
    screen.wide = false;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.hasAttribute("wide")).toBe(false);
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(startButton(screen)).toBe(primary);
    // Compact carries the same nodes directly under the body again: no card,
    // no second heading, the countdown stays the centred shared element.
    expect(screen.querySelector(".sb-screen-free-ride-start__card")).toBeNull();
    expect(screen.querySelector(".sb-option-card")).toBeNull();
    expect(screen.querySelector(".sb-screen-free-ride-start__body h2")).toBeNull();
    expect([...(body?.children ?? [])]).toEqual([
      screen.querySelector(".sb-screen-free-ride-start__mode"),
      screen.querySelector(".sb-screen-free-ride-start__hint"),
      countdown,
      screen.querySelector(".sb-screen-free-ride-start__actions")
    ]);
    expect(screen.querySelector("sb-lead-in-countdown")).toBe(countdown);

    // Setting the same value again is a no-op; a render on the current layout
    // keeps the already-attached nodes in place.
    screen.wide = false;
    screen.applyProps({ wide: false });
    await flush();
    expect(startButton(screen)).toBe(primary);
    screen.applyProps({ wide: true });
    await flush();
    screen.applyProps({ wide: true });
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(startButton(screen)).toBe(primary);
    expect([...(body?.children ?? [])]).toEqual([card]);
    expect([...(card?.children ?? [])]).toHaveLength(5);
  });

  it("keeps a fresh element compact and ignores a shell update without a DTO", async () => {
    const screen = document.createElement("sb-screen-free-ride-start") as ScreenFreeRideStart;
    document.body.append(screen);
    await flush();
    expect(screen.wide).toBe(false);
    expect(screen.hasAttribute("wide")).toBe(false);

    const { root, screen: mounted } = mountFreeRideStart();
    await flush();
    FreeRideStart.update({ ignored: true });
    FreeRideStart.update(null);
    expect(root.querySelector("sb-screen-free-ride-start")).toBe(mounted);

    FreeRideStart.unmount();
    expect(root.querySelector("sb-screen-free-ride-start")).toBeNull();
    // A second unmount without an active screen is a no-op.
    FreeRideStart.unmount();
  });

  it("leaves an already registered custom element definition alone on a re-evaluation", async () => {
    vi.resetModules();
    const again = await import("./FreeRideStart");
    expect(again.FREE_RIDE_COUNTDOWN_SECONDS).toBe(FREE_RIDE_COUNTDOWN_SECONDS);
    expect(customElements.get("sb-screen-free-ride-start")).toBe(ScreenFreeRideStart);
  });
});

describe("free-ride start unfinished-ride gate (issue 462 finding 11)", () => {
  it("shows the offer instead of Start and the mode line, and never starts a countdown", async () => {
    vi.useFakeTimers();
    setTransport(createFixtureTransport("unfinished"));
    const { screen, own } = mountFreeRideStart();
    await flush();
    await flush();

    expect(screen.unfinishedRideId).toBe("ride-2026-12-15-01");
    const offer = screen.querySelector("sb-unfinished-ride-offer");
    expect(offer).not.toBeNull();
    expect(offer?.getAttribute("ride-id")).toBe("ride-2026-12-15-01");
    // No Start, no mode line, no countdown in the DOM.
    expect(screen.querySelector(".sb-screen-free-ride-start__actions")).toBeNull();
    expect(screen.querySelector(".sb-screen-free-ride-start__mode")).toBeNull();
    expect(startButton(screen)).toBeNull();

    // A stray countdown action never runs one: state stays idle, no launch.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: FREE_RIDE_START_ACTIONS.countdown } })
    );
    await vi.advanceTimersByTimeAsync(6000);
    await flush();
    expect(screen.state).toBe("idle");
    expect(own.filter((detail) => detail.name === FREE_RIDE_START_ACTIONS.launch)).toEqual([]);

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
    expect(
      own
        .filter((detail) => detail.name !== FREE_RIDE_START_ACTIONS.countdown)
        .map((detail) => ({ name: detail.name, route: detail.route, rideId: detail.rideId }))
    ).toEqual([
      { name: "resume", route: "workout", rideId: "ride-2026-12-15-01" },
      { name: "startFresh", route: "choose", rideId: undefined }
    ]);
  });

  it("gates the wide card: title and offer only", async () => {
    setTransport(createFixtureTransport("unfinished"));
    const { screen } = mountFreeRideStart(true);
    await flush();
    await flush();

    const card = screen.querySelector(".sb-screen-free-ride-start__card");
    expect(screen.querySelector("sb-unfinished-ride-offer")).not.toBeNull();
    expect(card?.querySelector(".sb-option-card__title")?.textContent).toBe(
      t("screens.freeRideStart.title")
    );
    expect(startButton(screen)).toBeNull();
    expect(screen.querySelector(".sb-screen-free-ride-start__countdown")).toBeNull();
  });

  it("shows Start and the countdown normally when no ride waits", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountFreeRideStart();
    await flush();
    await flush();

    expect(screen.querySelector("sb-unfinished-ride-offer")).toBeNull();
    expect(startButton(screen)).not.toBeNull();
    expect(screen.querySelector(".sb-screen-free-ride-start__mode")).not.toBeNull();
  });
});

describe("free-ride start gate transitions (issue 462 finding 11)", () => {
  it("cancels a running countdown when the gate appears and drops a stray countdown action", async () => {
    vi.useFakeTimers();
    setTransport(createFixtureTransport("default"));
    const { screen, own } = mountFreeRideStart();
    await flush();
    await flush();

    // Start the countdown, then the gate appears mid-countdown: back to idle,
    // the offer on screen, and no launch when the 5 s would have elapsed.
    click(startButton(screen));
    await flush();
    expect(screen.state).toBe("counting");
    screen.unfinishedRideId = "ride-2026-12-15-01";
    await flush();
    expect(screen.state).toBe("idle");
    expect(screen.getAttribute("data-state")).toBe("idle");
    expect(screen.querySelector("sb-unfinished-ride-offer")).not.toBeNull();
    await vi.advanceTimersByTimeAsync(6000);
    await flush();
    expect(own.filter((detail) => detail.name === FREE_RIDE_START_ACTIONS.launch)).toEqual([]);

    // A stray countdown action from inside the offer starts nothing.
    const offer = screen.querySelector("sb-unfinished-ride-offer");
    offer?.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: FREE_RIDE_START_ACTIONS.countdown }
      })
    );
    await vi.advanceTimersByTimeAsync(6000);
    await flush();
    expect(screen.state).toBe("idle");
    expect(own.filter((detail) => detail.name === FREE_RIDE_START_ACTIONS.launch)).toEqual([]);
  });
});

describe("free-ride start late home_state answer (issue 462 finding 11)", () => {
  it("ignores a late gate answer after unmount", async () => {
    let resolveHome: (value: unknown) => void = () => undefined;
    setTransport((command) => {
      if (command === "home_state") {
        return new Promise((resolve) => {
          resolveHome = resolve;
        });
      }
      return Promise.reject({ message: `no fixture for command: ${command}`, retryable: false });
    });
    const { screen } = mountFreeRideStart();
    await flush();
    FreeRideStart.unmount();
    resolveHome({ unfinishedRideId: "ride-late" });
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.unfinishedRideId).toBeNull();
    expect(startButton(screen)).not.toBeNull();
  });
});
