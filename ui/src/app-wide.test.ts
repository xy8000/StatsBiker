// <sb-app-shell> wide composition tests (UI-18, UI-19): at the ≥ 1200 px
// breakpoint the home/choose routes render L01 Workouts and the preRide route
// renders L02 Ready to ride inside the contract LaptopShell (nav rail + wide
// ScreenHeader + content slot), set data-density="analysis" on <html>, collapse
// the rail to its icon class between 1200 and 1440, and keep the compact/medium
// composition untouched below 1200 px.
//
// The viewport width is set through window.innerWidth (happy-dom's matchMedia
// reads it) and a resize event; no clientWidth read happens in the shell.

import { afterEach, describe, expect, it, vi } from "vitest";
import devicesFaultFixture from "../tests/fixtures/devices-fault.json";
import devicesStateFixture from "../tests/fixtures/devices-state.json";
import {
  RAIL_POLL_MS,
  WIDE_FULL_BLEED_ROUTES,
  WIDE_MEDIA_QUERY,
  WIDE_ROUTES,
  SbAppShell,
  isRoute
} from "./app";
import { LaptopShell } from "./components/LaptopShell";
import { NavRail } from "./components/NavRail";
import { createFixtureTransport } from "./fixtures/transport";
import { destinationLabel } from "./lib/syncWords";
import { ScreenChooseWorkout } from "./screens/ChooseWorkout";
import { setTransport } from "./ipc";

const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function setViewportWidth(width: number): void {
  (window as unknown as { innerWidth: number }).innerWidth = width;
}

function resize(width: number): void {
  setViewportWidth(width);
  window.dispatchEvent(new Event("resize"));
}

function createShell(attributes: Record<string, string> = {}): SbAppShell {
  const shell = document.createElement("sb-app-shell") as SbAppShell;
  for (const [name, value] of Object.entries(attributes)) shell.setAttribute(name, value);
  document.body.appendChild(shell);
  return shell;
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function wideRows(shell: SbAppShell): HTMLElement[] {
  return [
    ...shell.querySelectorAll<HTMLElement>(
      ".sb-screen-choose-workout__wide-row"
    )
  ];
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  setViewportWidth(1024);
  vi.useRealTimers();
});

describe("wide shell composition (UI-18)", () => {
  it("declares the thirteen routes as the wide routes at the 1200 px query", () => {
    expect(WIDE_MEDIA_QUERY).toBe("(min-width: 1200px)");
    expect([...WIDE_ROUTES]).toEqual([
      "home",
      "choose",
      "preRide",
      "workout",
      "summary",
      "history",
      "settings",
      "rideStart",
      "freeRideStart",
      "pair",
      "devices",
      "sync",
      "audit",
      "diagnostics",
      "errorReports",
      "setup",
      "cluster"
    ]);
    // L03 Ride is full bleed: no nav rail, no ScreenHeader (UI-20).
    expect([...WIDE_FULL_BLEED_ROUTES]).toEqual(["workout"]);
    // ISSUE-267: the page gutter is binding for every route — the shell no
    // longer carries a bleed list, so Ride start keeps the 24 px inset.
    expect(WIDE_ROUTES).toContain("rideStart");
    expect(WIDE_ROUTES).toContain("freeRideStart");
    expect(isRoute("home")).toBe(true);
    // The ride details share the summary route (v0.1.3): no detail route.
    expect(isRoute("detail")).toBe(false);
  });

  it("boots home at 1440 px into the LaptopShell with the nav rail, header and L01 rows", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default" });
    await flush();

    expect(shell.getAttribute("data-layout")).toBe("wide");
    const laptop = shell.querySelector("sb-laptop-shell") as LaptopShell | null;
    expect(laptop).not.toBeNull();
    expect(laptop?.classList.contains("sb-laptop-shell")).toBe(true);

    // The shell nests the nav rail and the wide ScreenHeader.
    const nav = laptop?.querySelector("sb-nav-rail") as NavRail | null;
    expect(nav).not.toBeNull();
    expect(nav?.querySelectorAll(".sb-nav-rail__button")).toHaveLength(5);
    // ISSUE-234: the rail foot shows the real `devices_state()` rows of the
    // fixture (two live devices plus the Garmin strap, `<kind> · <name> ·
    // <state>`), never the master's three samples.
    expect(
      [...(nav?.querySelectorAll(".sb-nav-rail__device-label") ?? [])].map(
        (row) => row.textContent
      )
    ).toEqual([
      "Trainer · Wahoo Kickr · Ready",
      "Power · Assioma Duo · Ready",
      "Heart rate · HRM-Pro Plus:123456 · Ready"
    ]);
    expect(nav?.textContent).not.toContain("Trainer · Kickr");
    // The strap row is the real device, not the catalogue's `Heart rate ·
    // HRM` sample.
    expect(
      [...(nav?.querySelectorAll(".sb-nav-rail__device-label") ?? [])].at(-1)?.textContent
    ).toBe("Heart rate · HRM-Pro Plus:123456 · Ready");
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe("Workouts");
    expect(laptop?.querySelector(".sb-screen-header__subtitle")?.textContent).toBe(
      "5 sessions · 30 to 120 min"
    );

    // The library block is the choose screen's wide composition, not the phone Home.
    expect(shell.querySelector("sb-screen-home")).toBeNull();
    expect(shell.querySelector("sb-screen-header-phone")).toBeNull();
    const screen = shell.querySelector("sb-screen-choose-workout") as ScreenChooseWorkout | null;
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("home");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(wideRows(shell)).toHaveLength(5);
    expect(wideRows(shell).map((row) => row.querySelector(".sb-screen-choose-workout__wide-row-title")?.textContent)).toEqual([
      "My Over-Under",
      "VO₂max 30/15",
      "Sweet Spot 3 × 10",
      "Sweet Spot 3 × 20",
      "The Long Ride"
    ]);
    // Every L01 row is generated from the library DTO, with its thumbnail profile.
    const sweetSpot = shell.querySelector(
      ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10']"
    );
    expect(sweetSpot?.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe("thumbnail");

    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");
  });

  it("reads the athlete name at boot and shows it in the rail foot only while set", async () => {
    setViewportWidth(1440);
    const inner = createFixtureTransport("default");
    setTransport(async (command, args) => {
      if (command === "athlete_settings") {
        const settings = (await inner(command, args)) as Record<string, unknown>;
        return { ...settings, athleteName: "Ada Lovelace" };
      }
      return inner(command, args);
    });
    const shell = createShell();
    await flush();

    const nav = shell.querySelector("sb-nav-rail") as NavRail | null;
    expect(nav).not.toBeNull();
    expect(nav?.querySelector(".sb-nav-rail__athlete")?.textContent).toBe("Ada Lovelace");

    // The Settings screen's save re-emit updates the rail at once.
    shell.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: "athleteNameChanged", athleteName: "Grace Hopper" },
        bubbles: true
      })
    );
    await flush();
    expect(nav?.querySelector(".sb-nav-rail__athlete")?.textContent).toBe("Grace Hopper");

    // The empty name removes the line and its divider.
    shell.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: "athleteNameChanged", athleteName: "" },
        bubbles: true
      })
    );
    await flush();
    expect(nav?.querySelector(".sb-nav-rail__athlete")).toBeNull();
    expect(nav?.querySelector(".sb-nav-rail__divider")).toBeNull();

    // A malformed detail (non-string name) is treated as no name.
    shell.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: "athleteNameChanged", athleteName: 42 },
        bubbles: true
      })
    );
    await flush();
    expect(nav?.querySelector(".sb-nav-rail__athlete")).toBeNull();
  });

  it("boots without a rail athlete line when athlete_settings cannot be read", async () => {
    setViewportWidth(1440);
    const inner = createFixtureTransport("default");
    setTransport((command, args) => {
      if (command === "athlete_settings") {
        return Promise.reject({ message: "no settings store", retryable: false });
      }
      return inner(command, args);
    });
    const shell = createShell();
    await flush();

    // The failed name read never fails the boot: the wide library renders and
    // the rail foot has no name line.
    expect(shell.error).toBeNull();
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
    expect(shell.querySelector(".sb-nav-rail__athlete")).toBeNull();
    expect(shell.querySelector(".sb-nav-rail__divider")).toBeNull();
  });

  it("leaves the rail foot without device rows when devices_state fails (no shell error)", async () => {
    setViewportWidth(1440);
    const inner = createFixtureTransport("default");
    setTransport((command, args) => {
      if (command === "devices_state") {
        return Promise.reject({ message: "bridge down", retryable: false });
      }
      return inner(command, args);
    });
    const shell = createShell();
    await flush();

    // ISSUE-234: a failed device read is never the shell error state and
    // never the master's samples — the whole strip stays hidden.
    expect(shell.error).toBeNull();
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
    const nav = shell.querySelector("sb-nav-rail") as NavRail;
    expect(nav.querySelectorAll(".sb-nav-rail__device")).toHaveLength(0);
    expect(nav.querySelector<HTMLElement>(".sb-nav-rail__caption")?.hidden).toBe(true);
    expect(nav.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(true);
    expect(nav.textContent).not.toContain("Kickr");
    expect(nav.textContent).not.toContain("Assioma");
  });

  it("shows only live links in the rail foot and hides a lost device", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "devices-fault" });
    await flush();

    expect(shell.error).toBeNull();
    const nav = shell.querySelector("sb-nav-rail") as NavRail;
    expect(
      [...nav.querySelectorAll(".sb-nav-rail__device-label")].map((row) => row.textContent)
    ).toEqual([
      "Trainer · Wahoo Kickr · Ready",
      "Power · Assioma Duo · Ready",
      "Speed and cadence · Wahoo cadence · Degraded"
    ]);
    expect(
      [...nav.querySelectorAll(".sb-nav-rail__device")].map((row) => row.getAttribute("data-tone"))
    ).toEqual(["success", "success", "warning"]);
    // The lost heart-rate strap is not a live link: it stays on L08 Devices.
    expect(nav.textContent).not.toContain("HRM-Pro Plus");
  });

  it("re-reads devices_state once when a device command emits devicesChanged", async () => {
    setViewportWidth(1440);
    const inner = createFixtureTransport("devices-fault");
    let devicesCalls = 0;
    let answered = false;
    setTransport((command, args) => {
      if (command === "devices_state") {
        devicesCalls += 1;
        return Promise.resolve(
          structuredClone(answered ? devicesStateFixture : devicesFaultFixture)
        );
      }
      return inner(command, args);
    });
    const shell = createShell();
    await flush();

    const nav = shell.querySelector("sb-nav-rail") as NavRail;
    expect(nav.querySelectorAll(".sb-nav-rail__device")).toHaveLength(3);
    expect(devicesCalls).toBe(1);

    // The re-read only happens on the action: one call, no extra read yet.
    await flush();
    expect(devicesCalls).toBe(1);
    answered = true;
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "devicesChanged" }, bubbles: true })
    );
    await flush();
    expect(devicesCalls).toBe(2);
    expect(
      [...nav.querySelectorAll(".sb-nav-rail__device-label")].map((row) => row.textContent)
    ).toEqual([
      "Trainer · Wahoo Kickr · Ready",
      "Power · Assioma Duo · Ready",
      "Heart rate · HRM-Pro Plus:123456 · Ready"
    ]);
  });

  it("drops a late devices_state answer once the shell moved on to another route", async () => {
    setViewportWidth(1440);
    const inner = createFixtureTransport("default");
    const held: Array<(value: unknown) => void> = [];
    setTransport((command, args) => {
      if (command === "devices_state") {
        return new Promise((resolve) => {
          held.push(resolve);
        });
      }
      return inner(command, args);
    });
    const shell = createShell();
    await flush();
    expect(held).toHaveLength(1);

    // A second wide route re-reads: the first read is stale from then on.
    shell.navigate("history");
    await flush();
    expect(held).toHaveLength(2);
    const nav = shell.querySelector("sb-nav-rail") as NavRail;
    held[0]?.(structuredClone(devicesFaultFixture));
    await flush();
    expect(nav.querySelectorAll(".sb-nav-rail__device")).toHaveLength(0);

    held[1]?.(structuredClone(devicesStateFixture));
    await flush();
    expect(
      [...nav.querySelectorAll(".sb-nav-rail__device-label")].map((row) => row.textContent)
    ).toEqual([
      "Trainer · Wahoo Kickr · Ready",
      "Power · Assioma Duo · Ready",
      "Heart rate · HRM-Pro Plus:123456 · Ready"
    ]);
  });

  it("polls devices_state every RAIL_POLL_MS and refreshes the rail foot without a route change (issue 334)", async () => {
    vi.useFakeTimers();
    setViewportWidth(1440);
    const inner = createFixtureTransport("default");
    let phase: "connecting" | "ready" | "lost" = "connecting";
    let devicesCalls = 0;
    setTransport((command, args) => {
      if (command === "devices_state") {
        devicesCalls += 1;
        const dto = structuredClone(devicesStateFixture);
        if (phase === "connecting") {
          for (const row of dto.devices) {
            row.line.state = "connecting";
            row.line.ready = false;
          }
        } else if (phase === "lost") {
          const trainer = dto.devices[0]!;
          trainer.line.state = "lost";
          trainer.line.ready = false;
          dto.devices = [trainer];
        }
        return Promise.resolve(dto);
      }
      return inner(command, args);
    });
    const shell = createShell();
    await flush();

    const nav = shell.querySelector("sb-nav-rail") as NavRail;
    expect(devicesCalls).toBe(1);
    // The boot snapshot lists the remembered devices as `connecting`: the
    // rail foot keeps its strip; every row shows the state word beside the
    // shared busy ring (device report F2, 2026-12-28).
    const connectingRows = [...nav.querySelectorAll(".sb-nav-rail__device")];
    expect(connectingRows).toHaveLength(3);
    expect(
      connectingRows.map((row) => row.querySelector(".sb-nav-rail__device-label")?.textContent)
    ).toEqual([
      "Trainer · Wahoo Kickr · Connecting",
      "Power · Assioma Duo · Connecting",
      "Heart rate · HRM-Pro Plus:123456 · Connecting"
    ]);
    expect(
      connectingRows.every((row) => row.querySelector(".sb-spinner") !== null)
    ).toBe(true);
    expect(nav.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(false);

    // The background reconnect lands; one poll period later the foot shows
    // the ready rows — no route change, no devicesChanged action, no ring.
    phase = "ready";
    await vi.advanceTimersByTimeAsync(RAIL_POLL_MS - 1);
    await flush();
    expect(devicesCalls).toBe(1);
    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(devicesCalls).toBe(2);
    expect(
      [...nav.querySelectorAll(".sb-nav-rail__device-label")].map((row) => row.textContent)
    ).toEqual([
      "Trainer · Wahoo Kickr · Ready",
      "Power · Assioma Duo · Ready",
      "Heart rate · HRM-Pro Plus:123456 · Ready"
    ]);
    expect(nav.querySelectorAll(".sb-spinner")).toHaveLength(0);

    // The trainer link drops: the lost row disappears within one poll period.
    phase = "lost";
    await vi.advanceTimersByTimeAsync(RAIL_POLL_MS);
    await flush();
    expect(devicesCalls).toBe(3);
    expect(nav.querySelectorAll(".sb-nav-rail__device")).toHaveLength(0);
  });

  it("stops the rail poll on compact layout and on disconnect, and pauses while hidden (issue 334)", async () => {
    vi.useFakeTimers();
    let hidden = false;
    const originalHidden = Object.getOwnPropertyDescriptor(document, "hidden");
    Object.defineProperty(document, "hidden", {
      configurable: true,
      get: () => hidden
    });
    try {
      setViewportWidth(1440);
      const inner = createFixtureTransport("default");
      let devicesCalls = 0;
      setTransport((command, args) => {
        if (command === "devices_state") {
          devicesCalls += 1;
          return Promise.resolve(structuredClone(devicesStateFixture));
        }
        return inner(command, args);
      });
      const shell = createShell();
      await flush();
      expect(devicesCalls).toBe(1);

      // Hidden window: no poll read; a visibility event while hidden is a no-op.
      hidden = true;
      document.dispatchEvent(new Event("visibilitychange"));
      await vi.advanceTimersByTimeAsync(RAIL_POLL_MS * 2);
      await flush();
      expect(devicesCalls).toBe(1);

      // Becoming visible refreshes at once; the tick cadence continues.
      hidden = false;
      document.dispatchEvent(new Event("visibilitychange"));
      await flush();
      expect(devicesCalls).toBe(2);
      await vi.advanceTimersByTimeAsync(RAIL_POLL_MS);
      await flush();
      expect(devicesCalls).toBe(3);

      // Compact layout: the rail foot is gone, the timer stops.
      resize(1024);
      await flush();
      await vi.advanceTimersByTimeAsync(RAIL_POLL_MS * 3);
      await flush();
      expect(devicesCalls).toBe(3);

      // Back to wide: the timer resumes; disconnect stops it for good.
      resize(1440);
      await flush();
      expect(devicesCalls).toBe(4);
      shell.remove();
      await flush();
      await vi.advanceTimersByTimeAsync(RAIL_POLL_MS * 3);
      await flush();
      expect(devicesCalls).toBe(4);
    } finally {
      if (originalHidden !== undefined) Object.defineProperty(document, "hidden", originalHidden);
      else delete (document as unknown as { hidden?: boolean }).hidden;
    }
  });

  it("keeps one rail devices_state read in flight across poll ticks (issue 334)", async () => {
    vi.useFakeTimers();
    setViewportWidth(1440);
    const inner = createFixtureTransport("default");
    let devicesCalls = 0;
    const held: Array<(value: unknown) => void> = [];
    setTransport((command, args) => {
      if (command === "devices_state") {
        devicesCalls += 1;
        if (devicesCalls === 1) return Promise.resolve(structuredClone(devicesStateFixture));
        return new Promise((resolve) => {
          held.push(resolve);
        });
      }
      return inner(command, args);
    });
    const shell = createShell();
    await flush();
    expect(shell.error).toBeNull();
    expect(devicesCalls).toBe(1);

    await vi.advanceTimersByTimeAsync(RAIL_POLL_MS);
    await flush();
    expect(devicesCalls).toBe(2);
    expect(held).toHaveLength(1);

    // The held read blocks further poll reads while it is in flight.
    await vi.advanceTimersByTimeAsync(RAIL_POLL_MS * 3);
    await flush();
    expect(devicesCalls).toBe(2);

    held[0]?.(structuredClone(devicesStateFixture));
    await flush();
    await vi.advanceTimersByTimeAsync(RAIL_POLL_MS);
    await flush();
    expect(devicesCalls).toBe(3);
  });

  it("serves the choose route through the same wide library block", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "choose" });
    await flush();

    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-laptop-shell sb-nav-rail")).not.toBeNull();
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe("Workouts");
    const screen = shell.querySelector("sb-screen-choose-workout");
    expect(screen?.getAttribute("data-route")).toBe("choose");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(wideRows(shell)).toHaveLength(5);
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");
  });

  it("collapses the rail to its icon class between 1200 and 1440 px, by class only", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default" });
    await flush();
    const nav = shell.querySelector("sb-nav-rail") as NavRail;
    expect(nav.classList.contains("sb-nav-rail-collapsed")).toBe(false);

    resize(1200);
    await flush();
    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(nav.classList.contains("sb-nav-rail-collapsed")).toBe(true);
    expect(nav.querySelector<HTMLElement>(".sb-nav-rail__label")?.hidden).toBe(true);
    expect(wideRows(shell)).toHaveLength(5);
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");

    resize(1440);
    await flush();
    expect(nav.classList.contains("sb-nav-rail-collapsed")).toBe(false);
    expect(nav.querySelector<HTMLElement>(".sb-nav-rail__label")?.hidden).toBe(false);
  });

  it("keeps the compact/medium composition untouched below 1200 px", async () => {
    setViewportWidth(1024);
    const shell = createShell({ fixture: "default" });
    await flush();

    expect(shell.getAttribute("data-layout")).toBeNull();
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
    expect(shell.querySelector("sb-screen-home sb-screen-header-phone h1")?.textContent).toBe("Home");
    expect(document.documentElement.getAttribute("data-density")).toBe("workout");
  });

  it("drops the wide chrome and analysis density when a non-wide route takes over", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "choose" });
    await flush();
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");

    // Row tap opens the detail panel beside the list; Choose routes to preRide.
    click(wideRows(shell)[2] ?? null);
    await flush();
    expect(shell.querySelector(".sb-screen-choose-workout__wide-layout")?.getAttribute("data-detail")).toBe(
      "true"
    );

    click(shell.querySelector(".sb-laptop-shell__footer > sb-button-primary"));
    await flush();

    // preRide is the wide L02 route too (UI-19): the shell keeps the chrome.
    expect(shell.route).toBe("preRide");
    expect(shell.querySelector("sb-screen-pre-ride-check")).not.toBeNull();
    expect(shell.querySelector("sb-laptop-shell")).not.toBeNull();
    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");

    // GO (tap 3) leaves for the ride: L03 is the full-bleed wide route (UI-20)
    // — the ride owns the canvas, so the LaptopShell and its rail step aside
    // for the RideTopbar inside the screen.
    click(shell.querySelector(".sb-laptop-shell__footer > sb-button-primary"));
    await flush();
    await flush();

    expect(shell.route).toBe("workout");
    const ride = shell.querySelector("sb-screen-workout");
    expect(ride).not.toBeNull();
    expect(ride?.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();
    expect(shell.querySelector("sb-nav-rail")).toBeNull();
    expect(shell.querySelector("sb-ride-topbar")).not.toBeNull();
    expect(shell.querySelector("sb-ride-topbar h1")?.textContent).toBe("Sweet Spot 3 × 10");
    expect(shell.querySelector("sb-chart-panel")).not.toBeNull();
    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");

    // Leaving the ride route brings the LaptopShell back for the library route.
    shell.navigate("choose");
    await flush();
    expect(shell.querySelector("sb-laptop-shell")).not.toBeNull();
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
  });

  it("shows the L03 ride full-bleed at 1440 px and returns the compact 04 below 1200 px", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "workout" });
    await flush();
    await flush();

    // Full bleed: no LaptopShell, the ride's own topbar.
    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();
    expect(shell.querySelector(".sb-app-shell__footer")).toBeNull();
    const screen = shell.querySelector("sb-screen-workout");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(screen?.querySelector("sb-ride-topbar")).not.toBeNull();
    expect(screen?.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(screen?.querySelector("sb-gauge")).toBeNull();
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");

    // Below the breakpoint the same screen renders the compact 04 composition
    // and the shell drops back to compact.
    resize(1024);
    await flush();
    expect(shell.getAttribute("data-layout")).toBeNull();
    expect(document.documentElement.getAttribute("data-density")).toBe("workout");
    const compact = shell.querySelector("sb-screen-workout");
    expect(compact?.getAttribute("data-layout")).toBe("compact");
    expect(compact?.querySelector("sb-gauge")).not.toBeNull();
    expect(compact?.querySelector("sb-ride-topbar")).toBeNull();
    expect(shell.querySelector(".sb-app-shell__footer")).toBeNull();
  });

  it("renders the preRide route as the wide L02 check inside the LaptopShell (UI-19)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "preRide" });
    await flush();

    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");
    const laptop = shell.querySelector("sb-laptop-shell");
    expect(laptop).not.toBeNull();
    // The header lives in the shell: Ready to ride + the sensor/mode subtitle.
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe("Ready to ride");
    expect(laptop?.querySelector(".sb-screen-header__subtitle")?.textContent).toBe(
      "2 sensors ready · ERG"
    );
    // The back chevron is shown on L02 and follows the route table's back edge.
    const back = laptop?.querySelector<HTMLButtonElement>(".sb-screen-header__back");
    expect(back?.hidden).toBe(false);
    // The rail marks Ride as the active section.
    expect(
      laptop?.querySelector(".sb-nav-rail__button[data-item='ride']")?.getAttribute("aria-current")
    ).toBe("page");

    // The library block is replaced by the wide check; the phone header is gone.
    expect(shell.querySelector("sb-screen-home")).toBeNull();
    const screen = shell.querySelector("sb-screen-pre-ride-check");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("preRide");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(screen?.querySelector("sb-screen-header-phone")).toBeNull();
    // The wide check mounts the shared four-button FTP stepper (no contract
    // Stepper) and has no SCALE control (every new ride starts at 100 %,
    // 2026-12-20).
    expect(screen?.querySelectorAll("sb-stepper")).toHaveLength(0);
    expect(screen?.querySelectorAll("sb-ftp-stepper")).toHaveLength(1);
    expect(screen?.querySelectorAll(".sb-ftp-stepper__step")).toHaveLength(4);
    expect(screen?.textContent ?? "").not.toContain("SCALE");

    // Back returns to the library (preRide -> choose).
    click(back ?? null);
    await flush();
    expect(shell.route).toBe("choose");
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
  });

  it("routes every rail item with a v0.2 surface to its route (UI-24)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default" });
    await flush();

    click(shell.querySelector("sb-nav-rail .sb-nav-rail__button[data-item='workouts']"));
    await flush();
    expect(shell.route).toBe("choose");
    expect(shell.querySelector("sb-screen-choose-workout")?.getAttribute("data-route")).toBe("choose");

    // History opens the wide L12 route inside the LaptopShell with History
    // active in the rail.
    click(shell.querySelector("sb-nav-rail .sb-nav-rail__button[data-item='history']"));
    await flush();
    expect(shell.route).toBe("history");
    expect(shell.querySelector("sb-laptop-shell sb-screen-history")).not.toBeNull();
    expect(
      shell.querySelector(".sb-nav-rail__button[data-item='history']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe("History");
    // L12 History (UI-26): the wide table renders from the history read and
    // the screen reports its count subtitle through ScreenContext.setHeader.
    expect(shell.querySelector(".sb-screen-history__wide-table")).not.toBeNull();
    expect(shell.querySelectorAll(".sb-screen-history__wide-row")).toHaveLength(2);
    expect(
      shell.querySelector("sb-laptop-shell .sb-screen-header__subtitle")?.textContent
    ).toBe("2 rides · local only");

    // Settings opens the wide L07 placeholder with Settings active.
    click(shell.querySelector("sb-nav-rail .sb-nav-rail__button[data-item='settings']"));
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-laptop-shell sb-screen-settings")).not.toBeNull();
    expect(
      shell.querySelector(".sb-nav-rail__button[data-item='settings']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe("Settings");

    // The Ride item never starts a ride (v0.1.6): with no ride active it opens
    // the ride-start screen inside the LaptopShell with Ride active in the
    // rail; Choose workout leads on to the library.
    click(shell.querySelector("sb-nav-rail .sb-nav-rail__button[data-item='ride']"));
    await flush();
    await flush();
    expect(shell.route).toBe("rideStart");
    expect(shell.querySelector("sb-laptop-shell sb-screen-ride-start")).not.toBeNull();
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe("Ride");
    expect(
      shell.querySelector(".sb-nav-rail__button[data-item='ride']")?.getAttribute("aria-current")
    ).toBe("page");
    // ISSUE-267: Ride start keeps the page gutter — the shell content slot
    // stays its one inset owner and there is no bleed flag on the shell.
    const content = shell.querySelector("sb-laptop-shell .sb-laptop-shell__content");
    expect(content?.getAttribute("data-bleed")).toBeNull();
    expect(shell.querySelector("sb-laptop-shell")?.hasAttribute("bleed")).toBe(false);
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    expect(shell.querySelector("sb-screen-ride-start sb-tab-bar")).toBeNull();
    expect(shell.querySelector("sb-screen-ride-start sb-screen-header-phone")).toBeNull();
    // Wide L01 Workouts keeps its LaptopShell footer primary — no phone tab bar.
    expect(shell.querySelector("sb-screen-choose-workout sb-tab-bar")).toBeNull();

    click(shell.querySelector("sb-screen-ride-start [data-option='chooseWorkout'] sb-button-primary"));
    await flush();
    expect(shell.route).toBe("choose");
    expect(shell.querySelector("sb-laptop-shell sb-screen-choose-workout")).not.toBeNull();
    // The next wide screen keeps the same content slot and gutter.
    expect(
      shell.querySelector("sb-laptop-shell .sb-laptop-shell__content")?.getAttribute("data-bleed")
    ).toBeNull();
  });

  it("shows the free-ride step inside the LaptopShell with a back chevron and launches the ride after 5 s", async () => {
    vi.useFakeTimers();
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "rideStart" });
    await flush();
    expect(shell.querySelector("sb-laptop-shell sb-screen-ride-start")).not.toBeNull();

    click(shell.querySelector("sb-screen-ride-start [data-option='freeRide'] sb-button-secondary"));
    await flush();
    await flush();
    expect(shell.route).toBe("freeRideStart");
    const step = shell.querySelector("sb-laptop-shell sb-screen-free-ride-start");
    expect(step).not.toBeNull();
    expect(step?.getAttribute("data-layout")).toBe("wide");
    // ISSUE-267: the free-ride start step keeps the page gutter as well —
    // the shell content slot owns the 24 px inset, no bleed on this route.
    expect(
      shell.querySelector("sb-laptop-shell .sb-laptop-shell__content")?.getAttribute("data-bleed")
    ).toBeNull();
    expect(shell.querySelector("sb-laptop-shell")?.hasAttribute("bleed")).toBe(false);
    // The wide header is the LaptopShell's ScreenHeader (`Free ride`) with the
    // back chevron, the Ride rail item stays active, and the phone header is
    // not attached.
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe("Free ride");
    expect(
      shell.querySelector("sb-laptop-shell sb-screen-header .sb-screen-header__back")
    ).not.toBeNull();
    expect(
      shell.querySelector(".sb-nav-rail__button[data-item='ride']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(shell.querySelector("sb-screen-free-ride-start sb-screen-header-phone")).toBeNull();
    // Still no ride: the step waits for Start.
    expect(shell.querySelector("sb-screen-workout")).toBeNull();

    click(shell.querySelector("sb-screen-free-ride-start sb-button-primary"));
    await flush();
    await vi.advanceTimersByTimeAsync(5000);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("workout");
    // L03 Ride is full bleed (UI-20): no LaptopShell around it.
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();

    // Leaving the step with the wide back chevron cancels a running countdown.
    shell.remove();
    await flush();
    const again = createShell({ fixture: "default", route: "rideStart" });
    await flush();
    click(again.querySelector("sb-screen-ride-start [data-option='freeRide'] sb-button-secondary"));
    await flush();
    click(again.querySelector("sb-screen-free-ride-start sb-button-primary"));
    await flush();
    await vi.advanceTimersByTimeAsync(1000);
    await flush();
    const back = again.querySelector("sb-laptop-shell sb-screen-header .sb-screen-header__back");
    expect(back).not.toBeNull();
    back?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();
    expect(again.route).toBe("rideStart");
    await vi.advanceTimersByTimeAsync(10_000);
    await flush();
    expect(again.route).toBe("rideStart");
    expect(again.querySelector("sb-screen-workout")).toBeNull();
  });

  it("hands the nav action of the phone bar items to the same routes and keeps the active slot", async () => {
    setViewportWidth(1024);
    const shell = createShell({ fixture: "default" });
    await flush();

    const bar = shell.querySelector("sb-screen-home sb-tab-bar");
    expect(bar?.getAttribute("active")).toBe("home");
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();

    click(shell.querySelector("sb-screen-home sb-tab-bar .sb-tab-bar__slot[data-item='history']"));
    await flush();
    expect(shell.route).toBe("history");
    expect(shell.querySelector("sb-screen-history sb-tab-bar")?.getAttribute("active")).toBe("history");
    expect(shell.querySelector("sb-screen-header-phone h1")?.textContent).toBe("History");
    // The compact/medium composition stays phone-width; no rail appears.
    expect(shell.querySelector("sb-nav-rail")).toBeNull();
  });

  it("renders the settings route wide with Settings active", async () => {
    setViewportWidth(1440);
    const settingsShell = createShell({ fixture: "default", route: "settings" });
    await flush();
    expect(settingsShell.getAttribute("data-layout")).toBe("wide");
    expect(settingsShell.querySelector("sb-laptop-shell sb-screen-settings")).not.toBeNull();
    expect(settingsShell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
      "Settings"
    );
    expect(
      settingsShell.querySelector(".sb-nav-rail__button[data-item='settings']")?.getAttribute("aria-current")
    ).toBe("page");
    // L07 has no wide back chevron (the compact 09 header carries the back).
    expect(settingsShell.querySelector<HTMLButtonElement>(".sb-screen-header__back")?.hidden).toBe(
      true
    );
  });

  it("opens the sync surface wide from the Settings Sync card with the Settings rail item active (issue 344)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "home" });
    await flush();
    await flush();
    const rail = shell.querySelector("sb-laptop-shell sb-nav-rail");
    expect(rail).not.toBeNull();

    // Rail `settings` → wide L07 Settings; the Sync card is the entry.
    click(rail?.querySelector(".sb-nav-rail__button[data-item='settings']") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    const cardAction = shell.querySelector(
      "sb-laptop-shell sb-screen-settings .sb-screen-settings__sync-row"
    );
    expect(cardAction).not.toBeNull();
    click(cardAction ?? null);
    await flush();
    await flush();

    expect(shell.route).toBe("sync");
    const laptop = shell.querySelector("sb-laptop-shell");
    expect(laptop?.querySelector("sb-screen-sync")).not.toBeNull();
    // Issue 657: the Settings row opens the shared page scoped to its
    // connection — the wide header names it rather than `Sync`.
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe(
      destinationLabel("intervals")
    );
    // The rail keeps the Settings item lit while the sync surface is open.
    expect(
      laptop?.querySelector(".sb-nav-rail__button[data-item='settings']")?.getAttribute("aria-current")
    ).toBe("page");
    // The wide header carries the back chevron; it returns to Settings.
    const back = laptop?.querySelector<HTMLButtonElement>(".sb-screen-header__back");
    expect(back?.hidden).toBe(false);
    click(back ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(
      shell
        .querySelector("sb-laptop-shell sb-nav-rail .sb-nav-rail__button[data-item='settings']")
        ?.getAttribute("aria-current")
    ).toBe("page");
  });

  it("renders the sync route wide inside the LaptopShell with Settings active and a back chevron (UI-36)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "sync" });
    await flush();
    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-laptop-shell sb-screen-sync")).not.toBeNull();
    const laptop = shell.querySelector("sb-laptop-shell");
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe("Sync");
    // Operator finding V17-1: the wide primary `Sync now` is the shell footer
    // bar, never a header action.
    const wideFooter = laptop?.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    expect(wideFooter?.hidden).toBe(false);
    expect(wideFooter?.querySelector(".sb-button-primary__label")?.textContent).toBe("Sync now");
    const headerAction = laptop?.querySelector<HTMLElement>(".sb-screen-header__action");
    expect(headerAction?.hidden).toBe(true);
    // The footer primary's sb-action reaches the screen and runs sync_now.
    click(wideFooter?.querySelector("sb-button-primary") ?? null);
    await flush();
    await flush();
    // The footer bar stays with the same primary and the run reports no error.
    expect(wideFooter?.querySelector(".sb-button-primary__label")?.textContent).toBe("Sync now");
    expect(laptop?.querySelector("sb-screen-sync .sb-screen-sync__action-error")?.textContent).toBe("");
    // The rail keeps the Settings item lit while the sync surface is open.
    expect(
      laptop?.querySelector(".sb-nav-rail__button[data-item='settings']")?.getAttribute("aria-current")
    ).toBe("page");
    // The wide header carries the back chevron (a flow step, WIDE_BACK_ROUTES).
    const back = laptop?.querySelector<HTMLButtonElement>(".sb-screen-header__back");
    expect(back).not.toBeNull();
    expect(back?.hidden).toBe(false);
    // The phone header is not attached in the wide composition.
    expect(shell.querySelector("sb-screen-sync sb-screen-header-phone")).toBeNull();

    // A direct wide boot has no origin: the back chevron falls back to home —
    // the laptop's home is L01 Workouts (SCREENS.choose in the LaptopShell).
    click(back ?? null);
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-laptop-shell sb-screen-choose-workout")).not.toBeNull();

    // Below 1200 px the route returns to the compact composition.
    setViewportWidth(1024);
    const compact = createShell({ fixture: "default", route: "sync" });
    await flush();
    expect(compact.querySelector("sb-laptop-shell")).toBeNull();
    const screen = compact.querySelector("sb-screen-sync");
    expect(screen?.getAttribute("data-layout")).toBe("compact");
    expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Sync");
  });

  it("renders the diagnostics screen wide inside the LaptopShell from the Settings card and returns on back (UI-45)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();
    await flush();
    const cardAction = shell.querySelector(
      "sb-laptop-shell sb-screen-settings .sb-screen-settings__diagnostics"
    );
    expect(cardAction).not.toBeNull();
    click(cardAction);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("diagnostics");
    expect(shell.getAttribute("data-layout")).toBe("wide");
    const screen = shell.querySelector("sb-laptop-shell sb-screen-diagnostics");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
      "Diagnostics"
    );
    expect(
      shell
        .querySelector("sb-laptop-shell .sb-nav-rail__button[data-item='settings']")
        ?.getAttribute("aria-current")
    ).toBe("page");
    expect(screen?.querySelectorAll(".sb-screen-diagnostics__cap")).toHaveLength(5);
    expect(screen?.querySelectorAll(".sb-screen-diagnostics__preview-line")).toHaveLength(6);

    // The back chevron returns to Settings, the origin.
    click(shell.querySelector<HTMLButtonElement>("sb-laptop-shell .sb-screen-header__back") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("settings");

    // A direct wide boot has no origin: back falls back to home (L01 Workouts).
    const direct = createShell({ fixture: "default", route: "diagnostics" });
    await flush();
    await flush();
    expect(direct.querySelector("sb-laptop-shell sb-screen-diagnostics")).not.toBeNull();
    click(direct.querySelector<HTMLButtonElement>("sb-laptop-shell .sb-screen-header__back") ?? null);
    await flush();
    await flush();
    expect(direct.route).toBe("home");
    direct.remove();
    shell.remove();
    await flush();
  });

  it("keeps Settings as the diagnostics origin across the wide Error reports detour (issue 757)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();
    await flush();

    click(shell.querySelector("sb-laptop-shell sb-screen-settings .sb-screen-settings__diagnostics"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("diagnostics");

    click(shell.querySelector("sb-laptop-shell sb-screen-diagnostics .sb-screen-diagnostics__error-row"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("errorReports");
    expect(shell.querySelector("sb-laptop-shell sb-screen-error-reports")).not.toBeNull();

    click(shell.querySelector<HTMLButtonElement>("sb-laptop-shell .sb-screen-header__back") ?? null);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("diagnostics");

    // The Error reports detour did not overwrite the diagnostics origin.
    click(shell.querySelector<HTMLButtonElement>("sb-laptop-shell .sb-screen-header__back") ?? null);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    shell.remove();
    await flush();
  });

  it("renders the setup screen wide inside the LaptopShell from the Settings card and completes with the footer Continue (UI-47)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "setup-rows", route: "settings" });
    await flush();
    await flush();
    await flush();
    const cardAction = shell.querySelector(
      "sb-laptop-shell sb-screen-settings .sb-screen-settings__setup"
    );
    expect(cardAction).not.toBeNull();
    click(cardAction);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("setup");
    expect(shell.getAttribute("data-layout")).toBe("wide");
    const screen = shell.querySelector("sb-laptop-shell sb-screen-setup");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
      "Set up StatsBiker"
    );
    expect(
      shell
        .querySelector("sb-laptop-shell .sb-nav-rail__button[data-item='settings']")
        ?.getAttribute("aria-current")
    ).toBe("page");
    // The three rows of the harness with the denied explanation and its Retry;
    // the laptop draws no PERMISSIONS header (L06).
    expect(screen?.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(3);
    expect(
      (screen?.querySelector(".sb-screen-setup__permission-label") as HTMLElement | null)?.hidden ??
        true
    ).toBe(true);
    const denied = screen?.querySelector(
      ".sb-screen-setup__permission[data-row='location'][data-state='denied']"
    );
    expect(denied?.querySelector(".sb-list-tile__meta")?.textContent).toBe(
      "Off — nearby devices cannot be found"
    );
    expect(denied?.querySelector(".sb-screen-setup__permission-retry")).not.toBeNull();
    expect(screen?.querySelector(".sb-screen-setup__ftp sb-stepper")).not.toBeNull();
    expect(screen?.querySelector(".sb-screen-setup__max-hr sb-stepper")).not.toBeNull();
    // The one primary lives in the LaptopShell footer (ISSUE-249).
    const footer = shell.querySelector<HTMLElement>(
      "sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary"
    );
    expect(footer?.querySelector(".sb-button-primary__label")?.textContent).toBe("Continue");

    // Continue calls complete_setup and leaves through the origin — Settings.
    click(footer);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();
    expect(
      (shell.querySelector("sb-laptop-shell .sb-laptop-shell__footer") as HTMLElement | null)?.hidden
    ).toBe(true);

    // A direct wide boot has no origin: back falls back to home (L01 Workouts).
    const direct = createShell({ fixture: "setup-rows", route: "setup" });
    await flush();
    await flush();
    await flush();
    expect(direct.querySelector("sb-laptop-shell sb-screen-setup")).not.toBeNull();
    click(direct.querySelector<HTMLButtonElement>("sb-laptop-shell .sb-screen-header__back") ?? null);
    await flush();
    await flush();
    expect(direct.route).toBe("home");
    direct.remove();
    shell.remove();
    await flush();
  });

  it("renders the audit log wide inside the LaptopShell from the Sync link and returns on back (UI-39)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "sync" });
    await flush();
    await flush();
    const link = shell.querySelector<HTMLButtonElement>("sb-screen-sync .sb-screen-sync__audit-link");
    expect(link).not.toBeNull();
    expect(link?.hidden).toBe(false);
    click(link ?? null);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("audit");
    expect(shell.getAttribute("data-layout")).toBe("wide");
    const screen = shell.querySelector("sb-laptop-shell sb-screen-audit-log");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe("Sync");
    expect(
      shell
        .querySelector("sb-laptop-shell .sb-nav-rail__button[data-item='settings']")
        ?.getAttribute("aria-current")
    ).toBe("page");
    // The wide table renders the default fixture's two audit rows.
    expect(shell.querySelectorAll("sb-screen-audit-log tbody tr")).toHaveLength(2);
    // The back chevron returns to the Sync surface it was entered from.
    click(shell.querySelector<HTMLButtonElement>("sb-laptop-shell .sb-screen-header__back") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("sync");
    // A direct wide boot of `audit` has no origin: back falls back to home —
    // the laptop's home is L01 Workouts (SCREENS.choose in the LaptopShell).
    const direct = createShell({ fixture: "default", route: "audit" });
    await flush();
    await flush();
    expect(direct.querySelector("sb-laptop-shell sb-screen-audit-log")).not.toBeNull();
    click(direct.querySelector<HTMLButtonElement>("sb-laptop-shell .sb-screen-header__back") ?? null);
    await flush();
    await flush();
    expect(direct.route).toBe("home");
  });

  it("opens the summary as Ride details from a History row with its ride id and names both sources (UI-27, UI-28)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "history" });
    await flush();
    await flush();

    const row = shell.querySelector<HTMLElement>(".sb-screen-history__wide-row[data-ride-id='ride-7f3a']");
    expect(row).not.toBeNull();
    click(row);
    await flush();
    await flush();
    await flush();

    // The one ride screen: the summary route in its historical mode.
    expect(shell.route).toBe("summary");
    expect(shell.getAttribute("data-layout")).toBe("wide");
    const screen = shell.querySelector("sb-laptop-shell sb-screen-summary");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-mode")).toBe("historical");
    expect(screen?.getAttribute("data-ride-id")).toBe("ride-7f3a");
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
      "Ride details"
    );
    expect(
      shell.querySelector("sb-laptop-shell .sb-screen-header__subtitle")?.textContent
    ).toBe("15 Dec 2026 · Sweet Spot 3 × 10");
    const sources = shell.querySelector<HTMLElement>(".sb-screen-summary__sources");
    expect(sources?.hidden).toBe(false);
    expect(sources?.textContent).toContain("ride-7f3a + ride-0b0e");
    expect(shell.querySelector("sb-laptop-shell sb-ride-graph")?.getAttribute("data-variant")).toBe(
      "detail"
    );
    // The summary blocks and the ride-details block live on the one screen.
    expect(shell.querySelector(".sb-screen-summary__hr-zones")).not.toBeNull();
    // Seven power rows plus the five heart-rate band rows of the wide HR table
    // (issue 548) — the same table anatomy, its own zone.h1..h5 ramp.
    expect(shell.querySelectorAll("sb-screen-summary .sb-screen-summary__wide-zone-row")).toHaveLength(12);
    expect(shell.querySelectorAll("sb-screen-summary .sb-screen-summary__wide-hr-zone-table tbody tr")).toHaveLength(5);
    expect(
      shell.querySelector(".sb-nav-rail__button[data-item='history']")?.getAttribute("aria-current")
    ).toBe("page");

    // The wide header carries the back chevron; it walks back to History.
    const back = shell.querySelector<HTMLButtonElement>(".sb-screen-header__back");
    expect(back?.hidden).toBe(false);
    click(back);
    await flush();
    await flush();
    expect(shell.route).toBe("history");
    expect(shell.querySelector("sb-laptop-shell sb-screen-history")).not.toBeNull();
    shell.remove();
    await flush();
  });

  it("keeps the live wide summary on its own title and shows no Details link (UI-27 merged away)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "summary" });
    await flush();
    await flush();

    // No Details link and no back chevron on the live post-ride summary.
    expect(shell.querySelector(".sb-screen-header__link")).toBeNull();
    expect(shell.querySelector<HTMLButtonElement>(".sb-screen-header__back")?.hidden).toBe(true);
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
      "Ride complete"
    );
    shell.remove();
    await flush();
  });

  it("renders the summary route as the wide L04 Summary inside the LaptopShell (UI-21)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "summary" });
    await flush();
    await flush();

    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");
    const laptop = shell.querySelector("sb-laptop-shell");
    expect(laptop).not.toBeNull();
    // The header lives in the shell: Ride complete + the Quit text action.
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe("Ride complete");
    // The ride-details merged in (v0.1.3): the header carries the ride meta.
    expect(
      laptop?.querySelector(".sb-screen-header__subtitle")?.textContent
    ).toBe("15 Dec 2026 · Sweet Spot 3 × 10");
    // The rail returns on L04 with History active (dsn-alignment.md).
    expect(
      laptop?.querySelector(".sb-nav-rail__button[data-item='history']")?.getAttribute("aria-current")
    ).toBe("page");

    // The phone 05 composition is replaced by the L04 block, never duplicated.
    expect(shell.querySelector("sb-screen-home")).toBeNull();
    const screen = shell.querySelector("sb-screen-summary");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("summary");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(screen?.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen?.querySelector(".sb-screen-summary__wide-grid")).not.toBeNull();

    // The graph is the wide RideGraph in its detail face (UI-27) in the
    // ChartPanel (Wide); the ride-details block sits under it.
    const panel = screen?.querySelector("sb-chart-panel");
    expect(panel?.getAttribute("data-bp")).toBe("wide");
    const graph = screen?.querySelector("sb-chart-panel sb-ride-graph");
    expect(graph?.getAttribute("data-variant")).toBe("detail");
    expect(graph?.querySelector(".sb-ride-graph__band")).toBeNull();
    expect(screen?.querySelector(".sb-screen-summary__details")).not.toBeNull();
    // The compact graph card is not attached.
    expect(screen?.querySelector(".sb-screen-summary__plot")).toBeNull();

    // Done routes home from the shared shell footer (issue 416); the screen itself
    // carries no action row any more.
    expect(screen?.querySelector(".sb-screen-summary__wide-actions")).toBeNull();
    expect(screen?.querySelector("sb-button-primary")).toBeNull();
    const done = shell.querySelector(
      "sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary"
    );
    expect(done?.textContent?.trim()).toBe("Done");
    click(done ?? null);
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
  });

  it("puts Delete… · Export · Done in the shared shell footer on the wide summary and Delete… · Export on the stored ride (issue 416)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "summary" });
    await flush();
    await flush();

    // Live, finalised: the shared footer carries the three actions in order.
    const footer = shell.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    expect(footer?.hidden).toBe(false);
    expect(shell.querySelector(".sb-screen-summary__wide-actions")).toBeNull();
    const leading = footer?.querySelector<HTMLElement>(".sb-laptop-shell__footer-leading");
    expect(leading?.hidden).toBe(false);
    const controls = [...(footer?.querySelectorAll("button, sb-button-secondary, sb-button-primary") ?? [])];
    expect(controls.map((el) => el.textContent?.trim())).toEqual(["Delete…", "Export", "Done"]);
    expect(footer?.querySelector(".sb-screen-summary__delete")?.textContent).toBe("Delete…");
    expect(footer?.querySelector(".sb-screen-summary__export")?.textContent?.trim()).toBe("Export");
    expect(footer?.querySelector(".sb-screen-summary__delete")?.className).toContain(
      "sb-wide-action-bar__footer-danger"
    );
    expect(footer?.querySelector("sb-button-secondary.sb-screen-summary__export")).not.toBeNull();
    // The order in the DOM is the left-to-right order of the bar.
    const [deleteEl, exportEl, doneEl] = controls;
    expect(deleteEl?.compareDocumentPosition(exportEl as Node)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(exportEl?.compareDocumentPosition(doneEl as Node)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);

    // Delete… is forwarded from the shell footer to the screen: dialog opens.
    click(deleteEl ?? null);
    await flush();
    expect(shell.querySelector("sb-dialog-danger")?.textContent).toContain(
      "Deletes this ride and its samples on this device."
    );
    click(shell.querySelector("sb-dialog-danger .sb-button-secondary"));
    await flush();
    expect(shell.querySelector("sb-dialog-danger")).toBeNull();

    // Export opens the shared export flow as the laptop dialog.
    click(exportEl ?? null);
    await flush();
    await flush();
    const flow = shell.querySelector("sb-export-flow");
    expect(flow?.getAttribute("data-layout")).toBe("dialog");
    click(flow?.querySelector(".sb-export-flow__cancel") ?? null);
    await flush();
    expect(shell.querySelector("sb-export-flow")).toBeNull();

    // The stored ride (Ride details): the same footer with Delete… · Export
    // and no primary — the header chevron is the way back.
    const stored = createShell({ fixture: "default", route: "history" });
    await flush();
    click(stored.querySelector(".sb-screen-history__wide-row[data-ride-id='ride-7f3a']"));
    await flush();
    await flush();
    const detailsFooter = stored.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    expect(detailsFooter?.hidden).toBe(false);
    expect(stored.querySelector(".sb-screen-summary__wide-actions")).toBeNull();
    const storedControls = [
      ...(detailsFooter?.querySelectorAll("button, sb-button-secondary, sb-button-primary") ?? [])
    ];
    expect(
      storedControls.filter((el) => !(el as HTMLElement).hidden).map((el) => el.textContent?.trim())
    ).toEqual(["Delete…", "Export"]);
    expect(detailsFooter?.querySelector<HTMLElement>("sb-button-primary")?.hidden).toBe(true);
    expect(
      stored.querySelector<HTMLElement>(".sb-laptop-shell .sb-screen-header__back")?.hidden
    ).toBe(false);
  });

  it("hands a wide header action (Quit) to the mounted summary screen, which routes home", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "summary" });
    await flush();
    await flush();

    const quit = shell.querySelector<HTMLButtonElement>(
      "sb-laptop-shell sb-screen-header .sb-screen-header__action"
    );
    expect(quit?.hidden).toBe(false);
    expect(quit?.textContent).toBe("Quit");
    expect(quit?.getAttribute("aria-label")).toBe("Quit");

    click(quit ?? null);
    await flush();
    await flush();

    // The screen answered the header action and routed home; the next route
    // carries no stale header action.
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
    expect(
      shell.querySelector<HTMLButtonElement>("sb-laptop-shell .sb-screen-header__action")?.hidden
    ).toBe(true);
  });

  it("shows the summary L04 at 1440 px and returns the compact 05 below 1200 px", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "summary" });
    await flush();
    await flush();
    expect(shell.querySelector("sb-screen-summary")?.getAttribute("data-layout")).toBe("wide");

    resize(1024);
    await flush();
    await flush();
    expect(shell.getAttribute("data-layout")).toBeNull();
    expect(document.documentElement.getAttribute("data-density")).toBe("workout");
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();
    const compact = shell.querySelector("sb-screen-summary");
    expect(compact?.getAttribute("data-layout")).toBe("compact");
    expect(compact?.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Ride complete");
    expect(compact?.querySelector(".sb-screen-summary__wide-grid")).toBeNull();
    expect(compact?.querySelector(".sb-screen-summary__plot")).not.toBeNull();
    expect(compact?.querySelector("sb-ride-graph")).toBeNull();
  });

  it("mounts the compact Pair surface for the devices route below 1200 px (ISSUE-234)", async () => {
    setViewportWidth(1024);
    const shell = createShell({ fixture: "default", route: "devices" });
    await flush();

    expect(shell.getAttribute("data-layout")).toBeNull();
    const pair = shell.querySelector("sb-screen-pair");
    expect(pair).not.toBeNull();
    expect(pair?.getAttribute("data-route")).toBe("devices");
    expect(pair?.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Add device");
    expect(shell.querySelector("sb-screen-devices")).toBeNull();

    // Resizing up swaps to the wide L08 Devices screen on the same route.
    resize(1440);
    await flush();
    await flush();
    expect(shell.querySelector("sb-laptop-shell sb-screen-devices")).not.toBeNull();
    expect(shell.querySelector("sb-laptop-shell sb-screen-pair")).toBeNull();

    // Resizing back below 1200 px lands on the compact Pair surface again —
    // never the blank UI-32 placeholder.
    resize(1024);
    await flush();
    await flush();
    expect(shell.querySelector("sb-screen-pair")?.getAttribute("data-route")).toBe("devices");
    expect(shell.querySelector("sb-screen-devices")).toBeNull();
  });

  it("opens the devices route from the rail as the wide L08 screen with Devices active (UI-32)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default" });
    await flush();
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();

    click(shell.querySelector(".sb-nav-rail__button[data-item='devices']"));
    await flush();

    expect(shell.route).toBe("devices");
    expect(shell.getAttribute("data-layout")).toBe("wide");
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");
    const laptop = shell.querySelector("sb-laptop-shell");
    expect(laptop).not.toBeNull();
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe("Devices");
    expect(
      laptop?.querySelector(".sb-nav-rail__button[data-item='devices']")?.getAttribute("aria-current")
    ).toBe("page");
    // The screen draws only its own body: the LaptopShell owns header and rail.
    const screen = shell.querySelector("sb-screen-devices");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("devices");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(screen?.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen?.querySelector(".sb-screen-devices__body")).not.toBeNull();
    // ISSUE-249: no ⋯ in the wide header, and the shell footer carries the
    // one primary action of L08 (`Add device`) instead of a body row.
    expect(laptop?.querySelector("sb-screen-header sb-menu-button")).toBeNull();
    const footer = shell.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    expect(footer?.hidden).toBe(false);
    expect(
      footer?.querySelector(".sb-button-primary__label")?.textContent
    ).toBe("Add device");
    expect(screen?.querySelector(".sb-screen-devices__toolbar")).toBeNull();
    expect(screen?.querySelector(".sb-screen-devices__add")).toBeNull();
  });

  it("wires the shell footer for Devices and Pair and hides it on routes without a primary (ISSUE-249)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "devices" });
    await flush();
    await flush();
    const laptop = shell.querySelector("sb-laptop-shell") as LaptopShell;
    const footer = laptop.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    const footerPrimary = laptop.querySelector<HTMLElement>(
      ".sb-laptop-shell__footer > sb-button-primary"
    );
    expect(footer?.hidden).toBe(false);
    expect(footerPrimary?.querySelector(".sb-button-primary__label")?.textContent).toBe(
      "Add device"
    );

    // The footer primary's sb-action is forwarded to the mounted screen and
    // opens the Pair route; pair writes its own primary into the same bar.
    click(footerPrimary ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("pair");
    expect(footer?.hidden).toBe(false);
    expect(footerPrimary?.querySelector(".sb-button-primary__label")?.textContent).toBe(
      "Scan again"
    );
    expect(
      shell.querySelector("sb-laptop-shell sb-screen-pair")?.querySelector(
        ".sb-screen-pair__wide-actions"
      )
    ).toBeNull();

    // Leaving for a route without a primary hides the footer again.
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "nav", item: "history" }, bubbles: true })
    );
    await flush();
    await flush();
    expect(shell.route).toBe("history");
    expect(footer?.hidden).toBe(true);
  });

  it("shows Stop scan in the shell footer on the scanning pair state and cancels the scan", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "pair-scanning", route: "pair" });
    await flush();
    await flush();
    const footer = shell.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    const footerPrimary = shell.querySelector<HTMLElement>(
      ".sb-laptop-shell__footer > sb-button-primary"
    );
    expect(footer?.hidden).toBe(false);
    expect(footerPrimary?.querySelector(".sb-button-primary__label")?.textContent).toBe(
      "Stop scan"
    );
    // ISSUE-255/268: the available Scan-sources row (BLE) carries the scanning
    // state and a spinner in the row; ANT+ is not available and never shows
    // one. The 4 px track is gone.
    const sources = [...shell.querySelectorAll<HTMLElement>(".sb-screen-pair__source")];
    expect(
      sources.map((row) => [row.getAttribute("data-capability"), row.getAttribute("data-state")])
    ).toEqual([
      ["ble", "scanning"],
      ["ant", "unavailable"]
    ]);
    expect(
      shell.querySelector('.sb-screen-pair__source[data-capability="ble"] .sb-screen-pair__spinner')
    ).not.toBeNull();
    expect(shell.querySelectorAll(".sb-screen-pair__source-track")).toHaveLength(0);
    expect(shell.querySelectorAll(".sb-screen-pair__source-fill")).toHaveLength(0);

    click(footerPrimary ?? null);
    await flush();
    await flush();
    expect(footerPrimary?.querySelector(".sb-button-primary__label")?.textContent).toBe(
      "Scan again"
    );
    expect(shell.querySelector("sb-laptop-shell sb-screen-pair")?.getAttribute("data-layout")).toBe(
      "wide"
    );
    expect(
      [...shell.querySelectorAll<HTMLElement>(".sb-screen-pair__source")].map((row) =>
        row.getAttribute("data-state")
      )
    ).toEqual(["idle", "unavailable"]);
    expect(shell.querySelectorAll(".sb-screen-pair__source-track")).toHaveLength(0);
  });

  it("renders the pair route inside the LaptopShell with the back chevron and returns to its origin (UI-32)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "devices" });
    await flush();
    expect(shell.querySelector("sb-screen-devices")).not.toBeNull();

    // `Add device` (UI-34) opens pair with a routed sb-action.
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "addDevice", route: "pair" }, bubbles: true })
    );
    await flush();
    await flush();

    expect(shell.route).toBe("pair");
    const laptop = shell.querySelector("sb-laptop-shell");
    expect(laptop).not.toBeNull();
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe("Add device");
    // pair is a flow step: the ScreenHeader carries the back chevron and the
    // rail keeps the Devices item lit.
    const back = laptop?.querySelector<HTMLButtonElement>(".sb-screen-header__back");
    expect(back).not.toBeNull();
    expect(back?.hidden).toBe(false);
    expect(
      laptop?.querySelector(".sb-nav-rail__button[data-item='devices']")?.getAttribute("aria-current")
    ).toBe("page");
    const screen = shell.querySelector("sb-screen-pair");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(screen?.querySelector("sb-screen-header-phone")).toBeNull();

    // Back from the wide header returns to the origin it was entered from.
    click(back ?? null);
    await flush();
    expect(shell.route).toBe("devices");
    expect(shell.querySelector("sb-laptop-shell sb-screen-devices")).not.toBeNull();

    // A direct boot into pair falls back to home — the wide home is L01.
    const direct = createShell({ fixture: "default", route: "pair" });
    await flush();
    await flush();
    expect(direct.querySelector("sb-laptop-shell sb-screen-pair")).not.toBeNull();
    const directBack = direct.querySelector<HTMLButtonElement>(
      "sb-laptop-shell .sb-screen-header__back"
    );
    click(directBack);
    await flush();
    expect(direct.route).toBe("home");
    expect(direct.querySelector("sb-laptop-shell sb-screen-choose-workout")).not.toBeNull();
  });

  it("switches the pair route between the wide and the compact composition below 1200 px", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "pair" });
    await flush();
    expect(shell.querySelector("sb-laptop-shell sb-screen-pair")).not.toBeNull();
    expect(shell.querySelector("sb-screen-pair")?.querySelector("sb-screen-header-phone")).toBeNull();

    resize(1024);
    await flush();
    await flush();
    expect(shell.getAttribute("data-layout")).toBeNull();
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();
    expect(document.documentElement.getAttribute("data-density")).toBe("workout");
    const compact = shell.querySelector("sb-screen-pair");
    expect(compact?.getAttribute("data-layout")).toBe("compact");
    expect(compact?.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Add device");

    resize(1440);
    await flush();
    await flush();
    expect(shell.querySelector("sb-laptop-shell sb-screen-pair")).not.toBeNull();
    expect(shell.querySelector("sb-screen-pair")?.querySelector("sb-screen-header-phone")).toBeNull();
  });

  it("keeps the Settings sync origin across the audit-log detour and resets the content scroll (issue 409)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();
    const content = shell.querySelector<HTMLElement>("sb-laptop-shell .sb-laptop-shell__content");
    expect(content).not.toBeNull();
    if (content === null) return;
    content.scrollTop = 420;

    click(shell.querySelector(".sb-screen-settings__sync-row"));
    await flush();
    await flush();
    expect(shell.route).toBe("sync");
    const scoped = shell.querySelector("sb-laptop-shell sb-screen-sync");
    expect(scoped).not.toBeNull();
    // Issue 657: the Settings row opened the shared Sync page scoped to its
    // connection — the wide header names it and the other sections stay hidden.
    expect(scoped?.getAttribute("provider")).toBe("intervals");
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
      destinationLabel("intervals")
    );
    // A route change resets the content scroll after the new screen mounted.
    expect(content.scrollTop).toBe(0);

    content.scrollTop = 160;
    click(shell.querySelector(".sb-screen-sync__audit-link"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("audit");
    expect(shell.querySelector("sb-laptop-shell sb-screen-audit-log")).not.toBeNull();
    expect(content.scrollTop).toBe(0);

    // Audit → Back lands on the same connection-scoped Sync page, whose origin
    // is still Settings (no loop).
    click(shell.querySelector("sb-laptop-shell .sb-screen-header__back"));
    await flush();
    await flush();
    expect(shell.route).toBe("sync");
    expect(shell.querySelector("sb-laptop-shell sb-screen-sync")?.getAttribute("provider")).toBe(
      "intervals"
    );
    expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
      destinationLabel("intervals")
    );
    click(shell.querySelector("sb-laptop-shell .sb-screen-header__back"));
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-laptop-shell sb-screen-settings")).not.toBeNull();
    expect(content.scrollTop).toBe(0);
  });

  it("draws the wide Sync page scoped to each Settings SYNC row's connection (issue 657)", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();
    const providers = ["intervals", "strava", "garmin"] as const;
    for (const provider of providers) {
      click(
        shell.querySelector(
          `.sb-screen-settings__sync-row[data-destination="${provider}"]`
        )
      );
      await flush();
      await flush();
      expect(shell.route).toBe("sync");
      const screen = shell.querySelector("sb-laptop-shell sb-screen-sync");
      expect(screen).not.toBeNull();
      // The wide LaptopShell header names the connection, not `Sync`.
      expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
        destinationLabel(provider)
      );
      for (const other of providers) {
        const section = screen?.querySelector<HTMLElement>(
          `section.sb-screen-sync__provider[data-destination="${other}"]`
        );
        expect(section?.hidden).toBe(other !== provider);
      }
      click(shell.querySelector("sb-laptop-shell sb-screen-header .sb-screen-header__back"));
      await flush();
      await flush();
      expect(shell.route).toBe("settings");
      expect(shell.querySelector("sb-laptop-shell sb-screen-settings")).not.toBeNull();
    }
  });

  it("returns from the audit log to the same historical ride on the wide layout (issue 409)", async () => {
    setViewportWidth(1440);
    setTransport(createFixtureTransport("synced"));
    const shell = createShell({ route: "history" });
    await flush();
    await flush();
    click(shell.querySelector(".sb-screen-history__wide-row[data-ride-id='ride-synced']"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("summary");
    const details = shell.querySelector("sb-laptop-shell sb-screen-summary");
    expect(details?.getAttribute("data-mode")).toBe("historical");
    expect(details?.getAttribute("data-ride-id")).toBe("ride-synced");

    click(shell.querySelector(".sb-screen-summary__ride-log-audit"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("audit");
    expect(shell.querySelector("sb-laptop-shell sb-screen-audit-log")).not.toBeNull();

    click(shell.querySelector("sb-laptop-shell .sb-screen-header__back"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("summary");
    const again = shell.querySelector("sb-laptop-shell sb-screen-summary");
    expect(again?.getAttribute("data-mode")).toBe("historical");
    expect(again?.getAttribute("data-ride-id")).toBe("ride-synced");
  });
});
