// <sb-screen-settings> DOM tests (UI-30): the Settings route — the
// `athlete_settings` read, the athlete block (FTP control, boundary caption,
// scale / control-mode read-outs), the max-HR block (`not set` on a fresh
// store, the typed measured value calling `save_max_hr`, `Estimate from age`
// calling `estimate_max_hr` and its deviation note), the five heart-rate bands
// in the neutral palette (contract HrZoneRow rows compact, the ZONE / % MAX HR /
// BPM table wide), the wide FTP stepper writing through `save_settings`, the
// error / retry path and the lifecycle — plus "no v0.4 settings row exists".
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import athleteSettingsFixture from "../../tests/fixtures/athlete-settings.json";
import estimateMaxHrFixture from "../../tests/fixtures/estimate-max-hr.json";
import saveMaxHrFixture from "../../tests/fixtures/save-max-hr.json";
import saveSettingsFixture from "../../tests/fixtures/save-settings.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type AthleteSettingsDto,
  type PreRideDto,
  type Transport
} from "../ipc";
import {
  FTP_MAX_W,
  FTP_MIN_W,
  SETTINGS_ACTIONS,
  ScreenSettings,
  controlModeWord,
  ftpLabel,
  maxHrSourceWord,
  maxHrValue,
  scaleValue
} from "./Settings";
import * as Settings from "./Settings";
import type { ScreenContext } from "./screen";

const flush = async (turns = 40): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function freshDto(): AthleteSettingsDto {
  return structuredClone(athleteSettingsFixture) as unknown as AthleteSettingsDto;
}

function measuredDto(): AthleteSettingsDto {
  return structuredClone(saveMaxHrFixture) as unknown as AthleteSettingsDto;
}

function estimatedDto(): AthleteSettingsDto {
  return structuredClone(estimateMaxHrFixture) as unknown as AthleteSettingsDto;
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenSettings;
  calls: Call[];
  headers: Array<{ title: string; subtitle: string }>;
}

/**
 * Mount the screen over a transport whose state answers follow the store: a
 * successful `save_max_hr` / `estimate_max_hr` answers the rebuilt DTO and the
 * next `athlete_settings` read returns it.
 */
function mountScreen(
  options: {
    wide?: boolean;
    store?: AthleteSettingsDto | (() => AthleteSettingsDto);
    failRead?: boolean;
    failSaveSettings?: boolean;
    failSaveMaxHr?: string;
    failEstimateMaxHr?: string;
  } = {}
): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const calls: Call[] = [];
  const headers: Array<{ title: string; subtitle: string }> = [];
  let store: AthleteSettingsDto =
    typeof options.store === "function"
      ? options.store()
      : (options.store ?? freshDto());
  let failRead = options.failRead === true;
  const inner = createFixtureTransport("default");

  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    switch (command) {
      case "athlete_settings":
        if (failRead) return Promise.reject({ message: "store locked", retryable: true });
        return Promise.resolve(structuredClone(store) as unknown as AthleteSettingsDto);
      case "save_max_hr":
        if (options.failSaveMaxHr !== undefined) {
          return Promise.reject({ message: options.failSaveMaxHr, retryable: false });
        }
        store = measuredDto();
        return Promise.resolve(structuredClone(store) as unknown as AthleteSettingsDto);
      case "estimate_max_hr":
        if (options.failEstimateMaxHr !== undefined) {
          return Promise.reject({ message: options.failEstimateMaxHr, retryable: false });
        }
        store = estimatedDto();
        return Promise.resolve(structuredClone(store) as unknown as AthleteSettingsDto);
      case "save_settings":
        if (options.failSaveSettings === true) {
          return Promise.reject({ message: "disk full", retryable: false });
        }
        return Promise.resolve(
          structuredClone(saveSettingsFixture) as unknown as PreRideDto
        );
      default:
        return inner(command, args);
    }
  };
  setTransport(transport);

  const ctx: ScreenContext = {
    route: "settings",
    navigate: vi.fn(),
    wide: options.wide === true,
    setHeader: (title, subtitle) => headers.push({ title, subtitle })
  };
  Settings.mount(root, ctx);
  const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
  return {
    root,
    screen,
    calls,
    headers,
    ...(failRead ? {} : {})
  };
}

function setInput(input: HTMLInputElement, value: string): void {
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

function text(screen: ScreenSettings, selector: string): string | null {
  return screen.querySelector(selector)?.textContent ?? null;
}

afterEach(() => {
  Settings.unmount();
  document.body.replaceChildren();
  setTransport(null);
});

describe("Settings formatting helpers", () => {
  it("labels the FTP, the scale read-out, the control mode and the max HR", () => {
    const fresh = freshDto();
    expect(ftpLabel(fresh)).toBe("FTP · defaults to 200 W");
    expect(ftpLabel(measuredDto())).toBe("FTP");
    expect(scaleValue({ startScalePercent: 105, effectiveFtpW: 242 })).toBe(
      "105 % · effective FTP 242 W"
    );
    expect(controlModeWord("erg")).toBe("ERG");
    expect(controlModeWord("sim")).toBe("SIM");
    expect(controlModeWord("resistance")).toBe("resistance");
    expect(maxHrValue(fresh)).toBe("not set");
    expect(maxHrValue(measuredDto())).toBe("185 bpm");
    expect(maxHrSourceWord(null)).toBe("");
    expect(maxHrSourceWord("measured")).toBe("measured");
    expect(maxHrSourceWord("estimated")).toBe("estimated");
    // An unknown source word prints as-is (never a silent empty cell).
    expect(maxHrSourceWord("derived")).toBe("derived");
    expect(FTP_MIN_W).toBe(150);
    expect(FTP_MAX_W).toBe(300);
  });
});

describe("Settings read (fresh store: max HR not set)", () => {
  it("reads athlete_settings once and renders the athlete block with no max HR and no zone row", async () => {
    const mounted = mountScreen();
    await flush();

    expect(mounted.calls.filter((call) => call.command === "athlete_settings")).toHaveLength(1);
    const screen = mounted.screen;
    expect(screen.getAttribute("data-route")).toBe("settings");
    expect(screen.getAttribute("data-layout")).toBe("compact");

    // Compact header: title + back, no action slot.
    const header = screen.querySelector("sb-screen-header-phone");
    expect(header?.querySelector("h1")?.textContent).toBe(t("screens.settings.title"));
    expect(
      header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__back")?.hidden
    ).toBe(false);
    expect(
      header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action")?.hidden
    ).toBe(true);

    // Athlete section: the read-only FTP row, the caption, scale and mode.
    expect(text(screen, ".sb-screen-settings__athlete sb-section-label")).toBe("Athlete");
    const ftp = screen.querySelector(".sb-screen-settings__ftp");
    expect(ftp?.querySelector(".sb-pref-row__label")?.textContent).toBe("FTP · defaults to 200 W");
    expect(ftp?.querySelector(".sb-pref-row__value")?.textContent).toBe("200 W");
    expect(ftp?.querySelector("sb-stepper")).toBeNull();
    expect(text(screen, ".sb-screen-settings__boundary")).toBe(
      "Applies from the next segment boundary"
    );
    expect(
      screen.querySelector(".sb-screen-settings__scale .sb-pref-row__value")?.textContent
    ).toBe("100 % · effective FTP 200 W");
    expect(
      screen.querySelector(".sb-screen-settings__mode .sb-pref-row__label")?.textContent
    ).toBe("Control mode");
    expect(
      screen.querySelector(".sb-screen-settings__mode .sb-pref-row__value")?.textContent
    ).toBe("ERG");

    // Max HR: `not set`, no source word, no note; the inputs are usable.
    expect(text(screen, ".sb-screen-settings__maxhr-label")).toBe("Max heart rate");
    expect(text(screen, ".sb-screen-settings__maxhr-value")).toBe("not set");
    expect(screen.querySelector(".sb-screen-settings__maxhr-value")?.getAttribute("data-state")).toBe(
      "unset"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__maxhr-unit")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__maxhr-source")?.hidden).toBe(
      true
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__maxhr-note")?.hidden).toBe(true);
    const inputs = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-settings__input")];
    expect(inputs).toHaveLength(2);
    expect(inputs[0]?.value).toBe("");
    expect(inputs[0]?.getAttribute("type")).toBe("number");
    expect(inputs[0]?.getAttribute("aria-label")).toBe("Max heart rate in bpm");
    expect(inputs[1]?.value).toBe("");
    expect(inputs[1]?.getAttribute("aria-label")).toBe("Age in years");
    // The two entry labels: the measured prompt and the age hint `220 − age`
    // (the hint span must survive the label text render).
    const entryLabels = [...screen.querySelectorAll<HTMLElement>(".sb-screen-settings__entry-label")];
    expect(entryLabels.map((label) => label.textContent)).toEqual([
      "Type a measured value",
      "Age · 220 − age"
    ]);
    // Both entries carry an enabled action and a label.
    const actions = [...screen.querySelectorAll<HTMLElement>(".sb-screen-settings__entry-action")];
    expect(actions.map((action) => action.getAttribute("label"))).toEqual([
      "Save",
      "Estimate from age"
    ]);
    expect(actions.every((action) => !action.hasAttribute("disabled"))).toBe(true);

    // Zones: the section label, no band row and the empty caption.
    expect(text(screen, ".sb-screen-settings__zones sb-section-label")).toBe("Heart-rate zones");
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-settings__zone-table")).toBeNull();
    expect(text(screen, ".sb-screen-settings__zones-empty")).toBe(
      "Set a max heart rate to see the five heart-rate zones."
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__zones-empty")?.hidden).toBe(
      false
    );

    // No v0.4 settings row exists on the v0.2 athlete block (Q28 = a).
    for (const word of ["Devices", "Signals", "Sync", "Backup", "Restore", "Permissions", "Privacy", "Retention"]) {
      expect(screen.textContent ?? "").not.toContain(word);
    }
  });
});

describe("Settings max HR — typed measured value and age estimate", () => {
  it("typing 185 and pressing Save calls save_max_hr { bpm: 185 } and renders 185 / measured with five bands", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    const measured = screen.querySelectorAll<HTMLInputElement>(".sb-screen-settings__input")[0];
    if (measured === undefined) throw new Error("measured input missing");
    setInput(measured, "185");
    click(screen.querySelectorAll(".sb-screen-settings__entry-action")[0]);
    await flush();

    const save = mounted.calls.filter((call) => call.command === "save_max_hr");
    expect(save).toHaveLength(1);
    expect(save[0]?.args).toEqual({ request: { bpm: 185 } });

    expect(text(screen, ".sb-screen-settings__maxhr-value")).toBe("185 bpm");
    expect(screen.querySelector(".sb-screen-settings__maxhr-value")?.getAttribute("data-state")).toBe(
      "set"
    );
    expect(text(screen, ".sb-screen-settings__maxhr-source")).toBe("measured");
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__maxhr-source")?.hidden).toBe(
      false
    );
    // A measured value is not an estimate: no deviation note.
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__maxhr-note")?.hidden).toBe(true);

    const rows = [...screen.querySelectorAll("sb-hr-zone-row")];
    expect(rows).toHaveLength(5);
    expect(rows.map((row) => row.getAttribute("data-zone-index"))).toEqual(["1", "2", "3", "4", "5"]);
    expect(rows.map((row) => row.querySelector(".sb-hr-zone-row__name")?.textContent)).toEqual([
      "Z1",
      "Z2",
      "Z3",
      "Z4",
      "Z5"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-hr-zone-row__pct")?.textContent)).toEqual([
      "50–60 %",
      "60–70 %",
      "70–80 %",
      "80–90 %",
      "90–100 %"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-hr-zone-row__range")?.textContent)).toEqual([
      "93–111 bpm",
      "111–130 bpm",
      "130–148 bpm",
      "148–167 bpm",
      "167–185 bpm"
    ]);
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__zones-empty")?.hidden).toBe(
      true
    );
    // The measured input now holds the stored value.
    expect(measured.value).toBe("185");
  });

  it("entering age 34 and pressing Estimate from age calls estimate_max_hr { age: 34 } and shows estimated + the note", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    const inputs = screen.querySelectorAll<HTMLInputElement>(".sb-screen-settings__input");
    const age = inputs[1];
    if (age === undefined) throw new Error("age input missing");
    setInput(age, "34");
    click(screen.querySelectorAll(".sb-screen-settings__entry-action")[1]);
    await flush();

    const estimate = mounted.calls.filter((call) => call.command === "estimate_max_hr");
    expect(estimate).toHaveLength(1);
    expect(estimate[0]?.args).toEqual({ request: { age: 34 } });

    expect(text(screen, ".sb-screen-settings__maxhr-value")).toBe("186 bpm");
    expect(text(screen, ".sb-screen-settings__maxhr-source")).toBe("estimated");
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__maxhr-note")?.hidden).toBe(
      false
    );
    expect(text(screen, ".sb-screen-settings__maxhr-note")).toBe(
      "±10–12 bpm typical — an estimate is stored as an estimate"
    );
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);
    // The age field is cleared; the measured field now carries the estimate.
    expect(age.value).toBe("");
    expect(inputs[0]?.value).toBe("186");
  });

  it("submits the measured value on Enter in the field", async () => {
    const mounted = mountScreen();
    await flush();
    const measured = mounted.screen.querySelectorAll<HTMLInputElement>(
      ".sb-screen-settings__input"
    )[0];
    if (measured === undefined) throw new Error("measured input missing");
    setInput(measured, "190");
    measured.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })
    );
    await flush();

    const save = mounted.calls.filter((call) => call.command === "save_max_hr");
    expect(save).toHaveLength(1);
    expect(save[0]?.args).toEqual({ request: { bpm: 190 } });
  });

  it("refuses an empty or non-numeric entry with an inline message and no command", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    click(screen.querySelectorAll(".sb-screen-settings__entry-action")[0]);
    await flush();
    expect(text(screen, ".sb-screen-settings__entry-error")).toBe(
      t("screens.settings.athlete.maxHr.invalidBpm")
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__entry-error")?.hidden).toBe(
      false
    );
    expect(mounted.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(0);

    const inputs = screen.querySelectorAll<HTMLInputElement>(".sb-screen-settings__input");
    const age = inputs[1];
    if (age === undefined) throw new Error("age input missing");
    setInput(age, "34.5");
    click(screen.querySelectorAll(".sb-screen-settings__entry-action")[1]);
    await flush();
    expect(text(screen, ".sb-screen-settings__entry-error")).toBe(
      t("screens.settings.athlete.maxHr.invalidAge")
    );
    expect(mounted.calls.filter((call) => call.command === "estimate_max_hr")).toHaveLength(0);
  });

  it("shows the core's message when save_max_hr refuses the value", async () => {
    const mounted = mountScreen({ failSaveMaxHr: "max HR must be 1 to 255 bpm" });
    await flush();
    const screen = mounted.screen;
    const measured = screen.querySelectorAll<HTMLInputElement>(".sb-screen-settings__input")[0];
    if (measured === undefined) throw new Error("measured input missing");
    setInput(measured, "999");
    click(screen.querySelectorAll(".sb-screen-settings__entry-action")[0]);
    await flush();

    expect(text(screen, ".sb-screen-settings__entry-error")).toBe("max HR must be 1 to 255 bpm");
    expect(screen.entryError).toBe("max HR must be 1 to 255 bpm");
    // The stored state is untouched: still `not set` with no zone row.
    expect(text(screen, ".sb-screen-settings__maxhr-value")).toBe("not set");
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(0);
  });

  it("submits the age estimate on Enter in the age field", async () => {
    const mounted = mountScreen();
    await flush();
    const inputs = mounted.screen.querySelectorAll<HTMLInputElement>(".sb-screen-settings__input");
    const age = inputs[1];
    if (age === undefined) throw new Error("age input missing");
    setInput(age, "34");
    age.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })
    );
    await flush();

    const estimate = mounted.calls.filter((call) => call.command === "estimate_max_hr");
    expect(estimate).toHaveLength(1);
    expect(estimate[0]?.args).toEqual({ request: { age: 34 } });
    expect(text(mounted.screen, ".sb-screen-settings__maxhr-value")).toBe("186 bpm");
  });

  it("shows the core's message when estimate_max_hr refuses the age", async () => {
    const mounted = mountScreen({ failEstimateMaxHr: "age must be 10 to 100 years" });
    await flush();
    const screen = mounted.screen;
    const age = screen.querySelectorAll<HTMLInputElement>(".sb-screen-settings__input")[1];
    if (age === undefined) throw new Error("age input missing");
    setInput(age, "3");
    click(screen.querySelectorAll(".sb-screen-settings__entry-action")[1]);
    await flush();

    expect(text(screen, ".sb-screen-settings__entry-error")).toBe("age must be 10 to 100 years");
    expect(text(screen, ".sb-screen-settings__maxhr-value")).toBe("not set");
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(0);
  });
});

describe("Settings wide L07 composition", () => {
  it("renders the FTP stepper on the wide block and reports the shell header", async () => {
    const mounted = mountScreen({ wide: true, store: measuredDto() });
    await flush();
    const screen = mounted.screen;

    expect(screen.getAttribute("data-layout")).toBe("wide");
    // The compact header is not attached on the wide composition.
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(mounted.headers).toContainEqual({ title: "Settings", subtitle: "" });

    const stepper = screen.querySelector(".sb-screen-settings__ftp sb-stepper");
    expect(stepper).not.toBeNull();
    expect(stepper?.querySelector(".sb-stepper__label")?.textContent).toBe("FTP");
    expect(stepper?.querySelector(".sb-stepper__value")?.textContent).toBe("225");
    expect(stepper?.querySelector(".sb-stepper__unit")?.textContent).toBe("W");
    expect(stepper?.querySelector(".sb-stepper__bounds")?.textContent).toBe("150 – 300 W");
    // The compact PrefRow FTP is not drawn inside the wide column.
    expect(screen.querySelector(".sb-screen-settings__ftp sb-pref-row")).toBeNull();
    expect(text(screen, ".sb-screen-settings__boundary")).toBe(
      "Applies from the next segment boundary"
    );

    // The five bands are the L07 table (ZONE / % MAX HR / BPM), not the rows.
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(0);
    const table = screen.querySelector(".sb-screen-settings__zone-table");
    expect(table).not.toBeNull();
    expect(table?.querySelector("thead")?.textContent).toContain("Zone");
    expect(
      [...table?.querySelectorAll("thead th") ?? []].map((cell) => cell.getAttribute("data-column"))
    ).toEqual(["zone", "percent", "bpm"]);
    const rows = [...table?.querySelectorAll(".sb-screen-settings__zone-row") ?? []];
    expect(rows).toHaveLength(5);
    expect(
      rows.map((row) => row.querySelector('th[data-column="zone"]')?.textContent)
    ).toEqual(["Z1", "Z2", "Z3", "Z4", "Z5"]);
    expect(
      rows.map((row) => row.querySelector('td[data-column="percent"]')?.textContent)
    ).toEqual(["50–60 %", "60–70 %", "70–80 %", "80–90 %", "90–100 %"]);
    expect(
      rows.map((row) => row.querySelector('td[data-column="bpm"]')?.textContent)
    ).toEqual(["93–111 bpm", "111–130 bpm", "130–148 bpm", "148–167 bpm", "167–185 bpm"]);
  });

  it("shows one stored value on both compositions", async () => {
    const stored = estimatedDto();
    const compact = mountScreen({ store: stored });
    await flush();
    expect(text(compact.screen, ".sb-screen-settings__maxhr-value")).toBe("186 bpm");
    expect(text(compact.screen, ".sb-screen-settings__maxhr-source")).toBe("estimated");
    expect(compact.screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);

    const wide = mountScreen({ wide: true, store: stored });
    await flush();
    expect(text(wide.screen, ".sb-screen-settings__maxhr-value")).toBe("186 bpm");
    expect(text(wide.screen, ".sb-screen-settings__maxhr-source")).toBe("estimated");
    expect(wide.screen.querySelectorAll(".sb-screen-settings__zone-row")).toHaveLength(5);
    expect(wide.screen.querySelector(".sb-screen-settings__maxhr-note")?.textContent).toBe(
      "±10–12 bpm typical — an estimate is stored as an estimate"
    );
  });

  it("steps the wide FTP stepper through save_settings and re-renders the answer", async () => {
    const mounted = mountScreen({ wide: true, store: freshDto() });
    await flush();
    const screen = mounted.screen;
    const stepper = screen.querySelector(".sb-screen-settings__ftp sb-stepper");
    const plus = stepper?.querySelector<HTMLButtonElement>(".sb-stepper__button-plus");
    click(plus);
    await flush();

    const saves = mounted.calls.filter((call) => call.command === "save_settings");
    expect(saves).toHaveLength(1);
    expect(saves[0]?.args).toEqual({ patch: { ftpW: 205 } });

    // The fixture answer: FTP 230 W, scale 105 %, effective 242 W, not default.
    expect(stepper?.querySelector(".sb-stepper__value")?.textContent).toBe("230");
    expect(stepper?.querySelector(".sb-stepper__label")?.textContent).toBe("FTP");
    expect(
      screen.querySelector(".sb-screen-settings__scale .sb-pref-row__value")?.textContent
    ).toBe("105 % · effective FTP 242 W");
    expect(screen.pendingFtp).toBeNull();
    expect(screen.saveError).toBeNull();
  });

  it("falls back to the stored FTP when save_settings fails", async () => {
    const mounted = mountScreen({
      wide: true,
      store: freshDto(),
      failSaveSettings: true
    });
    await flush();
    const screen = mounted.screen;
    const stepper = screen.querySelector(".sb-screen-settings__ftp sb-stepper");
    click(stepper?.querySelector(".sb-stepper__button-minus"));
    await flush();

    expect(stepper?.querySelector(".sb-stepper__value")?.textContent).toBe("200");
    expect(screen.saveError?.message).toBe("disk full");
    expect(text(screen, ".sb-screen-settings__save-error")).toBe(
      "Could not save the setting (disk full)"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__save-error")?.hidden).toBe(
      false
    );
  });
});

describe("Settings read error and lifecycle", () => {
  it("renders the error state with Retry and re-reads on the retry action", async () => {
    const mounted = mountScreen({ failRead: true });
    await flush();
    const screen = mounted.screen;

    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(true);
    const errorView = screen.querySelector(".sb-screen-settings__error");
    expect(errorView?.querySelector(".sb-empty-state__title")?.textContent).toBe(
      t("app.error.title")
    );
    const retry = errorView?.querySelector<HTMLButtonElement>(".sb-empty-state__action");
    expect(retry?.textContent).toBe(t("app.error.retry"));

    // The retry calls the read again; the answer replaces the error state.
    const reads = mounted.calls.filter((call) => call.command === "athlete_settings");
    expect(reads).toHaveLength(1);
    setTransport((command, args) => {
      if (command === "athlete_settings") return Promise.resolve(freshDto());
      return createFixtureTransport("default")(command, args);
    });
    click(retry);
    await flush();

    expect(screen.error).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(false);
    expect(text(screen, ".sb-screen-settings__maxhr-value")).toBe("not set");
  });

  it("accepts an AthleteSettingsDto through update() and ignores an answer after unmount()", async () => {
    let answer: ((dto: AthleteSettingsDto) => void) | null = null;
    setTransport((command) => {
      if (command === "athlete_settings") {
        return new Promise<AthleteSettingsDto>((resolve) => {
          answer = resolve;
        });
      }
      return createFixtureTransport("default")(command, undefined);
    });

    const root = document.createElement("div");
    document.body.append(root);
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(true);

    Settings.update(measuredDto());
    await flush();
    expect(text(screen, ".sb-screen-settings__maxhr-value")).toBe("185 bpm");
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);

    Settings.unmount();
    // A late answer is dropped: the detached element does not re-render.
    (answer as unknown as (dto: AthleteSettingsDto) => void)?.(freshDto());
    await flush();
    expect(screen.dto?.maxHrBpm).toBe(185);
  });

  it("emits no routed sb-action of its own (back travels to the shell untouched)", async () => {
    const mounted = mountScreen({ store: measuredDto() });
    await flush();
    const own: Array<Record<string, unknown>> = [];
    mounted.root.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && event.target === mounted.screen) {
        own.push({ ...detail });
      }
    });
    // The header's own back control emits on the header, which bubbles on to
    // the shell; the screen never re-emits it under its own name.
    click(mounted.screen.querySelector(".sb-screen-header-phone__back"));
    await flush();
    expect(own).toEqual([]);
    expect(SETTINGS_ACTIONS.retry).toBe("retry");
  });
});
