// <sb-screen-setup> — 08 Setup / L06 Setup (UI-47, v0.4 implementation plan
// order 43; PLT-21, PLT-15, §8.11; DSN-08 approved 2026-12-24, Q39; Q47 = a).
//
// The first-run step and the re-openable setup screen (Settings' `Setup` card,
// §8.11 "reachable again from settings"), built from the written record
// (`docs/penpot/dsn-08-athlete-settings.md`, the `08 Setup` / `L06 Setup`
// frames, `docs/penpot/structure-matrix.md`, `docs/penpot/open-fixes.md` item
// 12) and the RC-13 `SetupDto` (BE-79's `setup_state`, `ask_permission`,
// `complete_setup`):
//
//   - the purpose block (§8.11 "Order": what the app is about to ask for and
//     what each permission buys on the first ride) — rendered only when the
//     platform actually raises rows;
//   - the permission rows `setup_state` returns, in the core's order: each a
//     contract `ListTile` (name, the core's purpose line as the meta, the
//     state word) whose tap asks that one permission (`ask_permission { row }`)
//     — the 08 Setup master uses the same list tile as 10 Pair device
//     (`open-fixes.md` item 12) and the laptop uses the same tile so the
//     status column cannot drift (audit L06 P1). A denied row prints what
//     stops working in place of the purpose line and offers `Open settings`
//     beside `Retry`: `Open settings` calls `open_permission_settings { row }`
//     (BE-94, UI-51 — the route into the OS settings screen) and re-reads
//     `setup_state()`, so a grant made in settings turns the row `granted`
//     and removes both actions; `Retry` asks again (`ask_permission { row }`).
//     **On a platform with no rows (the Linux laptop, Q47 = a) the screen
//     shows no permission block at all** — never a checkbox for a permission
//     it cannot request. The row's dot is recoloured per state from this
//     screen's CSS (the component's dot is the success green);
//   - the `YOUR NUMBERS` block: FTP and max HR on the contract `Stepper` in
//     its editable mode (issues #432 + #433, operator findings 2026-12-26;
//     issue 460 finding 9): the value slot is a native number field with
//     `inputmode="numeric"`, the ± cells step beside it, and a typed value is
//     applied on its own after a ~500 ms pause — there is no `Set` cell any
//     more (Enter and blur commit at once, ± commits immediately and drops the
//     pending pause, partial/invalid text writes nothing). FTP: 150–400 W
//     whole watts, WKT-16's bounds kept invisible per the operator decision of
//     2026-12-20, `defaults to 200 W` shown while `ftpIsDefault`, each
//     commit/step through the Settings block's own
//     `save_settings { patch: { ftpW } }`. Max HR:
//     1…=255 bpm through `save_max_hr` (ANA-12 — the source word `measured` /
//     `estimated ±10–12 bpm` under it), the field available in both states —
//     a fresh store has **no** max HR, so the field is empty and both cells
//     stay off until a value exists (nothing is invented); an invalid entry
//     prints the inline message and writes nothing; both blocks are the same
//     component, so their label, value baseline, cells and caption line up in
//     both states and at both widths;
//   - `Continue` (`complete_setup { ftpW, maxHrBpm, maxHrSource }`), which
//     marks the first run done and leaves the route through the shell's back
//     edge — Home on the first run, Settings when re-opened from there. The
//     compact bottom bar is the frame's two-slot bar (`Back` / `Continue`);
//     the wide composition uses the LaptopShell footer primary
//     (`setFooterAction`, ISSUE-249) and the frame's single 1152 column.
//
// Recorded deviations (`ui/README.md`): the frames' `150 – 300 W` /
// `150 – 220 bpm` bounds lines are stale against WK-16 / ANA-12 and stay
// hidden; the `08 Setup · Continue` second-step frames carry no requirement
// row and are not built. The Linux laptop raises no permission rows (Q47 =
// a), so no denied row appears there; its `open_permission_settings` call
// would be a non-retryable refusal (the port has no such route).
//
// Every colour, type step, radius and spacing resolves from the token layer;
// no colour literal, no custom property defined locally, no `@media`. Every
// word comes from the catalogue except the core's purpose lines. Every read
// and write goes through `ui/src/ipc.ts` — the screen touches no Tauri global.

import "./Setup.css";
import "../lib/compactFooterBar.css";
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
import { EmptyState } from "../components/EmptyState";
import { ListTile } from "../components/ListTile";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { Stepper } from "../components/Stepper";
import { t, type StringKey } from "../copy/strings";
import {
  askPermission,
  completeSetup,
  openPermissionSettings,
  saveMaxHr,
  saveSettings,
  setupState,
  toErrorDto,
  type AthleteSettingsDto,
  type SetupAthleteDto,
  type SetupDto,
  type SetupPermissionRowDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatWatts } from "../lib/format";
import type { ScreenContext } from "./screen";

/** The sb-action names the setup screen answers (and emits). */
export const SETUP_ACTIONS = {
  /** The one `Continue` primary — `complete_setup`, then leaves the route. */
  continue: "setupContinue",
  /** The error state's `Retry` — re-reads `setup_state`. */
  retry: "retrySetup",
  /** A permission row's tap (the ListTile action) — `ask_permission { row }`. */
  askPermission: "askPermission",
  ftpDecrease: "setupFtpDecrease",
  ftpIncrease: "setupFtpIncrease",
  maxHrDecrease: "setupMaxHrDecrease",
  maxHrIncrease: "setupMaxHrIncrease"
} as const;

/** The shell's back action: `Continue` leaves through the route's back edge. */
export const SETUP_DONE_ACTION = "back";

/** WKT-16's FTP bounds for `save_settings` (the Settings dialog's bounds). */
export const FTP_MIN_W = 150;
export const FTP_MAX_W = 400;
/** The FTP stepper's 5 W step (style-guide §16, the L02 stepper). */
export const FTP_STEP_W = 5;
/** ANA-12's max-HR bounds (`MaxHr::new`, 1…=255). */
export const MAX_HR_MIN_BPM = 1;
export const MAX_HR_MAX_BPM = 255;
/** The pause after the last keystroke before the typed value is applied (issue 460). */
export const SETUP_COMMIT_DEBOUNCE_MS = 500;

const PERMISSION_LABEL_KEYS: Readonly<Record<string, StringKey>> = {
  bluetoothScan: "screens.setup.permission.label.bluetoothScan",
  location: "screens.setup.permission.label.location",
  notifications: "screens.setup.permission.label.notifications",
  backgroundActivity: "screens.setup.permission.label.backgroundActivity",
  batteryExemption: "screens.setup.permission.label.batteryExemption"
};

const PERMISSION_STATE_KEYS: Readonly<Record<string, StringKey>> = {
  granted: "screens.setup.permission.state.granted",
  denied: "screens.setup.permission.state.denied",
  notAsked: "screens.setup.permission.state.notAsked"
};

const PERMISSION_DENIED_KEYS: Readonly<Record<string, StringKey>> = {
  bluetoothScan: "screens.setup.permission.denied.bluetoothScan",
  location: "screens.setup.permission.denied.location",
  notifications: "screens.setup.permission.denied.notifications",
  backgroundActivity: "screens.setup.permission.denied.backgroundActivity",
  batteryExemption: "screens.setup.permission.denied.batteryExemption"
};

/** The row's label (`location` → `Location`); an unknown word prints as-is. */
export function setupPermissionLabel(row: string): string {
  const word = typeof row === "string" ? row : "";
  const key = PERMISSION_LABEL_KEYS[word];
  return key === undefined ? word : t(key);
}

/** The state word (`denied` → `Denied`); an unknown word prints as-is. */
export function setupPermissionStateWord(state: string): string {
  const word = typeof state === "string" ? state : "";
  const key = PERMISSION_STATE_KEYS[word];
  return key === undefined ? word : t(key);
}

/** What stops working while `row` is denied (PLT-21); "" for an unknown word. */
export function setupPermissionDeniedText(row: string): string {
  const word = typeof row === "string" ? row : "";
  const key = PERMISSION_DENIED_KEYS[word];
  return key === undefined ? "" : t(key);
}

/**
 * The row's meta line: the denied consequence while the row is denied (what
 * stops working, PLT-21), else the core's purpose line (`SetupPermissionRowDto
 * .purpose`, RC-13 — the one purpose sentence of §8.11).
 */
export function setupPermissionMeta(row: SetupPermissionRowDto): string {
  const state = typeof row.state === "string" ? row.state : "";
  if (state === "denied") {
    const denied = setupPermissionDeniedText(row.row);
    if (denied !== "") return denied;
  }
  return typeof row.purpose === "string" ? row.purpose : "";
}

/** The permission rows of a `SetupDto`: the DTO's list, `[]` for a malformed answer. */
export function setupPermissionRows(dto: SetupDto | null): SetupPermissionRowDto[] {
  if (dto === null || !Array.isArray(dto.permissionRows)) return [];
  return dto.permissionRows;
}

/**
 * A whole-number bpm inside ANA-12's `1…=255`, or null (absent, fractional
 * half of a pair, out of range). The screen never steps or completes with a
 * value the core would refuse.
 */
export function wholeBpm(value: unknown): number | null {
  if (typeof value !== "number" || !Number.isFinite(value)) return null;
  const rounded = Math.round(value);
  if (rounded < MAX_HR_MIN_BPM || rounded > MAX_HR_MAX_BPM) return null;
  return rounded;
}

/** Parse the typed max-HR field: a whole number `1…=255`, else null. */
export function parseBpmDraft(raw: string): number | null {
  const text = typeof raw === "string" ? raw.trim() : "";
  if (!/^\d+$/.test(text)) return null;
  return wholeBpm(Number(text));
}

/**
 * Parse the typed FTP field: a whole number inside WKT-16's 150–400 W, else
 * null (empty, fractional, signed, out of range). The Settings FTP dialog's
 * own bounds (`screens.settings.ftpDialog.invalid` names them on a refusal).
 */
export function parseFtpDraft(raw: string): number | null {
  const text = typeof raw === "string" ? raw.trim() : "";
  if (!/^\d+$/.test(text)) return null;
  const ftpW = Number(text);
  if (!Number.isFinite(ftpW) || ftpW < FTP_MIN_W || ftpW > FTP_MAX_W) return null;
  return ftpW;
}

/** Clamp `value` into `[min, max]`. */
export function clampValue(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/**
 * The FTP caption: `defaults to 200 W` while the WKT-16 default is in force
 * (`ftpIsDefault`, the DTO's own `ftpW`), else "".
 */
export function setupFtpCaption(athlete: SetupAthleteDto): string {
  if (athlete.ftpIsDefault !== true) return "";
  return `${t("screens.setup.numbers.defaultsTo")} ${formatWatts(athlete.ftpW)}`;
}

/**
 * The max-HR caption: `not set` while `maxHrBpm` is null (ANA-12 — no
 * default, the RC-13 contract word), `measured` / `estimated ±10–12 bpm` for
 * the stored source word, "" for an unknown source word.
 */
export function setupMaxHrCaption(athlete: SetupAthleteDto): string {
  if (wholeBpm(athlete.maxHrBpm) === null) return t("screens.setup.numbers.notSet");
  if (athlete.maxHrSource === "estimated") return t("screens.setup.numbers.estimated");
  if (athlete.maxHrSource === "measured") return t("screens.setup.numbers.measured");
  return "";
}

/**
 * The max-HR pair `complete_setup` takes: both null unless the athlete block
 * carries a whole bpm inside `1…=255` AND its `measured` / `estimated` source
 * word — half a pair is never sent (the core refuses it; BE-79).
 */
export function setupMaxHrPair(athlete: SetupAthleteDto): {
  readonly maxHrBpm: number | null;
  readonly maxHrSource: string | null;
} {
  const bpm = wholeBpm(athlete.maxHrBpm);
  const source =
    athlete.maxHrSource === "measured" || athlete.maxHrSource === "estimated"
      ? athlete.maxHrSource
      : null;
  if (bpm === null || source === null) return { maxHrBpm: null, maxHrSource: null };
  return { maxHrBpm: bpm, maxHrSource: source };
}

interface SetupParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  content: HTMLDivElement;
  purpose: HTMLParagraphElement;
  permissions: HTMLElement;
  permissionLabel: SectionLabel;
  permissionRows: HTMLDivElement;
  numbers: HTMLElement;
  numbersLabel: SectionLabel;
  ftpBlock: HTMLDivElement;
  ftpStepper: Stepper;
  ftpCaption: HTMLParagraphElement;
  maxHrBlock: HTMLDivElement;
  maxHrStepper: Stepper;
  maxHrCaption: HTMLParagraphElement;
  actionError: HTMLParagraphElement;
  footer: BottomBarTwoAction;
  loading: EmptyState;
  errorView: EmptyState;
}

export class ScreenSetup extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  #wide = false;
  #parts: SetupParts | null = null;
  #arrangement = "";
  #dto: SetupDto | null = null;
  #errorMessage = "";
  #actionError: string | null = null;
  // The refused `Open settings` of one denied row (#434): the reason prints in
  // that row's action box — where the athlete tapped — instead of below the
  // numbers, out of view on a phone.
  #permissionError: { row: string; message: string } | null = null;

  // The setup read.
  #loadToken = 0;
  // The athlete-value writes (save_settings / save_max_hr).
  #ftpPending: number | null = null;
  #ftpDraft: string | null = null;
  #ftpCommitTimer: ReturnType<typeof setTimeout> | null = null;
  #ftpToken = 0;
  #maxHrBusy = false;
  #maxHrDraft: string | null = null;
  #maxHrCommitTimer: ReturnType<typeof setTimeout> | null = null;
  #maxHrToken = 0;
  // The permission asks and the route into OS settings
  // (`ask_permission { row }`, `open_permission_settings { row }`).
  #permissionBusy = false;
  #permissionToken = 0;
  // `Continue` (`complete_setup`).
  #continueBusy = false;
  #continueToken = 0;

  /**
   * The wide shell header writer (mount passes ScreenContext.setHeader): the
   * shell's ScreenHeader carries the title (WIDE_TITLE_KEYS), so the screen
   * keeps it for the layout switch; null in compact.
   */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;
  /**
   * The wide shell footer writer (mount passes ScreenContext.setFooterAction):
   * the LaptopShell footer carries the one `Continue` primary at the bottom
   * right (L06, ISSUE-249). An empty label hides the bar.
   */
  public setFooterAction:
    | ((label: string, actionName: string, disabled?: boolean) => void)
    | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  disconnectedCallback(): void {
    this.cancelFtpCommit();
    this.cancelMaxHrCommit();
    this.#loadToken += 1;
    this.#ftpToken += 1;
    this.#maxHrToken += 1;
    this.#permissionToken += 1;
    this.#continueToken += 1;
  }

  /** True when the screen draws its wide (laptop) composition. */
  get wide(): boolean {
    return this.#wide;
  }

  set wide(value: boolean) {
    const next = value === true;
    if (next === this.#wide) return;
    this.#wide = next;
    this.reflectBoolean("wide", next);
    this.requestRender();
  }

  /** The last `setup_state` / `ask_permission` / `complete_setup` answer, or null. */
  get dto(): SetupDto | null {
    return this.#dto;
  }

  /** The failed read's message, or "". */
  get errorMessage(): string {
    return this.#errorMessage;
  }

  /** The one-line reason of the last failed write / ask / continue, or null. */
  get actionError(): string | null {
    return this.#actionError;
  }

  /** The refused `Open settings` row and its message, or null (issue 434). */
  get permissionError(): { row: string; message: string } | null {
    return this.#permissionError;
  }

  /** True while `complete_setup` is in flight. */
  get continueBusy(): boolean {
    return this.#continueBusy;
  }

  /** True while `ask_permission` is in flight. */
  get permissionBusy(): boolean {
    return this.#permissionBusy;
  }

  /** The typed FTP field's draft ("" until the athlete types). */
  get ftpDraft(): string {
    return this.#ftpDraft ?? "";
  }

  /** The typed max-HR field's draft ("" until the athlete types). */
  get maxHrDraft(): string {
    return this.#maxHrDraft ?? "";
  }

  /** Start the view: reset state, then read `setup_state`. */
  begin(): void {
    this.cancelFtpCommit();
    this.cancelMaxHrCommit();
    this.#dto = null;
    this.#errorMessage = "";
    this.clearErrors();
    this.#continueBusy = false;
    this.#permissionBusy = false;
    this.#maxHrBusy = false;
    this.#ftpPending = null;
    this.#ftpDraft = null;
    this.#maxHrDraft = null;
    this.#loadToken += 1;
    this.#ftpToken += 1;
    this.#maxHrToken += 1;
    this.#permissionToken += 1;
    this.#continueToken += 1;
    this.requestRender();
    this.load();
  }

  protected render(): void {
    this.classList.add("sb-screen-setup");
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    const parts = this.ensureParts();
    if (!this.#wide) parts.header.applyProps({ title: t("screens.setup.title"), back: false });
    this.compose(parts);
    this.renderBody(parts);
    this.renderFooter(parts);
  }

  // ---- read -----------------------------------------------------------------

  private load(): void {
    const token = ++this.#loadToken;
    setupState().then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = "";
        this.#dto = dto;
        this.clearErrors();
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = toErrorDto(error).message;
        this.#dto = null;
        this.requestRender();
      }
    );
  }

  // ---- athlete values (the Settings block's commands) ------------------------

  /**
   * One FTP stepper press: the next value is the typed draft (when valid), the
   * pending draft or the DTO's, ±5 W clamped to WKT-16's 150–400 W. A pending
   * debounce pause is dropped: the step writes immediately (issue 460).
   */
  private changeFtp(delta: number): void {
    this.cancelFtpCommit();
    const dto = this.#dto;
    if (dto === null) return;
    const drafted = this.#ftpDraft === null ? null : parseFtpDraft(this.#ftpDraft);
    const current = drafted ?? this.#ftpPending ?? Math.round(dto.athlete.ftpW);
    const next = clampValue(current + delta, FTP_MIN_W, FTP_MAX_W);
    if (next === current) return;
    this.writeFtp(next);
  }

  /** Every FTP keystroke: keep the draft, clear a stale message, restart the ~500 ms pause. */
  private onFtpInput(raw: string): void {
    this.#ftpDraft = raw;
    this.clearActionError();
    this.cancelFtpCommit();
    this.#ftpCommitTimer = setTimeout(() => {
      this.#ftpCommitTimer = null;
      this.commitFtpDraft();
    }, SETUP_COMMIT_DEBOUNCE_MS);
  }

  /** Enter or blur on the FTP field: commit the draft at once and drop the pending pause. */
  private flushFtpDraft(): void {
    this.cancelFtpCommit();
    this.commitFtpDraft();
  }

  private cancelFtpCommit(): void {
    if (this.#ftpCommitTimer === null) return;
    clearTimeout(this.#ftpCommitTimer);
    this.#ftpCommitTimer = null;
  }

  /**
   * Commit the FTP draft when it is a whole watt value inside 150–400 W and
   * differs from the last written/stored value. A whole number outside the
   * range shows the Settings dialog's inline message (once, after the pause);
   * empty, fractional or non-numeric text writes nothing and prints nothing
   * while the athlete is still typing.
   */
  private commitFtpDraft(): void {
    const dto = this.#dto;
    const raw = this.#ftpDraft;
    if (dto === null || raw === null) return;
    const text = raw.trim();
    if (!/^\d+$/.test(text)) return;
    const ftpW = Number(text);
    if (!Number.isFinite(ftpW) || ftpW < FTP_MIN_W || ftpW > FTP_MAX_W) {
      this.setActionError(t("screens.settings.ftpDialog.invalid"));
      return;
    }
    const last = this.#ftpPending ?? Math.round(dto.athlete.ftpW);
    if (ftpW === last) {
      this.clearActionError();
      return;
    }
    this.writeFtp(ftpW);
  }

  private setActionError(message: string): void {
    this.#actionError = message;
    this.requestRender();
  }

  private clearActionError(): void {
    if (this.#actionError === null) return;
    this.#actionError = null;
    this.requestRender();
  }

  /**
   * Write one FTP value through `save_settings { patch: { ftpW } }` — the
   * Settings FTP dialog's own command. The answer (`SaveSettingsAnswerDto`)
   * carries the rebuilt athlete settings in every session state (issue 461:
   * no workout is selected on Setup), so its `ftpW` / `ftpIsDefault` clear the
   * `defaults to 200 W` caption the moment a value is confirmed.
   */
  private writeFtp(ftpW: number): void {
    this.cancelFtpCommit();
    this.#ftpPending = ftpW;
    this.#ftpDraft = null;
    this.clearErrors();
    this.requestRender();
    const token = ++this.#ftpToken;
    saveSettings({ ftpW }).then(
      (answer) => {
        if (token !== this.#ftpToken || !this.isConnected) return;
        this.ftpApplied(answer.settings);
      },
      (error: unknown) => {
        if (token !== this.#ftpToken || !this.isConnected) return;
        this.#ftpPending = null;
        this.#actionError = `${t("screens.setup.failed.save")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  private ftpApplied(answer: Pick<AthleteSettingsDto, "ftpW" | "ftpIsDefault">): void {
    this.#ftpPending = null;
    this.patchAthlete({ ftpW: answer.ftpW, ftpIsDefault: answer.ftpIsDefault });
  }

  /** Merge one athlete-block patch from a saved answer into the DTO, then render. */
  private patchAthlete(patch: Partial<SetupAthleteDto>): void {
    const dto = this.#dto;
    if (dto === null) return;
    this.#dto = { ...dto, athlete: { ...dto.athlete, ...patch } };
    this.requestRender();
  }

  /**
   * One max-HR stepper press: `±1 bpm` from the typed draft (when valid) or
   * the stored value, clamped to ANA-12's `1…=255`; no value = no base, so
   * nothing is invented. A pending debounce pause is dropped (issue 460).
   */
  private changeMaxHr(delta: number): void {
    this.cancelMaxHrCommit();
    const dto = this.#dto;
    if (dto === null || this.#maxHrBusy) return;
    const drafted = this.#maxHrDraft === null ? null : parseBpmDraft(this.#maxHrDraft);
    const base = drafted ?? wholeBpm(dto.athlete.maxHrBpm);
    if (base === null) return;
    const next = clampValue(base + delta, MAX_HR_MIN_BPM, MAX_HR_MAX_BPM);
    if (next === base) return;
    this.writeMaxHr(next);
  }

  /** Every max-HR keystroke: keep the draft, clear a stale message, restart the ~500 ms pause. */
  private onMaxHrInput(raw: string): void {
    if (this.#maxHrBusy) return;
    this.#maxHrDraft = raw;
    this.clearActionError();
    this.cancelMaxHrCommit();
    this.#maxHrCommitTimer = setTimeout(() => {
      this.#maxHrCommitTimer = null;
      this.commitMaxHrDraft();
    }, SETUP_COMMIT_DEBOUNCE_MS);
  }

  /** Enter or blur on the max-HR field: commit the draft at once and drop the pending pause. */
  private flushMaxHrDraft(): void {
    this.cancelMaxHrCommit();
    this.commitMaxHrDraft();
  }

  private cancelMaxHrCommit(): void {
    if (this.#maxHrCommitTimer === null) return;
    clearTimeout(this.#maxHrCommitTimer);
    this.#maxHrCommitTimer = null;
  }

  /**
   * Commit the max-HR draft when it is a whole bpm inside `1…=255` and differs
   * from the stored value. A whole number outside the range shows the inline
   * message after the pause; empty or non-numeric text writes nothing.
   */
  private commitMaxHrDraft(): void {
    const dto = this.#dto;
    const raw = this.#maxHrDraft;
    if (dto === null || raw === null || this.#maxHrBusy) return;
    const text = raw.trim();
    if (!/^\d+$/.test(text)) return;
    const bpm = Number(text);
    if (!Number.isFinite(bpm) || bpm < MAX_HR_MIN_BPM || bpm > MAX_HR_MAX_BPM) {
      this.setActionError(t("screens.setup.numbers.invalidBpm"));
      return;
    }
    const stored = wholeBpm(dto.athlete.maxHrBpm);
    if (bpm === stored) {
      this.clearActionError();
      return;
    }
    this.writeMaxHr(bpm);
  }

  /**
   * Write one max HR through `save_max_hr { request: { bpm } }` — the Settings
   * max-HR dialog's own command (the core stores it as `measured` and answers
   * the rebuilt athlete settings).
   */
  private writeMaxHr(bpm: number): void {
    this.cancelMaxHrCommit();
    this.#maxHrBusy = true;
    this.#maxHrDraft = null;
    this.clearErrors();
    this.requestRender();
    const token = ++this.#maxHrToken;
    saveMaxHr(bpm).then(
      (answer: AthleteSettingsDto) => {
        if (token !== this.#maxHrToken || !this.isConnected) return;
        this.maxHrApplied(answer);
      },
      (error: unknown) => {
        if (token !== this.#maxHrToken || !this.isConnected) return;
        this.#maxHrBusy = false;
        this.#actionError = `${t("screens.setup.failed.save")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  private maxHrApplied(answer: Pick<AthleteSettingsDto, "maxHrBpm" | "maxHrSource">): void {
    this.#maxHrBusy = false;
    this.#maxHrDraft = null;
    this.patchAthlete({ maxHrBpm: wholeBpm(answer.maxHrBpm), maxHrSource: answer.maxHrSource });
  }

  // ---- permissions and the first-run step -------------------------------------

  /**
   * Raise one permission dialog through `ask_permission { row }` and render the
   * rebuilt rows. On a platform with no dialog the rows do not change (Q47 =
   * a); an unknown row word is refused by the core and shown as the one-line
   * error.
   */
  private requestPermission(row: string): void {
    const word = row.trim();
    if (word === "" || this.#permissionBusy || this.#dto === null) return;
    this.#permissionBusy = true;
    this.clearErrors();
    this.requestRender();
    const token = ++this.#permissionToken;
    askPermission(word).then(
      (answer) => {
        if (token !== this.#permissionToken || !this.isConnected) return;
        this.#permissionBusy = false;
        this.#dto = answer;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#permissionToken || !this.isConnected) return;
        this.#permissionBusy = false;
        this.#actionError = `${t("screens.setup.failed.permission")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  /**
   * Open this app's OS settings screen for one denied permission row
   * (`open_permission_settings { row }`, BE-94, UI-51, PLT-21, §8.11) and
   * re-read `setup_state()` on the answer: a grant made in settings turns the
   * row `granted` and removes both actions. A refusal (a platform with no
   * such route, an unknown row word) leaves the row as it was and prints the
   * reason on the error line.
   */
  private requestPermissionSettings(row: string): void {
    const word = row.trim();
    if (word === "" || this.#permissionBusy || this.#dto === null) return;
    this.#permissionBusy = true;
    this.clearErrors();
    this.requestRender();
    const token = ++this.#permissionToken;
    openPermissionSettings(word).then(
      () => {
        if (token !== this.#permissionToken || !this.isConnected) return;
        this.#permissionBusy = false;
        this.requestRender();
        this.load();
      },
      (error: unknown) => {
        if (token !== this.#permissionToken || !this.isConnected) return;
        this.#permissionBusy = false;
        // #434: the reason prints in the row that was tapped (its action box),
        // not on the screen's line below the numbers.
        this.#permissionError = {
          row: word,
          message: `${t("screens.setup.failed.settings")} (${toErrorDto(error).message})`
        };
        this.requestRender();
      }
    );
  }

  /** Clear the screen's error lines: the action line and the row's settings line. */
  private clearErrors(): void {
    this.#actionError = null;
    this.#permissionError = null;
  }

  /**
   * The one `Continue`: `complete_setup { ftpW, maxHrBpm, maxHrSource }` marks
   * the first run done, writes the athlete values through the core's settings
   * rules and answers the rebuilt `SetupDto` with `firstRun: false`. On the
   * answer the screen leaves through the shell's back edge (`back`: Home on
   * the first run, Settings when re-opened from Settings). A refusal changes
   * nothing and prints its reason; the athlete stays on the screen.
   */
  private runContinue(): void {
    const dto = this.#dto;
    if (dto === null || this.#continueBusy || this.#permissionBusy) return;
    const athlete = dto.athlete;
    const pair = setupMaxHrPair(athlete);
    const ftpW = Math.round(athlete.ftpW);
    this.#continueBusy = true;
    this.clearErrors();
    this.requestRender();
    const token = ++this.#continueToken;
    completeSetup(ftpW, pair.maxHrBpm, pair.maxHrSource).then(
      (answer) => {
        if (token !== this.#continueToken || !this.isConnected) return;
        this.#continueBusy = false;
        this.#dto = answer;
        this.requestRender();
        this.emit("sb-action", { name: SETUP_DONE_ACTION });
      },
      (error: unknown) => {
        if (token !== this.#continueToken || !this.isConnected) return;
        this.#continueBusy = false;
        this.#actionError = `${t("screens.setup.failed.complete")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  // ---- rendering ----------------------------------------------------------------

  /** Put the compact header/footer or the wide column under the host. */
  private compose(parts: SetupParts): void {
    const arrangement = this.#wide ? "wide" : "compact";
    if (arrangement === this.#arrangement) return;
    this.#arrangement = arrangement;
    if (this.#wide) {
      this.replaceChildren(parts.body);
    } else {
      this.replaceChildren(parts.header, parts.body, parts.footer);
    }
  }

  private renderBody(parts: SetupParts): void {
    const dto = this.#dto;
    const ready = dto !== null && this.#errorMessage === "";
    const loading = dto === null && this.#errorMessage === "";
    const error = this.#errorMessage !== "";

    parts.content.hidden = !ready;
    parts.loading.hidden = !loading;
    parts.errorView.hidden = !error;

    if (loading) {
      parts.loading.applyProps({
        title: t("screens.setup.loading.title"),
        body: t("screens.setup.loading.body"),
        actionLabel: ""
      });
    }
    if (error) {
      parts.errorView.applyProps({
        title: t("screens.setup.error.title"),
        body: this.#errorMessage,
        actionLabel: t("screens.setup.error.retry"),
        actionName: SETUP_ACTIONS.retry
      });
    }
    if (ready && dto !== null) this.renderReady(parts, dto);
  }

  private renderReady(parts: SetupParts, dto: SetupDto): void {
    // Q47 = a: only the rows the platform raises — on a platform with none the
    // purpose block and the permission block are absent (no empty section, no
    // checkbox for a permission it cannot request). A malformed entry (not an
    // object, no row word) is dropped rather than drawn as an empty row.
    const rows = setupPermissionRows(dto).filter(
      (entry) => entry !== null && typeof entry === "object" && typeof entry.row === "string"
    );
    const hasRows = rows.length > 0;
    parts.purpose.hidden = !hasRows;
    parts.purpose.textContent = hasRows ? t("screens.setup.purpose") : "";
    parts.permissions.hidden = !hasRows;
    // The L06 frame draws no `PERMISSIONS` header; the compact 08 frame does.
    parts.permissionLabel.hidden = !hasRows || this.#wide;
    parts.permissionRows.replaceChildren(...rows.map((row) => this.permissionRow(row)));
    this.renderNumbers(parts, dto.athlete);
    parts.actionError.hidden = this.#actionError === null;
    parts.actionError.textContent = this.#actionError ?? "";
  }

  /** One permission row: the contract ListTile in a wrapper that names the row. */
  private permissionRow(row: SetupPermissionRowDto): HTMLDivElement {
    const word = row.row;
    const state = typeof row.state === "string" ? row.state : "";
    const wrapper = document.createElement("div");
    wrapper.className = "sb-screen-setup__permission";
    wrapper.setAttribute("data-row", word);
    wrapper.setAttribute("data-state", state);

    const tile = document.createElement("sb-list-tile") as ListTile;
    tile.classList.add("sb-screen-setup__permission-tile");
    tile.applyProps({
      title: setupPermissionLabel(word),
      meta: setupPermissionMeta(row),
      status: setupPermissionStateWord(state),
      action: SETUP_ACTIONS.askPermission
    });
    wrapper.append(tile);

    if (state === "denied") {
      // The route into the OS settings screen beside the ask again (§8.11:
      // "offers the route into system settings and a retry").
      const actions = document.createElement("div");
      actions.className = "sb-screen-setup__permission-actions";

      const settings = document.createElement("button");
      settings.type = "button";
      settings.className = "sb-screen-setup__permission-settings";
      settings.textContent = t("screens.setup.permission.openSettings");
      settings.disabled = this.#permissionBusy;
      settings.addEventListener("click", () => this.requestPermissionSettings(word));
      actions.append(settings);

      const retry = document.createElement("button");
      retry.type = "button";
      retry.className = "sb-screen-setup__permission-retry";
      retry.textContent = t("screens.setup.permission.retry");
      retry.disabled = this.#permissionBusy;
      retry.addEventListener("click", () => this.requestPermission(word));
      actions.append(retry);

      // #434: a refused `Open settings` prints its reason in this row's action
      // box — the place the athlete tapped — with the reason the platform
      // answered (never a fixed message, never below the fold).
      const failure = this.#permissionError;
      if (failure !== null && failure.row === word) {
        const line = document.createElement("p");
        line.className = "sb-screen-setup__permission-error";
        line.setAttribute("role", "alert");
        line.textContent = failure.message;
        actions.append(line);
      }

      wrapper.append(actions);
    }
    return wrapper;
  }

  private renderNumbers(parts: SetupParts, athlete: SetupAthleteDto): void {
    const ftpW = Math.round(athlete.ftpW);
    parts.ftpStepper.applyProps({
      editable: true,
      label: t("screens.setup.numbers.ftp"),
      value: this.#ftpDraft ?? String(this.#ftpPending ?? ftpW),
      unit: t("screens.setup.numbers.watts"),
      min: FTP_MIN_W,
      max: FTP_MAX_W,
      step: FTP_STEP_W,
      // The frames' bounds lines (`150 – 300 W`) are stale against WK-16's
      // 150–400 W and the operator rule of 2026-12-20 keeps the bounds
      // invisible: the line stays hidden (`""`).
      bounds: "",
      decreaseName: SETUP_ACTIONS.ftpDecrease,
      increaseName: SETUP_ACTIONS.ftpIncrease,
      inputLabel: t("screens.setup.numbers.ftpAria"),
      name: t("screens.setup.numbers.ftp")
    });
    const ftpCaption = setupFtpCaption(athlete);
    parts.ftpCaption.textContent = ftpCaption;

    // ANA-12: a fresh store has no max HR — the field stays available and
    // empty, both step cells stay off (nothing is invented) and the caption
    // prints the contract word `not set`.
    const bpm = wholeBpm(athlete.maxHrBpm);
    parts.maxHrStepper.applyProps({
      editable: true,
      disabled: this.#maxHrBusy,
      label: t("screens.setup.numbers.maxHr"),
      value: this.#maxHrDraft ?? (bpm === null ? "" : String(bpm)),
      unit: t("screens.setup.numbers.bpm"),
      min: MAX_HR_MIN_BPM,
      max: MAX_HR_MAX_BPM,
      step: 1,
      bounds: "",
      decreaseName: SETUP_ACTIONS.maxHrDecrease,
      increaseName: SETUP_ACTIONS.maxHrIncrease,
      inputLabel: t("screens.setup.numbers.maxHrAria"),
      name: t("screens.setup.numbers.maxHr")
    });
    const maxHrCaption = setupMaxHrCaption(athlete);
    parts.maxHrCaption.textContent = maxHrCaption;
  }

  private renderFooter(parts: SetupParts): void {
    const ready = this.#dto !== null && this.#errorMessage === "";
    const busy = this.#continueBusy || this.#permissionBusy;
    if (this.#wide) {
      parts.footer.hidden = true;
      if (ready) {
        this.setFooterAction?.(t("screens.setup.continue"), SETUP_ACTIONS.continue, busy);
      } else {
        this.setFooterAction?.("", "", false);
      }
      return;
    }
    this.setFooterAction?.("", "", false);
    parts.footer.hidden = !ready;
    parts.footer.applyProps({
      secondaryLabel: t("common.back"),
      secondaryAction: SETUP_DONE_ACTION,
      primaryLabel: t("screens.setup.continue"),
      primaryAction: SETUP_ACTIONS.continue,
      primaryDisabled: busy
    });
  }

  private ensureParts(): SetupParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-setup__header");

    const body = document.createElement("div");
    body.className = "sb-screen-setup__body";

    const content = document.createElement("div");
    content.className = "sb-screen-setup__content";

    const purpose = document.createElement("p");
    purpose.className = "sb-screen-setup__purpose";
    purpose.hidden = true;

    const permissions = document.createElement("section");
    permissions.className = "sb-screen-setup__permissions";
    permissions.hidden = true;
    const permissionHead = document.createElement("div");
    permissionHead.className = "sb-screen-setup__section-head";
    const permissionLabel = document.createElement("sb-section-label") as SectionLabel;
    permissionLabel.classList.add("sb-screen-setup__permission-label");
    permissionLabel.applyProps({ label: t("screens.setup.sections.permissions") });
    permissionHead.append(permissionLabel);
    const permissionRows = document.createElement("div");
    permissionRows.className = "sb-screen-setup__permission-rows";
    permissions.append(permissionHead, permissionRows);

    const numbers = document.createElement("section");
    numbers.className = "sb-screen-setup__numbers";
    const numbersHead = document.createElement("div");
    numbersHead.className = "sb-screen-setup__section-head";
    const numbersLabel = document.createElement("sb-section-label") as SectionLabel;
    numbersLabel.classList.add("sb-screen-setup__numbers-label");
    numbersLabel.applyProps({ label: t("screens.setup.sections.numbers") });
    numbersHead.append(numbersLabel);
    const numbersGrid = document.createElement("div");
    numbersGrid.className = "sb-screen-setup__numbers-grid";

    const ftpBlock = document.createElement("div");
    ftpBlock.className = "sb-screen-setup__number sb-screen-setup__ftp";
    ftpBlock.setAttribute("data-field", "ftp");
    const ftpStepper = document.createElement("sb-stepper") as Stepper;
    ftpStepper.classList.add("sb-screen-setup__stepper");
    ftpStepper.input.addEventListener("input", () => {
      this.onFtpInput(ftpStepper.input.value);
    });
    ftpStepper.input.addEventListener("keydown", (event: KeyboardEvent) => {
      if (event.key === "Enter") {
        event.preventDefault();
        this.flushFtpDraft();
      }
    });
    ftpStepper.input.addEventListener("blur", (event: FocusEvent) => {
      // A press on this stepper's own ± cells moves focus inside the host and
      // must step from the draft instead of committing it twice.
      const related = event.relatedTarget;
      if (related instanceof Node && ftpStepper.contains(related)) {
        this.cancelFtpCommit();
        return;
      }
      this.flushFtpDraft();
    });
    const ftpCaption = document.createElement("p");
    ftpCaption.className = "sb-screen-setup__caption";
    ftpBlock.append(ftpStepper, ftpCaption);

    const maxHrBlock = document.createElement("div");
    maxHrBlock.className = "sb-screen-setup__number sb-screen-setup__max-hr";
    maxHrBlock.setAttribute("data-field", "maxHr");
    const maxHrStepper = document.createElement("sb-stepper") as Stepper;
    maxHrStepper.classList.add("sb-screen-setup__stepper");
    maxHrStepper.input.addEventListener("input", () => {
      this.onMaxHrInput(maxHrStepper.input.value);
    });
    maxHrStepper.input.addEventListener("keydown", (event: KeyboardEvent) => {
      if (event.key === "Enter") {
        event.preventDefault();
        this.flushMaxHrDraft();
      }
    });
    maxHrStepper.input.addEventListener("blur", (event: FocusEvent) => {
      const related = event.relatedTarget;
      if (related instanceof Node && maxHrStepper.contains(related)) {
        this.cancelMaxHrCommit();
        return;
      }
      this.flushMaxHrDraft();
    });
    const maxHrCaption = document.createElement("p");
    maxHrCaption.className = "sb-screen-setup__caption";
    maxHrBlock.append(maxHrStepper, maxHrCaption);

    numbersGrid.append(ftpBlock, maxHrBlock);
    numbers.append(numbersHead, numbersGrid);

    const actionError = document.createElement("p");
    actionError.className = "sb-screen-setup__action-error";
    actionError.setAttribute("role", "alert");
    actionError.hidden = true;

    content.append(purpose, permissions, numbers, actionError);

    const footer = document.createElement("sb-bottom-bar-two-action") as BottomBarTwoAction;
    footer.classList.add("sb-screen-setup__footer", "sb-compact-footer-bar");
    footer.hidden = true;

    const loading = document.createElement("sb-empty-state") as EmptyState;
    loading.classList.add("sb-screen-setup__loading");
    loading.hidden = true;
    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-setup__error");
    errorView.hidden = true;

    body.append(content, loading, errorView);

    this.#parts = {
      header,
      body,
      content,
      purpose,
      permissions,
      permissionLabel,
      permissionRows,
      numbers,
      numbersLabel,
      ftpBlock,
      ftpStepper,
      ftpCaption,
      maxHrBlock,
      maxHrStepper,
      maxHrCaption,
      actionError,
      footer,
      loading,
      errorView
    };
    return this.#parts;
  }

  // ---- events -------------------------------------------------------------------

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    const delta = (detail as { delta?: unknown }).delta;
    const step = typeof delta === "number" && Number.isFinite(delta) ? Math.abs(delta) : null;
    switch (name) {
      case SETUP_ACTIONS.continue:
        this.runContinue();
        break;
      case SETUP_ACTIONS.retry:
        this.load();
        break;
      case SETUP_ACTIONS.askPermission: {
        const target = event.target as Element;
        const rowEl = target.closest("[data-row]");
        this.requestPermission(rowEl?.getAttribute("data-row") ?? "");
        break;
      }
      case SETUP_ACTIONS.ftpDecrease:
        this.changeFtp(-(step ?? FTP_STEP_W));
        break;
      case SETUP_ACTIONS.ftpIncrease:
        this.changeFtp(step ?? FTP_STEP_W);
        break;
      case SETUP_ACTIONS.maxHrDecrease:
        this.changeMaxHr(-(step ?? 1));
        break;
      case SETUP_ACTIONS.maxHrIncrease:
        this.changeMaxHr(step ?? 1);
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };
}

if (!customElements.get("sb-screen-setup")) {
  customElements.define("sb-screen-setup", ScreenSetup);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenSetup | null = null;

/** Render the setup route into the shell's screen host and read `setup_state`. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-setup") as ScreenSetup;
  screen.className = "sb-screen sb-screen-setup";
  screen.setAttribute("data-route", ctx.route);
  screen.setHeader = ctx.setHeader ?? null;
  screen.setFooterAction = ctx.setFooterAction ?? null;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
  screen.begin();
}

/** The setup view is DTO-driven through its own read; no poll DTO. */
export function update(_dto: unknown): void {
  // No DTO-backed state beyond the screen's own `setup_state` answer.
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.setHeader = null;
  active.setFooterAction?.("", "", false);
  active.setFooterAction = null;
  active.remove();
  active = null;
}
