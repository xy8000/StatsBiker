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
  type RetentionPolicyDto,
  type RetentionPreviewDto,
  type RetentionStateDto,
  type Transport
} from "../ipc";
import {
  FTP_MAX_W,
  FTP_MIN_W,
  RETENTION_POLICIES,
  SETTINGS_ACTIONS,
  ScreenSettings,
  controlModeWord,
  ftpLabel,
  maxHrSourceWord,
  maxHrValue,
  retentionConsequence,
  retentionDialogPrimary,
  retentionDialogTitle,
  retentionPolicyCaption,
  retentionPolicyLabel,
  parseFtpW,
  scaleValue
} from "./Settings";
import * as Settings from "./Settings";
import type { ScreenContext } from "./screen";
import { APP_VERSION } from "../version.generated";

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
    // The edit-in-place FTP entry: whole watts inside the sb-domain bounds.
    expect(parseFtpW("200")).toBe(200);
    expect(parseFtpW(" 150 ")).toBe(150);
    expect(parseFtpW("300")).toBe(300);
    expect(parseFtpW("149")).toBeNull();
    expect(parseFtpW("301")).toBeNull();
    expect(parseFtpW("200.5")).toBeNull();
    expect(parseFtpW("")).toBeNull();
    expect(parseFtpW("abc")).toBeNull();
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

    // Athlete section: the edit-in-place FTP control, the caption, scale and mode.
    expect(text(screen, ".sb-screen-settings__athlete sb-section-label")).toBe("Athlete");
    const ftp = screen.querySelector(".sb-screen-settings__ftp");
    expect(ftp?.querySelector(".sb-screen-settings__ftp-label")?.textContent).toBe(
      "FTP · defaults to 200 W"
    );
    expect(ftp?.querySelector(".sb-screen-settings__ftp-value")?.textContent).toBe("200 W");
    expect(ftp?.querySelector("sb-stepper")).toBeNull();
    expect(ftp?.querySelector(".sb-screen-settings__ftp-bounds")?.textContent).toBe("150 – 300 W");
    const ftpInput = ftp?.querySelector<HTMLInputElement>(".sb-screen-settings__ftp-input");
    expect(ftpInput?.hidden).toBe(true);
    expect(ftpInput?.getAttribute("type")).toBe("number");
    expect(ftpInput?.getAttribute("aria-label")).toBe("FTP in watts");
    expect(ftpInput?.getAttribute("min")).toBe("150");
    expect(ftpInput?.getAttribute("max")).toBe("300");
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
    expect(text(screen, ".sb-screen-settings__max-hr sb-section-label")).toBe("Max heart rate");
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

    // No v0.4 settings row exists on the v0.2 route (Q28 = a): the v0.2
    // privacy block carries the retention policy only (UI-31).
    for (const word of ["Devices", "Signals", "Sync", "Backup", "Restore", "Permissions"]) {
      expect(screen.textContent ?? "").not.toContain(word);
    }

    // The four blocks are one card shape; the version line closes the screen.
    expect(screen.querySelectorAll(".sb-screen-settings__card")).toHaveLength(4);
    const footer = screen.querySelector<HTMLElement>(".sb-screen-settings__footer");
    expect(footer).not.toBeNull();
    expect(footer?.tagName).toBe("FOOTER");
    expect(footer?.querySelector(".sb-screen-settings__app-name")?.textContent).toBe("StatsBiker");
    expect(footer?.querySelector(".sb-screen-settings__version")?.textContent).toBe(
      `${t("app.footer.version")} ${APP_VERSION}`
    );
    expect(footer?.textContent).toBe(`StatsBiker ${t("app.footer.version")} ${APP_VERSION}`);
    const body = screen.querySelector(".sb-screen-settings__body");
    expect(body?.lastElementChild).toBe(footer);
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
  it("renders the edit-in-place FTP on the wide block and reports the shell header", async () => {
    const mounted = mountScreen({ wide: true, store: measuredDto() });
    await flush();
    const screen = mounted.screen;

    expect(screen.getAttribute("data-layout")).toBe("wide");
    // The compact header is not attached on the wide composition.
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(mounted.headers).toContainEqual({ title: "Settings", subtitle: "" });

    // One FTP control on both compositions: the compact stepper is gone too.
    expect(screen.querySelector(".sb-screen-settings__ftp sb-stepper")).toBeNull();
    const ftp = screen.querySelector(".sb-screen-settings__ftp");
    expect(ftp?.querySelector(".sb-screen-settings__ftp-label")?.textContent).toBe("FTP");
    expect(ftp?.querySelector(".sb-screen-settings__ftp-value")?.textContent).toBe("225 W");
    expect(ftp?.querySelector(".sb-screen-settings__ftp-bounds")?.textContent).toBe("150 – 300 W");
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
});

describe("Settings FTP edit-in-place", () => {
  function ftpValueButton(screen: ScreenSettings): HTMLButtonElement {
    const button = screen.querySelector<HTMLButtonElement>(".sb-screen-settings__ftp-value");
    if (button === null) throw new Error("FTP value button missing");
    return button;
  }

  function ftpInputOf(screen: ScreenSettings): HTMLInputElement {
    const input = screen.querySelector<HTMLInputElement>(".sb-screen-settings__ftp-input");
    if (input === null) throw new Error("FTP input missing");
    return input;
  }

  it("opens the editor on a click, saves a typed value on Enter and re-renders the answer", async () => {
    const mounted = mountScreen({ store: freshDto() });
    await flush();
    const screen = mounted.screen;

    expect(screen.ftpEditing).toBe(false);
    click(ftpValueButton(screen));
    await flush();
    expect(screen.ftpEditing).toBe(true);
    const input = ftpInputOf(screen);
    expect(input.hidden).toBe(false);
    expect(ftpValueButton(screen).hidden).toBe(true);
    expect(input.value).toBe("200");
    expect(document.activeElement).toBe(input);

    setInput(input, "235");
    input.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })
    );
    await flush();

    const saves = mounted.calls.filter((call) => call.command === "save_settings");
    expect(saves).toHaveLength(1);
    expect(saves[0]?.args).toEqual({ patch: { ftpW: 235 } });

    // The fixture answer: FTP 230 W, scale 105 %, effective 242 W, not default.
    expect(screen.ftpEditing).toBe(false);
    expect(screen.ftpEntryError).toBeNull();
    expect(input.hidden).toBe(true);
    expect(ftpValueButton(screen).hidden).toBe(false);
    expect(ftpValueButton(screen).textContent).toBe("230 W");
    expect(screen.querySelector(".sb-screen-settings__ftp-label")?.textContent).toBe("FTP");
    expect(
      screen.querySelector(".sb-screen-settings__scale .sb-pref-row__value")?.textContent
    ).toBe("105 % · effective FTP 242 W");
    expect(screen.pendingFtp).toBeNull();
    expect(screen.saveError).toBeNull();
  });

  it("works on the wide composition too and commits on blur", async () => {
    const mounted = mountScreen({ wide: true, store: freshDto() });
    await flush();
    const screen = mounted.screen;

    click(ftpValueButton(screen));
    await flush();
    const input = ftpInputOf(screen);
    expect(input.value).toBe("200");
    setInput(input, "215");
    input.dispatchEvent(new Event("blur"));
    await flush();

    const saves = mounted.calls.filter((call) => call.command === "save_settings");
    expect(saves).toHaveLength(1);
    expect(saves[0]?.args).toEqual({ patch: { ftpW: 215 } });
    expect(ftpValueButton(screen).textContent).toBe("230 W");
  });

  it("cancels on Escape without a command and keeps the stored value", async () => {
    const mounted = mountScreen({ store: freshDto() });
    await flush();
    const screen = mounted.screen;

    click(ftpValueButton(screen));
    await flush();
    const input = ftpInputOf(screen);
    setInput(input, "250");
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();

    expect(screen.ftpEditing).toBe(false);
    expect(ftpValueButton(screen).hidden).toBe(false);
    expect(ftpValueButton(screen).textContent).toBe("200 W");
    expect(screen.ftpEntryError).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
    // A late blur after Escape must not commit the abandoned text.
    input.dispatchEvent(new Event("blur"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
  });

  it("refuses empty, non-whole and out-of-bounds entries with the inline message and sends nothing", async () => {
    const mounted = mountScreen({ store: freshDto() });
    await flush();
    const screen = mounted.screen;
    click(ftpValueButton(screen));
    await flush();
    const input = ftpInputOf(screen);

    for (const invalid of ["", "149", "301", "200.5", "0"]) {
      setInput(input, invalid);
      input.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })
      );
      await flush();
      expect(screen.ftpEditing).toBe(true);
      expect(screen.ftpEntryError).toBe(t("screens.settings.athlete.ftpInvalid"));
      const error = screen.querySelector<HTMLElement>(".sb-screen-settings__ftp-error");
      expect(error?.hidden).toBe(false);
      expect(error?.textContent).toBe(t("screens.settings.athlete.ftpInvalid"));
    }
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);

    // Escape closes the editor and clears the message.
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.ftpEditing).toBe(false);
    expect(screen.ftpEntryError).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__ftp-error")?.hidden).toBe(true);
  });

  it("closes without a command when the typed value equals the stored FTP", async () => {
    const mounted = mountScreen({ store: freshDto() });
    await flush();
    const screen = mounted.screen;
    click(ftpValueButton(screen));
    await flush();
    const input = ftpInputOf(screen);
    setInput(input, "200");
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
    expect(screen.ftpEditing).toBe(false);
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
    expect(ftpValueButton(screen).textContent).toBe("200 W");
  });

  it("falls back to the stored FTP and shows the core's message when save_settings fails", async () => {
    const mounted = mountScreen({ store: freshDto(), failSaveSettings: true });
    await flush();
    const screen = mounted.screen;
    click(ftpValueButton(screen));
    await flush();
    const input = ftpInputOf(screen);
    setInput(input, "225");
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();

    expect(ftpValueButton(screen).textContent).toBe("200 W");
    expect(screen.pendingFtp).toBeNull();
    expect(screen.saveError?.message).toBe("disk full");
    expect(text(screen, ".sb-screen-settings__save-error")).toBe(
      "Could not save the setting (disk full)"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__save-error")?.hidden).toBe(
      false
    );
  });

  it("ignores an FTP value click before the settings read has answered", async () => {
    const mounted = mountScreen({ failRead: true });
    await flush();
    const screen = mounted.screen;

    expect(screen.dto).toBeNull();
    const value = screen.querySelector<HTMLButtonElement>(".sb-screen-settings__ftp-value");
    expect(value).not.toBeNull();
    click(value);
    await flush();
    expect(screen.ftpEditing).toBe(false);
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
  });

  it("ignores a non-commit key and a cancel while closed, and the focus callback when the editor closed first", async () => {
    const mounted = mountScreen({ store: freshDto() });
    await flush();
    const screen = mounted.screen;
    const input = ftpInputOf(screen);

    // Escape while not editing is a no-op.
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.ftpEditing).toBe(false);

    // Click then Escape in the same tick: the queued focus callback finds the input hidden.
    click(ftpValueButton(screen));
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.ftpEditing).toBe(false);
    expect(input.hidden).toBe(true);

    // A key that is neither Enter nor Escape leaves the editor open.
    click(ftpValueButton(screen));
    await flush();
    expect(screen.ftpEditing).toBe(true);
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    await flush();
    expect(screen.ftpEditing).toBe(true);
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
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

// ---- UI-31: the PRIVACY & DATA retention block ------------------------------

interface RetentionHarness {
  root: HTMLElement;
  screen: ScreenSettings;
  calls: Call[];
  rides: string[];
  policy: RetentionPolicyDto;
  eligible: Record<RetentionPolicyDto, string[]>;
  headers: Array<{ title: string; subtitle: string }>;
}

/**
 * Mount Settings over a transport whose retention state follows the store:
 * `retention_preview` counts the harness's eligible rides, `save_retention_policy`
 * stores the policy (so a re-mount reads it back) and `delete_expired_rides`
 * removes the policy's eligible rides from both lists.
 */
function mountRetention(
  options: {
    wide?: boolean;
    policy?: RetentionPolicyDto;
    rides?: string[];
    eligible?: Partial<Record<RetentionPolicyDto, string[]>>;
    failRead?: boolean;
    failRefresh?: string;
    failPreview?: string;
    failSave?: string;
    failDelete?: string;
  } = {}
): RetentionHarness {
  const state: RetentionHarness = {
    root: document.createElement("div"),
    screen: null as unknown as ScreenSettings,
    calls: [],
    rides: [...(options.rides ?? ["ride-old-1", "ride-old-2", "ride-new-3"])],
    policy: options.policy ?? "keepForever",
    eligible: {
      keepForever: [],
      months12: [...(options.eligible?.months12 ?? ["ride-old-1", "ride-old-2"])],
      months6: [...(options.eligible?.months6 ?? ["ride-old-1"])]
    },
    headers: []
  };
  document.body.append(state.root);
  const preview = (policy: RetentionPolicyDto): RetentionPreviewDto => ({
    policy,
    rideCount: state.eligible[policy].length
  });
  const stateDto = (): RetentionStateDto => ({ policy: state.policy, preview: preview(state.policy) });
  const inner = createFixtureTransport("default");
  let retentionReads = 0;
  const transport: Transport = (command, args) => {
    state.calls.push({ command, args });
    switch (command) {
      case "athlete_settings":
        return Promise.resolve(structuredClone(freshDto()) as unknown as AthleteSettingsDto);
      case "retention_state": {
        retentionReads += 1;
        if (options.failRead === true) return Promise.reject({ message: "store locked", retryable: true });
        if (options.failRefresh !== undefined && retentionReads >= 2) {
          return Promise.reject({ message: options.failRefresh, retryable: false });
        }
        return Promise.resolve(structuredClone(stateDto()));
      }
      case "retention_preview": {
        if (options.failPreview !== undefined) {
          return Promise.reject({ message: options.failPreview, retryable: false });
        }
        const policy = (args?.policy ?? "keepForever") as RetentionPolicyDto;
        return Promise.resolve(structuredClone(preview(policy)));
      }
      case "save_retention_policy": {
        if (options.failSave !== undefined) {
          return Promise.reject({ message: options.failSave, retryable: false });
        }
        const policy = (args?.policy ?? "keepForever") as RetentionPolicyDto;
        state.policy = policy;
        return Promise.resolve(structuredClone(stateDto()));
      }
      case "delete_expired_rides": {
        if (options.failDelete !== undefined) {
          return Promise.reject({ message: options.failDelete, retryable: false });
        }
        const policy = (args?.policy ?? "keepForever") as RetentionPolicyDto;
        if (args?.confirmed !== true) {
          return Promise.reject({
            message: "rides are deleted only after the explicit confirmation",
            retryable: false
          });
        }
        const ids = [...state.eligible[policy]];
        for (const key of RETENTION_POLICIES) {
          state.eligible[key] = state.eligible[key].filter((id) => !ids.includes(id));
        }
        state.rides = state.rides.filter((id) => !ids.includes(id));
        return Promise.resolve(
          ids.map((rideId) => ({ rideId, deletedAtEpochMs: 1797445200000 }))
        );
      }
      default:
        return inner(command, args);
    }
  };
  setTransport(transport);
  const ctx: ScreenContext = {
    route: "settings",
    navigate: vi.fn(),
    wide: options.wide === true,
    setHeader: (title, subtitle) => state.headers.push({ title, subtitle })
  };
  Settings.mount(state.root, ctx);
  state.screen = state.root.querySelector("sb-screen-settings") as ScreenSettings;
  return state;
}

function policyRow(screen: ScreenSettings, policy: RetentionPolicyDto): HTMLButtonElement {
  const row = screen.querySelector<HTMLButtonElement>(`.sb-screen-settings__policy-row[data-policy="${policy}"]`);
  if (row === null) throw new Error(`policy row missing: ${policy}`);
  return row;
}

function dialogOf(screen: ScreenSettings): HTMLElement {
  const card = screen.querySelector<HTMLElement>("sb-dialog-danger");
  if (card === null) throw new Error("DialogDanger missing");
  return card;
}

describe("Settings retention formatting helpers (UI-31)", () => {
  it("labels the three policies, the consequence, the dialog and the labels", () => {
    expect(RETENTION_POLICIES).toEqual(["keepForever", "months12", "months6"]);
    expect(retentionPolicyLabel("keepForever")).toBe("Keep raw forever");
    expect(retentionPolicyLabel("months12")).toBe("12 months");
    expect(retentionPolicyLabel("months6")).toBe("6 months");
    expect(retentionPolicyCaption("keepForever")).toBe("The default. Nothing is ever deleted.");
    expect(retentionPolicyCaption("months12")).toBe("");
    expect(retentionPolicyCaption("months6")).toBe("");
    expect(retentionConsequence("keepForever", 0)).toBe("0 rides · nothing to delete");
    expect(retentionConsequence("months12", 2)).toBe("2 rides older than 12 months");
    expect(retentionConsequence("months12", 1)).toBe("1 ride older than 12 months");
    expect(retentionConsequence("months6", 1)).toBe("1 ride older than 6 months");
    expect(retentionConsequence("months6", -3)).toBe("0 rides older than 6 months");
    expect(retentionConsequence("months12", Number.NaN)).toBe("0 rides older than 12 months");
    expect(retentionDialogTitle(0)).toBe("Delete 0 rides?");
    expect(retentionDialogTitle(1)).toBe("Delete 1 ride?");
    expect(retentionDialogTitle(30)).toBe("Delete 30 rides?");
    expect(retentionDialogPrimary(1)).toBe("Delete 1 ride");
    expect(retentionDialogPrimary(30)).toBe("Delete 30 rides");
  });
});

describe("Settings retention block — policy, consequence and Apply (UI-31)", () => {
  it("shows the fresh store: keepForever selected, 0 rides / nothing to delete and a disabled delete action", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;

    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__privacy")?.hidden).toBe(false);
    expect(text(screen, ".sb-screen-settings__privacy sb-section-label")).toBe("Privacy & data");
    expect(text(screen, ".sb-screen-settings__retention-title")).toBe("Retention");

    const group = screen.querySelector(".sb-screen-settings__policy-group");
    expect(group?.getAttribute("role")).toBe("radiogroup");
    expect(group?.getAttribute("aria-label")).toBe("Retention policy");
    const rows = [...screen.querySelectorAll<HTMLButtonElement>(".sb-screen-settings__policy-row")];
    expect(rows.map((row) => row.getAttribute("data-policy"))).toEqual([
      "keepForever",
      "months12",
      "months6"
    ]);
    expect(rows.map((row) => row.getAttribute("role"))).toEqual(["radio", "radio", "radio"]);
    expect(rows.map((row) => row.getAttribute("aria-checked"))).toEqual(["true", "false", "false"]);
    expect(rows.map((row) => row.querySelector(".sb-screen-settings__policy-label")?.textContent)).toEqual([
      "Keep raw forever",
      "12 months",
      "6 months"
    ]);
    const captions = [...screen.querySelectorAll<HTMLElement>(".sb-screen-settings__policy-caption")];
    expect(captions.map((caption) => caption.textContent)).toEqual([
      "The default. Nothing is ever deleted.",
      "",
      ""
    ]);
    expect(captions.map((caption) => caption.hidden)).toEqual([false, true, true]);

    expect(text(screen, ".sb-screen-settings__consequence")).toBe("0 rides · nothing to delete");
    expect(screen.querySelector(".sb-screen-settings__consequence")?.getAttribute("data-count")).toBe("0");
    expect(text(screen, ".sb-screen-settings__retention-rule")).toBe(
      "Nothing is deleted automatically."
    );

    const apply = screen.querySelector("sb-button-primary");
    expect(apply?.getAttribute("label")).toBe("Apply retention");
    expect(apply?.hasAttribute("disabled")).toBe(false);
    const del = screen.querySelector(".sb-screen-settings__delete-old");
    expect(del?.getAttribute("label")).toBe("Delete old rides…");
    expect(del?.hasAttribute("disabled")).toBe(true);
    expect(del?.getAttribute("aria-disabled")).toBe("true");

    expect(mounted.calls.filter((call) => call.command === "retention_state")).toHaveLength(1);
  });

  it("picking 12 months and 6 months re-queries the preview count; picking the stored policy restores it", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;

    click(policyRow(screen, "months12"));
    await flush();
    expect(
      mounted.calls.filter((call) => call.command === "retention_preview").map((call) => call.args)
    ).toEqual([{ policy: "months12" }]);
    expect(policyRow(screen, "months12").getAttribute("aria-checked")).toBe("true");
    expect(policyRow(screen, "keepForever").getAttribute("aria-checked")).toBe("false");
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("2 rides older than 12 months");
    expect(screen.querySelector(".sb-screen-settings__delete-old")?.hasAttribute("disabled")).toBe(false);

    click(policyRow(screen, "months6"));
    await flush();
    expect(
      mounted.calls.filter((call) => call.command === "retention_preview").map((call) => call.args)
    ).toEqual([{ policy: "months12" }, { policy: "months6" }]);
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("1 ride older than 6 months");

    // Picking the stored keepForever again needs no new preview read.
    click(policyRow(screen, "keepForever"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "retention_preview")).toHaveLength(2);
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("0 rides · nothing to delete");
    expect(screen.querySelector(".sb-screen-settings__delete-old")?.hasAttribute("disabled")).toBe(true);
  });

  it("Apply retention persists the policy and the stored value survives a re-open", async () => {
    const first = mountRetention();
    await flush();
    click(policyRow(first.screen, "months12"));
    await flush();
    click(first.screen.querySelector("sb-button-primary"));
    await flush();

    const saves = first.calls.filter((call) => call.command === "save_retention_policy");
    expect(saves).toHaveLength(1);
    expect(saves[0]?.args).toEqual({ policy: "months12" });
    expect(first.screen.selectedPolicy).toBe("months12");
    expect(first.screen.retention?.policy).toBe("months12");

    // Re-open: the same transport answers retention_state with months12.
    Settings.unmount();
    const second = mountRetention({ policy: first.policy });
    await flush();
    expect(policyRow(second.screen, "months12").getAttribute("aria-checked")).toBe("true");
    expect(text(second.screen, ".sb-screen-settings__consequence")).toBe("2 rides older than 12 months");
  });

  it("shows a failed Apply inline and keeps the selected policy", async () => {
    const mounted = mountRetention({ failSave: "disk full" });
    await flush();
    click(policyRow(mounted.screen, "months12"));
    await flush();
    click(mounted.screen.querySelector("sb-button-primary"));
    await flush();

    expect(mounted.screen.retentionError).toBe("Could not save the retention policy (disk full)");
    expect(text(mounted.screen, ".sb-screen-settings__retention-error")).toBe(
      "Could not save the retention policy (disk full)"
    );
    expect(policyRow(mounted.screen, "months12").getAttribute("aria-checked")).toBe("true");
    expect(mounted.policy).toBe("keepForever");
  });

  it("shows a failed preview inline and keeps the delete action disabled", async () => {
    const mounted = mountRetention({ failPreview: "clock missing" });
    await flush();
    click(policyRow(mounted.screen, "months12"));
    await flush();

    expect(mounted.screen.retentionError).toBe("Could not count the old rides (clock missing)");
    expect(mounted.screen.preview).toBeNull();
    expect(mounted.screen.querySelector(".sb-screen-settings__delete-old")?.hasAttribute("disabled")).toBe(
      true
    );
  });

  it("a failed read of the stored retention shows the screen error state", async () => {
    const mounted = mountRetention({ failRead: true });
    await flush();
    expect(mounted.screen.error?.message).toBe("store locked");
    expect(mounted.screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(true);
  });

  it("renders the same retention block on the wide composition", async () => {
    const mounted = mountRetention({ wide: true });
    await flush();
    const screen = mounted.screen;
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(text(screen, ".sb-screen-settings__privacy sb-section-label")).toBe("Privacy & data");
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("0 rides · nothing to delete");
    click(policyRow(screen, "months12"));
    await flush();
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("2 rides older than 12 months");
    expect(mounted.headers.at(-1)?.title).toBe("Settings");
  });
});

describe("Settings delete-old-rides confirmation (UI-31)", () => {
  it("opens DialogDanger with the count and the requirement line; no export or zip control exists", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    click(policyRow(screen, "months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();

    expect(screen.deleteDialogOpen).toBe(true);
    const dialog = dialogOf(screen);
    expect(dialog.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Delete 2 rides?");
    expect(dialog.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      "export in the ride detail first"
    );
    const secondary = dialog.querySelector("sb-button-secondary");
    const primary = dialog.querySelector("sb-button-primary");
    expect(secondary?.getAttribute("label")).toBe("Cancel");
    expect(primary?.getAttribute("label")).toBe("Delete 2 rides");
    // Only the two actions exist: nothing exports, zips or shows a folder.
    const controls = [...dialog.querySelectorAll("sb-button-primary, sb-button-secondary, button")];
    expect(controls.map((control) => control.getAttribute("label") ?? control.textContent)).toEqual([
      "Cancel",
      "Delete 2 rides"
    ]);
    expect((dialog.textContent ?? "").toLowerCase()).not.toContain("zip");
    expect((dialog.textContent ?? "").toLowerCase()).not.toContain("export,");
  });

  it("Cancel closes the confirmation without calling delete_expired_rides", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    click(policyRow(screen, "months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    click(dialogOf(screen).querySelector("sb-button-secondary"));
    await flush();

    expect(screen.deleteDialogOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "delete_expired_rides")).toHaveLength(0);
    expect(mounted.calls.filter((call) => call.command === "delete_ride")).toHaveLength(0);
  });

  it("confirm deletes the store's eligible set for the selected policy and refreshes the count", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    click(policyRow(screen, "months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    click(dialogOf(screen).querySelector("sb-button-primary"));
    await flush();

    const bulk = mounted.calls.filter((call) => call.command === "delete_expired_rides");
    expect(bulk.map((call) => call.args)).toEqual([{ policy: "months12", confirmed: true }]);
    // The UI names the policy only: no ride_history guess and no per-ride calls.
    expect(mounted.calls.filter((call) => call.command === "ride_history")).toHaveLength(0);
    expect(mounted.calls.filter((call) => call.command === "delete_ride")).toHaveLength(0);
    expect(screen.deleteDialogOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    // The eligible rides are gone from the store; the newer ride stays.
    expect(mounted.rides).toEqual(["ride-new-3"]);
    expect(mounted.eligible.months12).toEqual([]);
    // History re-read reflects the deletion, and the state was refreshed.
    expect(mounted.calls.filter((call) => call.command === "retention_state").length).toBeGreaterThanOrEqual(2);
    expect(screen.selectedPolicy).toBe("keepForever");
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("0 rides · nothing to delete");
    expect(screen.querySelector(".sb-screen-settings__delete-old")?.hasAttribute("disabled")).toBe(true);
  });

  it("names a single old ride in the singular", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    click(policyRow(screen, "months6"));
    await flush();
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("1 ride older than 6 months");
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    const dialog = dialogOf(screen);
    expect(dialog.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Delete 1 ride?");
    expect(dialog.querySelector("sb-button-primary")?.getAttribute("label")).toBe("Delete 1 ride");
  });

  it("keeps the dialog open with the core message when delete_expired_rides refuses", async () => {
    const mounted = mountRetention({ failDelete: "ride is busy" });
    await flush();
    const screen = mounted.screen;
    click(policyRow(screen, "months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    click(dialogOf(screen).querySelector("sb-button-primary"));
    await flush();

    expect(screen.deleteDialogOpen).toBe(true);
    expect(screen.deleteError).toBe("Could not delete the old rides (ride is busy)");
    expect(text(screen, ".sb-screen-settings__delete-error")).toBe(
      "Could not delete the old rides (ride is busy)"
    );
    expect(mounted.rides).toEqual(["ride-old-1", "ride-old-2", "ride-new-3"]);
  });

  it("shows the inline error when the stored state re-read after deleting fails", async () => {
    const mounted = mountRetention({ failRefresh: "store busy" });
    await flush();
    const screen = mounted.screen;
    click(policyRow(screen, "months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    click(dialogOf(screen).querySelector("sb-button-primary"));
    await flush();

    // The rides were deleted and the dialog closed; the failed re-read is inline.
    expect(mounted.rides).toEqual(["ride-new-3"]);
    expect(screen.deleteDialogOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(screen.retentionError).toBe("Could not count the old rides (store busy)");
    expect(text(screen, ".sb-screen-settings__retention-error")).toBe(
      "Could not count the old rides (store busy)"
    );
  });

  it("dismissing the scrim closes the confirmation without deleting", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    click(policyRow(screen, "months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    const shell = screen.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    shell?.dispatchEvent(new CustomEvent("sb-action", { bubbles: true, detail: { name: SETTINGS_ACTIONS.deleteCancel } }));
    await flush();

    expect(screen.deleteDialogOpen).toBe(false);
    expect(mounted.calls.filter((call) => call.command === "delete_expired_rides")).toHaveLength(0);
  });
});
