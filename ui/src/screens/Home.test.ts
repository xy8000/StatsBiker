// <sb-screen-home> DOM tests (UI-07): the home read from the fixture
// transport, the planned-today entry and its preselect marker, the device
// status lines and the §8.6 missing-device sentence, the unfinished-ride
// banner, the three entry actions (Start workout → choose, Free ride → the
// free-ride start step, planned entry → choose), the settings gear (→ settings,
// UI-24), the phone tab bar (UI-24) and the read's error / retry path.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import homeStateFixture from "../../tests/fixtures/home-state.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type DeviceLineDto, type HomeDto, type Transport } from "../ipc";
import { ScreenHome, HOME_ACTIONS, missingMetrics } from "./Home";
import { deviceRoleLabel, deviceStateLabel } from "../lib/deviceStatus";
import * as Home from "./Home";
import type { ScreenContext } from "./screen";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function fixtureDto(): HomeDto {
  return structuredClone(homeStateFixture) as unknown as HomeDto;
}

function withDto(overrides: Partial<HomeDto>): HomeDto {
  return { ...fixtureDto(), ...overrides } as HomeDto;
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenHome;
  /** Every route-carrying sb-action the screen emitted (re-emitted on the host). */
  routed: Array<Record<string, unknown>>;
}

function mountHome(): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = { route: "home", navigate: vi.fn() };
  Home.mount(root, ctx);
  const screen = root.querySelector("sb-screen-home") as ScreenHome;
  const routed: Array<Record<string, unknown>> = [];
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail !== null && typeof detail === "object" && "route" in detail) {
      routed.push({ ...detail, target: event.target });
    }
  });
  return { root, screen, routed };
}

async function renderDto(dto: HomeDto): Promise<ScreenHome> {
  const screen = document.createElement("sb-screen-home") as ScreenHome;
  document.body.append(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

function device(overrides: Partial<DeviceLineDto>): DeviceLineDto {
  return {
    id: "ble:01",
    name: "Device",
    role: "control",
    state: "ready",
    control: false,
    simulation: false,
    resistance: false,
    power: false,
    cadence: false,
    heartRate: false,
    speed: false,
    missingCharacteristics: [],
    readOnlyReason: null,
    contention: null,
    connectionLimit: null,
    ready: true,
    ...overrides
  };
}

afterEach(() => {
  Home.unmount();
  document.body.replaceChildren();
  setTransport(null);
});

describe("home screen read", () => {
  it("fetches home_state once on mount and renders the fixture", async () => {
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    setTransport((command, args) => {
      calls.push(command);
      return fixture(command, args);
    });

    const { root } = mountHome();
    await flush();

    expect(calls.filter((command) => command === "home_state")).toHaveLength(1);

    const screen = root.querySelector("sb-screen-home");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("home");
    expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.home.title")
    );

    // Start workout (primary) and Free ride (secondary) form the two entries.
    const primary = screen?.querySelector("sb-screen-home sb-button-primary");
    expect(primary?.textContent?.trim()).toBe(t("screens.home.startWorkout"));
    const secondary = screen?.querySelector(
      ".sb-screen-home__actions > sb-button-secondary"
    );
    expect(secondary?.textContent?.trim()).toBe(t("screens.home.freeRide"));

    // Planned today: the first entry, marked as the pre-selected workout.
    const planned = root.querySelector<HTMLElement>(".sb-screen-home__planned");
    expect(planned).not.toBeNull();
    expect(planned?.querySelector("sb-section-label")?.textContent).toBe(
      t("screens.home.plannedLabel")
    );
    expect(planned?.querySelector(".sb-list-tile__title")?.textContent).toBe(
      "Sweet Spot 3 × 10"
    );
    expect(planned?.querySelector(".sb-list-tile__meta")?.textContent).toBe(
      `${t("screens.home.today")} · 50:00`
    );
    expect(planned?.querySelector(".sb-list-tile__status")?.textContent).toBe(
      t("screens.home.preselected")
    );

    // Remembered devices: one status line per device, each with its state.
    const lines = [...root.querySelectorAll(".sb-screen-home__device")];
    expect(lines).toHaveLength(2);
    expect(lines.map((line) => line.querySelector(".sb-list-tile__title")?.textContent)).toEqual([
      "Wahoo Kickr",
      "Garmin HRM"
    ]);
    expect(lines.map((line) => line.querySelector(".sb-list-tile__meta")?.textContent)).toEqual([
      t("screens.preRideCheck.deviceRole.control"),
      t("screens.preRideCheck.deviceRole.heartRate")
    ]);
    expect(lines.map((line) => line.querySelector(".sb-list-tile__status")?.textContent)).toEqual([
      t("screens.preRideCheck.deviceState.ready"),
      t("screens.preRideCheck.deviceState.ready")
    ]);

    // Every metric is supplied by a ready line: no §8.6 sentence.
    expect(root.querySelectorAll(".sb-screen-home__missing-line")).toHaveLength(0);

    // No unfinished ride: the offer is not rendered at all.
    expect(root.querySelector("sb-unfinished-ride-offer")).toBeNull();
  });

  it("draws the shared busy ring beside Connecting on a connecting device line (device report F2)", async () => {
    const screen = await renderDto(
      withDto({
        devices: [
          device({
            id: "ble:t",
            name: "Wahoo Kickr",
            role: "control",
            state: "ready",
            control: true,
            power: true,
            cadence: true,
            ready: true
          }),
          device({
            id: "ble:h",
            name: "Polar H10",
            role: "heartRate",
            state: "connecting",
            heartRate: true,
            ready: false
          })
        ]
      })
    );
    const lines = [...screen.querySelectorAll(".sb-screen-home__device")];
    expect(lines).toHaveLength(2);

    const connectingTile = lines[1]?.querySelector("sb-list-tile");
    expect(connectingTile?.getAttribute("status-busy")).toBe("");
    const ring = connectingTile?.querySelector(".sb-list-tile__status .sb-spinner");
    expect(ring?.className).toBe("sb-spinner sb-device-status__ring");
    expect(ring?.getAttribute("aria-hidden")).toBe("true");
    expect(connectingTile?.querySelector(".sb-list-tile__status")?.textContent).toBe("Connecting");

    // The ready row keeps its word and draws no ring.
    const readyTile = lines[0]?.querySelector("sb-list-tile");
    expect(readyTile?.hasAttribute("status-busy")).toBe(false);
    expect(readyTile?.querySelector(".sb-spinner")).toBeNull();
    expect(readyTile?.querySelector(".sb-list-tile__status")?.textContent).toBe("Ready");
  });
});

describe("home screen actions", () => {
  it("emits route choose from Start workout in one sb-action", async () => {
    const fixture = createFixtureTransport("default");
    setTransport(fixture);
    const { root, routed } = mountHome();
    await flush();

    click(root.querySelector("sb-screen-home sb-button-primary"));
    await flush();

    expect(routed).toEqual([
      { name: HOME_ACTIONS.start, route: "choose", target: root.querySelector("sb-screen-home") }
    ]);
  });

  it("emits route freeRideStart from Free ride — the step, never a start command", async () => {
    setTransport(createFixtureTransport("default"));
    const { root, routed } = mountHome();
    await flush();

    click(root.querySelector(".sb-screen-home__actions > sb-button-secondary"));
    await flush();

    expect(routed).toEqual([
      {
        name: HOME_ACTIONS.freeRide,
        route: "freeRideStart",
        target: root.querySelector("sb-screen-home")
      }
    ]);
  });

  it("opens the chooser with the planned entry's workout id when the entry is tapped", async () => {
    setTransport(createFixtureTransport("default"));
    const { root, routed } = mountHome();
    await flush();

    click(root.querySelector(".sb-screen-home__planned sb-list-tile"));
    await flush();

    expect(routed).toEqual([
      {
        name: HOME_ACTIONS.openPlanned,
        route: "choose",
        workoutId: "starter-sweet-spot-3x10",
        target: root.querySelector("sb-screen-home")
      }
    ]);
  });

  it("opens the settings route from the header gear (UI-24)", async () => {
    const screen = await renderDto(fixtureDto());

    const header = screen.querySelector("sb-screen-header-phone");
    const slot = header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action");
    expect(slot?.hidden).toBe(false);
    expect(slot?.getAttribute("aria-label")).toBe(t("screens.home.settings"));
    expect(header?.querySelector(".sb-screen-header-phone__back")?.hasAttribute("hidden")).toBe(
      true
    );

    const routed: unknown[] = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && "route" in detail) {
        routed.push(detail);
      }
    });

    click(slot);
    await flush();
    expect(routed).toEqual([{ name: "settings", route: "settings" }]);
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.home.title")
    );
  });

  it("mounts the phone tab bar with Home active (UI-24, Q27)", async () => {
    const screen = await renderDto(fixtureDto());

    const bar = screen.querySelector("sb-tab-bar");
    expect(bar).not.toBeNull();
    expect(bar?.getAttribute("active")).toBe("home");
    const slots = [...screen.querySelectorAll("sb-tab-bar .sb-tab-bar__slot")];
    expect(slots.map((slot) => slot.getAttribute("data-item"))).toEqual([
      "home",
      "workouts",
      "ride",
      "history"
    ]);
    expect(
      screen.querySelector("sb-tab-bar .sb-tab-bar__slot[data-item='home']")?.getAttribute("aria-current")
    ).toBe("page");
    // The bar is the last child of the screen, below the body block.
    expect(screen.lastElementChild?.tagName.toLowerCase()).toBe("sb-tab-bar");
  });
});

describe("home screen optional blocks", () => {
  it("offers Free ride only when the DTO offers it", async () => {
    const screen = await renderDto(withDto({ canFreeRide: false }));
    expect(screen.querySelector(".sb-screen-home__actions > sb-button-secondary")).toBeNull();
    expect(screen.textContent).not.toContain(t("screens.home.freeRide"));

    screen.dto = withDto({ canFreeRide: true });
    await flush();
    const freeRide = screen.querySelector(".sb-screen-home__actions > sb-button-secondary");
    expect(freeRide?.textContent?.trim()).toBe(t("screens.home.freeRide"));
  });

  it("renders the planned block only when something is planned today", async () => {
    const screen = await renderDto(withDto({ plannedToday: [] }));
    expect(screen.querySelector(".sb-screen-home__planned")).toBeNull();
    expect(screen.textContent).not.toContain("Sweet Spot 3 × 10");
  });

  it("omits the preselect marker when the planned entry is not the pre-selected one", async () => {
    const screen = await renderDto(withDto({ preselectedId: "another-workout" }));
    const tile = screen.querySelector(".sb-screen-home__planned sb-list-tile");
    expect(tile?.querySelector<HTMLElement>(".sb-list-tile__status")?.hidden).toBe(true);
    expect(tile?.textContent).not.toContain(t("screens.home.preselected"));
  });

  it("lists a planned entry whose template is gone as Unavailable and not choosable", async () => {
    // WKT-20/BE-24: the template was deleted from the library. The entry stays
    // listed, marked unavailable, and carries no action at all.
    const base = fixtureDto().plannedToday[0];
    if (base === undefined) throw new Error("home fixture carries no planned entry");
    const unavailable = {
      ...base,
      name: base.workoutId,
      available: false,
      durationS: 0,
      blockCount: 0,
      profile: { ...base.profile, blocks: [], repeat: null }
    };
    const screen = await renderDto(
      withDto({ plannedToday: [unavailable], preselectedId: base.workoutId })
    );

    const tile = screen.querySelector(".sb-screen-home__planned sb-list-tile");
    expect(tile?.querySelector(".sb-list-tile__title")?.textContent).toBe(base.workoutId);
    expect(tile?.querySelector(".sb-list-tile__meta")?.textContent).toBe(t("screens.home.today"));
    expect(tile?.querySelector(".sb-list-tile__status")?.textContent).toBe(
      t("screens.home.unavailable")
    );
    expect(tile?.textContent).not.toContain(t("screens.home.preselected"));
    expect(tile?.getAttribute("role")).toBeNull();
    expect(tile?.hasAttribute("action")).toBe(false);

    const routed: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      routed.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
    });
    click(tile);
    await flush();
    expect(routed).toEqual([]);
  });

  it("renders the §8.6 wording for a missing device and keeps its state line", async () => {
    const dto = withDto({
      devices: [
        device({
          id: "ble:trainer",
          name: "Wahoo Kickr",
          role: "control",
          state: "ready",
          control: true,
          power: true,
          cadence: true
        }),
        device({
          id: "ble:hrm",
          name: "Garmin HRM",
          role: "heartRate",
          state: "lost",
          heartRate: true,
          ready: false
        })
      ]
    });
    const screen = await renderDto(dto);

    const lines = [...screen.querySelectorAll(".sb-screen-home__device")];
    expect(lines[1]?.getAttribute("data-state")).toBe("lost");
    expect(lines[1]?.getAttribute("data-ready")).toBe("false");
    expect(lines[1]?.querySelector(".sb-list-tile__status")?.textContent).toBe(
      t("screens.preRideCheck.deviceState.lost")
    );
    // ISSUE-234: the rest word of a remembered, switched-off device is
    // `Not connected` (the DTO state word stays `lost`).
    expect(lines[1]?.querySelector(".sb-list-tile__status")?.textContent).toBe("Not connected");

    const missing = [...screen.querySelectorAll(".sb-screen-home__missing-line")];
    expect(missing.map((line) => line.getAttribute("data-metric"))).toEqual(["heartRate"]);
    expect(missing[0]?.textContent).toBe("Heart rate not connected — 1 more step");
    expect(missing[0]?.textContent).toBe(t("screens.home.missing.heartRate"));
  });

  it("names every metric no ready line supplies, in the §8.6 order", async () => {
    const screen = await renderDto(withDto({ devices: [] }));
    const missing = [...screen.querySelectorAll(".sb-screen-home__missing-line")];
    expect(missing.map((line) => line.getAttribute("data-metric"))).toEqual([
      "control",
      "power",
      "cadence",
      "heartRate"
    ]);
    expect(missing.map((line) => line.textContent)).toEqual([
      t("screens.home.missing.control"),
      t("screens.home.missing.power"),
      t("screens.home.missing.cadence"),
      t("screens.home.missing.heartRate")
    ]);
  });

  it("renders Resume and Start fresh only when unfinishedRideId is set", async () => {
    const screen = await renderDto(fixtureDto());
    expect(screen.querySelector("sb-unfinished-ride-offer")).toBeNull();
    expect(screen.textContent).not.toContain(t("components.unfinishedRideOffer.resume"));

    screen.dto = withDto({ unfinishedRideId: "ride-2026-12-15-01" });
    await flush();
    const banner = screen.querySelector<HTMLElement>("sb-unfinished-ride-offer");
    expect(banner).not.toBeNull();
    expect(banner?.getAttribute("ride-id")).toBe("ride-2026-12-15-01");

    const buttons = [...(banner?.querySelectorAll("sb-button-secondary") ?? [])];
    expect(buttons.map((button) => button.textContent?.trim())).toEqual([
      t("components.unfinishedRideOffer.resume"),
      t("components.unfinishedRideOffer.startFresh")
    ]);

    const routed: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && "route" in detail) {
        routed.push(detail);
      }
    });

    click(buttons[0] ?? null);
    await flush();
    click(buttons[1] ?? null);
    await flush();
    expect(routed).toEqual([
      { name: HOME_ACTIONS.resume, route: "workout", rideId: "ride-2026-12-15-01" },
      { name: HOME_ACTIONS.startFresh, route: "choose" }
    ]);

    screen.dto = fixtureDto();
    await flush();
    expect(screen.querySelector("sb-unfinished-ride-offer")).toBeNull();
  });

  it("puts the unfinished-ride offer at the top of the content and disables the start entries (issue 462)", async () => {
    const screen = await renderDto(withDto({ unfinishedRideId: "ride-2026-12-15-01" }));

    // Block order: offer first, then Start workout / Free ride, planned, devices.
    const body = screen.querySelector(".sb-screen-home__body");
    const order = [...(body?.children ?? [])].map((child) =>
      child.tagName.toLowerCase() === "sb-unfinished-ride-offer"
        ? "offer"
        : child.className.replace("sb-screen-home__", "")
    );
    expect(order).toEqual(["offer", "actions", "planned", "devices"]);

    // The start entries stay visible but inoperable: the offer is the one
    // start path until Resume or Start fresh resolves the waiting ride.
    const start = screen.querySelector<HTMLElement>(
      ".sb-screen-home__actions > sb-button-primary"
    );
    expect(start?.hasAttribute("disabled")).toBe(true);
    expect(start?.getAttribute("aria-disabled")).toBe("true");
    const freeRide = screen.querySelector<HTMLElement>(
      ".sb-screen-home__actions > sb-button-secondary"
    );
    expect(freeRide?.hasAttribute("disabled")).toBe(true);
    // The planned entry opens nothing while the ride waits.
    const planned = screen.querySelector(".sb-screen-home__planned sb-list-tile");
    expect(planned?.hasAttribute("action")).toBe(false);

    // Clicking the disabled start emits nothing; no route leaves Home.
    const routed: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && "route" in detail) {
        routed.push(detail);
      }
    });
    click(start);
    click(freeRide);
    click(planned);
    await flush();
    expect(routed).toEqual([]);

    // Resolved: the entries work again and the offer is gone.
    screen.dto = fixtureDto();
    await flush();
    const enabledStart = screen.querySelector<HTMLElement>(
      ".sb-screen-home__actions > sb-button-primary"
    );
    expect(enabledStart?.hasAttribute("disabled")).toBe(false);
    const after: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && "route" in detail) {
        after.push(detail);
      }
    });
    click(enabledStart);
    await flush();
    expect(after.map((detail) => detail.name)).toEqual([HOME_ACTIONS.start]);
  });
});

describe("home screen device labels and missing metrics", () => {
  it("maps role and state words through the catalogue and keeps unknown words", () => {
    expect(deviceRoleLabel("power")).toBe(t("screens.preRideCheck.deviceRole.power"));
    expect(deviceStateLabel("scanning")).toBe(t("screens.preRideCheck.deviceState.scanning"));
    expect(deviceRoleLabel("somethingNew")).toBe("somethingNew");
    expect(deviceStateLabel("somethingNew")).toBe("somethingNew");
  });

  it("mirrors RC-02's missing_metrics rule and order", () => {
    expect(missingMetrics([])).toEqual(["control", "power", "cadence", "heartRate"]);

    const trainer = device({
      role: "control",
      state: "ready",
      control: true,
      power: true,
      cadence: true
    });
    expect(missingMetrics([trainer])).toEqual(["heartRate"]);

    const notReady = device({
      role: "control",
      state: "reconnecting",
      control: true,
      power: true,
      cadence: true,
      ready: false
    });
    expect(missingMetrics([notReady])).toEqual(["control", "power", "cadence", "heartRate"]);

    const hrm = device({ role: "heartRate", heartRate: true });
    expect(missingMetrics([trainer, hrm])).toEqual([]);
  });
});

describe("home screen read failure", () => {
  it("renders the error state and retries the read from its action", async () => {
    const fixture = createFixtureTransport("default");
    let calls = 0;
    const transport: Transport = (command, args) => {
      if (command === "home_state") {
        calls += 1;
        if (calls === 1) {
          return Promise.reject({ message: "home read failed", retryable: true });
        }
      }
      return fixture(command, args);
    };
    setTransport(transport);

    const { root } = mountHome();
    await flush();

    const screen = root.querySelector("sb-screen-home") as ScreenHome;
    const errorView = root.querySelector("sb-empty-state");
    expect(screen.querySelector<HTMLElement>(".sb-screen-home__body")?.hidden).toBe(true);
    expect(errorView?.textContent).toContain("home read failed");
    expect(errorView?.querySelector<HTMLButtonElement>(".sb-empty-state__action")?.hidden).toBe(
      false
    );

    click(root.querySelector(".sb-empty-state__action"));
    await flush();

    expect(calls).toBe(2);
    expect(screen.querySelector<HTMLElement>(".sb-screen-home__body")?.hidden).toBe(false);
    expect(root.querySelector<HTMLElement>("sb-empty-state")?.hidden).toBe(true);
    expect(root.querySelector(".sb-screen-home__planned .sb-list-tile__title")?.textContent).toBe(
      "Sweet Spot 3 × 10"
    );
  });
});

describe("home screen screen-module lifecycle", () => {
  it("ignores a late home_state answer after unmount", async () => {
    const deferred: { resolve?: (dto: HomeDto) => void } = {};
    const transport: Transport = (command) => {
      if (command === "home_state") {
        return new Promise<HomeDto>((res) => {
          deferred.resolve = res;
        });
      }
      return Promise.resolve({});
    };
    setTransport(transport);

    const root = document.createElement("div");
    document.body.append(root);
    Home.mount(root, { route: "home", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-home") as ScreenHome;

    Home.unmount();
    expect(root.querySelector("sb-screen-home")).toBeNull();

    deferred.resolve?.(fixtureDto());
    await flush();
    expect(screen.dto).toBeNull();
    expect(screen.error).toBeNull();
  });

  it("accepts a delivered HomeDto through update() and re-renders", async () => {
    setTransport(() => new Promise<never>(() => undefined));
    const root = document.createElement("div");
    document.body.append(root);
    Home.mount(root, { route: "home", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-home") as ScreenHome;
    await flush();

    Home.update(fixtureDto());
    await flush();
    expect(screen.querySelector(".sb-screen-home__planned .sb-list-tile__title")?.textContent).toBe(
      "Sweet Spot 3 × 10"
    );
  });
});

describe("Home Bluetooth contention note (issue 553)", () => {
  it("shows the contention hint once in the devices section, never on the device lines", async () => {
    const screen = await renderDto(
      withDto({
        devices: [
          device({
            id: "ble:kickr",
            name: "Kickr",
            state: "reconnecting",
            ready: false,
            contention: "noAnswer"
          }),
          device({
            id: "ble:hrm",
            name: "HRM",
            role: "heartRate",
            state: "reconnecting",
            ready: false,
            contention: "noAnswer"
          })
        ]
      })
    );
    const notes = [...screen.querySelectorAll<HTMLElement>(".sb-screen-home__contention-note")];
    expect(notes).toHaveLength(1);
    expect(notes[0]?.hidden).toBe(false);
    expect(notes[0]?.textContent).toBe(t("common.bluetoothContention.noAnswer"));
    expect(notes[0]?.textContent).toContain("another program may be using this device");
    expect(notes[0]?.getAttribute("data-contention")).toBe("noAnswer");
    expect(screen.querySelectorAll(".sb-screen-home__device .sb-screen-home__device-note")).toHaveLength(0);
    for (const line of screen.querySelectorAll(".sb-screen-home__device")) {
      expect(line.textContent).not.toContain("another program may be using this device");
    }
  });

  it("keeps the DEV-14 connection limit sentence on the refused device's own line", async () => {
    const limit =
      "2 devices are connected and this Bluetooth adapter cannot hold another connection. Disconnect a device and try again.";
    const screen = await renderDto(
      withDto({
        devices: [
          device({ id: "ble:kickr", name: "Kickr", state: "lost", ready: false, contention: null }),
          device({
            id: "ble:hrm",
            name: "HRM",
            role: "heartRate",
            state: "lost",
            ready: false,
            contention: null,
            connectionLimit: limit
          })
        ]
      })
    );
    const lines = [...screen.querySelectorAll(".sb-screen-home__device")];
    expect(lines[0]?.querySelector(".sb-screen-home__device-note")).toBeNull();
    const note = lines[1]?.querySelector(".sb-screen-home__device-note");
    expect(note?.textContent).toBe(limit);
    expect(note?.textContent).not.toContain("another program");
    expect(screen.querySelector<HTMLElement>(".sb-screen-home__contention-note")?.hidden).toBe(true);
  });
});

describe("home screen — edge paths", () => {
  it("keeps the read error when the dto is cleared", async () => {
    const screen = await renderDto(fixtureDto());
    screen.error = { message: "store locked", retryable: true };
    await flush();
    screen.dto = null;
    await flush();
    expect(screen.dto).toBeNull();
    expect(screen.error?.message).toBe("store locked");
  });

  it("opens the planned workout and the resume offer without a DTO value", async () => {
    const dto = withDto({ plannedToday: [], unfinishedRideId: null });
    const screen = await renderDto(dto);
    const routed: Array<Record<string, unknown>> = [];
    document.body.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && "route" in detail) {
        routed.push({ ...detail });
      }
    });
    const child = screen.querySelector(".sb-screen-home__actions");
    if (child === null) throw new Error("home actions missing");
    child.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: HOME_ACTIONS.openPlanned },
        bubbles: true
      })
    );
    child.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: HOME_ACTIONS.resume },
        bubbles: true
      })
    );
    await flush();
    const planned = routed.find((action) => action.name === HOME_ACTIONS.openPlanned);
    const resume = routed.find((action) => action.name === HOME_ACTIONS.resume);
    expect(planned?.workoutId).toBeNull();
    expect(resume?.rideId).toBeNull();
  });

  it("ignores a non-object action detail and an unknown action", async () => {
    const screen = await renderDto(fixtureDto());
    const child = screen.querySelector(".sb-screen-home__actions");
    if (child === null) throw new Error("home actions missing");
    child.dispatchEvent(new CustomEvent("sb-action", { detail: 5, bubbles: true }));
    child.dispatchEvent(new CustomEvent("sb-action", { detail: null, bubbles: true }));
    child.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "noSuchAction" }, bubbles: true })
    );
    await flush();
    expect(screen.isConnected).toBe(true);
  });

  it("keeps the module update() inert without a mount and drops non-DTO values", async () => {
    Home.update({ ignored: true });
    Home.unmount();
    const screen = await renderDto(fixtureDto());
    const before = screen.dto;
    Home.update("not a dto");
    Home.update(null);
    await flush();
    expect(screen.dto).toBe(before);
  });

  it("drops a late home read answer and a late home read failure after unmount", async () => {
    let resolveRead!: (value: HomeDto) => void;
    const pending = new Promise<HomeDto>((resolve) => {
      resolveRead = resolve;
    });
    let rejectRead!: (reason: unknown) => void;
    const failing = new Promise<HomeDto>((_resolve, reject) => {
      rejectRead = reject;
    });
    let first = true;
    setTransport(() => {
      if (first) {
        first = false;
        return pending;
      }
      return failing;
    });
    const mounted = mountHome();
    Home.unmount();
    resolveRead(fixtureDto());
    await flush();
    expect(mounted.screen.isConnected).toBe(false);

    const second = mountHome();
    Home.unmount();
    rejectRead({ message: "late home failure", retryable: false });
    await flush();
    expect(second.screen.isConnected).toBe(false);
  });
});
