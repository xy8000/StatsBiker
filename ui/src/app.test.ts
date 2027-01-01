// <sb-app-shell> DOM tests (UI-06): the route table and screen registry, the
// walk home → choose → preRide → workout → summary and back by emitting
// sb-action at each step with the fixture transport, the mount/update/unmount
// lifecycle, the 100 ms session_state poll (fake timers) that runs only on the
// workout route and stops on unmount, data-theme / data-density on <html>, the
// ?route=&fixture= dev harness and the error state when no bridge answers.

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  POLL_FAILURE_THRESHOLD,
  POLL_INTERVAL_MS,
  ROUTES,
  ROUTE_TABLE,
  SCREENS,
  SbAppShell,
  backRouteOf,
  isRoute,
  parseHarness
} from "./app";
import { t } from "./copy/strings";
import { createFixtureTransport } from "./fixtures/transport";
import devicesStateFixture from "../tests/fixtures/devices-state.json";
import preRideCheckFixture from "../tests/fixtures/pre-ride-check.json";
import {
  capabilities,
  setBackBridge,
  setTransport,
  toErrorDto,
  type DeviceLineDto,
  type DevicesDto,
  type PreRideDto,
  type SessionStateDto,
  type Transport
} from "./ipc";
import { APP_VERSION } from "./version.generated";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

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

/** A fixture transport wrapped in a call recorder. */
function spyTransport(name = "default"): { calls: string[]; transport: Transport } {
  const fixture = createFixtureTransport(name);
  const calls: string[] = [];
  const transport: Transport = (command, args) => {
    calls.push(command);
    return fixture(command, args);
  };
  return { calls, transport };
}

const sessionCalls = (calls: string[]): number =>
  calls.filter((command) => command === "session_state").length;

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  setBackBridge(null);
  vi.useRealTimers();
});

describe("app shell route table and registry", () => {
  it("lists the seventeen routes with their back edges", () => {
    expect(ROUTES).toEqual([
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
    expect(ROUTE_TABLE.map((spec) => spec.back)).toEqual([
      null,
      "home",
      "choose",
      "preRide",
      "home",
      "home",
      "home",
      "home",
      null,
      null,
      "home",
      null,
      null,
      null,
      null,
      null,
      null
    ]);
    expect(backRouteOf("preRide")).toBe("choose");
    expect(backRouteOf("summary")).toBe("home");
    expect(backRouteOf("history")).toBe("home");
    // What was the separate `detail` route is the summary screen's stored-ride
    // mode now (v0.1.3: Ride complete = Ride details).
    expect(isRoute("detail")).toBe(false);
    // Settings is a nav/tab destination with the static back edge home
    // (UI-24, issue 510: deterministic, never history-dependent). The flow
    // steps keep their origins: the free-ride start step (v0.1.6), the Pair
    // device surface (UI-32) and the sync/audit/diagnostics/errorReports/
    // setup/cluster sub-surfaces (settings when entered from Settings, home
    // on a direct boot).
    expect(backRouteOf("settings")).toBe("home");
    expect(backRouteOf("freeRideStart")).toBeNull();
    expect(backRouteOf("pair")).toBeNull();
    expect(backRouteOf("devices")).toBe("home");
    expect(backRouteOf("sync")).toBeNull();
    // The audit log view (UI-39) remembers its origin too: the Sync surface
    // when entered from its laptop link, `sync` on a direct boot.
    expect(backRouteOf("audit")).toBeNull();
    expect(isRoute("audit")).toBe(true);
    // The diagnostics screen (UI-45) remembers its origin too: Settings when
    // entered from its card, home on a direct boot.
    expect(backRouteOf("diagnostics")).toBeNull();
    expect(isRoute("diagnostics")).toBe(true);
    // The setup screen (UI-47) remembers its origin too: Settings when
    // re-opened from its card, Home on the first-run entry.
    expect(backRouteOf("setup")).toBeNull();
    expect(isRoute("setup")).toBe(true);
    expect(backRouteOf("home")).toBeNull();
    // The ride-start screen (v0.1.6) is the Ride nav destination with no ride.
    expect(backRouteOf("rideStart")).toBe("home");
    expect(isRoute("rideStart")).toBe(true);
    expect(isRoute("freeRideStart")).toBe(true);
    expect(isRoute("pair")).toBe(true);
    expect(isRoute("devices")).toBe(true);
    expect(isRoute("sync")).toBe(true);
    expect(isRoute("choose")).toBe(true);
    expect(isRoute("history")).toBe(true);
    expect(isRoute("settings")).toBe(true);
    expect(isRoute("bogus")).toBe(false);
  });

  it("registers one screen module per route", () => {
    for (const route of ROUTES) {
      const screen = SCREENS[route];
      expect(typeof screen.mount).toBe("function");
      expect(typeof screen.update).toBe("function");
      expect(typeof screen.unmount).toBe("function");
    }
  });
});

describe("app shell routes", () => {
  it("walks home → choose → preRide → workout → summary → home with the fixture transport", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();

    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
    click(shell.querySelector("sb-screen-home sb-button-primary"));
    await flush();

    expect(shell.getAttribute("route")).toBe("choose");
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
    expect(shell.querySelector("sb-screen-home")).toBeNull();
    // Tap 2 (PLT-15): tap the library row to open its detail, then Choose.
    click(shell.querySelector("sb-screen-choose-workout .sb-screen-choose-workout__row sb-list-tile"));
    await flush();
    expect(shell.querySelector("sb-screen-choose-workout .sb-screen-choose-workout__detail")).not.toBeNull();
    click(shell.querySelector("sb-screen-choose-workout .sb-screen-choose-workout__detail sb-button-primary"));
    await flush();

    expect(shell.querySelector("sb-screen-pre-ride-check")).not.toBeNull();
    click(shell.querySelector("sb-screen-pre-ride-check sb-button-primary"));
    await flush();

    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    // 04 Workout's UI-13 controls are on screen, but none of them carries a
    // route: Pause/Next only emit their action names (the live commands and
    // the guarded exit arrive with UI-22) and End workout lives in the paused
    // dialog, which the fixture session never enters. The walk therefore
    // leaves the route through the shell's navigation.
    const bar = shell.querySelector("sb-screen-workout sb-bottom-bar-two-action");
    if (bar === null) throw new Error("04 Workout action bar missing");
    expect([...bar.querySelectorAll(".sb-bottom-bar__slot")].map((slot) => slot.textContent)).toEqual([
      "Next",
      "Pause"
    ]);
    shell.navigate("summary");
    await flush();

    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
    click(shell.querySelector("sb-screen-summary sb-button-primary"));
    await flush();

    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
    expect(shell.querySelectorAll("sb-screen-summary")).toHaveLength(0);
  });

  it("walks back through the route table's back edges", async () => {
    const shell = createShell({ fixture: "default", route: "preRide" });
    await flush();
    expect(shell.querySelector("sb-screen-pre-ride-check")).not.toBeNull();

    click(shell.querySelector("sb-screen-pre-ride-check sb-screen-header-phone .sb-screen-header-phone__back"));
    await flush();
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();

    click(shell.querySelector("sb-screen-choose-workout sb-screen-header-phone .sb-screen-header-phone__back"));
    await flush();
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();

    // home is the root route: its header's back control stays hidden and
    // "back" is a no-op
    const back = shell.querySelector<HTMLElement>(
      "sb-screen-home .sb-screen-header-phone__back"
    );
    expect(back === null || back.hidden).toBe(true);
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
  });

  it("follows a route carried in the sb-action detail", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();

    shell.querySelector("sb-screen-home sb-button-primary")?.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "jump", route: "summary" }, bubbles: true })
    );
    await flush();
    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();

    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
  });

  it("mounts one screen per route with its header title", async () => {
    const expected = [
      ["home", "sb-screen-home", t("screens.home.title")],
      ["choose", "sb-screen-choose-workout", t("screens.chooseWorkout.title")],
      ["preRide", "sb-screen-pre-ride-check", t("screens.preRideCheck.title")],
      // 04 Workout's h1 is the ride header's block name (UI-12, LIVE-04): the
      // fixture session runs the Sweet Spot work block at blockIndex 5.
      ["workout", "sb-screen-workout", "10 min at 90 %"],
      ["summary", "sb-screen-summary", t("screens.summary.title")],
      ["history", "sb-screen-history", t("screens.history.title")],
      ["settings", "sb-screen-settings", t("screens.settings.title")],
      ["rideStart", "sb-screen-ride-start", t("screens.rideStart.title")],
      ["freeRideStart", "sb-screen-free-ride-start", t("screens.freeRideStart.title")],
      ["pair", "sb-screen-pair", t("screens.pair.title")],
      // ISSUE-234: the compact `devices` route mounts the compact Pair surface.
      ["devices", "sb-screen-pair", t("screens.pair.title")],
      // The sync route placeholder (UI-36): the compact ScreenHeaderPhone.
      ["sync", "sb-screen-sync", t("screens.sync.title")],
      // The audit log view (UI-39): the compact ScreenHeaderPhone.
      ["audit", "sb-screen-audit-log", t("screens.auditLog.title")],
      // The diagnostics screen (UI-45): the compact ScreenHeaderPhone.
      ["diagnostics", "sb-screen-diagnostics", t("screens.diagnostics.title")],
      // The setup screen (UI-47): the compact ScreenHeaderPhone.
      ["setup", "sb-screen-setup", t("screens.setup.title")]
    ] as const;

    for (const [route, tag, title] of expected) {
      const shell = createShell({ fixture: "default", route });
      await flush();
      const screen = shell.querySelector(tag);
      expect(screen, route).not.toBeNull();
      expect(screen?.getAttribute("data-route")).toBe(route);
      expect(screen?.querySelector("h1")?.textContent).toBe(title);
      shell.remove();
      await flush();
    }
  });

  it("ignores navigate() to the current route and unknown route names", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();
    const home = shell.querySelector("sb-screen-home");

    shell.navigate("home");
    await flush();
    expect(shell.querySelector("sb-screen-home")).toBe(home);

    shell.navigate("bogus" as "home");
    await flush();
    expect(shell.querySelector("sb-screen-home")).toBe(home);
  });

  it("boots every v0.2 route on the fixture transport (UI-24)", async () => {
    for (const [route, tag] of [
      ["history", "sb-screen-history"],
      ["settings", "sb-screen-settings"]
    ] as const) {
      const shell = createShell({ fixture: "default", route });
      await flush();
      expect(shell.error, route).toBeNull();
      const screen = shell.querySelector(tag);
      expect(screen, route).not.toBeNull();
      expect(screen?.getAttribute("data-route")).toBe(route);
      expect(screen?.getAttribute("data-layout")).toBe("compact");
      shell.remove();
      await flush();
    }
  });

  it("boots the pair and devices routes on the fixture transport (UI-32)", async () => {
    for (const [route, tag] of [
      ["pair", "sb-screen-pair"],
      ["devices", "sb-screen-pair"]
    ] as const) {
      const shell = createShell({ fixture: "default", route });
      await flush();
      expect(shell.error, route).toBeNull();
      const screen = shell.querySelector(tag);
      expect(screen, route).not.toBeNull();
      expect(screen?.getAttribute("data-route")).toBe(route);
      expect(screen?.getAttribute("data-layout")).toBe("compact");
      expect(screen?.querySelector("sb-screen-header-phone h1")).not.toBeNull();
      shell.remove();
      await flush();
    }
  });

  it("boots the sync route on the fixture transport with no read of its own (UI-36)", async () => {
    const shell = createShell({ fixture: "default", route: "sync" });
    await flush();
    expect(shell.error).toBeNull();
    const screen = shell.querySelector("sb-screen-sync");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("sync");
    expect(screen?.getAttribute("data-layout")).toBe("compact");
    expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.sync.title")
    );
    // A direct mount carries no provider context (issue 657): the unscoped
    // page draws every connection in SYNC_PROVIDERS order under the
    // DESTINATIONS overline.
    expect(screen?.hasAttribute("provider")).toBe(false);
    for (const destination of ["intervals", "strava", "garmin"]) {
      const section = screen?.querySelector<HTMLElement>(
        `section.sb-screen-sync__provider[data-destination="${destination}"]`
      );
      expect(section).not.toBeNull();
      expect(section?.hidden).toBe(false);
    }
    expect(
      screen?.querySelector<HTMLElement>(".sb-screen-sync__destinations-label")?.hidden
    ).toBe(false);
    // The compact header carries the back control; the placeholder mounts no
    // control and calls no sync command.
    const back = screen?.querySelector<HTMLElement>(
      "sb-screen-header-phone .sb-screen-header-phone__back"
    );
    expect(back).not.toBeNull();
    expect(back?.hidden).toBe(false);
  });

  it("opens the shared Sync page scoped to each Settings SYNC row's connection (issue 657)", async () => {
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();
    expect(shell.route).toBe("settings");

    const providers = ["intervals", "strava", "garmin"] as const;
    const labels = {
      intervals: t("screens.sync.destination.intervals"),
      strava: t("screens.sync.destination.strava"),
      garmin: t("screens.sync.destination.garmin")
    };
    for (const provider of providers) {
      const row = shell.querySelector(
        `sb-screen-settings .sb-screen-settings__sync-row[data-destination="${provider}"]`
      );
      expect(row).not.toBeNull();
      click(row);
      await flush();
      await flush();
      expect(shell.route).toBe("sync");
      const screen = shell.querySelector("sb-screen-sync");
      expect(screen).not.toBeNull();
      expect(screen?.getAttribute("provider")).toBe(provider);
      // The title names the connection; the DESTINATIONS overline is gone.
      expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(labels[provider]);
      expect(
        screen?.querySelector<HTMLElement>(".sb-screen-sync__destinations-label")?.hidden
      ).toBe(true);
      // Only that connection's section is drawn; the other two stay hidden.
      for (const other of providers) {
        const section = screen?.querySelector<HTMLElement>(
          `section.sb-screen-sync__provider[data-destination="${other}"]`
        );
        expect(section).not.toBeNull();
        expect(section?.hidden).toBe(other !== provider);
      }
      // The state line is that connection's own state word.
      const sectionState = screen?.querySelector(
        `section.sb-screen-sync__provider[data-destination="${provider}"] .sb-screen-sync__destination-state`
      )?.textContent;
      expect(screen?.querySelector(".sb-screen-sync__state-line")?.textContent).toBe(sectionState);
      // The queue is that connection's own: the queued Intervals.icu ride on
      // the Intervals.icu page, the Garmin import row on the Garmin page.
      expect(screen?.querySelectorAll("sb-queue-row[data-ride-id]")).toHaveLength(
        provider === "intervals" ? 1 : 0
      );
      expect(screen?.querySelectorAll("sb-queue-row.sb-screen-sync__garmin-row")).toHaveLength(
        provider === "garmin" ? 1 : 0
      );
      // Back returns to Settings.
      click(screen?.querySelector("sb-screen-header-phone .sb-screen-header-phone__back") ?? null);
      await flush();
      await flush();
      expect(shell.route).toBe("settings");
    }
  });

  it("treats an unknown provider word on the sync action as the unscoped page (issue 657)", async () => {
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    shell.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: "openSync", route: "sync", provider: "bogus" },
        bubbles: true
      })
    );
    await flush();
    await flush();
    expect(shell.route).toBe("sync");
    const screen = shell.querySelector("sb-screen-sync");
    expect(screen?.hasAttribute("provider")).toBe(false);
    expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.sync.title")
    );
    for (const destination of ["intervals", "strava", "garmin"]) {
      const section = screen?.querySelector<HTMLElement>(
        `section.sb-screen-sync__provider[data-destination="${destination}"]`
      );
      expect(section?.hidden).toBe(false);
    }
  });

  it("walks the 3 + 1 entry: pre-ride check → pair → back to the re-read check (UI-33)", async () => {
    const inner = createFixtureTransport("default");
    const preRide = structuredClone(preRideCheckFixture) as unknown as PreRideDto;
    const hrLine: DeviceLineDto = {
      id: "ble:hr",
      name: "Garmin HRM",
      role: "heartRate",
      state: "ready",
      control: false,
      simulation: false,
      resistance: false,
      power: false,
      cadence: false,
      heartRate: true,
      speed: false,
      missingCharacteristics: [],
      readOnlyReason: null,
      contention: null,
      connectionLimit: null,
      ready: true
    };
    const calls: string[] = [];
    let paired = false;
    const transport: Transport = (command, args) => {
      calls.push(command);
      if (command === "pre_ride_check") {
        const dto = structuredClone(preRide) as PreRideDto;
        if (paired) {
          dto.devices = [...dto.devices, hrLine];
          dto.missingMetrics = [];
        } else {
          dto.missingMetrics = ["heartRate"];
        }
        return Promise.resolve(dto);
      }
      if (command === "scan_devices") {
        return Promise.resolve({
          devices: [
            {
              id: "ble:hr",
              name: "Garmin HRM",
              kind: "heartRate",
              controllable: false,
              paired: false,
              ready: false
            }
          ]
        });
      }
      if (command === "pair_device") {
        paired = true;
        const devices = structuredClone(devicesStateFixture) as unknown as DevicesDto;
        devices.devices.push({
          line: hrLine,
          kind: "heartRate",
          signal: "good",
          sensor: { batteryPercent: null, bodyLocation: null }
        });
        return Promise.resolve(devices);
      }
      return inner(command, args);
    };
    setTransport(transport);

    const shell = createShell({ route: "preRide" });
    await flush(40);
    const line = shell.querySelector<HTMLButtonElement>(
      ".sb-screen-pre-ride-check__missing-line"
    );
    expect(line?.getAttribute("data-metric")).toBe("heartRate");

    click(line);
    await flush(40);
    expect(shell.route).toBe("pair");
    const pair = shell.querySelector("sb-screen-pair");
    expect(pair).not.toBeNull();
    // The pair surface was entered from preRide (the shell passes the origin).
    const tile = pair?.querySelector<HTMLElement>(
      '.sb-screen-pair__device[data-device-id="ble:hr"]'
    );
    expect(tile).not.toBeNull();

    // The heart-rate sensor pairs directly (no confirm sheet) and the shell
    // returns to the pre-ride check, which re-reads pre_ride_check.
    click(tile?.querySelector("sb-list-tile") ?? null);
    await flush(60);
    expect(shell.route).toBe("preRide");
    expect(shell.querySelector("sb-screen-pre-ride-check")).not.toBeNull();
    expect(shell.querySelectorAll(".sb-screen-pre-ride-check__missing-line")).toHaveLength(0);
    expect(
      shell.querySelector(".sb-screen-pre-ride-check__device-list")?.textContent
    ).toContain("Garmin HRM");
    expect(calls.filter((command) => command === "pre_ride_check")).toHaveLength(2);
    expect(calls).toContain("scan_devices");
    expect(calls).toContain("pair_device");
    shell.remove();
    await flush();
  });

  it("opens the settings route from the Home gear and returns to Home on back", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();

    click(shell.querySelector("sb-screen-home sb-screen-header-phone .sb-screen-header-phone__action"));
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();

    click(shell.querySelector("sb-screen-settings sb-screen-header-phone .sb-screen-header-phone__back"));
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
  });

  it("backs from settings to home from every origin — pair, devices and history via the tab-bar nav (issue 510)", async () => {
    // The tab bar and the NavRail both emit `{ name: "nav", item }`; the shell
    // answers them in one handler. Entering Settings from the Pair surface
    // ("Add device") used to pin `pair` as the settings origin, so Back landed
    // on the Pair surface; the route table's static edge is home.
    const shell = createShell({ fixture: "default", route: "pair" });
    await flush();
    expect(shell.querySelector("sb-screen-pair")).not.toBeNull();
    const nav = (item: string): void => {
      shell.dispatchEvent(
        new CustomEvent("sb-action", { detail: { name: "nav", item }, bubbles: true })
      );
    };

    for (const origin of ["pair", "devices", "history"]) {
      if (shell.route !== origin) {
        nav(origin);
        await flush();
      }
      expect(shell.route).toBe(origin);
      nav("settings");
      await flush();
      expect(shell.route).toBe("settings");
      expect(shell.querySelector("sb-screen-settings")).not.toBeNull();

      click(
        shell.querySelector(
          "sb-screen-settings sb-screen-header-phone .sb-screen-header-phone__back"
        )
      );
      await flush();
      expect(shell.route).toBe("home");
      expect(shell.querySelector("sb-screen-home")).not.toBeNull();
    }
    shell.remove();
    await flush();
  });

  it("drops the separate detail route: the viewport keeps no detail path", async () => {
    // A stored ride is opened on the summary route (see the History-row tests
    // above and below); the former `detail` route is not a route any more.
    const shell = createShell({ fixture: "default" });
    await flush();
    shell.navigate("detail" as "home");
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-ride-detail")).toBeNull();
    shell.remove();
    await flush();
  });

  it("opens the diagnostics screen from the Settings card and returns to Settings, or home on a direct boot (UI-45)", async () => {
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();
    const cardAction = shell.querySelector(
      "sb-screen-settings .sb-screen-settings__diagnostics"
    );
    expect(cardAction).not.toBeNull();
    click(cardAction);
    await flush();
    await flush();
    expect(shell.route).toBe("diagnostics");
    const screen = shell.querySelector("sb-screen-diagnostics");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("diagnostics");
    expect(screen?.getAttribute("data-layout")).toBe("compact");
    expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.diagnostics.title")
    );
    expect(
      screen?.querySelector(".sb-screen-diagnostics__build .sb-screen-diagnostics__row-value")
        ?.textContent
    ).toBe("0.1.17");
    expect(screen?.querySelectorAll(".sb-screen-diagnostics__cap")).toHaveLength(5);

    // Back returns to the origin — Settings.
    click(screen?.querySelector("sb-screen-header-phone .sb-screen-header-phone__back") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();

    // A direct boot has no origin: back falls back to home.
    const direct = createShell({ fixture: "default", route: "diagnostics" });
    await flush();
    await flush();
    expect(direct.querySelector("sb-screen-diagnostics")).not.toBeNull();
    click(
      direct.querySelector("sb-screen-diagnostics sb-screen-header-phone .sb-screen-header-phone__back")
    );
    await flush();
    await flush();
    expect(direct.route).toBe("home");
    direct.remove();
    shell.remove();
    await flush();
  });

  it("opens the setup screen from the Settings card and returns to Settings, or home on a direct boot (UI-47)", async () => {
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();
    const cardAction = shell.querySelector(
      "sb-screen-settings .sb-screen-settings__setup"
    );
    expect(cardAction).not.toBeNull();
    click(cardAction);
    await flush();
    await flush();
    expect(shell.route).toBe("setup");
    const screen = shell.querySelector("sb-screen-setup");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("setup");
    expect(screen?.getAttribute("data-layout")).toBe("compact");
    expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.setup.title")
    );
    // The default fixture is the Linux laptop (Q47 = a): no permission rows,
    // no permission block — the athlete block and Continue only.
    expect(screen?.querySelector(".sb-screen-setup__permissions")).not.toBeNull();
    expect((screen?.querySelector(".sb-screen-setup__permissions") as HTMLElement).hidden).toBe(true);
    expect((screen?.querySelector(".sb-screen-setup__purpose") as HTMLElement).hidden).toBe(true);
    expect(screen?.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(0);
    expect(screen?.querySelector(".sb-screen-setup__ftp sb-stepper")).not.toBeNull();
    expect(screen?.querySelector(".sb-screen-setup__max-hr .sb-stepper__input")).not.toBeNull();

    // The compact header has no back chevron (08 Setup draws none); the
    // bottom bar carries `Back`, which follows the origin — Settings.
    expect(
      (screen?.querySelector(".sb-screen-header-phone__back") as HTMLButtonElement | null)?.hidden ??
        true
    ).toBe(true);
    click(screen?.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();

    // A direct boot has no origin: back falls back to home.
    const direct = createShell({ fixture: "default", route: "setup" });
    await flush();
    await flush();
    expect(direct.querySelector("sb-screen-setup")).not.toBeNull();
    click(
      direct.querySelector("sb-screen-setup sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary")
    );
    await flush();
    await flush();
    expect(direct.route).toBe("home");
    direct.remove();
    shell.remove();
    await flush();
  });

  it("jumps from a permission-caused cluster error to the Setup permission rows and re-reads cluster_state on the way back (issue 493)", async () => {
    const { calls, transport } = spyTransport("cluster-permission");
    setTransport(transport);
    const shell = createShell({ route: "settings" });
    await flush();
    await flush();

    click(
      shell.querySelector(
        "sb-screen-settings .sb-screen-settings__cluster"
      )
    );
    await flush();
    await flush();
    expect(shell.route).toBe("cluster");

    const cluster = shell.querySelector("sb-screen-cluster");
    expect(cluster?.getAttribute("data-phase")).toBe("error");
    const jump = cluster?.querySelector<HTMLElement>(".sb-screen-cluster__permissions");
    expect(jump?.hidden).toBe(false);
    // The jump's own action: the screen re-emits it carrying the `setup` route
    // and the shell follows it.
    click(jump ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("setup");

    // The Setup screen's own permission rows are the destination (no copy).
    const setup = shell.querySelector("sb-screen-setup");
    expect(setup?.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(3);

    // A denied row's `Open settings` asks the core and re-reads `setup_state`
    // (UI-51) — the fixture grants nothing, the row stays denied.
    click(setup?.querySelector(".sb-screen-setup__permission-settings") ?? null);
    await flush();
    await flush();
    expect(calls).toContain("open_permission_settings");

    // Back returns to the cluster screen (setup's own origin), which mounts
    // fresh and re-reads the cluster state (`cluster_scan`, issue 499).
    const reads = (command: string): boolean =>
      command === "cluster_state" || command === "cluster_scan";
    const before = calls.filter(reads).length;
    click(setup?.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("cluster");
    expect(calls.filter(reads).length).toBeGreaterThan(before);

    // The cluster screen kept its own origin (Settings): returning from setup
    // is not a new origin.
    click(shell.querySelector("sb-screen-cluster .sb-screen-header-phone__back"));
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    shell.remove();
    await flush();
  });

  it("boots into the setup step on a fresh store, completes it and leaves for Home; a second start skips it (UI-47)", async () => {
    const fixture = createFixtureTransport("first-run");
    const calls: { command: string; args: Record<string, unknown> | undefined }[] = [];
    setTransport((command, args) => {
      calls.push({ command, args });
      return fixture(command, args);
    });

    const shell = createShell();
    await flush();
    await flush();
    expect(shell.route).toBe("setup");
    expect(shell.querySelector("sb-screen-setup")).not.toBeNull();
    expect(calls.map((call) => call.command)).toContain("setup_state");

    // `Continue` calls `complete_setup` with the athlete block (fresh store:
    // the 200 W default and no max HR) and leaves setup for Home.
    click(shell.querySelector("sb-screen-setup sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    await flush();
    const complete = calls.filter((call) => call.command === "complete_setup");
    expect(complete).toHaveLength(1);
    expect(complete[0]?.args).toEqual({ ftpW: 200, maxHrBpm: null, maxHrSource: null });
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
    expect(shell.querySelector("sb-screen-setup")).toBeNull();
    shell.remove();
    await flush();

    // A second start (the first run is done now) does not open setup again.
    const second = createShell();
    await flush();
    await flush();
    expect(second.route).toBe("home");
    expect(second.querySelector("sb-screen-home")).not.toBeNull();
    expect(second.querySelector("sb-screen-setup")).toBeNull();
    second.remove();
    await flush();
  });

  it("boots the audit log route on the fixture transport (UI-39)", async () => {
    const shell = createShell({ fixture: "default", route: "audit" });
    await flush();
    const screen = shell.querySelector("sb-screen-audit-log");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("audit");
    expect(screen?.getAttribute("data-layout")).toBe("compact");
    expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.auditLog.title")
    );
    // The whole log is read (no ride context) and the two audit rows render.
    expect(screen?.querySelector(".sb-screen-audit-log__count")?.textContent).toBe("2 entries");
    expect(screen?.querySelectorAll(".sb-screen-audit-log__list .sb-screen-audit-log__row")).toHaveLength(
      2
    );
    // A direct boot is entered from the shell's opening route: back goes home.
    screen?.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(shell.route).toBe("home");
  });

  it("opens the summary as a past ride from a phone History row and returns to History (UI-28)", async () => {
    const { calls, transport } = spyTransport();
    setTransport(transport);
    const shell = createShell({ route: "history" });
    await flush();
    await flush();

    const row = shell.querySelector<HTMLElement>(".sb-screen-history__row[data-ride-id]");
    expect(row).not.toBeNull();
    const rideId = row?.getAttribute("data-ride-id") ?? "";
    expect(rideId).not.toBe("");
    click(row);
    await flush();
    await flush();
    await flush();

    expect(shell.route).toBe("summary");
    const past = shell.querySelector("sb-screen-summary");
    expect(past?.getAttribute("data-mode")).toBe("historical");
    expect(past?.getAttribute("data-ride-id")).toBe(rideId);
    expect(past?.getAttribute("data-route")).toBe("summary");
    expect(calls).toContain("ride_detail");
    expect(calls).not.toContain("ride_summary");
    // No Quit / Done band on the past ride: Back is the one control.
    expect(past?.querySelector("sb-button-primary")).toBeNull();
    expect(past?.querySelector("sb-button-secondary")?.textContent?.trim()).toBe("Back");

    click(past?.querySelector("sb-button-secondary") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("history");
    expect(shell.querySelector("sb-screen-history")).not.toBeNull();

    // The live summary keeps reading ride_summary: the ride context is
    // dropped when the past-ride route is left.
    const before = calls.length;
    shell.navigate("summary");
    await flush();
    await flush();
    const live = shell.querySelector("sb-screen-summary");
    expect(live?.getAttribute("data-mode")).toBe("live");
    expect(live?.querySelector("sb-button-primary")?.textContent?.trim()).toBe("Done");
    expect(calls.slice(before)).toContain("ride_summary");
    expect(calls.slice(before)).not.toContain("ride_detail");
    shell.remove();
    await flush();
  });

  it("opens the audit log for one ride from the ride details upload facts (UI-39)", async () => {
    const { calls, transport } = spyTransport("synced");
    setTransport(transport);
    const shell = createShell({ route: "history" });
    await flush();
    await flush();
    const row = shell.querySelector<HTMLElement>(".sb-screen-history__row[data-ride-id='ride-synced']");
    expect(row).not.toBeNull();
    click(row);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("summary");

    const rideLogRow = shell.querySelector<HTMLElement>(".sb-screen-summary__ride-log-row");
    expect(rideLogRow?.querySelector(".sb-screen-summary__ride-log-facts")?.textContent).toContain(
      "remote 8f3c2a1"
    );
    const link = shell.querySelector<HTMLButtonElement>(".sb-screen-summary__ride-log-audit");
    expect(link).not.toBeNull();
    click(link);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("audit");
    const screen = shell.querySelector("sb-screen-audit-log");
    expect(screen?.getAttribute("data-mode")).toBe("ride");
    expect(screen?.getAttribute("data-ride-id")).toBe("ride-synced");
    expect(shell.querySelector(".sb-screen-audit-log__count")?.textContent).toBe("6 entries");
    // The per-ride read asks the core for that ride's rows.
    expect(calls).toContain("sync_audit");
    // Back returns to the ride summary it was opened from.
    screen?.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    await flush();
    expect(shell.route).toBe("summary");
    shell.remove();
    await flush();
  });

  it("renders the phone tab bar on Home (home active) and History (history active)", async () => {
    const homeShell = createShell({ fixture: "default" });
    await flush();
    const homeBar = homeShell.querySelector("sb-tab-bar");
    expect(homeBar).not.toBeNull();
    expect(homeBar?.getAttribute("active")).toBe("home");
    expect(homeShell.querySelectorAll("sb-tab-bar .sb-tab-bar__slot")).toHaveLength(4);
    homeShell.remove();
    await flush();

    const historyShell = createShell({ fixture: "default", route: "history" });
    await flush();
    const historyBar = historyShell.querySelector("sb-screen-history sb-tab-bar");
    expect(historyBar).not.toBeNull();
    expect(historyBar?.getAttribute("active")).toBe("history");
    // The laptop composition has no phone tab bar.
    expect(historyShell.querySelector("sb-screen-settings sb-tab-bar")).toBeNull();
  });

  it("routes the phone tab bar: History → history, Workouts → choose, Home → home", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();

    click(shell.querySelector("sb-tab-bar .sb-tab-bar__slot[data-item='history']"));
    await flush();
    expect(shell.route).toBe("history");
    expect(shell.querySelector("sb-screen-history sb-tab-bar")).not.toBeNull();

    click(shell.querySelector("sb-tab-bar .sb-tab-bar__slot[data-item='workouts']"));
    await flush();
    expect(shell.route).toBe("choose");
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
    // ISSUE-458: Workouts mounts the same phone tab bar, its slot active.
    const chooseBar = shell.querySelector("sb-screen-choose-workout sb-tab-bar");
    expect(chooseBar?.getAttribute("active")).toBe("workouts");
    expect(chooseBar?.querySelectorAll(".sb-tab-bar__slot")).toHaveLength(4);

    // Back to Home through the route table, then Home from the bar's history.
    shell.navigate("home");
    await flush();
    click(shell.querySelector("sb-tab-bar .sb-tab-bar__slot[data-item='history']"));
    await flush();
    click(shell.querySelector("sb-tab-bar .sb-tab-bar__slot[data-item='home']"));
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home sb-tab-bar")).not.toBeNull();
  });

  it("opens the ride-start screen from the Ride tab when no ride is active — no ride starts yet", async () => {
    const { calls, transport } = spyTransport();
    setTransport(transport);
    const shell = createShell();
    await flush();
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();

    click(shell.querySelector("sb-tab-bar .sb-tab-bar__slot[data-item='ride']"));
    await flush();
    // No start command runs: the Ride slot opens the ride-start screen (v0.1.6)
    // with the two options, and a ride starts only from an explicit choice.
    expect(calls).not.toContain("start_free_ride");
    expect(calls).not.toContain("go");
    expect(shell.route).toBe("rideStart");
    const start = shell.querySelector("sb-screen-ride-start");
    expect(start).not.toBeNull();
    expect(start?.querySelector("sb-tab-bar")?.getAttribute("active")).toBe("ride");
    expect(start?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.rideStart.title")
    );
    expect(shell.querySelector("sb-screen-workout")).toBeNull();

    // Choose workout opens the library the screen promised.
    click(
      start?.querySelector(
        ".sb-screen-ride-start [data-option='chooseWorkout'] sb-button-primary"
      ) ?? null
    );
    await flush();
    expect(shell.route).toBe("choose");
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
    expect(calls).not.toContain("start_free_ride");
  });

  it("opens the free-ride start step from the ride-start screen and starts only after 5 s", async () => {
    vi.useFakeTimers();
    const { calls, transport } = spyTransport();
    setTransport(transport);
    const shell = createShell({ route: "rideStart" });
    await flush();
    expect(shell.route).toBe("rideStart");
    expect(shell.querySelector("sb-screen-ride-start")).not.toBeNull();

    // Free ride opens the step — it never calls `start_free_ride` itself.
    click(
      shell.querySelector(
        ".sb-screen-ride-start [data-option='freeRide'] sb-button-secondary"
      )
    );
    await flush();
    expect(calls).not.toContain("start_free_ride");
    expect(shell.route).toBe("freeRideStart");
    expect(shell.querySelector("sb-screen-free-ride-start")).not.toBeNull();
    expect(shell.querySelector("sb-screen-workout")).toBeNull();

    // Start runs the visible countdown; 4 999 ms is still short of the launch.
    click(shell.querySelector("sb-screen-free-ride-start sb-button-primary"));
    await flush();
    await vi.advanceTimersByTimeAsync(4999);
    await flush();
    expect(calls).not.toContain("start_free_ride");
    expect(shell.route).toBe("freeRideStart");

    // At exactly 5 000 ms `start_free_ride` runs once and the workout opens.
    await vi.advanceTimersByTimeAsync(1);
    await flush();
    await flush();
    expect(calls.filter((command) => command === "start_free_ride")).toHaveLength(1);
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(shell.querySelector("sb-screen-free-ride-start")).toBeNull();
  });

  it("cancels a running free-ride countdown on back and returns to the ride-start screen", async () => {
    vi.useFakeTimers();
    const { calls, transport } = spyTransport();
    setTransport(transport);
    const shell = createShell({ route: "rideStart" });
    await flush();
    click(
      shell.querySelector(
        ".sb-screen-ride-start [data-option='freeRide'] sb-button-secondary"
      )
    );
    await flush();
    click(shell.querySelector("sb-screen-free-ride-start sb-button-primary"));
    await flush();
    await vi.advanceTimersByTimeAsync(2000);
    await flush();
    expect(shell.querySelector("sb-screen-free-ride-start")?.getAttribute("data-state")).toBe(
      "counting"
    );

    click(
      shell.querySelector(
        "sb-screen-free-ride-start sb-screen-header-phone .sb-screen-header-phone__back"
      )
    );
    await flush();
    expect(shell.route).toBe("rideStart");
    expect(shell.querySelector("sb-screen-ride-start")).not.toBeNull();

    // The aborted countdown never fires its launch.
    await vi.advanceTimersByTimeAsync(10_000);
    await flush();
    expect(calls).not.toContain("start_free_ride");
    expect(shell.route).toBe("rideStart");
  });

  it("opens the free-ride step from Home (back goes home) and falls back to rideStart on a direct boot", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();
    click(shell.querySelector("sb-screen-home .sb-screen-home__actions > sb-button-secondary"));
    await flush();
    expect(shell.route).toBe("freeRideStart");
    expect(shell.querySelector("sb-screen-free-ride-start")).not.toBeNull();

    click(
      shell.querySelector(
        "sb-screen-free-ride-start sb-screen-header-phone .sb-screen-header-phone__back"
      )
    );
    await flush();
    expect(shell.route).toBe("home");
    shell.remove();
    await flush();

    // A direct `?route=freeRideStart` boot remembers Home as its origin (the
    // shell's start route); once the shell is detached and re-attached the
    // origin is dropped and back falls back to the ride-start screen.
    const direct = createShell({ fixture: "default", route: "freeRideStart" });
    await flush();
    expect(direct.querySelector("sb-screen-free-ride-start")).not.toBeNull();
    direct.remove();
    await flush();
    document.body.append(direct);
    await flush();
    expect(direct.route).toBe("freeRideStart");
    expect(direct.querySelector("sb-screen-free-ride-start")).not.toBeNull();
    direct.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(direct.route).toBe("rideStart");
    expect(direct.querySelector("sb-screen-ride-start")).not.toBeNull();
  });

  it("returns to the running ride from the Ride tab once a ride is active", async () => {
    const { calls, transport } = spyTransport();
    setTransport(transport);
    const shell = createShell();
    await flush();

    // Start the ride the only way there is: chooser → preRide → GO.
    click(shell.querySelector("sb-screen-home sb-button-primary"));
    await flush();
    click(shell.querySelector("sb-screen-choose-workout .sb-screen-choose-workout__row sb-list-tile"));
    await flush();
    click(shell.querySelector("sb-screen-choose-workout .sb-screen-choose-workout__detail sb-button-primary"));
    await flush();
    click(shell.querySelector("sb-screen-pre-ride-check sb-button-primary"));
    await flush();
    expect(shell.route).toBe("workout");
    const startsAfterGo = calls.filter((command) => command === "go").length;
    expect(startsAfterGo).toBe(1);

    shell.navigate("home");
    await flush();
    click(shell.querySelector("sb-tab-bar .sb-tab-bar__slot[data-item='ride']"));
    await flush();
    // The active ride is reopened without a second start command.
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(calls.filter((command) => command === "go")).toHaveLength(startsAfterGo);
    expect(calls).not.toContain("start_free_ride");
  });

  it("routes the nav item devices to the devices route (UI-32)", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();
    expect(shell.route).toBe("home");

    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "nav", item: "devices" }, bubbles: true })
    );
    await flush();
    expect(shell.route).toBe("devices");
    // ISSUE-234: below the wide breakpoint the devices route mounts the
    // compact Pair surface (the same screen Settings routes to on compact).
    const screen = shell.querySelector("sb-screen-pair");
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute("data-route")).toBe("devices");
    expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.pair.title")
    );

    // The devices route's back edge is home (compact back chevron).
    click(shell.querySelector("sb-screen-pair sb-screen-header-phone .sb-screen-header-phone__back"));
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
  });

  it("ignores an unknown nav item without leaving the current route", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();
    expect(shell.route).toBe("home");

    shell.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: "nav", item: "something-else" },
        bubbles: true
      })
    );
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
  });

  it("opens the Pair device surface from the Settings entry and returns to the origin (UI-32)", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();

    shell.navigate("settings");
    await flush();
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();

    // The Settings Devices card's action (UI-35) navigates with a routed
    // sb-action; the shell only needs the route in the detail.
    shell.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: "openPair", route: "pair" },
        bubbles: true
      })
    );
    await flush();
    expect(shell.route).toBe("pair");
    const pair = shell.querySelector("sb-screen-pair");
    expect(pair).not.toBeNull();
    expect(pair?.getAttribute("data-route")).toBe("pair");
    expect(pair?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.pair.title")
    );

    // Back returns to the route pair was entered from — settings.
    click(pair?.querySelector("sb-screen-header-phone .sb-screen-header-phone__back") ?? null);
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();

    // From another origin (devices) back returns there, too.
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "nav", item: "devices" }, bubbles: true })
    );
    await flush();
    expect(shell.route).toBe("devices");
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "addDevice", route: "pair" }, bubbles: true })
    );
    await flush();
    expect(shell.route).toBe("pair");
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(shell.route).toBe("devices");
    expect(shell.querySelector("sb-screen-pair")?.getAttribute("data-route")).toBe("devices");

    // A direct boot into pair has no origin: back falls back to home.
    shell.remove();
    await flush();
    const direct = createShell({ fixture: "default", route: "pair" });
    await flush();
    expect(direct.querySelector("sb-screen-pair")).not.toBeNull();
    direct.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(direct.route).toBe("home");
    expect(direct.querySelector("sb-screen-home")).not.toBeNull();
  });

  it("opens the sync surface from the Settings Sync card and returns to the origin (UI-36, issue 344)", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();

    // Home → gear → Settings, so Settings' own origin is home.
    click(shell.querySelector("sb-screen-home sb-screen-header-phone .sb-screen-header-phone__action"));
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();

    // The Sync card is the real entry into the sync surface: each SYNC row's
    // action carries the routed `{ name: "openSync", route: "sync", provider }`
    // (issue 657), so the shared Sync page opens scoped to that connection.
    const syncCardAction = shell.querySelector(
      "sb-screen-settings .sb-screen-settings__sync-row"
    );
    expect(syncCardAction).not.toBeNull();
    click(syncCardAction ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("sync");
    const sync = shell.querySelector("sb-screen-sync");
    expect(sync).not.toBeNull();
    expect(sync?.getAttribute("data-route")).toBe("sync");
    expect(sync?.getAttribute("provider")).toBe("intervals");
    expect(sync?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.sync.destination.intervals")
    );

    // Back returns to the route sync was entered from — settings.
    click(sync?.querySelector("sb-screen-header-phone .sb-screen-header-phone__back") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();

    // The second back returns home (the route table's static edge for
    // Settings, issue 510), never back into sync (issue 344).
    click(
      shell.querySelector(
        "sb-screen-settings sb-screen-header-phone .sb-screen-header-phone__back"
      )
    );
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();

    // A direct boot into sync has no origin: back falls back to home.
    shell.remove();
    await flush();
    const direct = createShell({ fixture: "default", route: "sync" });
    await flush();
    expect(direct.querySelector("sb-screen-sync")).not.toBeNull();
    direct.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(direct.route).toBe("home");
    expect(direct.querySelector("sb-screen-home")).not.toBeNull();
  });
});

describe("app shell session_state poll", () => {
  it("polls every 100 ms only on the workout route and stops when the route is left", async () => {
    vi.useFakeTimers();
    const { calls, transport } = spyTransport();
    setTransport(transport);

    const shell = createShell({ route: "home" });
    await flush();
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS * 5);
    expect(sessionCalls(calls)).toBe(0);

    shell.navigate("workout");
    await flush();
    expect(sessionCalls(calls)).toBe(1);

    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS - 1);
    expect(sessionCalls(calls)).toBe(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(sessionCalls(calls)).toBe(2);
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS * 3);
    expect(sessionCalls(calls)).toBe(5);

    shell.navigate("summary");
    await flush();
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS * 5);
    expect(sessionCalls(calls)).toBe(5);
  });

  it("starts polling when the shell boots straight into the workout route", async () => {
    vi.useFakeTimers();
    const { calls, transport } = spyTransport();
    setTransport(transport);

    const shell = createShell({ route: "workout" });
    await flush();
    expect(screen(shell, "sb-screen-workout")).toBe(true);
    expect(sessionCalls(calls)).toBe(1);

    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    expect(sessionCalls(calls)).toBe(2);
  });

  it("stops polling on unmount", async () => {
    vi.useFakeTimers();
    const { calls, transport } = spyTransport();
    setTransport(transport);

    const shell = createShell({ route: "workout" });
    await flush();
    expect(sessionCalls(calls)).toBe(1);

    shell.remove();
    await flush();
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS * 5);
    expect(sessionCalls(calls)).toBe(1);
  });

  it("stops polling when the session is no longer running", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    const sample = (await fixture("session_state")) as SessionStateDto;
    const calls: string[] = [];
    setTransport((command, args) => {
      calls.push(command);
      if (command === "session_state") return Promise.resolve({ ...sample, state: "idle" });
      return fixture(command, args);
    });

    const shell = createShell({ route: "workout" });
    await flush();
    expect(sessionCalls(calls)).toBe(1);

    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS * 5);
    expect(sessionCalls(calls)).toBe(1);
    expect(shell.error).toBeNull();

    // an unrelated re-render does not restart the stopped poll
    shell.theme = "light";
    await flush();
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS * 2);
    expect(sessionCalls(calls)).toBe(1);
  });

  it("delivers each polled SessionStateDto to the workout screen's update()", async () => {
    vi.useFakeTimers();
    const { transport } = spyTransport();
    setTransport(transport);

    const updates: unknown[] = [];
    const original = SCREENS.workout;
    SCREENS.workout = {
      mount(): void {},
      update(dto: unknown): void {
        updates.push(dto);
      },
      unmount(): void {}
    };

    try {
      const shell = createShell({ route: "workout" });
      await flush();
      expect(updates).toHaveLength(1);
      await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
      expect(updates).toHaveLength(2);
      expect((updates[0] as SessionStateDto).state).toBe("running");
      expect(shell.error).toBeNull();
    } finally {
      SCREENS.workout = original;
    }
  });

  it("keeps the ride and its last snapshot when one poll fails, and recovers on the next tick (issue 287)", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    let failuresLeft = 0;
    setTransport((command, args) => {
      calls.push(command);
      if (command === "session_state" && failuresLeft > 0) {
        failuresLeft -= 1;
        return Promise.reject({ message: "bridge lost", retryable: false });
      }
      return fixture(command, args);
    });

    const shell = createShell({ route: "workout" });
    await flush();
    const ride = (): (HTMLElement & { dto: SessionStateDto | null }) | null =>
      shell.querySelector("sb-screen-workout");
    expect(ride()?.dto?.state).toBe("running");

    // One dropped reply is transport noise: never the shell error screen, the
    // last snapshot stays painted and no warning is shown for a single miss.
    failuresLeft = 1;
    const before = sessionCalls(calls);
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(sessionCalls(calls)).toBe(before + 1);
    expect(shell.error).toBeNull();
    expect(errorView(shell)?.hidden).toBe(true);
    expect(screen(shell, "sb-screen-workout")).toBe(true);
    expect(ride()?.dto?.state).toBe("running");
    expect(shell.querySelector("sb-screen-workout sb-notice")).toBeNull();

    // The next tick retries and succeeds: the poll runs on normally.
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(sessionCalls(calls)).toBe(before + 2);
    expect(shell.error).toBeNull();
    expect(screen(shell, "sb-screen-workout")).toBe(true);
    expect(ride()?.dto?.state).toBe("running");
  });

  it("warns in the ride after N consecutive failed polls and clears the warning when a poll succeeds (issue 287)", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    let failing = false;
    setTransport((command, args) => {
      calls.push(command);
      if (command === "session_state" && failing) {
        return Promise.reject({ message: "bridge lost", retryable: false });
      }
      return fixture(command, args);
    });

    const shell = createShell({ route: "workout" });
    await flush();
    expect(shell.querySelector("sb-screen-workout sb-notice")).toBeNull();

    failing = true;
    for (let i = 0; i < POLL_FAILURE_THRESHOLD - 1; i += 1) {
      await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
      await flush();
      // Below the threshold a failed poll stays silent.
      expect(shell.querySelector("sb-screen-workout sb-notice")).toBeNull();
    }
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();

    // N in a row: the ride stays mounted (never the error screen) and the
    // reserved notice box carries the warning.
    expect(shell.error).toBeNull();
    expect(errorView(shell)?.hidden).toBe(true);
    expect(shell.route).toBe("workout");
    expect(screen(shell, "sb-screen-workout")).toBe(true);
    const warning = shell.querySelector("sb-screen-workout sb-notice");
    expect(warning).not.toBeNull();
    expect(warning?.getAttribute("data-tone")).toBe("warning");
    expect(warning?.querySelector(".sb-notice__label")?.textContent).toBe(
      t("screens.workout.pollError.label")
    );
    expect(warning?.querySelector(".sb-notice__cause")?.textContent).toBe(
      t("screens.workout.pollError.cause")
    );

    // The poll keeps retrying and the warning holds while the failures last.
    const pollsBefore = sessionCalls(calls);
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(sessionCalls(calls)).toBe(pollsBefore + 1);
    expect(shell.querySelector("sb-screen-workout sb-notice")).not.toBeNull();

    // A successful poll clears the warning on its own.
    failing = false;
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(shell.error).toBeNull();
    expect(screen(shell, "sb-screen-workout")).toBe(true);
    expect(shell.querySelector("sb-screen-workout sb-notice")).toBeNull();
  });
});

describe("app shell error state", () => {
  it("renders the error state instead of throwing with no bridge and no fixture", async () => {
    expect(window.__TAURI__).toBeUndefined();
    const shell = createShell();
    await flush();

    expect(shell.error).toEqual({ message: "not running inside the shell", retryable: false });
    expect(screen(shell, "sb-screen-home")).toBe(false);
    expect(errorView(shell)?.hidden).toBe(false);
    expect(errorTitle(shell)).toBe(t("app.error.title"));
    expect(errorBody(shell)).toContain(t("app.error.body"));
    expect(errorBody(shell)).toContain("not running inside the shell");
  });

  it("retries the boot from the error state's action", async () => {
    const shell = createShell();
    await flush();
    expect(errorView(shell)?.hidden).toBe(false);

    setTransport(createFixtureTransport("default"));
    click(shell.querySelector(".sb-empty-state__action"));
    await flush();

    expect(shell.error).toBeNull();
    expect(errorView(shell)?.hidden).toBe(true);
    expect(screen(shell, "sb-screen-home")).toBe(true);
  });

  it("surfaces an unknown fixture as the error state and never installs a transport", async () => {
    const shell = createShell({ fixture: "nope" });
    await flush();

    expect(shell.error?.message).toContain("unknown fixture: nope");
    expect(errorView(shell)?.hidden).toBe(false);
    await expect(capabilities().catch(toErrorDto)).resolves.toEqual({
      message: "not running inside the shell",
      retryable: false
    });
  });

  it("surfaces an unknown route as the error state", async () => {
    const shell = createShell({ fixture: "default", route: "bogus" });
    await flush();

    expect(shell.error?.message).toContain("unknown route: bogus");
    expect(errorView(shell)?.hidden).toBe(false);
    expect(shell.querySelector("sb-screen-home")).toBeNull();
  });

  it("installs the fixture transport for its own mount only", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();
    expect(screen(shell, "sb-screen-home")).toBe(true);

    shell.remove();
    await flush();
    await expect(capabilities().catch(toErrorDto)).resolves.toEqual({
      message: "not running inside the shell",
      retryable: false
    });
  });

  it("returns to the real bridge when the fixture attribute is removed", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();
    expect(shell.error).toBeNull();

    shell.removeAttribute("fixture");
    await flush();
    expect(shell.error).toEqual({ message: "not running inside the shell", retryable: false });
    expect(errorView(shell)?.hidden).toBe(false);

    shell.setAttribute("fixture", "default");
    await flush();
    expect(shell.error).toBeNull();
    expect(screen(shell, "sb-screen-home")).toBe(true);
  });

  // issue 463 (findings 12-13): the error screen has a visible way out — a
  // Close control in the ISSUE-261 details column that emits `closeError`,
  // clears the error and lands on Home with fresh shell state.
  it("offers a Close control that emits closeError and lands on Home", async () => {
    const shell = createShell();
    await flush();
    const close = shell.querySelector<HTMLElement>(".sb-app-shell__error-close");
    const details = shell.querySelector<HTMLElement>(".sb-app-shell__error-details");
    expect(close).not.toBeNull();
    expect(close?.hidden).toBe(false);
    expect(close?.tagName).toBe("SB-BUTTON-SECONDARY");
    expect(close?.textContent).toBe(t("app.error.close"));
    expect(details?.contains(close ?? null)).toBe(true);

    const acts: unknown[] = [];
    shell.addEventListener("sb-action", (event) => {
      acts.push((event as CustomEvent).detail);
    });
    setTransport(createFixtureTransport("default"));
    click(close);
    expect(acts).toEqual([{ name: "closeError" }]);
    await flush();

    expect(shell.error).toBeNull();
    expect(shell.route).toBe("home");
    expect(errorView(shell)?.hidden).toBe(true);
    expect(screen(shell, "sb-screen-home")).toBe(true);
    expect(close?.hidden).toBe(true);
  });

  it("renders the Close control only while the error state is showing", async () => {
    setTransport(createFixtureTransport("default"));
    const shell = createShell();
    await flush();
    expect(shell.error).toBeNull();
    const close = shell.querySelector<HTMLElement>(".sb-app-shell__error-close");
    expect(close).not.toBeNull();
    expect(close?.hidden).toBe(true);
  });
});

describe("app shell error details (ISSUE-261)", () => {
  it("shows a Details toggle that reveals the full error text and closes again", async () => {
    const shell = createShell();
    await flush();

    const toggle = shell.querySelector<HTMLButtonElement>(".sb-app-shell__details-toggle");
    const block = shell.querySelector<HTMLElement>(".sb-app-shell__details-text");
    expect(toggle).not.toBeNull();
    expect(block).not.toBeNull();
    expect(toggle?.tagName).toBe("BUTTON");
    expect(toggle?.type).toBe("button");
    expect(toggle?.textContent).toBe(t("app.error.details"));
    expect(toggle?.getAttribute("aria-expanded")).toBe("false");
    expect(toggle?.getAttribute("aria-controls")).toBe(block?.id ?? "");
    expect(block?.hidden).toBe(true);

    click(toggle);
    expect(toggle?.getAttribute("aria-expanded")).toBe("true");
    expect(toggle?.textContent).toBe(t("app.error.hideDetails"));
    expect(block?.hidden).toBe(false);
    const text = block?.textContent ?? "";
    expect(text).toContain("not running inside the shell");
    expect(text).toContain(`${t("app.error.detailError")}: not running inside the shell`);
    expect(text).toContain(`${t("app.error.detailRetryable")}: ${t("app.error.retryableNo")}`);
    expect(text).toContain(`${t("app.error.detailAction")}: capabilities`);
    expect(text).toContain(`${t("app.error.detailRoute")}: home`);
    expect(text).toContain(`${t("app.error.detailVersion")}: ${APP_VERSION}`);
    expect(text).toMatch(new RegExp(`${t("app.error.detailTime")}: \\d{4}-\\d{2}-\\d{2}T`));

    click(toggle);
    expect(toggle?.getAttribute("aria-expanded")).toBe("false");
    expect(block?.hidden).toBe(true);
  });

  it("names the failing command, the route and the retryable flag", async () => {
    const fixture = createFixtureTransport("default");
    setTransport((command, args) => {
      if (command === "go") {
        return Promise.reject({ message: "unsupported: characteristic not found", retryable: true });
      }
      return fixture(command, args);
    });
    const shell = createShell({ route: "preRide" });
    await flush();
    expect(shell.error).toBeNull();

    click(shell.querySelector("sb-screen-pre-ride-check sb-button-primary"));
    await flush();

    expect(shell.error).toEqual({
      message: "unsupported: characteristic not found",
      retryable: true
    });
    const toggle = shell.querySelector<HTMLButtonElement>(".sb-app-shell__details-toggle");
    click(toggle);
    const text = shell.querySelector(".sb-app-shell__details-text")?.textContent ?? "";
    expect(text).toContain(`${t("app.error.detailError")}: unsupported: characteristic not found`);
    expect(text).toContain(`${t("app.error.detailRetryable")}: ${t("app.error.retryableYes")}`);
    expect(text).toContain(`${t("app.error.detailAction")}: go`);
    expect(text).toContain(`${t("app.error.detailRoute")}: preRide`);
    // PLT-25: a command error after a finished boot carries no stale boot
    // phase lines — the phase trail belongs to a failed start only.
    expect(text).not.toContain(t("app.error.detailPhases"));
  });

  it("closes the details state when the boot is retried", async () => {
    const shell = createShell();
    await flush();
    click(shell.querySelector(".sb-app-shell__details-toggle"));
    expect(
      shell.querySelector(".sb-app-shell__details-toggle")?.getAttribute("aria-expanded")
    ).toBe("true");

    setTransport(createFixtureTransport("default"));
    click(shell.querySelector(".sb-empty-state__action"));
    await flush();
    expect(shell.error).toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error-details")?.hidden).toBe(true);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__details-text")?.hidden).toBe(true);

    // A later failure starts closed again.
    setTransport((command) => Promise.reject({ message: `refused: ${command}`, retryable: false }));
    await shell.boot();
    await flush();
    expect(shell.error?.message).toBe("refused: capabilities");
    expect(
      shell.querySelector(".sb-app-shell__details-toggle")?.getAttribute("aria-expanded")
    ).toBe("false");
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__details-text")?.hidden).toBe(true);
  });

  it("mounts the details container in the shell next to the error view, not inside it", async () => {
    const shell = createShell();
    await flush();
    const details = shell.querySelector(".sb-app-shell__error-details");
    expect(details).not.toBeNull();
    expect(details?.closest("sb-empty-state")).toBeNull();
    expect(details?.parentElement).toBe(shell);
  });
});

describe("app version placement (v0.1.3)", () => {
  it("renders no shell footer and puts the version line at the bottom of Settings", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();

    expect(shell.querySelector("footer.sb-app-shell__footer")).toBeNull();
    expect(shell.querySelector(".sb-app-shell__version")).toBeNull();

    shell.navigate("settings");
    await flush();
    const footer = shell.querySelector<HTMLElement>(".sb-screen-settings__footer");
    expect(footer).not.toBeNull();
    expect(footer?.textContent).toBe(`${t("app.name")} ${t("app.footer.version")} ${APP_VERSION}`);
  });

  it("shows no version line in the error state (no bridge and no fixture)", async () => {
    const shell = createShell();
    await flush();

    expect(shell.error).not.toBeNull();
    expect(shell.querySelector(".sb-app-shell__version")).toBeNull();
    expect(shell.querySelector(".sb-screen-settings__version")).toBeNull();
  });
});

describe("app shell theme and density", () => {
  it("sets data-theme and data-density on the document element and restores them on disconnect", async () => {
    const shell = createShell({ fixture: "default" });
    await flush();
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    expect(document.documentElement.getAttribute("data-density")).toBe("workout");

    shell.theme = "light";
    shell.density = "analysis";
    await flush();
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");
    expect(shell.getAttribute("theme")).toBe("light");
    expect(shell.getAttribute("density")).toBe("analysis");

    shell.remove();
    expect(document.documentElement.getAttribute("data-theme")).toBeNull();
    expect(document.documentElement.getAttribute("data-density")).toBeNull();
  });

  it("takes theme and density from its attributes at connect", async () => {
    const shell = createShell({ fixture: "default", theme: "light", density: "analysis" });
    await flush();
    expect(shell.theme).toBe("light");
    expect(shell.density).toBe("analysis");
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    expect(document.documentElement.getAttribute("data-density")).toBe("analysis");
  });

  it("leaves the safe-area custom properties the phone bridge writes on <html> untouched", async () => {
    // Issue 430: the Android WindowInsets bridge writes the two inset custom
    // properties inline on <html>; booting, navigating and switching the
    // layout must neither clear nor overwrite them.
    document.documentElement.style.setProperty("--sb-inset-top", "32px");
    document.documentElement.style.setProperty("--sb-inset-bottom", "24px");
    try {
      const shell = createShell({ fixture: "default" });
      await flush();
      expect(document.documentElement.style.getPropertyValue("--sb-inset-top")).toBe("32px");
      expect(document.documentElement.style.getPropertyValue("--sb-inset-bottom")).toBe("24px");
      expect(shell.getAttribute("style")).toBeNull();

      shell.navigate("settings");
      await flush();
      expect(document.documentElement.style.getPropertyValue("--sb-inset-top")).toBe("32px");
      expect(document.documentElement.style.getPropertyValue("--sb-inset-bottom")).toBe("24px");
      expect(shell.getAttribute("style")).toBeNull();
    } finally {
      document.documentElement.style.removeProperty("--sb-inset-top");
      document.documentElement.style.removeProperty("--sb-inset-bottom");
    }
  });
});

describe("dev harness query", () => {
  it("reads route and fixture from the query string", () => {
    expect(parseHarness("?route=choose&fixture=default")).toEqual({
      route: "choose",
      fixture: "default"
    });
    expect(parseHarness("?route=preRide")).toEqual({ route: "preRide", fixture: "" });
    expect(parseHarness("?fixture=default&route=workout")).toEqual({
      route: "workout",
      fixture: "default"
    });
    expect(parseHarness("")).toEqual({ route: "", fixture: "" });
  });
});

// ---- small DOM readers ----------------------------------------------------

function screen(shell: SbAppShell, tag: string): boolean {
  return shell.querySelector(tag) !== null;
}

function errorView(shell: SbAppShell): HTMLElement | null {
  return shell.querySelector<HTMLElement>(".sb-app-shell__error");
}

function errorTitle(shell: SbAppShell): string | null | undefined {
  return shell.querySelector(".sb-empty-state__title")?.textContent;
}

function errorBody(shell: SbAppShell): string | null {
  return shell.querySelector(".sb-empty-state__body")?.textContent ?? null;
}

// ---- the Android system back (issue 437) ---------------------------------

/**
 * A fake Tauri event bridge for the Android system back (issue 437): the
 * `app` plugin's `back-button` listener is installed through `setBackBridge`
 * and `press()` is the hardware key / gesture. No Android device runs here.
 */
function fakeSystemBack(): {
  press: () => void;
  registered: () => number;
  unregistered: () => number;
} {
  let handlers: Array<() => void> = [];
  let unregisteredCount = 0;
  setBackBridge((handler) => {
    handlers.push(handler);
    return Promise.resolve({
      unregister: async () => {
        handlers = handlers.filter((candidate) => candidate !== handler);
        unregisteredCount += 1;
      }
    });
  });
  return {
    press: () => {
      for (const handler of [...handlers]) handler();
    },
    registered: () => handlers.length,
    unregistered: () => unregisteredCount
  };
}

describe("app shell system back (issue 437)", () => {
  it("walks the header chevron's back edge on every route of the table", async () => {
    const edges: Array<[string, string]> = [
      ["choose", "home"],
      ["preRide", "choose"],
      ["history", "home"],
      ["devices", "home"],
      ["rideStart", "home"],
      ["freeRideStart", "home"],
      ["pair", "home"],
      ["sync", "home"],
      ["audit", "home"],
      ["diagnostics", "home"],
      ["errorReports", "home"],
      ["setup", "home"],
      ["settings", "home"],
      ["summary", "home"]
    ];
    for (const [from, to] of edges) {
      document.body.replaceChildren();
      const back = fakeSystemBack();
      const shell = createShell({ fixture: "default", route: from });
      await flush();
      await flush();
      expect(shell.route).toBe(from);

      back.press();
      await flush();

      expect([from, shell.route]).toEqual([from, to]);
      shell.remove();
      await flush();
    }
  });

  it("backs from a directly booted cluster screen to home (no origin)", async () => {
    const back = fakeSystemBack();
    const shell = createShell({ fixture: "cluster", route: "cluster" });
    await flush(40);
    await flush(40);
    expect(shell.error).toBeNull();
    expect(shell.route).toBe("cluster");
    expect(shell.querySelector("sb-screen-cluster")).not.toBeNull();
    back.press();
    await flush();
    expect(shell.route).toBe("home");

    shell.remove();
    await flush();
  });

  it("keeps the guarded mid-workout leave: system back on workout opens the dialog", async () => {
    const back = fakeSystemBack();
    const shell = createShell({ fixture: "default", route: "workout" });
    await flush();
    await flush();
    expect(shell.route).toBe("workout");
    expect(shell.querySelector(".sb-screen-workout")).not.toBeNull();

    back.press();
    await flush();

    // Never leaves the ride: the route stays and the DialogDanger stands
    // (PLT-16, UI-22) — the same edge the header chevron walks.
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    const leave = shell.querySelector<HTMLElement>(".sb-screen-workout__leave-shell");
    expect(leave).not.toBeNull();
    expect(leave?.hidden).toBe(false);
    expect(shell.querySelector("sb-dialog-danger")?.getAttribute("role")).not.toBeNull();
  });

  it("returns the opened past ride's summary to History", async () => {
    const { transport } = spyTransport();
    setTransport(transport);
    const back = fakeSystemBack();
    const shell = createShell({ route: "history" });
    await flush();
    await flush();

    const row = shell.querySelector<HTMLElement>(".sb-screen-history__row[data-ride-id]");
    expect(row).not.toBeNull();
    click(row);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("summary");
    expect(shell.querySelector("sb-screen-summary")?.getAttribute("data-mode")).toBe("historical");

    back.press();
    await flush();
    await flush();

    expect(shell.route).toBe("history");
    expect(shell.querySelector("sb-screen-history")).not.toBeNull();
    shell.remove();
    await flush();
  });

  it("leaves the app on home — the one route with no back edge", async () => {
    const { calls, transport } = spyTransport();
    setTransport(transport);
    const back = fakeSystemBack();
    const shell = createShell({ route: "home" });
    await flush();
    await flush();
    expect(shell.route).toBe("home");
    expect(calls).not.toContain("leave_app");

    back.press();
    await flush();

    expect(shell.route).toBe("home");
    expect(calls.filter((command) => command === "leave_app")).toHaveLength(1);
    shell.remove();
    await flush();
  });

  it("removes the back-button listener when the shell unmounts", async () => {
    const back = fakeSystemBack();
    const shell = createShell({ fixture: "default" });
    await flush();
    await flush();
    expect(back.registered()).toBe(1);

    shell.remove();
    await flush();

    expect(back.unregistered()).toBe(1);
    // A detached shell answers no press: nothing navigates and nothing leaves.
    back.press();
    await flush();
  });

  // issue 463 (findings 12-13): with the error state showing, the system back
  // press is that state's Close action — it clears the error and boots Home
  // again. On Home (the route with no back edge) it must not reach leaveApp().
  it("closes the error state on Home instead of leaving the app", async () => {
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    let failing = true;
    setTransport((command, args) => {
      calls.push(command);
      if (command === "capabilities" && failing) {
        return Promise.reject({ message: "the store is locked", retryable: false });
      }
      return fixture(command, args);
    });
    const back = fakeSystemBack();
    const shell = createShell({ route: "home" });
    await flush();
    await flush();
    expect(shell.error?.message).toBe("the store is locked");
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);

    failing = false;
    back.press();
    await flush();
    await flush();

    expect(shell.error).toBeNull();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(true);
    expect(calls).not.toContain("leave_app");
    shell.remove();
    await flush();
  });
});

describe("back origin across the Error reports detour (issue 757)", () => {
  it("keeps Settings as the diagnostics origin: Settings → Diagnostics → Error reports → Back → Diagnostics → Back → Settings", async () => {
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();

    click(shell.querySelector(".sb-screen-settings .sb-screen-settings__diagnostics"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("diagnostics");

    const errorRow = shell.querySelector(
      "sb-screen-diagnostics .sb-screen-diagnostics__error-row"
    );
    expect(errorRow?.getAttribute("data-kind")).toBe("errorReports");
    click(errorRow);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("errorReports");
    expect(shell.querySelector("sb-screen-error-reports")).not.toBeNull();

    click(
      shell.querySelector(
        "sb-screen-error-reports sb-screen-header-phone .sb-screen-header-phone__back"
      )
    );
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("diagnostics");

    // The Error reports detour did not overwrite the diagnostics origin.
    click(
      shell.querySelector(
        "sb-screen-diagnostics sb-screen-header-phone .sb-screen-header-phone__back"
      )
    );
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();
    shell.remove();
    await flush();
  });

  it("system back walks the same edges: Settings → Diagnostics → Error reports → back → Diagnostics → back → Settings", async () => {
    const back = fakeSystemBack();
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();

    click(shell.querySelector(".sb-screen-settings .sb-screen-settings__diagnostics"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("diagnostics");

    click(shell.querySelector("sb-screen-diagnostics .sb-screen-diagnostics__error-row"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("errorReports");

    back.press();
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("diagnostics");

    back.press();
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    shell.remove();
    await flush();
  });
});

describe("back origin across the audit-log detour (issue 409)", () => {
  const pressBack = (shell: SbAppShell): void => {
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
  };

  it("keeps Settings as the sync origin: Settings → Sync → Audit → Back → Sync → Back → Settings", async () => {
    const shell = createShell({ fixture: "default", route: "settings" });
    await flush();
    await flush();

    click(shell.querySelector(".sb-screen-settings__sync-row"));
    await flush();
    await flush();
    expect(shell.route).toBe("sync");

    click(shell.querySelector(".sb-screen-sync__audit-link"));
    await flush();
    await flush();
    expect(shell.route).toBe("audit");
    expect(shell.querySelector("sb-screen-audit-log")).not.toBeNull();

    pressBack(shell);
    await flush();
    await flush();
    expect(shell.route).toBe("sync");

    // The audit detour did not overwrite the sync surface's origin.
    pressBack(shell);
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();
    shell.remove();
    await flush();
  });

  it("returns from the audit log to the same historical ride: History → Ride details → Audit log → Back", async () => {
    const { transport } = spyTransport("synced");
    setTransport(transport);
    const shell = createShell({ route: "history" });
    await flush();
    await flush();

    click(shell.querySelector(".sb-screen-history__row[data-ride-id='ride-synced']"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("summary");
    const details = shell.querySelector("sb-screen-summary");
    expect(details?.getAttribute("data-mode")).toBe("historical");
    expect(details?.getAttribute("data-ride-id")).toBe("ride-synced");

    click(shell.querySelector(".sb-screen-summary__ride-log-audit"));
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("audit");
    expect(shell.querySelector("sb-screen-audit-log")?.getAttribute("data-mode")).toBe("ride");

    pressBack(shell);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("summary");
    const again = shell.querySelector("sb-screen-summary");
    expect(again?.getAttribute("data-mode")).toBe("historical");
    expect(again?.getAttribute("data-ride-id")).toBe("ride-synced");

    // The ride context still belongs to the summary route: Back stays History.
    pressBack(shell);
    await flush();
    await flush();
    expect(shell.route).toBe("history");
    shell.remove();
    await flush();
  });

  it("leaves the direct-entry back targets unchanged: direct sync → audit → sync → home", async () => {
    const shell = createShell({ fixture: "default", route: "sync" });
    await flush();
    await flush();
    expect(shell.route).toBe("sync");
    // A direct boot records Home as the shell's opening route (settings rule).
    click(shell.querySelector(".sb-screen-sync__audit-link"));
    await flush();
    await flush();
    expect(shell.route).toBe("audit");
    pressBack(shell);
    await flush();
    await flush();
    expect(shell.route).toBe("sync");
    pressBack(shell);
    await flush();
    await flush();
    expect(shell.route).toBe("home");
    shell.remove();
    await flush();
  });

  it("adopts a fresh ride context when the audit log opens for a ride the details were not showing", async () => {
    const openAuditFor = (shell: SbAppShell, rideId: string): void => {
      shell.dispatchEvent(
        new CustomEvent("sb-action", {
          detail: { name: "syncAuditLog", route: "audit", rideId },
          bubbles: true
        })
      );
    };

    // No ride context yet (home): the audit log adopts the ride it filters by.
    const shell = createShell({ fixture: "synced", route: "home" });
    await flush();
    await flush();
    openAuditFor(shell, "ride-synced");
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("audit");
    expect(shell.querySelector("sb-screen-audit-log")?.getAttribute("data-ride-id")).toBe(
      "ride-synced"
    );
    shell.remove();
    await flush();

    // Ride details for one ride, audit log opened for another: the ride
    // details' context is not kept (it names a different ride).
    setTransport(createFixtureTransport("synced"));
    const detailsShell = createShell({ route: "history" });
    await flush();
    await flush();
    click(detailsShell.querySelector(".sb-screen-history__row[data-ride-id='ride-synced']"));
    await flush();
    await flush();
    await flush();
    expect(detailsShell.route).toBe("summary");
    openAuditFor(detailsShell, "ride-other");
    await flush();
    await flush();
    await flush();
    expect(detailsShell.route).toBe("audit");
    expect(detailsShell.querySelector("sb-screen-audit-log")?.getAttribute("data-ride-id")).toBe(
      "ride-other"
    );
    detailsShell.remove();
    await flush();
  });
});
