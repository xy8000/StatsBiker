// <sb-screen-setup> DOM tests (UI-47, UI-51, v0.4 implementation plan order
// 43; PLT-21, PLT-15, §8.11; DSN-08, Q47 = a): the setup screen over a
// scripted transport — the purpose block and the permission rows the platform
// raises (three rows with state and the denied explanation; none on the
// Linux laptop), `ask_permission` on a row tap and the denied `Retry`,
// `open_permission_settings` on the denied `Open settings` followed by the
// `setup_state` re-read, the athlete block (FTP on the contract stepper with
// the visible default, max HR with its source or the typed entry while unset)
// writing through the Settings block's own commands (`save_settings`,
// `save_max_hr`), `Continue` calling `complete_setup` and leaving through
// the shell's back edge, the error state with its Retry, the wide
// composition's footer primary, and the late-answer guards.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import {
  askPermission,
  completeSetup,
  openPermissionSettings,
  saveMaxHr,
  saveSettings,
  setTransport,
  setupState,
  type AthleteSettingsDto,
  type SaveSettingsAnswerDto,
  type SetupAthleteDto,
  type SetupDto,
  type SetupPermissionRowDto
} from "../ipc";
import {
  FTP_MAX_W,
  FTP_MIN_W,
  MAX_HR_MAX_BPM,
  MAX_HR_MIN_BPM,
  SETUP_COMMIT_DEBOUNCE_MS,
  ScreenSetup,
  SETUP_ACTIONS,
  clampValue,
  parseBpmDraft,
  parseFtpDraft,
  setupFtpCaption,
  setupMaxHrCaption,
  setupMaxHrPair,
  setupPermissionDeniedText,
  setupPermissionLabel,
  setupPermissionMeta,
  setupPermissionRows,
  setupPermissionStateWord,
  wholeBpm
} from "./Setup";
import * as Setup from "./Setup";
import type { ScreenContext } from "./screen";

const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Deferred<T> {
  readonly promise: Promise<T>;
  readonly resolve: (value: T) => void;
  readonly reject: (reason?: unknown) => void;
}

function deferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

type Override = (args?: Record<string, unknown>) => unknown;

interface MountOptions {
  readonly wide?: boolean;
  readonly overrides?: Record<string, Override>;
}

interface Mounted {
  readonly root: HTMLElement;
  readonly screen: ScreenSetup;
  readonly calls: Call[];
  readonly footers: { label: string; action: string; disabled: boolean }[];
}

function row(
  word: string,
  state: string,
  purpose: string
): SetupPermissionRowDto {
  return { row: word, state, purpose };
}

function athlete(overrides: Partial<SetupAthleteDto> = {}): SetupAthleteDto {
  return {
    ftpW: 200,
    ftpIsDefault: true,
    maxHrBpm: null,
    maxHrSource: null,
    ...overrides
  };
}

function setupDto(overrides: Partial<SetupDto> = {}): SetupDto {
  return {
    firstRun: true,
    permissionRows: [],
    athlete: athlete(),
    ...overrides
  };
}

function rowsDto(): SetupDto {
  return setupDto({
    permissionRows: [
      row("bluetoothScan", "granted", "find and control the trainer, the pedals and the straps"),
      row(
        "location",
        "denied",
        "Android requires it for BLE discovery; the app does not record or use a position"
      ),
      row("notifications", "notAsked", "say that a ride is running and that the trainer dropped, with the screen off; and that cluster sync is running while the app is minimised")
    ],
    athlete: athlete({ ftpW: 225, ftpIsDefault: false, maxHrBpm: 185, maxHrSource: "estimated" })
  });
}

function athleteSettings(overrides: Partial<AthleteSettingsDto> = {}): AthleteSettingsDto {
  return {
    ftpW: 225,
    ftpIsDefault: false,
    startScalePercent: 100,
    effectiveFtpW: 225,
    controlMode: "erg",
    maxHrBpm: 184,
    maxHrSource: "measured",
    hrZones: [],
    powerZones: [],
    sweetSpot: { name: "Sweet Spot", percentRange: "88–94 %", wattRange: "198–212 W" },
    athleteName: "",
    ...overrides
  } as AthleteSettingsDto;
}

function preRideAnswer(ftpW: number, ftpIsDefault = false): SaveSettingsAnswerDto {
  // Issue 461: the `save_settings` answer carries the rebuilt athlete
  // settings in every session state and the pre-ride check only while a
  // workout is selected — Setup has none, so `preRide` is null.
  return {
    settings: athleteSettings({ ftpW, ftpIsDefault, effectiveFtpW: ftpW }),
    preRide: null
  };
}

function mountedTransport(
  initial: SetupDto,
  overrides: Record<string, Override> = {}
): { transport: (command: string, args?: Record<string, unknown>) => Promise<unknown>; calls: Call[] } {
  const calls: Call[] = [];
  let state = structuredClone(initial);
  const transport = (command: string, args?: Record<string, unknown>): Promise<unknown> => {
    calls.push({ command, args });
    const override = overrides[command];
    if (override !== undefined) {
      try {
        return Promise.resolve(override(args));
      } catch (error: unknown) {
        return Promise.reject(error);
      }
    }
    switch (command) {
      case "setup_state":
        return Promise.resolve(structuredClone(state));
      case "ask_permission": {
        const asked = typeof args?.row === "string" ? args.row : "";
        state = {
          ...state,
          permissionRows: setupPermissionRows(state).map((entry) =>
            entry.row === asked ? { ...entry, state: "granted" } : entry
          )
        };
        return Promise.resolve(structuredClone(state));
      }
      case "open_permission_settings": {
        // UI-51: the grant a return from the OS settings screen makes.
        const asked = typeof args?.row === "string" ? args.row : "";
        state = {
          ...state,
          permissionRows: setupPermissionRows(state).map((entry) =>
            entry.row === asked ? { ...entry, state: "granted" } : entry
          )
        };
        return Promise.resolve(structuredClone(state));
      }
      case "complete_setup": {
        state = {
          ...state,
          firstRun: false,
          athlete: athlete({
            ftpW: typeof args?.ftpW === "number" ? args.ftpW : state.athlete.ftpW,
            ftpIsDefault: false,
            maxHrBpm: typeof args?.maxHrBpm === "number" ? args.maxHrBpm : null,
            maxHrSource:
              typeof args?.maxHrBpm === "number" && typeof args?.maxHrSource === "string"
                ? args.maxHrSource
                : null
          })
        };
        return Promise.resolve(structuredClone(state));
      }
      case "save_settings": {
        const patch = (args as { patch?: { ftpW?: unknown } } | undefined)?.patch;
        const ftpW = typeof patch?.ftpW === "number" ? patch.ftpW : state.athlete.ftpW;
        state = {
          ...state,
          athlete: { ...state.athlete, ftpW, ftpIsDefault: false }
        };
        return Promise.resolve(preRideAnswer(ftpW));
      }
      case "save_max_hr": {
        const bpm = (args as { request?: { bpm?: unknown } } | undefined)?.request?.bpm;
        const value = typeof bpm === "number" ? bpm : state.athlete.maxHrBpm;
        state = {
          ...state,
          athlete: { ...state.athlete, maxHrBpm: value, maxHrSource: "measured" }
        };
        return Promise.resolve(athleteSettings({ maxHrBpm: value, maxHrSource: "measured" }));
      }
      default:
        return Promise.reject({ message: `unexpected command: ${command}`, retryable: false });
    }
  };
  return { transport, calls };
}

function mountScreen(initial: SetupDto, options: MountOptions = {}): Mounted {
  const { transport, calls } = mountedTransport(initial, options.overrides ?? {});
  setTransport(transport);
  const footers: { label: string; action: string; disabled: boolean }[] = [];
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = {
    route: "setup",
    navigate: vi.fn(),
    wide: options.wide === true,
    setHeader: vi.fn(),
    setFooterAction: (label, actionName, disabled) =>
      footers.push({ label, action: actionName, disabled: disabled === true })
  };
  Setup.mount(root, ctx);
  const screen = root.querySelector("sb-screen-setup") as ScreenSetup;
  return { root, screen, calls, footers };
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function typeInto(input: HTMLInputElement, value: string): void {
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

function text(element: Element | null | undefined, selector: string): string {
  return element?.querySelector(selector)?.textContent ?? "";
}

function texts(root: ParentNode, selector: string): string[] {
  return [...root.querySelectorAll(selector)].map((element) => element.textContent ?? "");
}

function visible(element: Element | null | undefined): boolean {
  return element !== null && element !== undefined && !(element as HTMLElement).hidden;
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("setup helpers", () => {
  it("maps the five row words and the three state words to the catalogue, unknown words as-is", () => {
    expect(setupPermissionLabel("bluetoothScan")).toBe("Bluetooth");
    expect(setupPermissionLabel("location")).toBe("Location");
    expect(setupPermissionLabel("notifications")).toBe("Notifications");
    expect(setupPermissionLabel("backgroundActivity")).toBe("Background activity");
    expect(setupPermissionLabel("batteryExemption")).toBe("Battery optimisation");
    expect(setupPermissionLabel("somethingElse")).toBe("somethingElse");
    expect(setupPermissionLabel(null as unknown as string)).toBe("");

    expect(setupPermissionStateWord("granted")).toBe("Granted");
    expect(setupPermissionStateWord("denied")).toBe("Denied");
    expect(setupPermissionStateWord("notAsked")).toBe("Not asked");
    expect(setupPermissionStateWord("paused")).toBe("paused");
    expect(setupPermissionStateWord(undefined as unknown as string)).toBe("");
  });

  it("states what stops working for every known denied row and nothing for an unknown one", () => {
    expect(setupPermissionDeniedText("bluetoothScan")).toBe(
      "Off — the trainer, the pedals and the straps cannot be found"
    );
    expect(setupPermissionDeniedText("location")).toBe("Off — nearby devices cannot be found");
    expect(setupPermissionDeniedText("notifications")).toContain(
      "live ride values and the pause stay hidden with the screen off; the ride still records"
    );
    expect(setupPermissionDeniedText("backgroundActivity")).toBe(
      "Off — recording stops when the screen locks"
    );
    expect(setupPermissionDeniedText("batteryExemption")).toBe(
      "Off — the app can be put to sleep while a ride records"
    );
    expect(setupPermissionDeniedText("mystery")).toBe("");
    expect(setupPermissionDeniedText(null as unknown as string)).toBe("");

    // The meta line is the core's purpose, except on a denied row where the
    // consequence (what stops working) replaces it.
    expect(setupPermissionMeta(row("location", "granted", "purpose line"))).toBe("purpose line");
    expect(setupPermissionMeta(row("location", "denied", "purpose line"))).toBe(
      "Off — nearby devices cannot be found"
    );
    expect(setupPermissionMeta(row("mystery", "denied", "purpose line"))).toBe("purpose line");
    expect(setupPermissionMeta({ row: "location", state: null, purpose: null } as unknown as SetupPermissionRowDto)).toBe("");
  });

  it("reads permission rows defensively and parses whole bpm values", () => {
    expect(setupPermissionRows(null)).toEqual([]);
    expect(setupPermissionRows({ firstRun: true } as unknown as SetupDto)).toEqual([]);
    expect(setupPermissionRows(rowsDto())).toHaveLength(3);

    expect(wholeBpm(185)).toBe(185);
    expect(wholeBpm(184.6)).toBe(185);
    expect(wholeBpm(0)).toBeNull();
    expect(wholeBpm(256)).toBeNull();
    expect(wholeBpm("185")).toBeNull();
    expect(wholeBpm(null)).toBeNull();
    expect(wholeBpm(Number.NaN)).toBeNull();

    expect(parseBpmDraft(" 185 ")).toBe(185);
    expect(parseBpmDraft("1")).toBe(1);
    expect(parseBpmDraft("255")).toBe(255);
    expect(parseBpmDraft("0")).toBeNull();
    expect(parseBpmDraft("256")).toBeNull();
    expect(parseBpmDraft("18.5")).toBeNull();
    expect(parseBpmDraft("abc")).toBeNull();
    expect(parseBpmDraft("")).toBeNull();
    expect(parseBpmDraft(null as unknown as string)).toBeNull();

    // The typed FTP field: whole watts 150–400 (the Settings dialog's bounds).
    expect(parseFtpDraft(" 300 ")).toBe(300);
    expect(parseFtpDraft("150")).toBe(150);
    expect(parseFtpDraft("400")).toBe(400);
    expect(parseFtpDraft("149")).toBeNull();
    expect(parseFtpDraft("401")).toBeNull();
    expect(parseFtpDraft("12.5")).toBeNull();
    expect(parseFtpDraft("-200")).toBeNull();
    expect(parseFtpDraft("abc")).toBeNull();
    expect(parseFtpDraft("")).toBeNull();
    expect(parseFtpDraft(null as unknown as string)).toBeNull();

    expect(clampValue(5, 10, 20)).toBe(10);
    expect(clampValue(25, 10, 20)).toBe(20);
    expect(clampValue(15, 10, 20)).toBe(15);
  });

  it("composes the FTP default caption and the max-HR source caption", () => {
    expect(setupFtpCaption(athlete())).toBe("defaults to 200 W");
    expect(setupFtpCaption(athlete({ ftpW: 225, ftpIsDefault: false }))).toBe("");
    expect(setupFtpCaption(athlete({ ftpIsDefault: null as unknown as boolean }))).toBe("");

    expect(setupMaxHrCaption(athlete())).toBe("not set");
    expect(setupMaxHrCaption(athlete({ maxHrBpm: 185, maxHrSource: "measured" }))).toBe("measured");
    expect(setupMaxHrCaption(athlete({ maxHrBpm: 185, maxHrSource: "estimated" }))).toBe(
      "estimated ±10–12 bpm"
    );
    // A value with an unknown source word invents no source label.
    expect(setupMaxHrCaption(athlete({ maxHrBpm: 185, maxHrSource: "guessed" }))).toBe("");
    expect(setupMaxHrCaption(athlete({ maxHrBpm: 185, maxHrSource: null }))).toBe("");
  });

  it("builds the complete_setup max-HR pair only from a whole bpm with its source word", () => {
    expect(setupMaxHrPair(athlete())).toEqual({ maxHrBpm: null, maxHrSource: null });
    expect(setupMaxHrPair(athlete({ maxHrBpm: 185, maxHrSource: "measured" }))).toEqual({
      maxHrBpm: 185,
      maxHrSource: "measured"
    });
    expect(setupMaxHrPair(athlete({ maxHrBpm: 185, maxHrSource: "estimated" }))).toEqual({
      maxHrBpm: 185,
      maxHrSource: "estimated"
    });
    // Half a pair is never sent (the core refuses it).
    expect(setupMaxHrPair(athlete({ maxHrBpm: 185, maxHrSource: null }))).toEqual({
      maxHrBpm: null,
      maxHrSource: null
    });
    expect(setupMaxHrPair(athlete({ maxHrBpm: 999, maxHrSource: "measured" }))).toEqual({
      maxHrBpm: null,
      maxHrSource: null
    });
  });

  it("exposes the WK-16 and ANA-12 bounds the screen renders", () => {
    expect(FTP_MIN_W).toBe(150);
    expect(FTP_MAX_W).toBe(400);
    expect(MAX_HR_MIN_BPM).toBe(1);
    expect(MAX_HR_MAX_BPM).toBe(255);
  });
});

describe("setup screen — rows and athlete block", () => {
  it("renders the athlete block and Continue only when the platform raises no rows (Q47 = a)", async () => {
    const mounted = mountScreen(setupDto());
    await flush();
    const screen = mounted.screen;

    expect(mounted.calls.filter((call) => call.command === "setup_state")).toHaveLength(1);
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(text(screen, "sb-screen-header-phone h1")).toBe(t("screens.setup.title"));
    expect(screen.querySelector(".sb-screen-header-phone__back")?.hasAttribute("hidden")).toBe(true);

    // No purpose block, no permission block, no checkbox for a permission the
    // platform cannot request.
    expect(visible(screen.querySelector(".sb-screen-setup__purpose"))).toBe(false);
    expect(visible(screen.querySelector(".sb-screen-setup__permissions"))).toBe(false);
    expect(screen.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-setup__permission-label")?.hasAttribute("hidden")).toBe(
      true
    );

    // The athlete block (issues #432 / #433, finding 9 of issue 460): both
    // values are the contract Stepper in its editable mode — the value slot is
    // a native number field with `inputmode="numeric"`, the ± cells step
    // beside it and the typed value applies on its own after a pause (no `Set`
    // cell).
    const ftp = screen.querySelector(".sb-screen-setup__ftp sb-stepper");
    const ftpProps = ftp as unknown as {
      label: string;
      value: number;
      min: number;
      max: number;
      step: number;
      bounds: string;
      editable: boolean;
    };
    // `label` and `min` equal the contract stepper's own defaults, so they
    // reflect no attribute (the early-return setters); the rendered label and
    // the value/step/bounds attributes carry the rest.
    expect(ftpProps.label).toBe("FTP");
    expect(text(ftp, ".sb-stepper__label")).toBe("FTP");
    expect(ftpProps.min).toBe(150);
    expect(ftpProps.editable).toBe(true);
    expect(ftp?.getAttribute("value")).toBe("200");
    expect(ftp?.getAttribute("max")).toBe("400");
    expect(ftp?.getAttribute("step")).toBe("5");
    expect(ftp?.hasAttribute("bounds")).toBe(true);
    expect(ftp?.getAttribute("bounds")).toBe("");
    expect(text(screen, ".sb-screen-setup__ftp .sb-stepper__unit")).toBe("W");
    const ftpInput = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    expect(ftpInput?.value).toBe("200");
    expect(ftpInput?.getAttribute("inputmode")).toBe("numeric");
    expect(ftpInput?.getAttribute("aria-label")).toBe(t("screens.setup.numbers.ftpAria"));
    expect(ftpInput?.getAttribute("min")).toBe("150");
    expect(ftpInput?.getAttribute("max")).toBe("400");
    expect(screen.querySelector(".sb-screen-setup__ftp .sb-stepper__button-set")).toBeNull();
    expect(text(screen, ".sb-screen-setup__ftp .sb-screen-setup__caption")).toBe("defaults to 200 W");
    expect(visible(screen.querySelector(".sb-screen-setup__ftp .sb-screen-setup__caption"))).toBe(true);

    // Max HR is unset: the text field is there anyway — empty (nothing is
    // invented), both step cells stay off, the contract word `not set` under it.
    const maxHr = screen.querySelector(".sb-screen-setup__max-hr sb-stepper");
    expect(visible(maxHr)).toBe(true);
    expect(text(screen, ".sb-screen-setup__max-hr .sb-stepper__label")).toBe("Max heart rate");
    const maxHrInput = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    expect(maxHrInput?.value).toBe("");
    expect(maxHrInput?.getAttribute("inputmode")).toBe("numeric");
    expect(maxHrInput?.getAttribute("aria-label")).toBe(t("screens.setup.numbers.maxHrAria"));
    expect(maxHrInput?.getAttribute("min")).toBe("1");
    expect(maxHrInput?.getAttribute("max")).toBe("255");
    expect(
      screen.querySelector<HTMLButtonElement>(
        ".sb-screen-setup__max-hr .sb-stepper__button-minus"
      )?.disabled
    ).toBe(true);
    expect(
      screen.querySelector<HTMLButtonElement>(
        ".sb-screen-setup__max-hr .sb-stepper__button-plus"
      )?.disabled
    ).toBe(true);
    expect(text(screen, ".sb-screen-setup__max-hr .sb-stepper__unit")).toBe("bpm");
    expect(screen.querySelector(".sb-screen-setup__max-hr .sb-stepper__button-set")).toBeNull();
    expect(text(screen, ".sb-screen-setup__max-hr .sb-screen-setup__caption")).toBe("not set");

    // The bottom bar is the frame's two-slot bar: Back | Continue.
    const bar = screen.querySelector("sb-bottom-bar-two-action");
    expect(bar?.hasAttribute("hidden")).toBe(false);
    expect(text(bar, ".sb-bottom-bar__slot--secondary")).toBe("Back");
    expect(text(bar, ".sb-bottom-bar__slot--primary")).toBe("Continue");
    expect(visible(screen.querySelector(".sb-screen-setup__action-error"))).toBe(false);
    expect(screen.querySelector(".sb-screen-setup__loading")?.hasAttribute("hidden")).toBe(true);
    expect(screen.querySelector(".sb-screen-setup__error")?.hasAttribute("hidden")).toBe(true);
  });

  it("draws a denied permission row as ONE box: both actions share the row element with its title, meta and status (issue 431)", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;

    const rows = [...screen.querySelectorAll(".sb-screen-setup__permission")];
    const deniedRow = rows[1];
    // The row element itself is the box: the contract ListTile (title, meta,
    // state word) and the one action row are its only two children, and the
    // permissions container holds rows only — no action row beside them.
    expect(deniedRow?.children).toHaveLength(2);
    expect(deniedRow?.children[0]?.tagName.toLowerCase()).toBe("sb-list-tile");
    expect(deniedRow?.children[1]?.className).toBe("sb-screen-setup__permission-actions");
    const container = screen.querySelector(".sb-screen-setup__permission-rows");
    expect(container?.children).toHaveLength(3);
    expect([...(container?.children ?? [])].every((child) => child === rows[0] || child === deniedRow || child === rows[2])).toBe(true);
    // Title, meta and state word live in that box.
    for (const selector of [".sb-list-tile__title", ".sb-list-tile__meta", ".sb-list-tile__status"]) {
      const part = deniedRow?.querySelector(selector);
      expect(part, selector).not.toBeNull();
      expect(part?.closest(".sb-screen-setup__permission"), selector).toBe(deniedRow);
    }
    // Both actions live in the same box, side by side in one action row.
    const settings = deniedRow?.querySelector(".sb-screen-setup__permission-settings");
    const retry = deniedRow?.querySelector(".sb-screen-setup__permission-retry");
    expect(settings?.closest(".sb-screen-setup__permission")).toBe(deniedRow);
    expect(retry?.closest(".sb-screen-setup__permission")).toBe(deniedRow);
    expect(settings?.parentElement).toBe(deniedRow?.children[1]);
    expect(retry?.parentElement).toBe(deniedRow?.children[1]);
    // A granted or not-asked row stays the bare tile: one child, no action row.
    for (const index of [0, 2]) {
      expect(rows[index]?.children).toHaveLength(1);
      expect(rows[index]?.children[0]?.tagName.toLowerCase()).toBe("sb-list-tile");
    }
  });

  it("renders the three rows with purpose, state word and the denied explanation", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;

    // Purpose block and the compact `PERMISSIONS` section header.
    expect(visible(screen.querySelector(".sb-screen-setup__purpose"))).toBe(true);
    expect(text(screen, ".sb-screen-setup__purpose")).toBe(t("screens.setup.purpose"));
    expect(visible(screen.querySelector(".sb-screen-setup__permissions"))).toBe(true);
    expect(visible(screen.querySelector(".sb-screen-setup__permission-label"))).toBe(true);
    expect(text(screen, ".sb-screen-setup__permission-label")).toBe("Permissions");
    expect(text(screen, ".sb-screen-setup__numbers-label")).toBe("Your numbers");

    const rows = [...screen.querySelectorAll(".sb-screen-setup__permission")];
    expect(rows.map((element) => element.getAttribute("data-row"))).toEqual([
      "bluetoothScan",
      "location",
      "notifications"
    ]);
    expect(rows.map((element) => element.getAttribute("data-state"))).toEqual([
      "granted",
      "denied",
      "notAsked"
    ]);
    expect(texts(screen as unknown as ParentNode, ".sb-screen-setup__permission .sb-list-tile__title")).toEqual([
      "Bluetooth",
      "Location",
      "Notifications"
    ]);
    expect(
      texts(screen as unknown as ParentNode, ".sb-screen-setup__permission .sb-list-tile__meta")
    ).toEqual([
      "find and control the trainer, the pedals and the straps",
      // The denied row prints what stops working in place of the purpose line.
      "Off — nearby devices cannot be found",
      "say that a ride is running and that the trainer dropped, with the screen off; and that cluster sync is running while the app is minimised"
    ]);
    expect(
      texts(screen as unknown as ParentNode, ".sb-screen-setup__permission .sb-list-tile__status")
    ).toEqual(["Granted", "Denied", "Not asked"]);
    // Every row tile is the contract list tile in its button form; only the
    // denied row offers the two actions (UI-51): `Open settings` beside `Retry`.
    const tiles = [...screen.querySelectorAll(".sb-screen-setup__permission sb-list-tile")];
    expect(tiles.every((tile) => tile.getAttribute("role") === "button")).toBe(true);
    expect(tiles.every((tile) => tile.getAttribute("action") === SETUP_ACTIONS.askPermission)).toBe(
      true
    );
    expect(screen.querySelectorAll(".sb-screen-setup__permission-actions")).toHaveLength(1);
    expect(screen.querySelectorAll(".sb-screen-setup__permission-settings")).toHaveLength(1);
    expect(screen.querySelectorAll(".sb-screen-setup__permission-retry")).toHaveLength(1);
    expect(
      rows[1]?.querySelector(".sb-screen-setup__permission-settings")?.textContent
    ).toBe("Open settings");
    expect(rows[1]?.querySelector(".sb-screen-setup__permission-retry")?.textContent).toBe("Retry");
    expect(
      texts(rows[1] as unknown as ParentNode, ".sb-screen-setup__permission-actions button")
    ).toEqual(["Open settings", "Retry"]);
    // A granted or not-asked row keeps no action: its own tap asks.
    for (const index of [0, 2]) {
      expect(rows[index]?.querySelector(".sb-screen-setup__permission-actions")).toBeNull();
      expect(rows[index]?.querySelector(".sb-screen-setup__permission-settings")).toBeNull();
      expect(rows[index]?.querySelector(".sb-screen-setup__permission-retry")).toBeNull();
    }

    // The athlete block with stored values: both editable steppers, captions
    // present (issues #432 / #433 — the max-HR field stays available).
    const maxHr = screen.querySelector(".sb-screen-setup__max-hr sb-stepper");
    const maxHrProps = maxHr as unknown as { step: number; min: number; max: number };
    expect(visible(maxHr)).toBe(true);
    expect(maxHr?.getAttribute("label")).toBe("Max heart rate");
    expect(maxHr?.getAttribute("value")).toBe("185");
    expect(maxHrProps.min).toBe(1);
    expect(maxHrProps.max).toBe(255);
    // `step: 1` is the contract stepper's default: no attribute, the behaviour is 1 bpm.
    expect(maxHrProps.step).toBe(1);
    expect(text(maxHr, ".sb-stepper__unit")).toBe("bpm");
    const maxHrInput = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    expect(maxHrInput?.value).toBe("185");
    expect(
      screen.querySelector<HTMLButtonElement>(
        ".sb-screen-setup__max-hr .sb-stepper__button-plus"
      )?.disabled
    ).toBe(false);
    expect(text(screen, ".sb-screen-setup__max-hr .sb-screen-setup__caption")).toBe(
      "estimated ±10–12 bpm"
    );
    expect(text(screen, ".sb-screen-setup__ftp .sb-screen-setup__caption")).toBe("");
  });

  it("asks one permission on a row tap and renders the rebuilt answer", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;

    const tile = screen.querySelector(
      ".sb-screen-setup__permission[data-row='location'] sb-list-tile"
    );
    click(tile);
    await flush();
    expect(mounted.calls.filter((call) => call.command === "ask_permission")).toEqual([
      { command: "ask_permission", args: { row: "location" } }
    ]);
    const denied = screen.querySelector(".sb-screen-setup__permission[data-row='location']");
    expect(denied?.getAttribute("data-state")).toBe("granted");
    expect(denied?.querySelector(".sb-screen-setup__permission-retry")).toBeNull();
    expect(text(denied, ".sb-list-tile__status")).toBe("Granted");
    expect(text(denied, ".sb-list-tile__meta")).toContain("Android requires it");
  });

  it("the denied row's Retry asks the permission again", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;
    click(screen.querySelector(".sb-screen-setup__permission-retry"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "ask_permission")).toEqual([
      { command: "ask_permission", args: { row: "location" } }
    ]);
    expect(
      screen.querySelector(".sb-screen-setup__permission[data-row='location']")?.getAttribute("data-state")
    ).toBe("granted");
  });

  it("the denied row's Open settings calls open_permission_settings, then re-reads setup_state (UI-51)", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;
    // Only the mount read has happened so far.
    expect(mounted.calls.map((call) => call.command)).toEqual(["setup_state"]);

    click(screen.querySelector(".sb-screen-setup__permission-settings"));
    await flush();

    // The row word goes to the command and the screen re-reads setup_state on
    // the answer (never renders the command's own answer directly).
    expect(mounted.calls.slice(1)).toEqual([
      { command: "open_permission_settings", args: { row: "location" } },
      { command: "setup_state", args: undefined }
    ]);
    // The grant made in settings turns the denied row granted and removes
    // both actions; the other rows keep their states.
    const rowEl = screen.querySelector(".sb-screen-setup__permission[data-row='location']");
    expect(rowEl?.getAttribute("data-state")).toBe("granted");
    expect(text(rowEl, ".sb-list-tile__status")).toBe("Granted");
    expect(text(rowEl, ".sb-list-tile__meta")).toContain("Android requires it");
    expect(rowEl?.querySelector(".sb-screen-setup__permission-actions")).toBeNull();
    expect(rowEl?.querySelector(".sb-screen-setup__permission-settings")).toBeNull();
    expect(rowEl?.querySelector(".sb-screen-setup__permission-retry")).toBeNull();
    expect(
      screen.querySelector(".sb-screen-setup__permission[data-row='notifications']")?.getAttribute("data-state")
    ).toBe("notAsked");
    expect(visible(screen.querySelector(".sb-screen-setup__action-error"))).toBe(false);
    expect(screen.permissionBusy).toBe(false);
  });

  it("a refused open_permission_settings leaves the row and shows the reason in the row's action box (issue 434, UI-51)", async () => {
    const mounted = mountScreen(rowsDto(), {
      overrides: {
        open_permission_settings: () => {
          throw {
            message:
              "unavailable: the Android settings screen could not be opened — android.content.ActivityNotFoundException: No Activity found to handle Intent { act=android.settings.APPLICATION_DETAILS_SETTINGS }",
            retryable: false
          };
        }
      }
    });
    await flush();
    const screen = mounted.screen;

    click(screen.querySelector(".sb-screen-setup__permission-settings"));
    await flush();

    expect(mounted.calls.filter((call) => call.command === "open_permission_settings")).toEqual([
      {
        command: "open_permission_settings",
        args: { row: "location" }
      }
    ]);
    // No re-read on a refusal; the row stays denied with both actions.
    expect(mounted.calls.filter((call) => call.command === "setup_state")).toHaveLength(1);
    expect(screen.permissionBusy).toBe(false);
    // #434: the reason prints inside the tapped row's action box — where the
    // athlete tapped — never on the screen line below the numbers (out of view
    // on a phone) and never a fixed "no running activity" message.
    const expected =
      "Could not open the settings (unavailable: the Android settings screen could not be opened — android.content.ActivityNotFoundException: No Activity found to handle Intent { act=android.settings.APPLICATION_DETAILS_SETTINGS })";
    expect(screen.permissionError).toEqual({ row: "location", message: expected });
    expect(screen.actionError).toBeNull();
    expect(visible(screen.querySelector(".sb-screen-setup__action-error"))).toBe(false);
    const rowEl = screen.querySelector(".sb-screen-setup__permission[data-row='location']");
    const rowError = rowEl?.querySelector(".sb-screen-setup__permission-actions .sb-screen-setup__permission-error");
    expect(rowError?.getAttribute("role")).toBe("alert");
    expect(text(rowEl, ".sb-screen-setup__permission-error")).toBe(expected);
    // The other rows carry no error line of their own.
    expect(
      screen.querySelector(
        ".sb-screen-setup__permission[data-row='notifications'] .sb-screen-setup__permission-error"
      )
    ).toBeNull();
    expect(rowEl?.getAttribute("data-state")).toBe("denied");
    expect(text(rowEl, ".sb-list-tile__meta")).toBe("Off — nearby devices cannot be found");
    expect(rowEl?.querySelector(".sb-screen-setup__permission-settings")).not.toBeNull();
    expect(rowEl?.querySelector(".sb-screen-setup__permission-retry")).not.toBeNull();

    // The next row action clears the row's error line: a retry that grants the
    // row removes both actions and the reason.
    click(rowEl?.querySelector(".sb-screen-setup__permission-retry"));
    await flush();
    expect(screen.permissionError).toBeNull();
    expect(screen.actionError).toBeNull();
    expect(
      screen.querySelector(".sb-screen-setup__permission[data-row='location'] .sb-screen-setup__permission-error")
    ).toBeNull();
    expect(screen.querySelector(".sb-screen-setup__permission[data-row='location']")?.getAttribute("data-state")).toBe(
      "granted"
    );
  });

  it("guards one permission ask at a time and shows the core's refusal", async () => {
    const pending = deferred<SetupDto>();
    const mounted = mountScreen(rowsDto(), {
      overrides: { ask_permission: () => pending.promise }
    });
    await flush();
    const screen = mounted.screen;

    click(screen.querySelector(".sb-screen-setup__permission-retry"));
    await flush();
    expect(screen.permissionBusy).toBe(true);
    // Both actions of the denied row are disabled; a second tap asks nothing.
    const retry = screen.querySelector<HTMLButtonElement>(".sb-screen-setup__permission-retry");
    expect(retry?.disabled).toBe(true);
    const settings = screen.querySelector<HTMLButtonElement>(
      ".sb-screen-setup__permission-settings"
    );
    expect(settings?.disabled).toBe(true);
    click(retry);
    click(settings);
    click(screen.querySelector(".sb-screen-setup__permission[data-row='notifications'] sb-list-tile"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "ask_permission")).toHaveLength(1);
    expect(mounted.calls.filter((call) => call.command === "open_permission_settings")).toHaveLength(0);
    // Continue is held while a permission ask runs.
    expect(
      screen
        .querySelector<HTMLElement>("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary")
        ?.getAttribute("disabled")
    ).not.toBeNull();

    pending.reject({ message: "unknown permission row", retryable: false });
    await flush();
    expect(screen.permissionBusy).toBe(false);
    expect(screen.actionError).toBe(
      "Could not ask for the permission (unknown permission row)"
    );
    expect(visible(screen.querySelector(".sb-screen-setup__action-error"))).toBe(true);
    expect(text(screen, ".sb-screen-setup__action-error")).toBe(
      "Could not ask for the permission (unknown permission row)"
    );
  });

  it("a row action without a row wrapper asks nothing (guard)", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;
    // A bare askPermission action on the host itself has no wrapper: the
    // guard drops it.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: SETUP_ACTIONS.askPermission },
        bubbles: true
      })
    );
    await flush();
    expect(mounted.calls.filter((call) => call.command === "ask_permission")).toHaveLength(0);
  });
});

describe("setup screen — athlete values (the Settings block's commands)", () => {
  it("one FTP stepper press writes save_settings and clears the default caption", async () => {
    const mounted = mountScreen(setupDto());
    await flush();
    const screen = mounted.screen;

    click(screen.querySelector(".sb-screen-setup__ftp .sb-stepper__button-plus"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toEqual([
      { command: "save_settings", args: { patch: { ftpW: 205 } } }
    ]);
    const ftp = screen.querySelector(".sb-screen-setup__ftp sb-stepper");
    expect(ftp?.getAttribute("value")).toBe("205");
    expect(
      screen.querySelector<HTMLInputElement>(".sb-screen-setup__ftp .sb-stepper__input")?.value
    ).toBe("205");
    // The `defaults to 200 W` caption text clears (the line itself stays
    // reserved so both number blocks keep one height — issues 432 / 433).
    expect(text(screen, ".sb-screen-setup__ftp .sb-screen-setup__caption")).toBe("");
    expect(screen.dto?.athlete.ftpW).toBe(205);
    expect(screen.dto?.athlete.ftpIsDefault).toBe(false);

    // The minus press writes the lower value.
    click(screen.querySelector(".sb-screen-setup__ftp .sb-stepper__button-minus"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(2);
    expect(mounted.calls.at(-1)?.args).toEqual({ patch: { ftpW: 200 } });
  });

  it("the FTP text field applies a typed value after a ~500 ms pause, once (issue 460)", async () => {
    vi.useFakeTimers();
    const mounted = mountScreen(setupDto());
    await flush();
    const screen = mounted.screen;
    const input = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    if (input === null) throw new Error("FTP input missing");
    const saves = () => mounted.calls.filter((call) => call.command === "save_settings");

    // Three keystrokes inside one pause (250 W): a partial value writes
    // nothing and each keystroke restarts the pause.
    typeInto(input, "2");
    await flush();
    await vi.advanceTimersByTimeAsync(300);
    typeInto(input, "25");
    await flush();
    await vi.advanceTimersByTimeAsync(300);
    typeInto(input, "250");
    await flush();
    await vi.advanceTimersByTimeAsync(300);
    expect(saves()).toHaveLength(0);
    expect(screen.actionError).toBeNull();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS - 301);
    expect(saves()).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1);
    await flush();

    // Exactly one write after the pause, and the answer becomes the field.
    expect(saves()).toEqual([{ command: "save_settings", args: { patch: { ftpW: 250 } } }]);
    expect(screen.ftpDraft).toBe("");
    expect(screen.dto?.athlete.ftpW).toBe(250);
    expect(input.value).toBe("250");
    expect(text(screen, ".sb-screen-setup__ftp .sb-screen-setup__caption")).toBe("");

    // Empty, fractional and non-numeric text write nothing and stay quiet.
    for (const raw of ["", "12.5", "abc"]) {
      typeInto(input, raw);
      await flush();
      await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
      await flush();
      expect(saves(), raw).toHaveLength(1);
      expect(screen.actionError, raw).toBeNull();
    }
    // Nothing pending is left behind once the fake timers run out.
    await vi.advanceTimersByTimeAsync(1000);
    expect(saves()).toHaveLength(1);
  });

  it("an out-of-range FTP number shows the range message after the pause and writes nothing (issue 460)", async () => {
    vi.useFakeTimers();
    const mounted = mountScreen(setupDto());
    await flush();
    const screen = mounted.screen;
    const input = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    if (input === null) throw new Error("FTP input missing");
    const saves = () => mounted.calls.filter((call) => call.command === "save_settings");

    for (const raw of ["500", "149", "401", "0"]) {
      typeInto(input, raw);
      await flush();
      await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS - 1);
      // No message spam while the athlete may still be typing.
      expect(screen.actionError, raw).toBeNull();
      await vi.advanceTimersByTimeAsync(1);
      await flush();
      expect(saves(), raw).toHaveLength(0);
      expect(screen.actionError, raw).toBe(t("screens.settings.ftpDialog.invalid"));
      // The draft stays so the athlete can correct it.
      expect(screen.ftpDraft, raw).toBe(raw);
      expect(screen.dto?.athlete.ftpW, raw).toBe(200);
    }

    // A valid value clears the message and writes after its own pause.
    typeInto(input, "300");
    await flush();
    expect(screen.actionError).toBeNull();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(saves()).toEqual([{ command: "save_settings", args: { patch: { ftpW: 300 } } }]);
    expect(screen.dto?.athlete.ftpW).toBe(300);
  });

  it("Enter and blur commit the FTP draft at once and cancel the pending pause (issue 460)", async () => {
    vi.useFakeTimers();
    const first = mountScreen(setupDto());
    await flush();
    const firstInput = first.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    if (firstInput === null) throw new Error("FTP input missing");
    typeInto(firstInput, "260");
    await flush();
    await vi.advanceTimersByTimeAsync(200);
    firstInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
    expect(first.calls.filter((call) => call.command === "save_settings")).toEqual([
      { command: "save_settings", args: { patch: { ftpW: 260 } } }
    ]);
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    // Another key alone submits nothing immediately.
    firstInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", bubbles: true }));
    await flush();
    expect(first.calls.filter((call) => call.command === "save_settings")).toHaveLength(1);

    // Blur commits the draft immediately too.
    const second = mountScreen(setupDto());
    await flush();
    const secondInput = second.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    if (secondInput === null) throw new Error("FTP input missing");
    typeInto(secondInput, "270");
    await flush();
    await vi.advanceTimersByTimeAsync(100);
    secondInput.dispatchEvent(new FocusEvent("blur"));
    await flush();
    expect(second.calls.filter((call) => call.command === "save_settings")).toEqual([
      { command: "save_settings", args: { patch: { ftpW: 270 } } }
    ]);
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    expect(second.calls.filter((call) => call.command === "save_settings")).toHaveLength(1);

    // A blur moving focus onto this stepper's own ± cell drops the pause: the
    // press then steps from the draft once instead of writing twice.
    const third = mountScreen(setupDto());
    await flush();
    const thirdInput = third.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    const plus = third.screen.querySelector<HTMLButtonElement>(
      ".sb-screen-setup__ftp .sb-stepper__button-plus"
    );
    if (thirdInput === null || plus === null) throw new Error("FTP controls missing");
    typeInto(thirdInput, "300");
    await flush();
    thirdInput.dispatchEvent(new FocusEvent("blur", { relatedTarget: plus }));
    await flush();
    expect(third.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
    click(plus);
    await flush();
    expect(third.calls.filter((call) => call.command === "save_settings")).toEqual([
      { command: "save_settings", args: { patch: { ftpW: 305 } } }
    ]);
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    expect(third.calls.filter((call) => call.command === "save_settings")).toHaveLength(1);
    expect(third.screen.dto?.athlete.ftpW).toBe(305);
  });

  it("an FTP step press drops the pending pause and steps from the typed draft (issue 460)", async () => {
    vi.useFakeTimers();
    const mounted = mountScreen(setupDto());
    await flush();
    const input = mounted.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    if (input === null) throw new Error("FTP input missing");
    typeInto(input, "300");
    await flush();
    await vi.advanceTimersByTimeAsync(100);
    click(mounted.screen.querySelector(".sb-screen-setup__ftp .sb-stepper__button-plus"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toEqual([
      { command: "save_settings", args: { patch: { ftpW: 305 } } }
    ]);
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(1);
    expect(mounted.screen.dto?.athlete.ftpW).toBe(305);
  });

  it("a cleared or non-numeric FTP draft turns the step cells off and writes nothing (issue 460)", async () => {
    vi.useFakeTimers();
    const mounted = mountScreen(setupDto());
    await flush();
    const screen = mounted.screen;
    const input = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    if (input === null) throw new Error("FTP input missing");

    typeInto(input, "");
    await flush();
    const plus = screen.querySelector<HTMLButtonElement>(
      ".sb-screen-setup__ftp .sb-stepper__button-plus"
    );
    expect(plus?.disabled).toBe(true);
    click(plus);
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
    expect(screen.actionError).toBeNull();
    expect(screen.ftpDraft).toBe("");
  });

  it("a pending FTP write is not duplicated while typing and a newer value supersedes it (issue 460)", async () => {
    vi.useFakeTimers();
    const answers: Deferred<SaveSettingsAnswerDto>[] = [];
    const mounted = mountScreen(setupDto(), {
      overrides: {
        save_settings: () => {
          const answer = deferred<SaveSettingsAnswerDto>();
          answers.push(answer);
          return answer.promise;
        }
      }
    });
    await flush();
    const screen = mounted.screen;
    const input = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    if (input === null) throw new Error("FTP input missing");
    const saves = () => mounted.calls.filter((call) => call.command === "save_settings");

    typeInto(input, "250");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(saves()).toEqual([{ command: "save_settings", args: { patch: { ftpW: 250 } } }]);
    expect(answers).toHaveLength(1);

    // The same value typed again while the write is in flight sends nothing.
    typeInto(input, "250");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    await flush();
    expect(saves()).toHaveLength(1);

    // A newer value supersedes the pending one with a fresh token.
    typeInto(input, "275");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(saves()).toHaveLength(2);
    expect(saves()[1]?.args).toEqual({ patch: { ftpW: 275 } });
    expect(answers).toHaveLength(2);

    // The stale answer of the superseded write is dropped; the current one lands.
    answers[0]?.resolve(preRideAnswer(250));
    await flush();
    expect(screen.dto?.athlete.ftpW).toBe(200);
    answers[1]?.resolve(preRideAnswer(275));
    await flush();
    expect(screen.dto?.athlete.ftpW).toBe(275);
    expect(input.value).toBe("275");
  });

  it("an FTP press at a bound sends nothing and a refusal shows the one-line reason", async () => {
    const mounted = mountScreen(setupDto({ athlete: athlete({ ftpW: 400, ftpIsDefault: false }) }), {
      overrides: {
        save_settings: () => {
          throw { message: "ftp out of range", retryable: false };
        }
      }
    });
    await flush();
    const screen = mounted.screen;
    // At the upper bound the plus cell is a disabled native button.
    expect(
      screen.querySelector<HTMLButtonElement>(".sb-screen-setup__ftp .sb-stepper__button-plus")
        ?.disabled
    ).toBe(true);
    click(screen.querySelector(".sb-screen-setup__ftp .sb-stepper__button-plus"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);

    click(screen.querySelector(".sb-screen-setup__ftp .sb-stepper__button-minus"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(1);
    expect(screen.actionError).toBe("Could not save the setting (ftp out of range)");
    // The refused edit falls back to the stored value.
    expect(screen.dto?.athlete.ftpW).toBe(400);
    expect(screen.dto?.athlete.ftpIsDefault).toBe(false);
    expect(
      screen.querySelector<HTMLInputElement>(".sb-screen-setup__ftp .sb-stepper__input")?.value
    ).toBe("400");
  });

  it("a max-HR stepper press writes save_max_hr and shows the measured source", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;

    click(screen.querySelector(".sb-screen-setup__max-hr .sb-stepper__button-plus"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_max_hr")).toEqual([
      { command: "save_max_hr", args: { request: { bpm: 186 } } }
    ]);
    expect(screen.dto?.athlete.maxHrBpm).toBe(186);
    expect(text(screen, ".sb-screen-setup__max-hr .sb-screen-setup__caption")).toBe("measured");

    click(screen.querySelector(".sb-screen-setup__max-hr .sb-stepper__button-minus"));
    await flush();
    expect(mounted.calls.at(-1)?.args).toEqual({ request: { bpm: 185 } });
    // A max-HR refusal keeps the stored value and prints the reason.
    const failing = mountScreen(rowsDto(), {
      overrides: {
        save_max_hr: () => {
          throw { message: "max hr out of range", retryable: false };
        }
      }
    });
    await flush();
    click(failing.screen.querySelector(".sb-screen-setup__max-hr .sb-stepper__button-plus"));
    await flush();
    expect(failing.screen.actionError).toBe("Could not save the setting (max hr out of range)");
    expect(failing.screen.dto?.athlete.maxHrBpm).toBe(185);
  });

  it("the unset max-HR entry applies a typed value after the pause, never a default (issue 460)", async () => {
    vi.useFakeTimers();
    const mounted = mountScreen(setupDto());
    await flush();
    const screen = mounted.screen;
    const input = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (input === null) throw new Error("max-HR input missing");
    const writes = () => mounted.calls.filter((call) => call.command === "save_max_hr");

    // Empty text writes nothing and stays quiet.
    typeInto(input, "");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    await flush();
    expect(writes()).toHaveLength(0);
    expect(screen.actionError).toBeNull();

    // Out of range: the inline message appears only once the pause has run out.
    typeInto(input, "0");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS - 1);
    expect(screen.actionError).toBeNull();
    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(writes()).toHaveLength(0);
    expect(screen.actionError).toBe(t("screens.setup.numbers.invalidBpm"));
    expect(screen.maxHrDraft).toBe("0");
    expect(input.value).toBe("0");

    // Typing a whole bpm in 1…=255 in one pause writes exactly once.
    typeInto(input, "1");
    await flush();
    await vi.advanceTimersByTimeAsync(100);
    typeInto(input, "19");
    await flush();
    await vi.advanceTimersByTimeAsync(100);
    typeInto(input, "190");
    await flush();
    expect(screen.actionError).toBeNull();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(writes()).toEqual([{ command: "save_max_hr", args: { request: { bpm: 190 } } }]);
    expect(screen.maxHrDraft).toBe("");
    expect(screen.dto?.athlete.maxHrBpm).toBe(190);
    expect(screen.dto?.athlete.maxHrSource).toBe("measured");
    expect(input.value).toBe("190");
    expect(text(screen, ".sb-screen-setup__max-hr .sb-screen-setup__caption")).toBe("measured");
  });

  it("Enter and blur commit the max-HR draft at once; another key waits for the pause (issue 460)", async () => {
    vi.useFakeTimers();
    const first = mountScreen(setupDto());
    await flush();
    const firstInput = first.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (firstInput === null) throw new Error("max-HR input missing");
    typeInto(firstInput, "190");
    await flush();
    firstInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
    expect(first.calls.filter((call) => call.command === "save_max_hr")).toEqual([
      { command: "save_max_hr", args: { request: { bpm: 190 } } }
    ]);
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    expect(first.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(1);

    const second = mountScreen(setupDto());
    await flush();
    const secondInput = second.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (secondInput === null) throw new Error("max-HR input missing");
    typeInto(secondInput, "181");
    await flush();
    await vi.advanceTimersByTimeAsync(100);
    secondInput.dispatchEvent(new FocusEvent("blur"));
    await flush();
    expect(second.calls.filter((call) => call.command === "save_max_hr")).toEqual([
      { command: "save_max_hr", args: { request: { bpm: 181 } } }
    ]);
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    expect(second.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(1);

    const third = mountScreen(setupDto());
    await flush();
    const thirdInput = third.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (thirdInput === null) throw new Error("max-HR input missing");
    typeInto(thirdInput, "190");
    await flush();
    thirdInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", bubbles: true }));
    await flush();
    expect(third.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(0);

    // Blur moving focus onto this stepper's own ± cell drops the pause: the
    // press then steps from the draft once.
    const plus = third.screen.querySelector<HTMLButtonElement>(
      ".sb-screen-setup__max-hr .sb-stepper__button-plus"
    );
    if (plus === null) throw new Error("max-HR plus cell missing");
    thirdInput.dispatchEvent(new FocusEvent("blur", { relatedTarget: plus }));
    await flush();
    expect(third.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(0);
    click(plus);
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    await flush();
    expect(third.calls.filter((call) => call.command === "save_max_hr")).toEqual([
      { command: "save_max_hr", args: { request: { bpm: 191 } } }
    ]);
  });

  it("the max-HR text field stays available after a value is set, steps from the draft and reverts a refusal (issues 433 / 460)", async () => {
    vi.useFakeTimers();
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;
    const input = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (input === null) throw new Error("max-HR input missing");
    const writes = () => mounted.calls.filter((call) => call.command === "save_max_hr");
    // The stored value (185, estimated) fills the field.
    expect(input.value).toBe("185");

    // Typing 191 applies after the pause through save_max_hr as measured.
    typeInto(input, "191");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(writes()).toEqual([{ command: "save_max_hr", args: { request: { bpm: 191 } } }]);
    expect(screen.maxHrDraft).toBe("");
    expect(screen.dto?.athlete.maxHrBpm).toBe(191);
    expect(screen.dto?.athlete.maxHrSource).toBe("measured");
    expect(input.value).toBe("191");
    expect(text(screen, ".sb-screen-setup__max-hr .sb-screen-setup__caption")).toBe("measured");

    // A step press before the pause ends drops it and steps from the draft.
    typeInto(input, "200");
    await flush();
    await vi.advanceTimersByTimeAsync(100);
    click(screen.querySelector(".sb-screen-setup__max-hr .sb-stepper__button-plus"));
    await flush();
    expect(writes()).toHaveLength(2);
    expect(writes()[1]?.args).toEqual({ request: { bpm: 201 } });
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    expect(writes()).toHaveLength(2);
    expect(screen.dto?.athlete.maxHrBpm).toBe(201);

    // An out-of-range entry writes nothing and keeps the inline message.
    typeInto(input, "0");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(writes()).toHaveLength(2);
    expect(screen.actionError).toBe(t("screens.setup.numbers.invalidBpm"));
    expect(screen.dto?.athlete.maxHrBpm).toBe(201);

    // The stored value typed again writes nothing and clears the message.
    typeInto(input, "201");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(writes()).toHaveLength(2);
    expect(screen.actionError).toBeNull();
    expect(screen.dto?.athlete.maxHrBpm).toBe(201);
  });

  it("while a max-HR write is in flight typing, steps and Enter send nothing; a refusal reverts (issue 460)", async () => {
    vi.useFakeTimers();
    const pending = deferred<AthleteSettingsDto>();
    const busy = mountScreen(rowsDto(), {
      overrides: { save_max_hr: () => pending.promise }
    });
    await flush();
    const input = busy.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (input === null) throw new Error("max-HR input missing");
    click(busy.screen.querySelector(".sb-screen-setup__max-hr .sb-stepper__button-plus"));
    await flush();
    expect(input.disabled).toBe(true);
    // While the write runs the field is disabled and nothing else is sent.
    typeInto(input, "220");
    await flush();
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
    busy.screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: SETUP_ACTIONS.maxHrIncrease, delta: 1 },
        bubbles: true
      })
    );
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    await flush();
    expect(busy.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(1);
    pending.resolve(athleteSettings({ maxHrBpm: 186, maxHrSource: "measured" }));
    await flush();
    expect(busy.screen.dto?.athlete.maxHrBpm).toBe(186);
    expect(input.disabled).toBe(false);

    // A refused write drops the typed draft and keeps the stored value.
    const failing = mountScreen(rowsDto(), {
      overrides: {
        save_max_hr: () => {
          throw { message: "max hr out of range", retryable: false };
        }
      }
    });
    await flush();
    const failInput = failing.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (failInput === null) throw new Error("max-HR input missing");
    typeInto(failInput, "220");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS);
    await flush();
    expect(failing.screen.actionError).toBe("Could not save the setting (max hr out of range)");
    expect(failing.screen.maxHrDraft).toBe("");
    expect(failing.screen.dto?.athlete.maxHrBpm).toBe(185);
    expect(failInput.value).toBe("185");
  });

  it("unmounting or leaving the screen cancels a pending commit pause (issue 460)", async () => {
    vi.useFakeTimers();
    const mounted = mountScreen(setupDto());
    await flush();
    const input = mounted.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    if (input === null) throw new Error("FTP input missing");
    typeInto(input, "250");
    await flush();
    mounted.root.replaceChildren();
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
  });
});

describe("setup screen — Continue, error state and the wide composition", () => {
  it("Continue calls complete_setup with the athlete block and leaves through back", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;
    const seen: unknown[] = [];
    mounted.root.addEventListener("sb-action", (event) =>
      seen.push((event as CustomEvent).detail)
    );

    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "complete_setup")).toEqual([
      {
        command: "complete_setup",
        args: { ftpW: 225, maxHrBpm: 185, maxHrSource: "estimated" }
      }
    ]);
    expect(screen.continueBusy).toBe(false);
    expect(screen.dto?.firstRun).toBe(false);
    expect(seen).toContainEqual({ name: "back" });

    // A fresh store sends the null max-HR pair (nothing is invented).
    const fresh = mountScreen(setupDto());
    await flush();
    click(fresh.screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    expect(fresh.calls.filter((call) => call.command === "complete_setup")).toEqual([
      { command: "complete_setup", args: { ftpW: 200, maxHrBpm: null, maxHrSource: null } }
    ]);
  });

  it("a half max-HR pair is sent as both null, and a Continue refusal stays on the screen", async () => {
    const half = mountScreen(
      setupDto({ athlete: athlete({ ftpW: 225, ftpIsDefault: false, maxHrBpm: 185, maxHrSource: null }) })
    );
    await flush();
    click(half.screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    expect(half.calls.filter((call) => call.command === "complete_setup")[0]?.args).toEqual({
      ftpW: 225,
      maxHrBpm: null,
      maxHrSource: null
    });

    const pending = deferred<SetupDto>();
    const refused = mountScreen(setupDto(), {
      overrides: { complete_setup: () => pending.promise }
    });
    await flush();
    const primary = refused.screen.querySelector<HTMLElement>(
      "sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"
    );
    click(primary);
    await flush();
    expect(refused.screen.continueBusy).toBe(true);
    expect(primary?.getAttribute("disabled")).not.toBeNull();
    // A second press while `complete_setup` runs sends nothing.
    click(primary);
    await flush();
    expect(refused.calls.filter((call) => call.command === "complete_setup")).toHaveLength(1);
    pending.reject({ message: "ftp out of range", retryable: false });
    await flush();
    expect(refused.screen.continueBusy).toBe(false);
    expect(refused.screen.actionError).toBe("Could not finish the setup (ftp out of range)");
    expect(refused.calls.some((call) => call.command === "complete_setup")).toBe(true);
    expect(text(refused.screen, ".sb-screen-setup__action-error")).toBe(
      "Could not finish the setup (ftp out of range)"
    );
  });

  it("shows the loading then the error state, and the Retry re-reads setup_state", async () => {
    const first = deferred<SetupDto>();
    let attempts = 0;
    const mounted = mountScreen(setupDto(), {
      overrides: {
        setup_state: () => {
          attempts += 1;
          return attempts === 1 ? first.promise : rowsDto();
        }
      }
    });
    // While `setup_state` is in flight the loading state is the only visible block.
    await flush();
    expect(visible(mounted.screen.querySelector(".sb-screen-setup__loading"))).toBe(true);
    expect(visible(mounted.screen.querySelector(".sb-screen-setup__content"))).toBe(false);

    first.reject({ message: "store busy", retryable: true });
    await flush();
    expect(visible(mounted.screen.querySelector(".sb-screen-setup__error"))).toBe(true);
    expect(visible(mounted.screen.querySelector(".sb-screen-setup__loading"))).toBe(false);
    expect(mounted.screen.errorMessage).toBe("store busy");
    expect(visible(mounted.screen.querySelector(".sb-screen-setup__content"))).toBe(false);
    expect(
      mounted.screen.querySelector("sb-bottom-bar-two-action")?.hasAttribute("hidden")
    ).toBe(true);

    mounted.root
      .querySelector("sb-screen-setup .sb-screen-setup__error")
      ?.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SETUP_ACTIONS.retry }, bubbles: true }));
    await flush();
    expect(mounted.screen.errorMessage).toBe("");
    expect(visible(mounted.screen.querySelector(".sb-screen-setup__content"))).toBe(true);
    expect(mounted.screen.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(3);
  });

  it("drops a late setup_state answer after unmount", async () => {
    const pending = deferred<SetupDto>();
    const mounted = mountScreen(setupDto(), {
      overrides: { setup_state: () => pending.promise }
    });
    Setup.unmount();
    pending.resolve(rowsDto());
    await flush();
    expect(mounted.screen.dto).toBeNull();
  });

  it("accepts a pushed DTO only through its own read and tolerates an unknown action", async () => {
    const mounted = mountScreen(setupDto());
    await flush();
    const called = Setup.update({ anything: true });
    expect(called).toBeUndefined();
    mounted.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "unknownAction" }, bubbles: true })
    );
    await flush();
    expect(mounted.calls.filter((call) => call.command === "setup_state")).toHaveLength(1);
  });

  it("renders the wide composition with the shell footer primary and no compact chrome", async () => {
    const wide = mountScreen(rowsDto(), { wide: true });
    await flush();
    const screen = wide.screen;

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).toBeNull();
    expect(wide.footers.at(-1)).toEqual({
      label: "Continue",
      action: SETUP_ACTIONS.continue,
      disabled: false
    });
    // L06: the rows render without the compact `PERMISSIONS` header, and the
    // purpose block names them.
    expect(visible(screen.querySelector(".sb-screen-setup__permission-label"))).toBe(false);
    expect(visible(screen.querySelector(".sb-screen-setup__purpose"))).toBe(true);
    expect(screen.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(3);
    // UI-51: the wide composition carries the denied row's two actions too —
    // inside the same row element as the tile, not in a row of their own
    // (issue #431: one box in both compositions).
    const wideDenied = screen.querySelector(".sb-screen-setup__permission[data-row='location']");
    expect(
      texts(wideDenied as unknown as ParentNode, ".sb-screen-setup__permission-actions button")
    ).toEqual(["Open settings", "Retry"]);
    expect(wide.screen.querySelectorAll(".sb-screen-setup__permission-actions")).toHaveLength(1);
    expect(wideDenied?.children).toHaveLength(2);
    expect(wideDenied?.children[0]?.tagName.toLowerCase()).toBe("sb-list-tile");
    expect(wideDenied?.children[1]?.className).toBe("sb-screen-setup__permission-actions");
    expect(wideDenied?.querySelector(".sb-list-tile__status")?.textContent).toBe("Denied");

    // A wide error state clears the footer bar.
    const failing = mountScreen(setupDto(), {
      wide: true,
      overrides: {
        setup_state: () => {
          throw { message: "store busy", retryable: true };
        }
      }
    });
    await flush();
    expect(failing.footers.at(-1)).toEqual({ label: "", action: "", disabled: false });
    expect(failing.screen.errorMessage).toBe("store busy");
  });

  it("a wide <-> compact switch moves the content without rebuilding the values", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    const screen = mounted.screen;
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).not.toBeNull();

    screen.wide = true;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).toBeNull();
    expect(screen.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(3);
    expect(mounted.footers.at(-1)?.label).toBe("Continue");

    // Setting the same value again is a no-op (early-return setter).
    screen.wide = true;
    screen.wide = false;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(mounted.footers.at(-1)).toEqual({ label: "", action: "", disabled: false });
  });

  it("the facade readers report the live state", async () => {
    const mounted = mountScreen(setupDto());
    await flush();
    expect(mounted.screen.dto).not.toBeNull();
    expect(mounted.screen.errorMessage).toBe("");
    expect(mounted.screen.continueBusy).toBe(false);
    expect(mounted.screen.permissionBusy).toBe(false);
    expect(mounted.screen.maxHrDraft).toBe("");
    expect(mounted.screen.wide).toBe(false);
  });
});

describe("setup screen — guards, stale answers and malformed DTOs", () => {
  it("ignores athlete actions before the read answers and drops malformed permission rows", async () => {
    const pending = deferred<SetupDto>();
    const before = mountScreen(setupDto(), { overrides: { setup_state: () => pending.promise } });
    await flush();
    const screen = before.screen;
    for (const name of [
      SETUP_ACTIONS.ftpIncrease,
      SETUP_ACTIONS.ftpDecrease,
      SETUP_ACTIONS.maxHrIncrease,
      SETUP_ACTIONS.maxHrDecrease
    ]) {
      screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name }, bubbles: true }));
    }
    // Typing before the read answers schedules nothing that writes.
    vi.useFakeTimers();
    const ftpInput = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__ftp .sb-stepper__input"
    );
    const maxHrInput = screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (ftpInput === null || maxHrInput === null) throw new Error("number inputs missing");
    typeInto(ftpInput, "300");
    typeInto(maxHrInput, "190");
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    await flush();
    expect(
      before.calls.filter((call) => call.command === "save_settings" || call.command === "save_max_hr")
    ).toHaveLength(0);

    // A malformed list: a null entry and an entry without a row word are
    // dropped; a row without state / purpose renders with an empty status.
    pending.resolve(
      setupDto({
        permissionRows: [
          null,
          { state: "granted" },
          { row: "location", state: null, purpose: null }
        ] as unknown as SetupPermissionRowDto[]
      })
    );
    await flush();
    expect(screen.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(1);
    const only = screen.querySelector(".sb-screen-setup__permission");
    expect(only?.getAttribute("data-row")).toBe("location");
    expect(only?.getAttribute("data-state")).toBe("");
    expect(visible(only?.querySelector(".sb-list-tile__status"))).toBe(false);
    expect(visible(only?.querySelector(".sb-list-tile__meta"))).toBe(false);
  });

  it("ignores steps at the bounds and while a max-HR write is in flight; default deltas step by the control", async () => {
    // FTP at the top bound: a + step (direct action) writes nothing.
    const top = mountScreen(setupDto({ athlete: athlete({ ftpW: 400, ftpIsDefault: false }) }));
    await flush();
    top.screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: SETUP_ACTIONS.ftpIncrease, delta: 5 },
        bubbles: true
      })
    );
    await flush();
    expect(top.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);

    // Max HR unset: a step has no base value to step from.
    const unset = mountScreen(setupDto());
    await flush();
    unset.screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: SETUP_ACTIONS.maxHrIncrease, delta: 1 },
        bubbles: true
      })
    );
    await flush();
    expect(unset.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(0);

    // Max HR at the lower bound: a minus step is ignored.
    const low = mountScreen(
      setupDto({
        athlete: athlete({ ftpW: 225, ftpIsDefault: false, maxHrBpm: 1, maxHrSource: "measured" })
      })
    );
    await flush();
    low.screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: SETUP_ACTIONS.maxHrDecrease, delta: -1 },
        bubbles: true
      })
    );
    await flush();
    expect(low.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(0);

    // While a max-HR save runs a second step, Enter and a typed pause send nothing.
    vi.useFakeTimers();
    const pending = deferred<AthleteSettingsDto>();
    const busy = mountScreen(
      setupDto({
        athlete: athlete({ ftpW: 225, ftpIsDefault: false, maxHrBpm: 185, maxHrSource: "measured" })
      }),
      { overrides: { save_max_hr: () => pending.promise } }
    );
    await flush();
    click(busy.screen.querySelector(".sb-screen-setup__max-hr .sb-stepper__button-plus"));
    await flush();
    busy.screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: SETUP_ACTIONS.maxHrIncrease, delta: 1 },
        bubbles: true
      })
    );
    const busyInput = busy.screen.querySelector<HTMLInputElement>(
      ".sb-screen-setup__max-hr .sb-stepper__input"
    );
    if (busyInput === null) throw new Error("max-HR input missing");
    typeInto(busyInput, "190");
    busyInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
    await vi.advanceTimersByTimeAsync(SETUP_COMMIT_DEBOUNCE_MS + 100);
    await flush();
    expect(busy.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(1);
    pending.resolve(athleteSettings({ maxHrBpm: 186, maxHrSource: "measured" }));
    await flush();

    // Actions without a numeric delta fall back to the control's own step
    // (5 W for FTP, 1 bpm for max HR).
    const fallback = mountScreen(rowsDto());
    await flush();
    fallback.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SETUP_ACTIONS.ftpIncrease }, bubbles: true })
    );
    await flush();
    fallback.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SETUP_ACTIONS.ftpDecrease }, bubbles: true })
    );
    await flush();
    fallback.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SETUP_ACTIONS.maxHrIncrease }, bubbles: true })
    );
    await flush();
    fallback.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SETUP_ACTIONS.maxHrDecrease }, bubbles: true })
    );
    await flush();
    expect(fallback.calls.filter((call) => call.command === "save_settings").map((call) => call.args)).toEqual([
      { patch: { ftpW: 230 } },
      { patch: { ftpW: 225 } }
    ]);
    expect(fallback.calls.filter((call) => call.command === "save_max_hr").map((call) => call.args)).toEqual([
      { request: { bpm: 186 } },
      { request: { bpm: 185 } }
    ]);
  });

  it("a Retry supersedes an in-flight read and the stale answer is dropped", async () => {
    const first = deferred<SetupDto>();
    const second = deferred<SetupDto>();
    let attempts = 0;
    const mounted = mountScreen(setupDto(), {
      overrides: {
        setup_state: () => {
          attempts += 1;
          return attempts === 1 ? first.promise : second.promise;
        }
      }
    });
    await flush();
    mounted.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SETUP_ACTIONS.retry }, bubbles: true })
    );
    await flush();
    first.resolve(rowsDto());
    await flush();
    expect(mounted.screen.dto).toBeNull();
    second.resolve(setupDto({ athlete: athlete({ ftpW: 240, ftpIsDefault: false }) }));
    await flush();
    expect(mounted.screen.dto?.athlete.ftpW).toBe(240);

    // The stale failure arm: a superseded read rejects and is ignored too.
    const a = deferred<SetupDto>();
    const b = deferred<SetupDto>();
    let count = 0;
    const stale = mountScreen(setupDto(), {
      overrides: {
        setup_state: () => {
          count += 1;
          return count === 1 ? a.promise : b.promise;
        }
      }
    });
    await flush();
    stale.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SETUP_ACTIONS.retry }, bubbles: true })
    );
    await flush();
    a.reject({ message: "stale failure", retryable: true });
    await flush();
    expect(stale.screen.errorMessage).toBe("");
    b.resolve(rowsDto());
    await flush();
    expect(stale.screen.querySelectorAll(".sb-screen-setup__permission")).toHaveLength(3);
  });

  it("drops late write answers (success and failure) after the screen unmounted", async () => {
    const cases = [
      {
        command: "save_settings",
        trigger: (screen: ScreenSetup) => click(screen.querySelector(".sb-screen-setup__ftp .sb-stepper__button-plus")),
        resolve: () => preRideAnswer(205)
      },
      {
        command: "save_max_hr",
        trigger: (screen: ScreenSetup) => click(screen.querySelector(".sb-screen-setup__max-hr .sb-stepper__button-plus")),
        resolve: () => athleteSettings()
      },
      {
        command: "ask_permission",
        trigger: (screen: ScreenSetup) => click(screen.querySelector(".sb-screen-setup__permission-retry")),
        resolve: () => rowsDto()
      },
      {
        command: "open_permission_settings",
        trigger: (screen: ScreenSetup) =>
          click(screen.querySelector(".sb-screen-setup__permission-settings")),
        resolve: () => rowsDto()
      },
      {
        command: "complete_setup",
        trigger: (screen: ScreenSetup) =>
          click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary")),
        resolve: () => rowsDto()
      }
    ] as const;

    for (const entry of cases) {
      for (const outcome of ["resolve", "reject"] as const) {
        const pending = deferred<unknown>();
        const mounted = mountScreen(rowsDto(), {
          overrides: { [entry.command]: () => pending.promise }
        });
        await flush();
        entry.trigger(mounted.screen);
        await flush();
        mounted.root.replaceChildren();
        await flush();
        if (outcome === "resolve") pending.resolve(entry.resolve());
        else pending.reject({ message: "late failure", retryable: false });
        await flush();
        expect(mounted.screen.actionError, `${entry.command} ${outcome}`).toBeNull();
        expect(mounted.screen.dto?.athlete.ftpW, `${entry.command} ${outcome}`).toBe(225);
      }
    }
  });

  it("tolerates a detail-less action, unmounts twice and an unloaded athlete patch", async () => {
    const mounted = mountScreen(rowsDto());
    await flush();
    mounted.screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    mounted.screen.dispatchEvent(new CustomEvent("sb-action", { bubbles: true }));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "setup_state")).toHaveLength(1);

    // The shared athlete patch guard: nothing to patch before the read lands.
    const pending = deferred<SetupDto>();
    const early = mountScreen(setupDto(), { overrides: { setup_state: () => pending.promise } });
    await flush();
    const raw = early.screen as unknown as {
      patchAthlete(patch: Partial<SetupAthleteDto>): void;
    };
    raw.patchAthlete({ ftpW: 210 });
    await flush();
    expect(early.screen.dto).toBeNull();

    Setup.unmount();
    Setup.unmount();
    await flush();
    expect(early.root.querySelector("sb-screen-setup")).toBeNull();
  });
});

describe("setup wrappers (ipc.ts)", () => {
  it("sends the payload shapes the RC-13 / BE-79 commands take", async () => {
    const calls: { command: string; args: Record<string, unknown> | undefined }[] = [];
    setTransport((command, args) => {
      calls.push({ command, args });
      return Promise.resolve({
        firstRun: false,
        permissionRows: [],
        athlete: athlete()
      } as SetupDto);
    });
    await setupState();
    await askPermission("location");
    await completeSetup(225, 185, "measured");
    await openPermissionSettings("location");
    await saveSettings({ ftpW: 205 });
    await saveMaxHr(184);
    expect(calls).toEqual([
      { command: "setup_state", args: undefined },
      { command: "ask_permission", args: { row: "location" } },
      { command: "complete_setup", args: { ftpW: 225, maxHrBpm: 185, maxHrSource: "measured" } },
      { command: "open_permission_settings", args: { row: "location" } },
      { command: "save_settings", args: { patch: { ftpW: 205 } } },
      { command: "save_max_hr", args: { request: { bpm: 184 } } }
    ]);
  });
});
