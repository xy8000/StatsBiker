// <sb-screen-pre-ride-check> DOM tests (UI-10): the pre-ride read from the
// fixture transport, the plan summary, the read-only FTP / SCALE rows (no
// MAX HR row, no −/+ control), the ERG|SIM control-mode switch (carried mode,
// one-tap override, no navigation), one DeviceRow per device, the §8.6
// "3 + 1" missing-metric lines with GO still enabled, the one-tap GO route,
// the helpers and the read's error / retry path.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import preRideFixture from "../../tests/fixtures/pre-ride-check.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type DeviceLineDto, type PreRideDto, type Transport } from "../ipc";
import {
  FTP_STEP_W,
  PRE_RIDE_ACTIONS,
  SCALE_STEP_PERCENT,
  ScreenPreRideCheck,
  deviceRoleLabel,
  deviceStateLabel,
  deviceTone,
  effectiveFtpLine,
  ftpRowLabel,
  missingMetricLabel,
  preRideSubtitle,
  rangeLine,
  scaleRowValue,
  summaryCells
} from "./PreRideCheck";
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

    // The read-only value rows: FTP and SCALE.
    const ftp = screen.querySelector(".sb-screen-pre-ride-check__ftp");
    expect(ftp?.querySelector(".sb-pref-row__label")?.textContent).toBe("FTP");
    expect(ftp?.querySelector(".sb-pref-row__value")?.textContent).toBe("225 W");
    const scale = screen.querySelector(".sb-screen-pre-ride-check__scale");
    expect(scale?.querySelector(".sb-pref-row__label")?.textContent).toBe("Scale");
    expect(scale?.querySelector(".sb-pref-row__value")?.textContent).toBe(
      "100 % · effective FTP 225 W"
    );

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
  it("renders the missing-metric line from missingMetrics and keeps GO enabled", async () => {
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

  it("shows the stored start scale and the effective FTP in the SCALE row", async () => {
    const screen = await renderDto(
      withDto({ startScalePercent: 110, ftpW: 200, effectiveFtpW: 220 })
    );
    const scale = screen.querySelector(".sb-screen-pre-ride-check__scale");
    expect(scale?.querySelector(".sb-pref-row__label")?.textContent).toBe("Scale");
    expect(scale?.querySelector(".sb-pref-row__value")?.textContent).toBe(
      "110 % · effective FTP 220 W"
    );
  });

  it("keeps the phone composition read-only: no −/+ control and no MAX HR row", async () => {
    const screen = await renderDto(fixtureDto());

    expect(screen.querySelectorAll("sb-stepper")).toHaveLength(0);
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
      "danger",
      "warning"
    ]);
  });

  it("maps role and state words through the catalogue and keeps unknown words", () => {
    expect(deviceRoleLabel("control")).toBe(t("screens.preRideCheck.deviceRole.control"));
    expect(deviceRoleLabel("heartRate")).toBe(t("screens.preRideCheck.deviceRole.heartRate"));
    expect(deviceRoleLabel("power")).toBe("Power");
    expect(deviceRoleLabel("somethingNew")).toBe("somethingNew");
    expect(deviceStateLabel("ready")).toBe(t("screens.preRideCheck.deviceState.ready"));
    expect(deviceStateLabel("lost")).toBe(t("screens.preRideCheck.deviceState.lost"));
    expect(deviceStateLabel("somethingNew")).toBe("somethingNew");
  });

  it("gives a ready line the success tone, lost/closed danger and the rest warning", () => {
    expect(deviceTone(device({ state: "ready", ready: true }))).toBe("success");
    expect(deviceTone(device({ state: "lost", ready: false }))).toBe("danger");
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

  it("formats the FTP label and the SCALE value from the DTO", () => {
    expect(ftpRowLabel({ ftpIsDefault: false, ftpW: 225 })).toBe("FTP");
    expect(ftpRowLabel({ ftpIsDefault: true, ftpW: 200 })).toBe("FTP · defaults to 200 W");
    expect(scaleRowValue({ startScalePercent: 100, effectiveFtpW: 225 })).toBe(
      "100 % · effective FTP 225 W"
    );
    expect(scaleRowValue({ startScalePercent: 150, effectiveFtpW: 337.5 })).toBe(
      "150 % · effective FTP 338 W"
    );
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
  own: Array<Record<string, unknown>>;
}> {
  if (transport !== undefined) setTransport(transport);
  const screen = document.createElement("sb-screen-pre-ride-check") as ScreenPreRideCheck;
  const headers: Array<{ title: string; subtitle: string }> = [];
  const own: Array<Record<string, unknown>> = [];
  screen.setHeader = (title, subtitle) => headers.push({ title, subtitle });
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
  return { screen, headers, own };
}

function wideStepper(screen: ScreenPreRideCheck, which: "ftp" | "scale"): HTMLElement {
  const stepper = screen.querySelector(
    `.sb-screen-pre-ride-check__wide-${which}`
  ) as HTMLElement | null;
  if (stepper === null) throw new Error(`wide ${which} stepper missing`);
  return stepper;
}

function stepperValue(stepper: HTMLElement): string {
  return stepper.querySelector(".sb-stepper__value")?.textContent ?? "";
}

function stepperText(stepper: HTMLElement, className: string): string {
  return stepper.querySelector(`.${className}`)?.textContent ?? "";
}

function stepperButton(stepper: HTMLElement, which: "minus" | "plus"): HTMLButtonElement {
  const button = stepper.querySelector<HTMLButtonElement>(
    `.sb-stepper__button-${which}`
  );
  if (button === null) throw new Error(`stepper ${which} button missing`);
  return button;
}

describe("pre-ride check wide L02 composition (UI-19)", () => {
  it("renders the two steppers in the check column with the plan panel and devices beside it", async () => {
    const { screen, headers } = await renderWide(fixtureDto());

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    const layout = screen.querySelector(".sb-screen-pre-ride-check__wide-layout");
    expect(layout).not.toBeNull();

    const steppers = [...screen.querySelectorAll("sb-stepper")];
    expect(steppers).toHaveLength(2);
    expect(steppers[0]?.classList.contains("sb-screen-pre-ride-check__wide-ftp")).toBe(true);
    expect(steppers[1]?.classList.contains("sb-screen-pre-ride-check__wide-scale")).toBe(true);

    const ftp = wideStepper(screen, "ftp");
    expect(stepperText(ftp, "sb-stepper__label")).toBe("FTP");
    expect(stepperValue(ftp)).toBe("225");
    expect(stepperText(ftp, "sb-stepper__unit")).toBe("W");
    expect(stepperText(ftp, "sb-stepper__bounds")).toBe("150 – 300 W");

    const scale = wideStepper(screen, "scale");
    expect(stepperText(scale, "sb-stepper__label")).toBe("Scale");
    expect(stepperValue(scale)).toBe("100");
    expect(stepperText(scale, "sb-stepper__unit")).toBe("%");
    expect(stepperText(scale, "sb-stepper__bounds")).toBe("50 – 200 %");

    // The effective FTP line and the MODE block sit under the steppers.
    const check = screen.querySelector(".sb-screen-pre-ride-check__wide-check");
    expect(check?.querySelector(".sb-screen-pre-ride-check__effective-ftp")?.textContent).toBe(
      "effective FTP 225 W"
    );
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

    // GO is visible on the wide screen (the compact footer is not left hidden).
    const footer = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__footer");
    expect(footer?.hidden).toBe(false);
    expect(footer?.closest(".sb-screen-pre-ride-check__wide-actions")).not.toBeNull();
    // The compact body (the read-only PrefRows) is not attached on the wide screen.
    expect(screen.querySelector(".sb-screen-pre-ride-check__body")).toBeNull();
    expect(screen.querySelector("sb-pref-row")).toBeNull();
  });

  it("keeps GO and the mode control on the wide screen and reports the mode in the header", async () => {
    const { screen, headers, own } = await renderWide(fixtureDto());

    click(screen.querySelector("sb-button-primary"));
    await flush();
    expect(own).toEqual([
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
      if (command === "save_settings") return Promise.resolve(structuredClone(response));
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    click(stepperButton(wideStepper(screen, "ftp"), "plus"));
    await flush();

    expect(calls).toEqual([{ command: "save_settings", args: { patch: { ftpW: 230 } } }]);
    expect(screen.dto?.ftpW).toBe(230);
    expect(screen.pendingFtp).toBeNull();
    expect(stepperValue(wideStepper(screen, "ftp"))).toBe("230");
    expect(screen.querySelector(".sb-screen-pre-ride-check__effective-ftp")?.textContent).toBe(
      "effective FTP 230 W"
    );
    expect(stepperText(wideStepper(screen, "ftp"), "sb-stepper__label")).toBe("FTP");

    // The default label follows the answer's ftpIsDefault (WKT-16).
    response = withDto({ ftpW: 200, effectiveFtpW: 200, ftpIsDefault: true });
    click(stepperButton(wideStepper(screen, "ftp"), "minus"));
    await flush();

    expect(calls).toHaveLength(2);
    expect(stepperValue(wideStepper(screen, "ftp"))).toBe("200");
    expect(stepperText(wideStepper(screen, "ftp"), "sb-stepper__label")).toBe(
      "FTP · defaults to 200 W"
    );
    expect(screen.querySelector(".sb-screen-pre-ride-check__effective-ftp")?.textContent).toBe(
      "effective FTP 200 W"
    );
  });

  it("bounds the start-scale stepper at 50–200 % and disables the control at the bound", async () => {
    const calls: SaveCall[] = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        return Promise.resolve(
          withDto({ startScalePercent: 101, effectiveFtpW: 227 })
        );
      }
      return createFixtureTransport("default")(command, args);
    };

    const atMin = await renderWide(withDto({ startScalePercent: 50, effectiveFtpW: 113 }), transport);
    expect(stepperButton(wideStepper(atMin.screen, "scale"), "minus").disabled).toBe(true);
    expect(stepperButton(wideStepper(atMin.screen, "scale"), "plus").disabled).toBe(false);
    expect(wideStepper(atMin.screen, "scale").getAttribute("data-state")).toBe("at bound");
    // A press on the disabled bound emits nothing.
    click(stepperButton(wideStepper(atMin.screen, "scale"), "minus"));
    await flush();
    expect(calls).toEqual([]);
    atMin.screen.remove();

    const atMax = await renderWide(withDto({ startScalePercent: 200, effectiveFtpW: 450 }), transport);
    expect(stepperButton(wideStepper(atMax.screen, "scale"), "plus").disabled).toBe(true);
    expect(stepperButton(wideStepper(atMax.screen, "scale"), "minus").disabled).toBe(false);
    expect(stepperText(wideStepper(atMax.screen, "scale"), "sb-stepper__bounds")).toBe(
      "50 – 200 %"
    );
    atMax.screen.remove();

    const middle = await renderWide(withDto({ startScalePercent: 100, effectiveFtpW: 225 }), transport);
    click(stepperButton(wideStepper(middle.screen, "scale"), "plus"));
    await flush();
    expect(calls).toEqual([{ command: "save_settings", args: { patch: { startScalePercent: 101 } } }]);
    expect(stepperValue(wideStepper(middle.screen, "scale"))).toBe("101");
    expect(
      middle.screen.querySelector(".sb-screen-pre-ride-check__effective-ftp")?.textContent
    ).toBe("effective FTP 227 W");
  });

  it("discards a pending edit on cancel and ignores its late answer without another store write", async () => {
    const deferred: { resolve: ((dto: PreRideDto) => void) | null } = { resolve: null };
    const calls: SaveCall[] = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        return new Promise<PreRideDto>((resolve) => {
          deferred.resolve = resolve;
        });
      }
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    click(stepperButton(wideStepper(screen, "ftp"), "plus"));
    await flush();
    expect(calls).toHaveLength(1);
    expect(screen.pendingFtp).toBe(230);
    expect(stepperValue(wideStepper(screen, "ftp"))).toBe("230");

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
    expect(stepperValue(wideStepper(screen, "ftp"))).toBe("225");
    expect(screen.dto?.ftpW).toBe(225);
    // The cancel itself emits nothing to the store (no revert write).
    expect(calls).toHaveLength(1);

    // The late answer of the cancelled save does not land on screen.
    deferred.resolve?.(withDto({ ftpW: 230, effectiveFtpW: 230, ftpIsDefault: false }));
    await flush();
    expect(screen.dto?.ftpW).toBe(225);
    expect(stepperValue(wideStepper(screen, "ftp"))).toBe("225");
    expect(calls).toHaveLength(1);
  });

  it("falls back to the stored value and shows the error when the save is refused", async () => {
    const transport: Transport = (command) =>
      command === "save_settings"
        ? Promise.reject({ message: "store is read-only", retryable: true })
        : createFixtureTransport("default")(command);
    const { screen } = await renderWide(fixtureDto(), transport);

    click(stepperButton(wideStepper(screen, "ftp"), "plus"));
    await flush();

    expect(screen.pendingFtp).toBeNull();
    expect(stepperValue(wideStepper(screen, "ftp"))).toBe("225");
    expect(screen.saveError).toEqual({ message: "store is read-only", retryable: true });
    const line = screen.querySelector<HTMLElement>(".sb-screen-pre-ride-check__save-error");
    expect(line?.hidden).toBe(false);
    expect(line?.textContent).toBe("Could not save the setting (store is read-only)");
    expect(line?.getAttribute("role")).toBe("alert");
  });

  it("keeps only the latest of two fast presses in flight and applies its answer", async () => {
    const calls: SaveCall[] = [];
    const resolvers: Array<(dto: PreRideDto) => void> = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        return new Promise<PreRideDto>((resolve) => {
          resolvers.push(resolve);
        });
      }
      return createFixtureTransport("default")(command, args);
    };
    const { screen } = await renderWide(fixtureDto(), transport);

    const plus = stepperButton(wideStepper(screen, "ftp"), "plus");
    click(plus);
    await flush();
    click(plus);
    await flush();

    expect(calls.map((call) => call.args)).toEqual([
      { patch: { ftpW: 230 } },
      { patch: { ftpW: 235 } }
    ]);

    // The older answer arrives first and is dropped; the newer one lands.
    resolvers[0]?.(withDto({ ftpW: 230, effectiveFtpW: 230, ftpIsDefault: false }));
    await flush();
    expect(stepperValue(wideStepper(screen, "ftp"))).toBe("235");
    expect(screen.pendingFtp).toBe(235);

    resolvers[1]?.(withDto({ ftpW: 235, effectiveFtpW: 235, ftpIsDefault: false }));
    await flush();
    expect(screen.pendingFtp).toBeNull();
    expect(screen.dto?.ftpW).toBe(235);
    expect(stepperValue(wideStepper(screen, "ftp"))).toBe("235");
    expect(screen.querySelector(".sb-screen-pre-ride-check__effective-ftp")?.textContent).toBe(
      "effective FTP 235 W"
    );
  });

  it("bounds the FTP stepper from the DTO's ftpMinW/ftpMaxW and disables the control at the bound", async () => {
    const calls: SaveCall[] = [];
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "save_settings") {
        return Promise.resolve(withDto({ ftpW: 275, effectiveFtpW: 275, ftpIsDefault: false }));
      }
      return createFixtureTransport("default")(command, args);
    };

    const atMax = await renderWide(
      withDto({ ftpW: 280, ftpMinW: 160, ftpMaxW: 280, effectiveFtpW: 280 }),
      transport
    );
    const ftp = wideStepper(atMax.screen, "ftp");
    expect(stepperText(ftp, "sb-stepper__bounds")).toBe("160 – 280 W");
    expect(stepperButton(ftp, "plus").disabled).toBe(true);
    expect(stepperButton(ftp, "minus").disabled).toBe(false);
    click(stepperButton(ftp, "plus"));
    await flush();
    expect(calls).toEqual([]);

    click(stepperButton(ftp, "minus"));
    await flush();
    expect(calls).toEqual([{ command: "save_settings", args: { patch: { ftpW: 275 } } }]);
    expect(stepperValue(wideStepper(atMax.screen, "ftp"))).toBe("275");
  });

  it("exports the wide helpers with the fitted FTP bounds and the header copy", () => {
    const fixture = fixtureDto();
    expect(fixture.ftpMinW).toBe(150);
    expect(fixture.ftpMaxW).toBe(300);
    expect(FTP_STEP_W).toBe(5);
    expect(SCALE_STEP_PERCENT).toBe(1);
    expect(rangeLine(fixture.ftpMinW, fixture.ftpMaxW, "W")).toBe("150 – 300 W");
    expect(rangeLine(50, 200, "%")).toBe("50 – 200 %");
    expect(effectiveFtpLine({ effectiveFtpW: 337.5 })).toBe("effective FTP 338 W");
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
