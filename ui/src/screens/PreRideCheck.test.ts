// <sb-screen-pre-ride-check> DOM tests (UI-10): the pre-ride read from the
// fixture transport, the plan summary, the read-only FTP row (no SCALE row,
// no MAX HR row, no −/+ control on the phone), the ERG|SIM control-mode
// switch (carried mode, one-tap override, no navigation), one DeviceRow per
// device, the §8.6 "3 + 1" missing-metric lines with GO still enabled, the
// one-tap GO route, the helpers and the read's error / retry path.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import preRideFixture from "../../tests/fixtures/pre-ride-check.json";
import clusterStateFixture from "../../tests/fixtures/cluster-state.json";
import clusterStateMirrorFixture from "../../tests/fixtures/cluster-state-mirror.json";
import clusterStateEmptyFixture from "../../tests/fixtures/cluster-state-empty.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type ClusterStateDto, type DeviceLineDto, type PreRideDto, type Transport, type AthleteSettingsDto, type SaveSettingsAnswerDto } from "../ipc";
import { CLUSTER_POLL_MS } from "./Cluster";
import {
  FTP_STEPS,
  PRE_RIDE_ACTIONS,
  ScreenPreRideCheck,
  ftpRowLabel,
  ftpStepGlyph,
  ftpStepLabel,
  missingMetricLabel,
  preRideSubtitle,
  summaryCells
} from "./PreRideCheck";
import { deviceRoleLabel, deviceStateLabel, deviceTone } from "../lib/deviceStatus";
import { MOUNTED_REFRESH_MS } from "../lib/mountedRefresh";
import * as PreRideCheck from "./PreRideCheck";
import type { ScreenContext } from "./screen";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function fixtureDto(): PreRideDto {
  return structuredClone(preRideFixture) as unknown as PreRideDto;
}

function withDto(overrides: Partial<PreRideDto>): PreRideDto {
  return { ...fixtureDto(), ...overrides };
}

/**
 * The `save_settings` answer (issue 461): the rebuilt athlete settings read
 * and the rebuilt pre-ride check. The pre-ride screen renders the check, so a
 * test's pre-ride DTO travels under `preRide`; the settings half carries the
 * same FTP figures `athlete_settings` would answer.
 */
function saveAnswer(preRide: PreRideDto): SaveSettingsAnswerDto {
  return {
    settings: {
      ftpW: preRide.ftpW,
      ftpIsDefault: preRide.ftpIsDefault,
      startScalePercent: preRide.startScalePercent,
      effectiveFtpW: preRide.effectiveFtpW,
      controlMode: preRide.controlMode,
      maxHrBpm: null,
      maxHrSource: null,
      hrZones: [],
      powerZones: [],
      sweetSpot: { name: "Sweet Spot", percentRange: "88–94 %", wattRange: "< 1 W" },
      athleteName: ""
    } as AthleteSettingsDto,
    preRide
  };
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

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenPreRideCheck;
  /** Every route-carrying sb-action the screen emitted (re-emitted on the host). */
  routed: Array<Record<string, unknown>>;
  /** Every sb-action re-emitted on the screen host itself. */
  own: Array<Record<string, unknown>>;
}

function mountScreen(): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = { route: "preRide", navigate: vi.fn() };
  PreRideCheck.mount(root, ctx);
  const screen = root.querySelector("sb-screen-pre-ride-check") as ScreenPreRideCheck;
  const routed: Array<Record<string, unknown>> = [];
  const own: Array<Record<string, unknown>> = [];
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail === null || typeof detail !== "object") return;
    if ("route" in detail) routed.push({ ...detail, target: event.target });
    if (event.target === screen) own.push({ ...detail });
  });
  return { root, screen, routed, own };
}

async function renderDto(dto: PreRideDto): Promise<ScreenPreRideCheck> {
  const screen = document.createElement("sb-screen-pre-ride-check") as ScreenPreRideCheck;
  document.body.append(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

afterEach(() => {
  PreRideCheck.unmount();
  document.body.replaceChildren();
  setTransport(null);
});

describe("pre-ride check read", () => {
  it("fetches pre_ride_check once on mount and renders the fixture", async () => {
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    setTransport((command, args) => {
      calls.push(command);
      return fixture(command, args);
    });

    const { root, screen } = mountScreen();
    await flush();

    expect(calls.filter((command) => command === "pre_ride_check")).toHaveLength(1);
    expect(screen.getAttribute("data-route")).toBe("preRide");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.preRideCheck.title")
    );
    expect(root.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Ready to ride");

    // The header keeps the back control and carries no action (no Settings link).
    const header = screen.querySelector("sb-screen-header-phone");
    expect(
      header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__back")?.hidden
    ).toBe(false);
    expect(
      header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action")?.hidden
    ).toBe(true);

    // The plan summary: name, derived duration, blocks, work kJ, repeats.
    expect(screen.querySelector(".sb-screen-pre-ride-check__plan-name")?.textContent).toBe(
      "Sweet Spot 3 × 10"
    );
    const stats = [...screen.querySelectorAll(".sb-screen-pre-ride-check__stat")];
    expect(stats.map((stat) => stat.getAttribute("data-stat"))).toEqual([
      "duration",
      "blocks",
      "work",
      "repeats"
    ]);
    expect(stats.map((stat) => stat.querySelector(".sb-screen-pre-ride-check__stat-value")?.textContent)).toEqual([
      "50:00",
      "7",
      "518 kJ",
      "3"
    ]);
    expect(
      stats
        .map((stat) => stat.querySelector(".sb-screen-pre-ride-check__stat-label")?.textContent)
    ).toEqual([
      t("screens.preRideCheck.plan.duration"),
      t("screens.preRideCheck.plan.blocks"),
      t("screens.preRideCheck.plan.work"),
      t("screens.preRideCheck.plan.repeats")
    ]);

    // The read-only value row: FTP only — no SCALE row (every new ride starts
    // at 100 %, operator rule 2026-12-20).
    const rows = [...screen.querySelectorAll(".sb-screen-pre-ride-check__values sb-pref-row")];
    expect(rows).toHaveLength(1);
    const ftp = screen.querySelector(".sb-screen-pre-ride-check__ftp");
    expect(ftp?.querySelector(".sb-pref-row__label")?.textContent).toBe("FTP");
    expect(ftp?.querySelector(".sb-pref-row__value")?.textContent).toBe("225 W");
    expect(screen.querySelector(".sb-screen-pre-ride-check__scale")).toBeNull();
    expect(screen.textContent ?? "").not.toContain("Scale");

    // The control mode: the carried mode ERG is the active segment.
    const control = screen.querySelector("sb-segmented-control");
    expect(control?.getAttribute("data-mode")).toBe("erg");
    expect(
      control?.querySelector(".sb-segmented-control__option-erg")?.getAttribute("aria-pressed")
    ).toBe("true");
    expect(
      control?.querySelector(".sb-segmented-control__option-sim")?.getAttribute("aria-pressed")
    ).toBe("false");

    // One DeviceRow per device line: name, role as meta, state word, tone.
    const lines = [...screen.querySelectorAll(".sb-screen-pre-ride-check__device")];
    expect(lines).toHaveLength(2);
    expect(lines.map((line) => line.querySelector(".sb-device-row__name")?.textContent)).toEqual([
      "Wahoo Kickr",
      "Garmin HRM"
    ]);
    expect(lines.map((line) => line.querySelector(".sb-device-row__meta")?.textContent)).toEqual([
      t("screens.preRideCheck.deviceRole.control"),
      t("screens.preRideCheck.deviceRole.heartRate")
    ]);
    expect(lines.map((line) => line.querySelector(".sb-device-row__state")?.textContent)).toEqual([
      t("screens.preRideCheck.deviceState.ready"),
      t("screens.preRideCheck.deviceState.ready")
    ]);
    expect(lines.map((line) => line.querySelector(".sb-device-row")?.getAttribute("data-tone"))).toEqual([
      "success",
      "success"
    ]);

    // All fixtures ready: no missing-metric line.
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__missing-line")).toHaveLength(0);
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__missing")?.hidden).toBe(
      true
    );

    // GO (tap 3) is there and enabled.
    const go = screen.querySelector<HTMLElement>("sb-button-primary");
    expect(go?.textContent?.trim()).toBe("GO");
    expect(go?.hasAttribute("disabled")).toBe(false);
    expect(go?.getAttribute("aria-disabled")).toBeNull();
  });
});

describe("pre-ride check actions", () => {
  it("emits the go action in one tap and routes to workout with the carried mode", async () => {
    setTransport(createFixtureTransport("default"));
    const { root, screen, routed } = mountScreen();
    await flush();

    click(screen.querySelector("sb-button-primary"));
    await flush();

    expect(routed).toEqual([
      {
        name: PRE_RIDE_ACTIONS.go,
        route: "workout",
        workoutId: "starter-sweet-spot-3x10",
        controlMode: "erg",
        target: screen
      }
    ]);
    expect(root.querySelector("sb-button-primary")?.textContent?.trim()).toBe("GO");
  });

  it("toggles the control mode with one tap, emits the change and never navigates", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen, routed, own } = mountScreen();
    await flush();
    const modeEvents = (): Array<Record<string, unknown>> =>
      own.filter((action) => action.name === PRE_RIDE_ACTIONS.mode);

    const sim = screen.querySelector(".sb-segmented-control__option-sim");
    click(sim);
    await flush();

    // The change is announced on the host with no route: nothing navigated.
    expect(routed).toEqual([]);
    expect(modeEvents()).toEqual([
      { name: PRE_RIDE_ACTIONS.mode, mode: "sim", controlMode: "sim" }
    ]);
    expect(screen.controlMode).toBe("sim");
    expect(screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe("sim");
    expect(
      screen
        .querySelector(".sb-segmented-control__option-sim")
        ?.getAttribute("aria-pressed")
    ).toBe("true");
    expect(
      screen
        .querySelector(".sb-segmented-control__option-erg")
        ?.getAttribute("aria-pressed")
    ).toBe("false");

    // GO carries the overridden mode (WKT-17: written when the workout starts).
    click(screen.querySelector("sb-button-primary"));
    await flush();
    expect(routed).toEqual([
      {
        name: PRE_RIDE_ACTIONS.go,
        route: "workout",
        workoutId: "starter-sweet-spot-3x10",
        controlMode: "sim",
        target: screen
      }
    ]);

    // A second tap on the active segment is silent; the other one switches back.
    click(screen.querySelector(".sb-segmented-control__option-sim"));
    await flush();
    expect(modeEvents()).toHaveLength(1);

    click(screen.querySelector(".sb-segmented-control__option-erg"));
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(modeEvents()[1]).toEqual({
      name: PRE_RIDE_ACTIONS.mode,
      mode: "erg",
      controlMode: "erg"
    });
  });

  it("shows the carried SIM mode when the DTO arrives in SIM", async () => {
    const screen = await renderDto(withDto({ controlMode: "sim" }));
    expect(screen.controlMode).toBe("sim");
    expect(screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe("sim");

    screen.dto = withDto({ controlMode: "erg" });
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe("erg");
  });

  it("offers only GO, the mode control and back: no Settings link and no explanatory copy", async () => {
    const screen = await renderDto(fixtureDto());

    expect(screen.querySelectorAll("sb-button-primary")).toHaveLength(1);
    expect(screen.querySelectorAll("sb-button-secondary")).toHaveLength(0);
    const header = screen.querySelector("sb-screen-header-phone");
    expect(
      header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action")?.hidden
    ).toBe(true);
    const text = screen.textContent ?? "";
    expect(text).not.toContain("Settings");
    expect(text.toLowerCase()).not.toContain("settings");
  });
});

describe("pre-ride check 3 + 1 rule", () => {
  it("renders the 3 + 1 missing-metric line from missingMetrics and keeps GO enabled", async () => {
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
        })
      ],
      missingMetrics: ["heartRate"]
    });
    setTransport(() => Promise.resolve(structuredClone(dto)));
    const { screen, routed } = mountScreen();
    await flush();

    const lines = [...screen.querySelectorAll(".sb-screen-pre-ride-check__missing-line")];
    expect(lines).toHaveLength(1);
    expect(lines[0]?.getAttribute("data-metric")).toBe("heartRate");
    expect(lines[0]?.textContent).toBe("Heart rate not connected — 1 more step");
    expect(lines[0]?.textContent).toBe(t("screens.preRideCheck.missing.heartRate"));
    // The line is the §8.6 3 + 1 entry: a native button (UI-33).
    expect(lines[0]?.tagName).toBe("BUTTON");
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__missing")?.hidden
    ).toBe(false);
    // The §8.6 sentence: the missing metric is named and GO still starts.
    expect(lines[0]?.querySelector(".sb-screen-pre-ride-check__missing-dot")?.getAttribute("aria-hidden")).toBe(
      "true"
    );

    const go = screen.querySelector<HTMLElement>("sb-button-primary");
    expect(go?.hasAttribute("disabled")).toBe(false);
    expect(go?.getAttribute("aria-disabled")).toBeNull();

    click(go);
    await flush();
    expect(routed).toEqual([
      {
        name: PRE_RIDE_ACTIONS.go,
        route: "workout",
        workoutId: "starter-sweet-spot-3x10",
        controlMode: "erg",
        target: screen
      }
    ]);
  });

  // Requirement §8.6 (3 + 1): the pre-ride check is where the missing-metric
  // sentence is stated — Home dropped its copy in issue 555, the check keeps it
  // and names every missing metric.
  it("names every missing metric in the DTO's order and keeps an unknown word as-is", async () => {
    const screen = await renderDto(
      withDto({ devices: [], missingMetrics: ["control", "power", "cadence", "heartRate"] })
    );
    const lines = [...screen.querySelectorAll(".sb-screen-pre-ride-check__missing-line")];
    expect(lines.map((line) => line.getAttribute("data-metric"))).toEqual([
      "control",
      "power",
      "cadence",
      "heartRate"
    ]);
    expect(lines.map((line) => line.textContent)).toEqual([
      t("screens.preRideCheck.missing.control"),
      t("screens.preRideCheck.missing.power"),
      t("screens.preRideCheck.missing.cadence"),
      t("screens.preRideCheck.missing.heartRate")
    ]);

    screen.dto = withDto({ missingMetrics: ["speedSensor"] });
    await flush();
    const unknown = [...screen.querySelectorAll(".sb-screen-pre-ride-check__missing-line")];
    expect(unknown.map((line) => line.textContent)).toEqual(["speedSensor"]);
  });

  it("opens the pair surface from a missing-metric line as a routed action (UI-33)", async () => {
    const dto = withDto({ devices: [], missingMetrics: ["heartRate", "power"] });
    setTransport(() => Promise.resolve(structuredClone(dto)));
    const { screen, routed } = mountScreen();
    await flush();

    const lines = [...screen.querySelectorAll<HTMLButtonElement>(".sb-screen-pre-ride-check__missing-line")];
    expect(lines).toHaveLength(2);
    for (const line of lines) {
      expect(line.tagName).toBe("BUTTON");
      expect(line.type).toBe("button");
    }
    click(lines[1]);
    await flush();
    expect(routed).toEqual([
      {
        name: PRE_RIDE_ACTIONS.openPair,
        route: "pair",
        metric: "power",
        target: screen
      }
    ]);

    // A click on a non-missing element (e.g. a card child) emits nothing.
    click(screen.querySelector(".sb-screen-pre-ride-check__plan"));
    await flush();
    expect(routed).toHaveLength(1);
  });
});

describe("pre-ride check value rows (WKT-16, WKT-19, Q19)", () => {
  it("labels the default FTP with the 200 W default when ftpIsDefault", async () => {
    const screen = await renderDto(
      withDto({ ftpW: 200, effectiveFtpW: 200, ftpIsDefault: true })
    );
    const ftp = screen.querySelector(".sb-screen-pre-ride-check__ftp");
    expect(ftp?.querySelector(".sb-pref-row__label")?.textContent).toBe(
      "FTP · defaults to 200 W"
    );
    expect(ftp?.querySelector(".sb-pref-row__label")?.textContent).toBe(
      t("screens.preRideCheck.ftp") +
        " · " +
        t("screens.preRideCheck.defaultsTo") +
        " 200 W"
    );
    expect(ftp?.querySelector(".sb-pref-row__value")?.textContent).toBe("200 W");
  });

  it("shows no SCALE row even when the DTO still carries a start scale", async () => {
    // The wire keeps `startScalePercent` for old fixtures, but the screen
    // never draws a start scale: every new ride starts at 100 % (2026-12-20).
    const screen = await renderDto(
      withDto({ startScalePercent: 110, ftpW: 200, effectiveFtpW: 220 })
    );
    expect(screen.querySelector(".sb-screen-pre-ride-check__scale")).toBeNull();
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__values sb-pref-row")).toHaveLength(
      1
    );
    const text = screen.textContent ?? "";
    expect(text).not.toContain("Scale");
    expect(text).not.toContain("110 %");
  });

  it("keeps the phone composition read-only: no −/+ control and no MAX HR row", async () => {
    const screen = await renderDto(fixtureDto());

    expect(screen.querySelectorAll("sb-stepper")).toHaveLength(0);
    expect(screen.querySelectorAll("sb-ftp-stepper")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__values button")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__values input")).toHaveLength(0);
    const text = screen.textContent ?? "";
    expect(text.toLowerCase()).not.toContain("max hr");
    expect(text.toLowerCase()).not.toContain("max heart");
    expect(text).not.toContain("−");
    expect(text).not.toContain("+");
  });
});

describe("pre-ride check devices", () => {
  it("renders one DeviceRow per device with its role, state word and tone", async () => {
    const screen = await renderDto(
      withDto({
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
          }),
          device({
            id: "ble:cadence",
            name: "Cadence sensor",
            role: "cadence",
            state: "reconnecting",
            cadence: true,
            ready: false
          })
        ]
      })
    );

    const lines = [...screen.querySelectorAll(".sb-screen-pre-ride-check__device")];
    expect(lines).toHaveLength(3);
    expect(lines.map((line) => line.getAttribute("data-role"))).toEqual([
      "control",
      "heartRate",
      "cadence"
    ]);
    expect(lines.map((line) => line.getAttribute("data-state"))).toEqual([
      "ready",
      "lost",
      "reconnecting"
    ]);
    expect(lines.map((line) => line.getAttribute("data-ready"))).toEqual([
      "true",
      "false",
      "false"
    ]);
    expect(lines.map((line) => line.querySelector(".sb-device-row__state")?.textContent)).toEqual([
      t("screens.preRideCheck.deviceState.ready"),
      t("screens.preRideCheck.deviceState.lost"),
      t("screens.preRideCheck.deviceState.reconnecting")
    ]);
    expect(lines.map((line) => line.querySelector(".sb-device-row")?.getAttribute("data-tone"))).toEqual([
      "success",
      // ISSUE-234: a remembered, switched-off device (`lost`) is warning at rest.
      "warning",
      "warning"
    ]);
  });

  it("draws the shared busy ring beside Connecting on a connecting device row (device report F2)", async () => {
    const dto = withDto({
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
    });
    const screen = await renderDto(dto);
    const lines = [...screen.querySelectorAll(".sb-screen-pre-ride-check__device")];
    expect(lines).toHaveLength(2);

    const connectingRow = lines[1]?.querySelector("sb-device-row");
    expect(connectingRow?.getAttribute("busy")).toBe("");
    expect(connectingRow?.getAttribute("data-tone")).toBe("warning");
    const ring = connectingRow?.querySelector(".sb-device-row__state .sb-spinner");
    expect(ring?.className).toBe("sb-spinner sb-device-status__ring");
    expect(ring?.getAttribute("aria-hidden")).toBe("true");
    expect(connectingRow?.querySelector(".sb-device-row__state")?.textContent).toBe("Connecting");

    // The ready row keeps its word and draws no ring.
    const readyRow = lines[0]?.querySelector("sb-device-row");
    expect(readyRow?.hasAttribute("busy")).toBe(false);
    expect(readyRow?.querySelector(".sb-spinner")).toBeNull();
    expect(readyRow?.querySelector(".sb-device-row__state")?.textContent).toBe("Ready");
  });

  it("maps role and state words through the catalogue and keeps unknown words", () => {
    expect(deviceRoleLabel("control")).toBe(t("screens.preRideCheck.deviceRole.control"));
    expect(deviceRoleLabel("heartRate")).toBe(t("screens.preRideCheck.deviceRole.heartRate"));
    expect(deviceRoleLabel("power")).toBe("Power");
    expect(deviceRoleLabel("somethingNew")).toBe("somethingNew");
    expect(deviceStateLabel("ready")).toBe(t("screens.preRideCheck.deviceState.ready"));
    expect(deviceStateLabel("lost")).toBe(t("screens.preRideCheck.deviceState.lost"));
    expect(deviceStateLabel("lost")).toBe("Not connected");
    expect(deviceStateLabel("somethingNew")).toBe("somethingNew");
  });

  it("gives a ready line the success tone, lost and the rest warning, closed danger", () => {
    expect(deviceTone(device({ state: "ready", ready: true }))).toBe("success");
    // ISSUE-234: a remembered, switched-off device is `Not connected` in
    // warning, not a danger fault at rest.
    expect(deviceTone(device({ state: "lost", ready: false }))).toBe("warning");
    expect(deviceTone(device({ state: "closed", ready: false }))).toBe("danger");
    expect(deviceTone(device({ state: "degraded", ready: false }))).toBe("warning");
    expect(deviceTone(device({ state: "reconnecting", ready: false }))).toBe("warning");
    expect(deviceTone(device({ state: "scanning", ready: false }))).toBe("warning");
  });
});

describe("pre-ride check summary helpers", () => {
  it("builds the summary cells from the plan and keeps the repeat cell optional", () => {
    expect(summaryCells(fixtureDto())).toEqual([
      { key: "duration", label: t("screens.preRideCheck.plan.duration"), value: "50:00" },
      { key: "blocks", label: t("screens.preRideCheck.plan.blocks"), value: "7" },
      { key: "work", label: t("screens.preRideCheck.plan.work"), value: "518 kJ" },
      { key: "repeats", label: t("screens.preRideCheck.plan.repeats"), value: "3" }
    ]);

    const noRepeat = summaryCells(withDto({ repeat: null }));
    expect(noRepeat.map((cell) => cell.key)).toEqual(["duration", "blocks", "work"]);
  });

  it("omits the repeat cell when the plan has no repeat group", async () => {
    const screen = await renderDto(withDto({ repeat: null }));
    const stats = [...screen.querySelectorAll(".sb-screen-pre-ride-check__stat")];
    expect(stats.map((stat) => stat.getAttribute("data-stat"))).toEqual([
      "duration",
      "blocks",
      "work"
    ]);
    expect(screen.textContent).not.toContain(t("screens.preRideCheck.plan.repeats"));
  });

  it("formats the FTP label and the four step-button glyphs and labels", () => {
    expect(ftpRowLabel({ ftpIsDefault: false, ftpW: 225 })).toBe("FTP");
    expect(ftpRowLabel({ ftpIsDefault: true, ftpW: 200 })).toBe("FTP · defaults to 200 W");
    expect(FTP_STEPS).toEqual([-5, -1, 1, 5]);
    expect(FTP_STEPS.map((delta) => ftpStepGlyph(delta))).toEqual(["−5", "−1", "+1", "+5"]);
    expect(ftpStepLabel(-5)).toBe("Decrease FTP by 5 W");
    expect(ftpStepLabel(-1)).toBe("Decrease FTP by 1 W");
    expect(ftpStepLabel(1)).toBe("Increase FTP by 1 W");
    expect(ftpStepLabel(5)).toBe("Increase FTP by 5 W");
  });

  it("maps a missing metric to the §8.6 sentence", () => {
    expect(missingMetricLabel("heartRate")).toBe("Heart rate not connected — 1 more step");
    expect(missingMetricLabel("control")).toBe(t("screens.preRideCheck.missing.control"));
    expect(missingMetricLabel("somethingElse")).toBe("somethingElse");
  });
});

describe("pre-ride check read failure", () => {
  it("renders the error state and retries the read from its action", async () => {
    const fixture = createFixtureTransport("default");
    let calls = 0;
    const transport: Transport = (command, args) => {
      if (command === "pre_ride_check") {
        calls += 1;
        if (calls === 1) {
          return Promise.reject({ message: "pre-ride read failed", retryable: true });
        }
      }
      return fixture(command, args);
    };
    setTransport(transport);

    const { root, screen } = mountScreen();
    await flush();

    const errorView = root.querySelector("sb-empty-state");
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__body")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__footer")?.hidden).toBe(
      true
    );
    expect(errorView?.textContent).toContain("pre-ride read failed");
    expect(errorView?.querySelector<HTMLButtonElement>(".sb-empty-state__action")?.hidden).toBe(
      false
    );

    click(root.querySelector(".sb-empty-state__action"));
    await flush();

    expect(calls).toBe(2);
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__body")?.hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__footer")?.hidden).toBe(
      false
    );
    expect(root.querySelector<HTMLElement>("sb-empty-state")?.hidden).toBe(true);
    expect(root.querySelector(".sb-screen-pre-ride-check__plan-name")?.textContent).toBe(
      "Sweet Spot 3 × 10"
    );
  });
});

describe("pre-ride check screen-module lifecycle", () => {
  it("ignores a late pre_ride_check answer after unmount", async () => {
    const deferred: { resolve?: (dto: PreRideDto) => void } = {};
    const transport: Transport = (command) => {
      if (command === "pre_ride_check") {
        return new Promise<PreRideDto>((res) => {
          deferred.resolve = res;
        });
      }
      return Promise.resolve({});
    };
    setTransport(transport);

    const root = document.createElement("div");
    document.body.append(root);
    PreRideCheck.mount(root, { route: "preRide", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-pre-ride-check") as ScreenPreRideCheck;

    PreRideCheck.unmount();
    expect(root.querySelector("sb-screen-pre-ride-check")).toBeNull();

    deferred.resolve?.(fixtureDto());
    await flush();
    expect(screen.dto).toBeNull();
    expect(screen.error).toBeNull();
  });

  it("accepts a delivered PreRideDto through update() and re-renders", async () => {
    setTransport(() => new Promise<never>(() => undefined));
    const root = document.createElement("div");
    document.body.append(root);
    PreRideCheck.mount(root, { route: "preRide", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-pre-ride-check") as ScreenPreRideCheck;
    await flush();

    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__body")?.hidden).toBe(true);

    PreRideCheck.update(fixtureDto());
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__body")?.hidden).toBe(false);
    expect(screen.querySelector(".sb-screen-pre-ride-check__plan-name")?.textContent).toBe(
      "Sweet Spot 3 × 10"
    );
  });

  it("ignores malformed updates and actions, clears the DTO and guards empty lifecycle calls", async () => {
    // No screen is active: update() and unmount() are no-ops.
    PreRideCheck.unmount();
    expect(() => PreRideCheck.update(fixtureDto())).not.toThrow();
    expect(() => PreRideCheck.update(null)).not.toThrow();

    setTransport(createFixtureTransport("default"));
    const { screen, own } = mountScreen();
    await flush();

    // A non-object update leaves the DTO on screen untouched.
    PreRideCheck.update("not a dto");
    PreRideCheck.update(null);
    await flush();
    expect(screen.dto?.workoutId).toBe("starter-sweet-spot-3x10");

    // A bare CustomEvent without detail reads `detail === null` (happy-dom)
    // and is ignored; a mode action carrying an unknown mode is ignored too.
    screen.dispatchEvent(new CustomEvent("sb-action", { bubbles: true }));
    screen
      .querySelector(".sb-screen-pre-ride-check__body")
      ?.dispatchEvent(
        new CustomEvent("sb-action", {
          detail: { name: PRE_RIDE_ACTIONS.mode, mode: "ftp" },
          bubbles: true
        })
      );
    await flush();
    expect(own).toEqual([]);
    expect(screen.controlMode).toBe("erg");

    // Clearing the DTO hides the compact body again (error stays null).
    screen.dto = null;
    await flush();
    expect(screen.dto).toBeNull();
    expect(screen.error).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__body")?.hidden).toBe(true);
  });
});

// ---- UI-19: the wide L02 Ready to ride composition -------------------------

interface SaveCall {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

async function renderWide(
  dto: PreRideDto,
  transport?: Transport
): Promise<{
  screen: ScreenPreRideCheck;
  headers: Array<{ title: string; subtitle: string }>;
  footer: Array<{ label: string; action: string; disabled: boolean | undefined }>;
  own: Array<Record<string, unknown>>;
}> {
  if (transport !== undefined) setTransport(transport);
  const screen = document.createElement("sb-screen-pre-ride-check") as ScreenPreRideCheck;
  const headers: Array<{ title: string; subtitle: string }> = [];
  const footer: Array<{ label: string; action: string; disabled: boolean | undefined }> = [];
  const own: Array<Record<string, unknown>> = [];
  screen.setHeader = (title, subtitle) => headers.push({ title, subtitle });
  screen.setFooterAction = (label, action, disabled) => footer.push({ label, action, disabled });
  screen.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (event.target === screen && detail !== null && typeof detail === "object") {
      own.push({ ...detail });
    }
  });
  screen.wide = true;
  document.body.append(screen);
  screen.dto = dto;
  await flush();
  return { screen, headers, footer, own };
}

function wideFtp(screen: ScreenPreRideCheck): HTMLElement {
  const control = screen.querySelector("sb-ftp-stepper") as HTMLElement | null;
  if (control === null) throw new Error("wide FTP control missing");
  return control;
}

function ftpSteps(screen: ScreenPreRideCheck): HTMLButtonElement[] {
  return [...screen.querySelectorAll<HTMLButtonElement>(".sb-ftp-stepper__step")];
}

function ftpStep(screen: ScreenPreRideCheck, delta: number): HTMLButtonElement {
  const button = screen.querySelector<HTMLButtonElement>(
    `.sb-ftp-stepper__step[data-ftp-delta="${delta}"]`
  );
  if (button === null) throw new Error(`FTP step ${delta} button missing`);
  return button;
}

function ftpValue(screen: ScreenPreRideCheck): string {
  return wideFtp(screen).querySelector(".sb-ftp-stepper__value")?.textContent ?? "";
}

function ftpText(screen: ScreenPreRideCheck, className: string): string {
  return wideFtp(screen).querySelector(`.${className}`)?.textContent ?? "";
}

describe("pre-ride check wide L02 composition (UI-19)", () => {
  it("renders the four-button FTP control in the check column with the plan panel and devices beside it", async () => {
    const { screen, headers, footer } = await renderWide(fixtureDto());

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    const layout = screen.querySelector(".sb-screen-pre-ride-check__wide-layout");
    expect(layout).not.toBeNull();

    // The wide check is the screen's own FTP composition — no contract
    // Stepper is mounted (the four −5 / −1 / +1 / +5 buttons flank the value).
    expect(screen.querySelectorAll("sb-stepper")).toHaveLength(0);
    const buttons = ftpSteps(screen);
    expect(buttons).toHaveLength(4);
    expect(buttons.map((button) => button.textContent)).toEqual(["−5", "−1", "+1", "+5"]);
    expect(buttons.map((button) => button.getAttribute("data-ftp-delta"))).toEqual([
      "-5",
      "-1",
      "1",
      "5"
    ]);
    expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual([
      "Decrease FTP by 5 W",
      "Decrease FTP by 1 W",
      "Increase FTP by 1 W",
      "Increase FTP by 5 W"
    ]);
    expect(buttons.every((button) => button.type === "button")).toBe(true);
    // The value slot sits between the − buttons and the + buttons.
    const controls = wideFtp(screen).querySelector(".sb-ftp-stepper__controls");
    expect([...(controls?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-ftp-stepper__group",
      "sb-ftp-stepper__value-slot",
      "sb-ftp-stepper__group sb-ftp-stepper__group-plus"
    ]);

    expect(ftpText(screen, "sb-ftp-stepper__label")).toBe("FTP");
    expect(ftpValue(screen)).toBe("225");
    expect(ftpText(screen, "sb-ftp-stepper__unit")).toBe("W");
    // Operator decision 2026-12-20: the internal 150–400 W bounds stay
    // invisible — no bounds line under the FTP control.
    expect(screen.querySelector(".sb-screen-pre-ride-check__ftp-bounds")).toBeNull();
    expect(screen.textContent ?? "").not.toContain("150 – 400 W");
    expect(screen.textContent ?? "").not.toContain("150 – 300 W");
    expect(screen.textContent ?? "").not.toContain("400 W");

    // No SCALE anywhere: every new ride starts at 100 % (operator rule
    // 2026-12-20), compact and wide alike.
    const screenText = screen.textContent ?? "";
    expect(screenText).not.toContain("Scale");
    expect(screenText).not.toContain("SCALE");
    expect(screenText).not.toContain("%");

    // The effective-FTP line is gone too (operator decision 2026-12-20); the
    // MODE block stays under the FTP control in the check column.
    const check = screen.querySelector(".sb-screen-pre-ride-check__wide-check");
    expect(check?.querySelector(".sb-screen-pre-ride-check__effective-ftp")).toBeNull();
    expect(screenText.toLowerCase()).not.toContain("effective ftp");
    expect(check?.querySelector(".sb-screen-pre-ride-check__mode sb-segmented-control")).not.toBeNull();

    // Plan panel and the devices block are beside the check (the side column).
    const side = screen.querySelector(".sb-screen-pre-ride-check__wide-side");
    expect(side?.querySelector(".sb-screen-pre-ride-check__plan-name")?.textContent).toBe(
      "Sweet Spot 3 × 10"
    );
    expect(side?.querySelectorAll(".sb-screen-pre-ride-check__device")).toHaveLength(2);
    expect(side?.querySelector(".sb-screen-pre-ride-check__devices")).not.toBeNull();

    // No MAX HR row in v0.1 (Q19 = a).
    expect((screen.textContent ?? "").toLowerCase()).not.toContain("max hr");
    expect((screen.textContent ?? "").toLowerCase()).not.toContain("max heart");

    // The shell header copy comes from the DTO (title, ready sensors, mode).
    expect(headers[headers.length - 1]).toEqual({
      title: "Ready to ride",
      subtitle: "2 sensors ready · ERG"
    });

    // ISSUE-271: GO sits in the LaptopShell footer bar, not in the body — no
    // primary remains in the screen at all, and the shell writer got `GO`.
    expect(screen.querySelector("sb-button-primary")).toBeNull();
    expect(screen.querySelector(".sb-screen-pre-ride-check__wide-actions")).toBeNull();
    expect(footer.at(-1)).toEqual({ label: "GO", action: PRE_RIDE_ACTIONS.go, disabled: false });
    // The compact body (the read-only PrefRows) is not attached on the wide screen.
    expect(screen.querySelector(".sb-screen-pre-ride-check__body")).toBeNull();
    expect(screen.querySelector("sb-pref-row")).toBeNull();
  });

  it("keeps GO and the mode control on the wide screen and reports the mode in the header", async () => {
    const { screen, headers, own } = await renderWide(fixtureDto());

    // The shell forwards its footer primary as an sb-action on the screen
    // element (target = the screen, no `route`): the guard must answer it.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: PRE_RIDE_ACTIONS.go }, bubbles: true })
    );
    await flush();
    // Exactly one routed go event comes out of the forwarded footer click.
    expect(own.filter((action) => "route" in action)).toEqual([
      {
        name: PRE_RIDE_ACTIONS.go,
        route: "workout",
        workoutId: "starter-sweet-spot-3x10",
        controlMode: "erg"
      }
    ]);

    click(screen.querySelector(".sb-segmented-control__option-sim"));
    await flush();
    expect(own.filter((action) => action.name === PRE_RIDE_ACTIONS.mode)).toEqual([
      { name: PRE_RIDE_ACTIONS.mode, mode: "sim", controlMode: "sim" }
    ]);
    expect(headers[headers.length - 1]).toEqual({
      title: "Ready to ride",
      subtitle: "2 sensors ready · SIM"
    });
  });

  it("saves the FTP step through save_settings and re-renders from the response", async () => {
    const calls: SaveCall[] = [];
    let response = withDto({ ftpW: 230, effectiveFtpW: 230, ftpIsDefault: false });
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") return Promise.resolve(saveAnswer(structuredClone(response)));
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    click(ftpStep(screen, 5));
    await flush();

    expect(calls).toEqual([{ command: "save_settings", args: { patch: { ftpW: 230 } } }]);
    expect(screen.dto?.ftpW).toBe(230);
    expect(screen.pendingFtp).toBeNull();
    expect(ftpValue(screen)).toBe("230");
    expect(screen.querySelector(".sb-screen-pre-ride-check__effective-ftp")).toBeNull();
    expect(ftpText(screen, "sb-ftp-stepper__label")).toBe("FTP");

    // The default label follows the answer's ftpIsDefault (WKT-16).
    response = withDto({ ftpW: 200, effectiveFtpW: 200, ftpIsDefault: true });
    click(ftpStep(screen, -5));
    await flush();

    expect(calls).toHaveLength(2);
    expect(calls[1]?.args).toEqual({ patch: { ftpW: 225 } });
    expect(ftpValue(screen)).toBe("200");
    expect(ftpText(screen, "sb-ftp-stepper__label")).toBe(
      "FTP · defaults to 200 W"
    );
  });

  it("gives each of the four buttons its own delta with exactly one save_settings per click", async () => {
    const calls: SaveCall[] = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        const patch = (args as { patch?: { ftpW?: number } } | undefined)?.patch;
        const value = patch?.ftpW ?? 225;
        return Promise.resolve(
          saveAnswer(withDto({ ftpW: value, effectiveFtpW: value, ftpIsDefault: false }))
        );
      }
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    const steps: Array<readonly [number, number]> = [
      [1, 226],
      [5, 231],
      [-1, 230],
      [-5, 225]
    ];
    for (const [delta, expected] of steps) {
      const before = calls.length;
      click(ftpStep(screen, delta));
      await flush();
      expect(calls).toHaveLength(before + 1);
      expect(ftpValue(screen)).toBe(String(expected));
    }
    expect(calls.map((call) => call.args)).toEqual([
      { patch: { ftpW: 226 } },
      { patch: { ftpW: 231 } },
      { patch: { ftpW: 230 } },
      { patch: { ftpW: 225 } }
    ]);
  });

  it("disables the step buttons at the 150 W and 400 W bounds and emits nothing there", async () => {
    const calls: SaveCall[] = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        const patch = (args as { patch?: { ftpW?: number } } | undefined)?.patch;
        const value = patch?.ftpW ?? 150;
        return Promise.resolve(saveAnswer(withDto({ ftpW: value, effectiveFtpW: value, ftpIsDefault: false })));
      }
      return createFixtureTransport("default")(command, args);
    };

    const atMin = await renderWide(withDto({ ftpW: 150, effectiveFtpW: 150 }), transport);
    expect(ftpSteps(atMin.screen).map((button) => button.disabled)).toEqual([
      true,
      true,
      false,
      false
    ]);
    // A press on a disabled button emits nothing (WKT-08).
    click(ftpStep(atMin.screen, -5));
    click(ftpStep(atMin.screen, -1));
    await flush();
    expect(calls).toEqual([]);
    // A stray action that would clamp to the same value is dropped too.
    atMin.screen
      .querySelector(".sb-screen-pre-ride-check__wide-check")
      ?.dispatchEvent(
        new CustomEvent("sb-action", {
          detail: { name: PRE_RIDE_ACTIONS.ftpDecrease, delta: -1 },
          bubbles: true
        })
      );
    await flush();
    expect(calls).toEqual([]);
    atMin.screen.remove();

    const atMax = await renderWide(withDto({ ftpW: 400, effectiveFtpW: 400 }), transport);
    expect(ftpSteps(atMax.screen).map((button) => button.disabled)).toEqual([
      false,
      false,
      true,
      true
    ]);
    click(ftpStep(atMax.screen, 1));
    click(ftpStep(atMax.screen, 5));
    await flush();
    expect(calls).toEqual([]);
    atMax.screen.remove();

    // One watt below the ceiling the plus buttons still step, clamped to 400.
    const nearMax = await renderWide(withDto({ ftpW: 399, effectiveFtpW: 399 }), transport);
    expect(ftpSteps(nearMax.screen).map((button) => button.disabled)).toEqual([
      false,
      false,
      false,
      false
    ]);
    click(ftpStep(nearMax.screen, 5));
    await flush();
    expect(calls).toEqual([{ command: "save_settings", args: { patch: { ftpW: 400 } } }]);
    expect(ftpValue(nearMax.screen)).toBe("400");
  });

  it("ignores non-button clicks, non-numeric deltas, missing deltas and the compact host", async () => {
    const calls: SaveCall[] = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    // A click on the value slot (not a step button) emits nothing.
    click(wideFtp(screen).querySelector(".sb-ftp-stepper__value-slot"));
    // A button whose data delta is not a number emits nothing.
    const stray = document.createElement("button");
    stray.setAttribute("data-ftp-delta", "far");
    wideFtp(screen).querySelector(".sb-ftp-stepper__controls")?.append(stray);
    click(stray);
    // An sb-action without a numeric delta is ignored.
    wideFtp(screen).dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: PRE_RIDE_ACTIONS.ftpIncrease },
        bubbles: true
      })
    );
    await flush();
    expect(calls).toEqual([]);
    screen.remove();

    // A GO action on a screen without a DTO emits nothing.
    const bare = document.createElement("sb-screen-pre-ride-check") as ScreenPreRideCheck;
    const bareOwn: Array<Record<string, unknown>> = [];
    bare.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (event.target === bare && detail !== null && typeof detail === "object") {
        bareOwn.push({ ...detail });
      }
    });
    document.body.append(bare);
    await flush();
    bare
      .querySelector(".sb-screen-pre-ride-check__body")
      ?.dispatchEvent(
        new CustomEvent("sb-action", { detail: { name: PRE_RIDE_ACTIONS.go }, bubbles: true })
      );
    await flush();
    expect(bareOwn).toEqual([]);
    bare.remove();

    // The compact screen draws no FTP control: an FTP action changes nothing.
    setTransport(transport);
    const compact = await renderDto(fixtureDto());
    compact
      .querySelector(".sb-screen-pre-ride-check__body")
      ?.dispatchEvent(
        new CustomEvent("sb-action", {
          detail: { name: PRE_RIDE_ACTIONS.ftpIncrease, delta: 1 },
          bubbles: true
        })
      );
    await flush();
    expect(calls).toEqual([]);
  });

  it("discards a pending edit on cancel and ignores its late answer without another store write", async () => {
    const deferred: { resolve: ((dto: SaveSettingsAnswerDto) => void) | null } = { resolve: null };
    const calls: SaveCall[] = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        return new Promise<SaveSettingsAnswerDto>((resolve) => {
          deferred.resolve = resolve;
        });
      }
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    click(ftpStep(screen, 5));
    await flush();
    expect(calls).toHaveLength(1);
    expect(screen.pendingFtp).toBe(230);
    expect(ftpValue(screen)).toBe("230");

    // The explicit cancel arrives as an sb-action from the screen's own DOM.
    const check = screen.querySelector(".sb-screen-pre-ride-check__wide-check");
    check?.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: PRE_RIDE_ACTIONS.cancel },
        bubbles: true
      })
    );
    await flush();

    expect(screen.pendingFtp).toBeNull();
    expect(ftpValue(screen)).toBe("225");
    expect(screen.dto?.ftpW).toBe(225);
    // The cancel itself emits nothing to the store (no revert write).
    expect(calls).toHaveLength(1);

    // The late answer of the cancelled save does not land on screen.
    deferred.resolve?.(saveAnswer(withDto({ ftpW: 230, effectiveFtpW: 230, ftpIsDefault: false })));
    await flush();
    expect(screen.dto?.ftpW).toBe(225);
    expect(ftpValue(screen)).toBe("225");
    expect(calls).toHaveLength(1);
  });

  it("ignores a late failed answer of a superseded save", async () => {
    const calls: SaveCall[] = [];
    const failures: Array<(error: unknown) => void> = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        return new Promise<SaveSettingsAnswerDto>((_resolve, reject) => {
          failures.push(reject);
        });
      }
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    const plus = ftpStep(screen, 5);
    click(plus);
    await flush();
    click(plus);
    await flush();
    expect(calls).toHaveLength(2);

    // The first save fails after the second one took over: its error is
    // dropped and the pending value stays.
    failures[0]?.({ message: "first save refused", retryable: true });
    await flush();
    expect(screen.saveError).toBeNull();
    expect(screen.pendingFtp).toBe(235);
    expect(ftpValue(screen)).toBe("235");
  });

  it("falls back to the stored value and shows the error when the save is refused", async () => {
    const transport: Transport = (command) =>
      command === "save_settings"
        ? Promise.reject({ message: "store is read-only", retryable: true })
        : createFixtureTransport("default")(command);
    const { screen } = await renderWide(fixtureDto(), transport);

    click(ftpStep(screen, 5));
    await flush();

    expect(screen.pendingFtp).toBeNull();
    expect(ftpValue(screen)).toBe("225");
    expect(screen.saveError).toEqual({ message: "store is read-only", retryable: true });
    const line = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__save-error");
    expect(line?.hidden).toBe(false);
    expect(line?.textContent).toBe("Could not save the setting (store is read-only)");
    expect(line?.getAttribute("role")).toBe("alert");
  });

  it("keeps only the latest of two fast presses in flight and applies its answer", async () => {
    const calls: SaveCall[] = [];
    const resolvers: Array<(dto: SaveSettingsAnswerDto) => void> = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        return new Promise<SaveSettingsAnswerDto>((resolve) => {
          resolvers.push(resolve);
        });
      }
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    const plus = ftpStep(screen, 5);
    click(plus);
    await flush();
    click(plus);
    await flush();

    expect(calls.map((call) => call.args)).toEqual([
      { patch: { ftpW: 230 } },
      { patch: { ftpW: 235 } }
    ]);

    // The older answer arrives first and is dropped; the newer one lands.
    resolvers[0]?.(saveAnswer(withDto({ ftpW: 230, effectiveFtpW: 230, ftpIsDefault: false })));
    await flush();
    expect(ftpValue(screen)).toBe("235");
    expect(screen.pendingFtp).toBe(235);

    resolvers[1]?.(saveAnswer(withDto({ ftpW: 235, effectiveFtpW: 235, ftpIsDefault: false })));
    await flush();
    expect(screen.pendingFtp).toBeNull();
    expect(screen.dto?.ftpW).toBe(235);
    expect(ftpValue(screen)).toBe("235");
  });

  it("bounds the four step buttons from the DTO's ftpMinW/ftpMaxW and disables the control at the bound", async () => {
    const calls: SaveCall[] = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        return Promise.resolve(saveAnswer(withDto({ ftpW: 275, effectiveFtpW: 275, ftpIsDefault: false })));
      }
      return createFixtureTransport("default")(command, args);
    };

    const atMax = await renderWide(
      withDto({ ftpW: 280, ftpMinW: 160, ftpMaxW: 280, effectiveFtpW: 280 }),
      transport
    );
    // Even a DTO carrying other bounds draws no bounds line.
    expect(atMax.screen.querySelector(".sb-screen-pre-ride-check__ftp-bounds")).toBeNull();
    expect(atMax.screen.textContent ?? "").not.toContain("160 – 280 W");
    expect(ftpSteps(atMax.screen).map((button) => button.disabled)).toEqual([
      false,
      false,
      true,
      true
    ]);
    click(ftpStep(atMax.screen, 1));
    click(ftpStep(atMax.screen, 5));
    await flush();
    expect(calls).toEqual([]);

    click(ftpStep(atMax.screen, -5));
    await flush();
    expect(calls).toEqual([{ command: "save_settings", args: { patch: { ftpW: 275 } } }]);
    expect(ftpValue(atMax.screen)).toBe("275");
  });

  it("exports the wide helpers with the internal 150–400 W bounds and the header copy", () => {
    const fixture = fixtureDto();
    expect(fixture.ftpMinW).toBe(150);
    expect(fixture.ftpMaxW).toBe(400);
    expect(FTP_STEPS).toEqual([-5, -1, 1, 5]);
    expect(
      preRideSubtitle({ devices: [device({ ready: true })] }, "erg")
    ).toBe("1 sensor ready · ERG");
    expect(
      preRideSubtitle({ devices: [device({ ready: true }), device({ ready: false })] }, "sim")
    ).toBe("1 sensor ready · SIM");
    expect(
      preRideSubtitle({ devices: [device({ ready: true }), device({ ready: true })] }, "erg")
    ).toBe("2 sensors ready · ERG");
  });
});

describe("Pre-ride Bluetooth contention note (issue 553)", () => {
  it("renders the contention hint once in the devices section, never on the device rows", async () => {
    const screen = await renderDto(
      withDto({
        devices: [
          device({
            id: "ble:kickr",
            name: "Wahoo Kickr",
            role: "control",
            state: "reconnecting",
            ready: false,
            contention: "noAnswer"
          }),
          device({
            id: "ble:hrm",
            name: "Garmin HRM",
            role: "heartRate",
            state: "reconnecting",
            ready: false,
            contention: "noAnswer"
          })
        ]
      })
    );
    const notes = [
      ...screen.querySelectorAll<HTMLElement>(".sb-screen-pre-ride-check__contention-note")
    ];
    expect(notes).toHaveLength(1);
    expect(notes[0]?.hidden).toBe(false);
    expect(notes[0]?.textContent).toBe(t("common.bluetoothContention.noAnswer"));
    expect(notes[0]?.getAttribute("data-contention")).toBe("noAnswer");
    expect(
      screen.querySelectorAll(".sb-screen-pre-ride-check__device .sb-screen-pre-ride-check__device-note")
    ).toHaveLength(0);
    for (const line of screen.querySelectorAll(".sb-screen-pre-ride-check__device")) {
      expect(line.textContent).not.toContain("another program may be using this device");
    }
  });

  it("keeps the DEV-14 connection limit sentence on the refused device's own line", async () => {
    const limit =
      "2 devices are connected and this Bluetooth adapter cannot hold another connection. Disconnect a device and try again.";
    const screen = await renderDto(
      withDto({
        devices: [
          device({
            id: "ble:kickr",
            name: "Wahoo Kickr",
            role: "control",
            state: "lost",
            ready: false,
            contention: null
          }),
          device({
            id: "ble:hrm",
            name: "Garmin HRM",
            role: "heartRate",
            state: "lost",
            ready: false,
            contention: null,
            connectionLimit: limit
          })
        ]
      })
    );
    const lines = [...screen.querySelectorAll(".sb-screen-pre-ride-check__device")];
    expect(lines[0]?.querySelector(".sb-screen-pre-ride-check__device-note")).toBeNull();
    const note = lines[1]?.querySelector(".sb-screen-pre-ride-check__device-note");
    expect(note?.textContent).toBe(limit);
    expect(note?.textContent).not.toContain("another program");
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__contention-note")?.hidden
    ).toBe(true);
  });
});

describe("pre-ride check unfinished-ride gate (issue 462 finding 11)", () => {
  it("shows the offer instead of plan/mode/devices/GO and emits no go while a ride waits", async () => {
    setTransport(createFixtureTransport("unfinished"));
    const { screen, routed, own } = mountScreen();
    await flush();
    await flush();

    expect(screen.unfinishedRideId).toBe("ride-2026-12-15-01");
    const offer = screen.querySelector("sb-unfinished-ride-offer");
    expect(offer).not.toBeNull();
    expect(offer?.getAttribute("ride-id")).toBe("ride-2026-12-15-01");

    // The plan, the mode control and the devices are not in the DOM.
    expect(screen.querySelector(".sb-screen-pre-ride-check__body")).toBeNull();
    expect(screen.querySelector(".sb-screen-pre-ride-check__plan")).toBeNull();
    expect(screen.querySelector("sb-segmented-control")).toBeNull();
    // GO's footer is hidden and the button is disabled: nothing starts.
    const footer = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__footer");
    expect(footer?.hidden).toBe(true);
    const go = screen.querySelector<HTMLElement>(
      ".sb-screen-pre-ride-check__footer sb-button-primary"
    );
    expect(go?.hasAttribute("disabled")).toBe(true);

    // A stray go / mode / FTP-step action is ignored: nothing emitted, nothing sent.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: PRE_RIDE_ACTIONS.go } })
    );
    // The mode and FTP actions are dropped from a child target too (the
    // screen's own re-emits arrive with the same target — those stay ignored
    // by the self-re-emit guard).
    offer?.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: PRE_RIDE_ACTIONS.mode, mode: "sim" }
      })
    );
    offer?.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: PRE_RIDE_ACTIONS.ftpDecrease, delta: -5 }
      })
    );
    click(go);
    await flush();
    expect(routed).toEqual([]);
    expect(own).toEqual([]);
    expect(screen.controlMode).toBe("erg");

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
    expect(routed.map((detail) => ({ ...detail, target: undefined }))).toEqual([
      { name: "resume", route: "workout", rideId: "ride-2026-12-15-01", target: undefined },
      { name: "startFresh", route: "choose", target: undefined }
    ]);
  });

  it("shows the plan and GO normally when no ride waits", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountScreen();
    await flush();
    await flush();
    expect(screen.querySelector("sb-unfinished-ride-offer")).toBeNull();
    expect(screen.querySelector(".sb-screen-pre-ride-check__plan")).not.toBeNull();
    const footer = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__footer");
    expect(footer?.hidden).toBe(false);
    expect(
      screen
        .querySelector(".sb-screen-pre-ride-check__footer sb-button-primary")
        ?.hasAttribute("disabled")
    ).toBe(false);
  });

  it("gates the wide L02 composition: offer in place of the columns and the shell GO hidden", async () => {
    setTransport(createFixtureTransport("unfinished"));
    const root = document.createElement("div");
    document.body.append(root);
    const footer: Array<{ label: string; action: string }> = [];
    const headers: Array<[string, string]> = [];
    PreRideCheck.mount(root, {
      route: "preRide",
      navigate: vi.fn(),
      wide: true,
      setHeader: (title, subtitle) => headers.push([title, subtitle]),
      setFooterAction: (label, actionName) => footer.push({ label, action: actionName })
    });
    const screen = root.querySelector("sb-screen-pre-ride-check") as ScreenPreRideCheck;
    await flush();
    await flush();

    expect(screen.querySelector("sb-unfinished-ride-offer")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-pre-ride-check__wide-layout")).toBeNull();
    expect(footer[footer.length - 1]?.label).toBe("");
    expect(headers[headers.length - 1]).toEqual([t("screens.preRideCheck.title"), ""]);
  });
});

// ---- issue 696: the one-line cluster state on the pre-ride check -----------

function clusterDto(fixture: unknown): ClusterStateDto {
  return structuredClone(fixture) as unknown as ClusterStateDto;
}

describe("pre-ride check cluster line (issue 696)", () => {
  const join = t("screens.cluster.words.join");

  it("renders the Cluster head words in the compact body and the wide layout (one block)", async () => {
    const screen = await renderDto(fixtureDto());
    screen.cluster = clusterDto(clusterStateFixture);
    await flush();

    const block = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster");
    expect(block).not.toBeNull();
    expect(block?.hidden).toBe(false);
    expect(block?.dataset.status).toBe("synced");
    expect(block?.dataset.tone).toBe("success");
    const word = t("screens.cluster.states.synced");
    const role = t("screens.cluster.roles.main");
    const chip = [
      t("screens.cluster.session.quorum.lead"),
      "1",
      t("screens.cluster.session.quorum.of"),
      "2"
    ].join(" ") + join + t("screens.cluster.session.quorum.pair");
    // issue 736: the section label is the new `Cluster` overline.
    const label = block?.querySelector<HTMLElement>("sb-section-label");
    expect(label).not.toBeNull();
    expect(label?.textContent).toBe("Cluster");
    expect(block?.textContent).toBe(`Cluster${word}${join}${role}${join}${chip}`);
    expect(screen.querySelector(".sb-screen-pre-ride-check__cluster-word")?.textContent).toBe(word);
    expect(screen.querySelector(".sb-screen-pre-ride-check__cluster-role")?.textContent).toBe(role);
    const chipEl = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-chip");
    expect(chipEl?.textContent).toBe(chip);
    expect(chipEl?.dataset.held).toBe("true");
    const seps = [...screen.querySelectorAll<HTMLElement>(".sb-screen-pre-ride-check__cluster-sep")];
    expect(seps).toHaveLength(2);
    expect(seps.map((sep) => sep.textContent)).toEqual([join, join]);
    expect(seps.every((sep) => !sep.hidden)).toBe(true);
    // issue 716: the join text stays in the accessibility tree, so the
    // accessible text is `Synced · Main · Quorum 1 of 2 · pair`.
    expect(seps.every((sep) => !sep.hasAttribute("aria-hidden"))).toBe(true);
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-caption")?.hidden
    ).toBe(true);
    // issue 736: the mark is decorative — the word always carries the state.
    const mark = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-mark");
    expect(mark?.getAttribute("aria-hidden")).toBe("true");
    expect(mark?.hidden).toBe(false);
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-dot")?.hidden
    ).toBe(false);
    const spinner = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-spinner");
    expect(spinner?.hidden).toBe(true);
    expect(spinner?.classList.contains("sb-spinner")).toBe(true);

    // Compact: last body block, below the devices section.
    const body = screen.querySelector(".sb-screen-pre-ride-check__body");
    expect(body?.lastElementChild).toBe(block);
    expect(block?.previousElementSibling?.className).toBe("sb-screen-pre-ride-check__devices");
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__cluster")).toHaveLength(1);

    // Wide: the same node is the third side-column card; the grid is the
    // layout's only child.
    screen.wide = true;
    await flush();
    expect(screen.querySelector(".sb-screen-pre-ride-check__wide-layout")?.firstElementChild?.className).toBe(
      "sb-screen-pre-ride-check__wide-grid"
    );
    const side = screen.querySelector(".sb-screen-pre-ride-check__wide-side");
    expect(side?.lastElementChild).toBe(block);
    expect(block?.previousElementSibling?.className).toBe("sb-screen-pre-ride-check__devices");
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__cluster")).toHaveLength(1);

    // Back to compact: still exactly one block, back at the end of the body.
    screen.wide = false;
    await flush();
    expect(screen.querySelector(".sb-screen-pre-ride-check__body")?.lastElementChild).toBe(block);
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__cluster")).toHaveLength(1);
  });

  it("shows the mirrored role and the unheld quorum chip flag", async () => {
    const screen = await renderDto(fixtureDto());
    const mirrored = clusterDto(clusterStateMirrorFixture);
    if (mirrored.session === null) throw new Error("mirror fixture has a session");
    mirrored.session.quorum.held = false;
    screen.cluster = mirrored;
    expect(screen.querySelector(".sb-screen-pre-ride-check__cluster-role")?.textContent).toBe(
      t("screens.cluster.roles.mirrored")
    );
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-chip")?.dataset.held
    ).toBe("false");
  });

  it("uses the Cluster head's status words and leaves the line out when there is nothing", async () => {
    const screen = await renderDto(fixtureDto());
    const block = () =>
      screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster");
    const base = clusterDto(clusterStateEmptyFixture);
    const table: Array<[string, string, string, string]> = [
      ["no quorum", t("screens.cluster.session.quorum.noQuorum"), "warning", "dot"],
      ["joining", t("screens.cluster.status.joining"), "neutral", "spinner"],
      ["reconnecting", t("screens.cluster.session.reconnecting"), "warning", "dot"],
      ["syncing", t("screens.cluster.states.syncing"), "neutral", "spinner"],
      ["degraded", t("screens.cluster.states.degraded"), "warning", "dot"],
      ["error", t("screens.cluster.states.error"), "danger", "dot"],
      ["something-else", "something-else", "neutral", "dot"]
    ];
    const spinner = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-spinner");
    for (const [status, word, tone, mark] of table) {
      screen.cluster = { ...base, clusterStatus: status, session: null };
      expect(block()?.hidden).toBe(false);
      expect(block()?.dataset.status).toBe(status);
      expect(block()?.dataset.tone).toBe(tone);
      expect(screen.querySelector(".sb-screen-pre-ride-check__cluster-word")?.textContent).toBe(
        word
      );
      // issue 736: exactly one mark kind visible — ring for joining/syncing.
      expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-mark")?.hidden).toBe(
        false
      );
      expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-dot")?.hidden).toBe(
        mark !== "dot"
      );
      expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-spinner")).toBe(
        spinner
      );
      expect(spinner?.hidden).toBe(mark !== "spinner");
      // No session: word only, no dangling separator, no role, chip or caption.
      const seps = [
        ...screen.querySelectorAll<HTMLElement>(".sb-screen-pre-ride-check__cluster-sep")
      ];
      expect(seps.every((sep) => sep.hidden && sep.textContent === "")).toBe(true);
      expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-role")?.hidden).toBe(
        true
      );
      expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-chip")?.hidden).toBe(
        true
      );
      expect(
        screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-caption")?.hidden
      ).toBe(true);
    }

    // `no session`: the word + its existing caption, no role/chip/separators.
    screen.cluster = base;
    expect(block()?.dataset.status).toBe("no session");
    expect(block()?.dataset.tone).toBe("neutral");
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-dot")?.hidden).toBe(
      false
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-spinner")?.hidden).toBe(
      true
    );
    expect(screen.querySelector(".sb-screen-pre-ride-check__cluster-word")?.textContent).toBe(
      t("screens.cluster.status.noSession")
    );
    const caption = screen.querySelector<HTMLElement>(
      ".sb-screen-pre-ride-check__cluster-caption"
    );
    expect(caption?.hidden).toBe(false);
    expect(caption?.textContent).toBe(t("screens.cluster.status.noSessionLine"));
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-role")?.hidden).toBe(
      true
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-chip")?.hidden).toBe(
      true
    );

    // No answer and an empty status leave the section out and drop the data.
    screen.cluster = null;
    expect(block()?.hidden).toBe(true);
    expect(block()?.hasAttribute("data-status")).toBe(false);
    expect(block()?.hasAttribute("data-tone")).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster-mark")?.hidden).toBe(
      true
    );
    screen.cluster = clusterDto(clusterStateFixture);
    expect(block()?.hidden).toBe(false);
    screen.cluster = { ...base, clusterStatus: "   " };
    expect(block()?.hidden).toBe(true);
    expect(block()?.hasAttribute("data-status")).toBe(false);
    expect(block()?.hasAttribute("data-tone")).toBe(false);
  });

  it("keeps a cluster answer that lands before the first pre-ride read", async () => {
    const screen = document.createElement("sb-screen-pre-ride-check") as ScreenPreRideCheck;
    document.body.append(screen);
    screen.cluster = clusterDto(clusterStateFixture);
    expect(screen.cluster?.clusterStatus).toBe("synced");
    screen.dto = fixtureDto();
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster")?.hidden).toBe(
      false
    );
  });

  it("keeps the plan and device nodes across cluster answers (1 Hz isolation)", async () => {
    const screen = await renderDto(fixtureDto());
    const planName = screen.querySelector(".sb-screen-pre-ride-check__plan-name");
    const device = screen.querySelector(".sb-screen-pre-ride-check__device");
    screen.cluster = clusterDto(clusterStateFixture);
    expect(screen.querySelector(".sb-screen-pre-ride-check__plan-name")).toBe(planName);
    expect(screen.querySelector(".sb-screen-pre-ride-check__device")).toBe(device);
    screen.cluster = clusterDto(clusterStateEmptyFixture);
    expect(screen.querySelector(".sb-screen-pre-ride-check__plan-name")).toBe(planName);
    expect(screen.querySelector(".sb-screen-pre-ride-check__device")).toBe(device);
  });

  it("leaves the line out of the unfinished-ride offer and hides it with the body on error", async () => {
    const screen = await renderDto(fixtureDto());
    screen.cluster = clusterDto(clusterStateFixture);
    screen.unfinishedRideId = "ride-1";
    await flush();
    expect(screen.querySelector(".sb-screen-pre-ride-check__cluster")).toBeNull();
    screen.unfinishedRideId = null;
    await flush();
    expect(screen.querySelector(".sb-screen-pre-ride-check__cluster")).not.toBeNull();
    screen.error = { message: "boom", retryable: false };
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__body")?.hidden).toBe(true);
  });
});

describe("pre-ride check cluster poll (issue 696)", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("mounts with one cluster_state read and polls at CLUSTER_POLL_MS (never cluster_scan)", async () => {
    const state = clusterDto(clusterStateFixture);
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    setTransport((command, args) => {
      calls.push(command);
      return command === "cluster_state" ? Promise.resolve(state) : fixture(command, args);
    });
    const { screen } = mountScreen();
    await flush();
    expect(calls.filter((command) => command === "pre_ride_check")).toHaveLength(1);
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(1);
    expect(calls).not.toContain("cluster_scan");
    expect(screen.cluster?.clusterStatus).toBe("synced");
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster")?.hidden).toBe(
      false
    );

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(2);
  });

  it("keeps one cluster_state request in flight across several intervals", async () => {
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    const deferred: { release: ((dto: ClusterStateDto) => void) | null } = { release: null };
    setTransport((command, args) => {
      calls.push(command);
      if (command === "cluster_state") {
        return new Promise<ClusterStateDto>((resolve) => {
          deferred.release = resolve;
        });
      }
      return fixture(command, args);
    });
    const { screen } = mountScreen();
    await flush();
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(1);

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS * 3);
    await flush();
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(1);

    deferred.release?.(clusterDto(clusterStateFixture));
    await flush();
    expect(screen.cluster?.clusterStatus).toBe("synced");

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(2);
  });

  it("treats a failed read as best effort: the last line stands and a later success replaces it", async () => {
    let answer: () => Promise<ClusterStateDto> = () =>
      Promise.resolve(clusterDto(clusterStateFixture));
    const fixture = createFixtureTransport("default");
    setTransport((command, args) =>
      command === "cluster_state" ? answer() : fixture(command, args)
    );
    const { screen } = mountScreen();
    await flush();
    expect(screen.cluster?.clusterStatus).toBe("synced");

    answer = () => Promise.reject(new Error("cluster_state failed"));
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(screen.error).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__error")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__plan")?.hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__cluster")?.hidden).toBe(
      false
    );
    expect(screen.querySelector(".sb-screen-pre-ride-check__cluster-word")?.textContent).toBe(
      t("screens.cluster.states.synced")
    );

    answer = () => Promise.resolve(clusterDto(clusterStateEmptyFixture));
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(screen.querySelector(".sb-screen-pre-ride-check__cluster-word")?.textContent).toBe(
      t("screens.cluster.status.noSession")
    );
  });

  it("drops a late answer after unmount and stops polling; a remount gets a fresh poll", async () => {
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    let pending = true;
    const deferred: { release: ((dto: ClusterStateDto) => void) | null } = { release: null };
    setTransport((command, args) => {
      calls.push(command);
      if (command === "cluster_state") {
        if (pending) {
          return new Promise<ClusterStateDto>((resolve) => {
            deferred.release = resolve;
          });
        }
        return Promise.resolve(clusterDto(clusterStateEmptyFixture));
      }
      return fixture(command, args);
    });

    const root = document.createElement("div");
    document.body.append(root);
    PreRideCheck.mount(root, { route: "preRide", navigate: vi.fn() });
    const oldScreen = root.querySelector("sb-screen-pre-ride-check") as ScreenPreRideCheck;
    await flush();
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(1);

    PreRideCheck.unmount();
    deferred.release?.(clusterDto(clusterStateFixture));
    await flush();
    expect(oldScreen.cluster).toBeNull();

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS * 2);
    await flush();
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(1);

    pending = false;
    PreRideCheck.mount(root, { route: "preRide", navigate: vi.fn() });
    const newScreen = root.querySelector("sb-screen-pre-ride-check") as ScreenPreRideCheck;
    await flush();
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(2);
    expect(newScreen.cluster?.clusterStatus).toBe("no session");
    expect(oldScreen.cluster).toBeNull();

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(calls.filter((command) => command === "cluster_state")).toHaveLength(3);
  });
});

describe("pre-ride check mounted refresh (issue 714)", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    delete (document as unknown as { hidden?: unknown }).hidden;
  });

  function liveMounted(wide = false): {
    root: HTMLElement;
    screen: ScreenPreRideCheck;
    calls: string[];
    setDto: (next: PreRideDto) => void;
    setFail: (next: boolean) => void;
  } {
    let current = fixtureDto();
    let fail = false;
    const calls: string[] = [];
    const fixture = createFixtureTransport("default");
    setTransport((command, args) => {
      calls.push(command);
      if (command === "pre_ride_check") {
        if (fail) return Promise.reject(new Error("pre_ride_check failed"));
        return Promise.resolve(structuredClone(current));
      }
      if (command === "save_settings") {
        return new Promise<SaveSettingsAnswerDto>(() => undefined);
      }
      return fixture(command, args);
    });
    const root = document.createElement("div");
    document.body.append(root);
    PreRideCheck.mount(root, {
      route: "preRide",
      navigate: vi.fn(),
      wide,
      setHeader: vi.fn(),
      setFooterAction: vi.fn()
    });
    const screen = root.querySelector("sb-screen-pre-ride-check") as ScreenPreRideCheck;
    return {
      root,
      screen,
      calls,
      setDto: (next) => {
        current = next;
      },
      setFail: (next) => {
        fail = next;
      }
    };
  }

  it("shows a replicated FTP and control mode on the open screen within one poll without a remount", async () => {
    const live = liveMounted();
    await flush();
    expect(
      live.screen.querySelector(".sb-screen-pre-ride-check__ftp .sb-pref-row__value")?.textContent
    ).toBe("225 W");
    expect(live.screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "erg"
    );

    const changed = withDto({
      ftpW: 200,
      effectiveFtpW: 200,
      ftpIsDefault: true,
      controlMode: "sim"
    });
    live.setDto(changed);

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();

    expect(live.root.querySelector("sb-screen-pre-ride-check")).toBe(live.screen);
    expect(
      live.screen.querySelector(".sb-screen-pre-ride-check__ftp .sb-pref-row__label")?.textContent
    ).toBe(ftpRowLabel(changed));
    expect(
      live.screen.querySelector(".sb-screen-pre-ride-check__ftp .sb-pref-row__value")?.textContent
    ).toBe("200 W");
    const control = live.screen.querySelector("sb-segmented-control");
    expect(control?.getAttribute("data-mode")).toBe("sim");
    expect(
      control?.querySelector(".sb-segmented-control__option-sim")?.getAttribute("aria-pressed")
    ).toBe("true");
  });

  it("a poll with an unchanged answer renders nothing", async () => {
    const live = liveMounted();
    await flush();
    const render = vi.spyOn(
      ScreenPreRideCheck.prototype as unknown as { render: () => void },
      "render"
    );
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 10);
    await flush();
    expect(render).not.toHaveBeenCalled();
    render.mockRestore();
    expect(live.screen.error).toBeNull();
  });

  it("a hidden document skips the poll tick and resumes when visible", async () => {
    const live = liveMounted();
    await flush();
    const reads = (): number =>
      live.calls.filter((command) => command === "pre_ride_check").length;
    expect(reads()).toBe(1);

    Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 3);
    await flush();
    expect(reads()).toBe(1);

    delete (document as unknown as { hidden?: unknown }).hidden;
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads()).toBe(2);
  });

  it("unmount stops the poll and drops a late poll answer", async () => {
    let reads = 0;
    const deferred: { answer: ((dto: PreRideDto) => void) | null } = { answer: null };
    const calls: string[] = [];
    const fixture = createFixtureTransport("default");
    setTransport((command, args) => {
      calls.push(command);
      if (command !== "pre_ride_check") return fixture(command, args);
      reads += 1;
      if (reads === 1) return Promise.resolve(fixtureDto());
      return new Promise<PreRideDto>((resolve) => {
        deferred.answer = resolve;
      });
    });
    const { screen } = mountScreen();
    await flush();
    expect(reads).toBe(1);

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(2);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(2);

    PreRideCheck.unmount();
    await flush();
    deferred.answer?.(withDto({ ftpW: 245 }));
    await flush();
    expect(screen.dto?.ftpW).toBe(225);

    const after = calls.length;
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 3);
    await flush();
    expect(calls).toHaveLength(after);
  });

  it("keeps the last values and no error state when a poll read fails", async () => {
    const live = liveMounted();
    await flush();
    live.setFail(true);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 2);
    await flush();
    expect(live.screen.error).toBeNull();
    expect(live.screen.dto?.ftpW).toBe(225);
    expect(
      live.screen.querySelector(".sb-screen-pre-ride-check__ftp .sb-pref-row__value")?.textContent
    ).toBe("225 W");
  });

  it("keeps a local control-mode override while a replicated FTP change lands", async () => {
    const live = liveMounted();
    await flush();
    click(live.screen.querySelector(".sb-segmented-control__option-sim"));
    await flush();
    expect(live.screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "sim"
    );

    live.setDto(withDto({ ftpW: 245, effectiveFtpW: 245, controlMode: "erg" }));
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();

    expect(
      live.screen.querySelector(".sb-screen-pre-ride-check__ftp .sb-pref-row__value")?.textContent
    ).toBe("245 W");
    expect(live.screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "sim"
    );
  });

  it("keeps a pending wide FTP edit and applies the polled DTO once the edit is cancelled", async () => {
    const live = liveMounted(true);
    await flush();
    expect(ftpValue(live.screen)).toBe("225");

    click(ftpStep(live.screen, 1));
    await flush();
    expect(live.screen.pendingFtp).toBe(226);
    expect(ftpValue(live.screen)).toBe("226");

    live.setDto(withDto({ ftpW: 245, effectiveFtpW: 245, controlMode: "sim" }));
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(live.screen.dto?.ftpW).toBe(225);
    expect(live.screen.pendingFtp).toBe(226);
    expect(ftpValue(live.screen)).toBe("226");
    expect(live.screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "erg"
    );

    live.screen.cancelEdits();
    await flush();
    expect(live.screen.pendingFtp).toBeNull();
    expect(live.screen.dto?.ftpW).toBe(245);
    expect(ftpValue(live.screen)).toBe("245");
    expect(live.screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "sim"
    );
  });

  it("keeps focus on a control across a changed poll", async () => {
    const live = liveMounted();
    await flush();
    const go = live.screen.querySelector<HTMLElement>("sb-button-primary");
    go?.focus();
    expect(document.activeElement).toBe(go);

    live.setDto(withDto({ ftpW: 245 }));
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(document.activeElement).toBe(go);
  });

  it("recovers from the read error state when a poll answers", async () => {
    const fixture = createFixtureTransport("default");
    let first = true;
    const changed = withDto({ ftpW: 245, effectiveFtpW: 245 });
    setTransport((command, args) => {
      if (command !== "pre_ride_check") return fixture(command, args);
      if (first) {
        first = false;
        return Promise.reject(new Error("pre_ride_check failed"));
      }
      return Promise.resolve(structuredClone(changed));
    });
    const { screen } = mountScreen();
    await flush();
    expect(screen.error).not.toBeNull();
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__error")?.hidden
    ).toBe(false);

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(screen.error).toBeNull();
    expect(screen.dto?.ftpW).toBe(245);
    expect(
      screen.querySelector(".sb-screen-pre-ride-check__ftp .sb-pref-row__value")?.textContent
    ).toBe("245 W");
  });
});

describe("pre-ride busy ring node identity (issue 731)", () => {
  it("keeps an unchanged device row and its ring across applyRefreshed", async () => {
    const dto = withDto({
      devices: [
        device({ id: "ble:t", name: "Wahoo Kickr", role: "control", state: "ready", control: true, power: true, ready: true }),
        device({ id: "ble:h", name: "Polar H10", role: "heartRate", state: "connecting", heartRate: true, ready: false })
      ]
    });
    const screen = await renderDto(dto);
    const row = screen.querySelector(".sb-screen-pre-ride-check__device[data-role=\"heartRate\"]");
    const ring = row?.querySelector(".sb-device-row__state .sb-spinner");
    expect(ring).not.toBeNull();

    const next = structuredClone(dto);
    next.name = `${next.name} changed`;
    screen.applyRefreshed(next);
    await flush();
    expect(screen.querySelector(".sb-screen-pre-ride-check__device[data-role=\"heartRate\"]")).toBe(
      row
    );
    expect(screen.querySelector(".sb-device-row__state .sb-spinner")).toBe(ring);

    // A new state on the busy device replaces its row and ring.
    const flipped = structuredClone(next);
    const busyDevice = flipped.devices.find((entry) => entry.role === "heartRate");
    if (busyDevice === undefined) throw new Error("busy device missing");
    busyDevice.state = "reconnecting";
    screen.applyRefreshed(flipped);
    await flush();
    const after = screen.querySelector(".sb-device-row__state .sb-spinner");
    expect(after).not.toBeNull();
    expect(after).not.toBe(ring);
  });

  it("repaints the cluster line without touching the device rows", async () => {
    const dto = withDto({
      devices: [
        device({ id: "ble:h", name: "Polar H10", role: "heartRate", state: "connecting", heartRate: true, ready: false }),
        device({ id: "ble:s", name: "Garmin strap", role: "heartRate", state: "ready", heartRate: true, ready: true })
      ]
    });
    const screen = await renderDto(dto);
    const row = screen.querySelector(".sb-screen-pre-ride-check__device");
    const ring = row?.querySelector(".sb-spinner");
    expect(ring).not.toBeNull();
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__device")).toHaveLength(2);
    screen.cluster = structuredClone(clusterStateFixture) as unknown as ClusterStateDto;
    await flush();
    screen.cluster = structuredClone(clusterStateMirrorFixture) as unknown as ClusterStateDto;
    await flush();
    expect(screen.querySelector(".sb-screen-pre-ride-check__device")).toBe(row);
    expect(screen.querySelector(".sb-device-row__state .sb-spinner")).toBe(ring);
    expect(screen.querySelectorAll(".sb-screen-pre-ride-check__device")).toHaveLength(2);
  });
});
