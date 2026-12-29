// Label and readout derivation of the workout screen: the strings the header,
// the control band, the paused card and the wide cells print, all from the
// DTO and the catalogue (ADR-0006).
import type { NoticeTone } from "../../components/NoticeBadge";
import type { ControlMode } from "../../components/SegmentedControl";
import { t } from "../../copy/strings";
import type {
  ErrorDto,
  LiveReadoutDto,
  OverviewBlockDto,
  SessionStateDto
} from "../../ipc";
import {
  formatAge,
  formatDeltaWatts,
  formatDuration,
  formatMetricValue,
  formatPercent,
  formatRampPercent,
  formatRampWatts,
  formatWatts,
  formatZoneLabel
} from "../../lib/format";
import { LEAD_IN_SEGMENTS } from "../../lib/leadInCountdown";

/** True for a real, finite number (`NaN` / `Infinity` excluded). */
export function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

/** A free ride: no plan, no target, no zones (WKT-26). */
export function isFreeRide(dto: SessionStateDto | null): boolean {
  return dto?.live?.freeRide === true;
}

/** The running block's label as the DTO carries it, or "" when there is none. */
export function runningBlockLabel(dto: SessionStateDto): string {
  const blocks = dto.plan?.blocks ?? [];
  const index = dto.blockIndex;
  if (typeof index === "number" && index >= 0 && index < blocks.length) {
    return String(blocks[index]?.label ?? "").trim();
  }
  return "";
}

/**
 * The ride header's block name: the running block's label (`plan.blocks` at
 * `blockIndex`), else the workout name, else "" (LIVE-04). The screen falls
 * back to the catalogue's `Free ride` when a free ride carries no name.
 */
export function headerBlockName(dto: SessionStateDto | null): string {
  if (dto === null) return "";
  const label = runningBlockLabel(dto);
  return label !== "" ? label : dto.name ?? "";
}

/** The interval context's name: the running block's label, else the workout. */
export function intervalName(dto: SessionStateDto): string {
  const label = runningBlockLabel(dto);
  return label !== "" ? label : String(dto.name ?? "").trim();
}

/**
 * The overview block the session is executing right now, if any: the read
 * contract's `overview[dto.blockIndex]`.
 */
export function currentOverviewBlock(
  dto: { readonly blockIndex?: number | null } | null | undefined,
  live: LiveReadoutDto | null | undefined
): OverviewBlockDto | undefined {
  const index = dto?.blockIndex;
  return typeof index === "number" && index >= 0 ? live?.overview?.[index] : undefined;
}

/** A ramp block's endpoints from the overview: per-mille heights and resolved watts. */
export interface RampEndpoints {
  readonly fromPermille: number;
  readonly toPermille: number;
  readonly fromW: number;
  readonly toW: number;
}

/**
 * The ramp a block carries, or null for a steady block (ISSUE-324): a ramp's
 * endpoint heights differ (`fromPermille !== toPermille`); a steady block
 * repeats one height and is described by its single watt/percent figure. The
 * DTO carries both endpoints always, so no branch invents numbers — a block
 * without them reads as steady.
 */
export function rampEndpoints(block: OverviewBlockDto | undefined): RampEndpoints | null {
  if (block === undefined) return null;
  const fromPermille = Number(block.fromPermille);
  const toPermille = Number(block.toPermille);
  if (!Number.isFinite(fromPermille) || !Number.isFinite(toPermille)) return null;
  if (fromPermille === toPermille) return null;
  const target = Number(block.targetW);
  const fromRaw = Number(block.fromW);
  const toRaw = Number(block.toW);
  const fromW = Number.isFinite(fromRaw) ? fromRaw : target;
  const toW = Number.isFinite(toRaw) ? toRaw : target;
  return { fromPermille, toPermille, fromW, toW };
}

/** The target's enforcement state word: paused hold, enforced in ERG, or not enforced. */
export function targetStateLabel(dto: Pick<SessionStateDto, "enforcing" | "paused">): string {
  return dto.paused
    ? t("screens.workout.twentyPercentHold")
    : dto.enforcing
      ? t("screens.workout.enforcedInErg")
      : t("screens.workout.notEnforced");
}

/**
 * The target label rendered beside the ScaleStepper (WKT-29; LIVE-01):
 * `TARGET · ENFORCED IN ERG` while the core enforces the target,
 * `TARGET · NOT ENFORCED` otherwise, `TARGET · 20 % HOLD` while paused (DSN-14)
 * and "" without a target (free ride — the target block is hidden). A ramp
 * block names its range: `TARGET · 55–70 % · ENFORCED IN ERG` (ISSUE-324), so
 * the ramp is readable on the phone where the momentary figure alone moves
 * only slowly.
 */
export function headerTargetLabel(
  dto: Pick<SessionStateDto, "targetW" | "enforcing" | "paused"> &
    Partial<Pick<SessionStateDto, "blockIndex">> | null,
  live?: LiveReadoutDto | null
): string {
  if (dto === null || dto.targetW === null) return "";
  const base = t("screens.workout.target");
  const state = targetStateLabel(dto);
  const ramp = rampEndpoints(currentOverviewBlock(dto, live));
  if (ramp !== null) {
    return `${base} · ${formatRampPercent(ramp.fromPermille, ramp.toPermille)} · ${state}`;
  }
  return `${base} · ${state}`;
}

/**
 * The target figure in the band: while paused the value the trainer actually
 * holds (`writtenTargetW`, 20 % of the target — DSN-14), else the full target.
 */
export function targetReadoutW(
  dto: Pick<SessionStateDto, "targetW" | "writtenTargetW" | "paused"> | null
): number | null {
  if (dto === null || dto.targetW === null) return null;
  if (dto.paused && typeof dto.writtenTargetW === "number" && Number.isFinite(dto.writtenTargetW)) {
    return dto.writtenTargetW;
  }
  return dto.targetW;
}

/**
 * The wide L03 target cell's label (StatTarget; LIVE-01, LIVE-03, ANA-11):
 * `TARGET · Z3 · ENFORCED IN ERG`, `TARGET · Z3 · 20 % HOLD` while paused,
 * `TARGET · Z3 · NOT ENFORCED` in SIM; the zone word (the DTO's
 * `live.targetZone`) rides between the label and the state, and is omitted
 * when the DTO carries none. A ramp block adds its range after the zone:
 * `TARGET · Z3 · 55–70 % · ENFORCED IN ERG` (ISSUE-324). "" without a target
 * (free ride — the cell is not shown).
 */
export function wideTargetLabel(
  dto:
    | (Pick<SessionStateDto, "targetW" | "enforcing" | "paused"> &
        Partial<Pick<SessionStateDto, "blockIndex">>)
    | null,
  live: LiveReadoutDto | null | undefined
): string {
  if (dto === null || dto.targetW === null) return "";
  const base = t("screens.workout.target");
  const zone = formatZoneLabel(live?.targetZone ?? "");
  const state = targetStateLabel(dto);
  const ramp = rampEndpoints(currentOverviewBlock(dto, live));
  const parts = [base];
  if (zone !== "") parts.push(zone);
  if (ramp !== null) parts.push(formatRampPercent(ramp.fromPermille, ramp.toPermille));
  parts.push(state);
  return parts.join(" · ");
}

/**
 * The wide power cell's delta line (StatPower; LIVE-03 "plus a numeric delta,
 * updated with every sample"): `+15 W · effective FTP 225 W` — the same wording
 * the gauge's delta line uses (the caller supplies the difference). "" while
 * power or target is missing.
 */
export function powerDeltaLine(
  powerW: number | null | undefined,
  targetW: number | null | undefined,
  effectiveFtpW: number | null | undefined
): string {
  if (typeof powerW !== "number" || !Number.isFinite(powerW)) return "";
  if (typeof targetW !== "number" || !Number.isFinite(targetW)) return "";
  const delta = formatDeltaWatts(powerW - targetW);
  if (typeof effectiveFtpW !== "number" || !Number.isFinite(effectiveFtpW) || effectiveFtpW <= 0) {
    return delta;
  }
  return `${delta} · ${t("components.gauge.effectiveFtp")} ${formatWatts(effectiveFtpW)}`;
}

/**
 * The current block's sub line (CurrentBlock; L03 `203 W · 90 % FTP`): the
 * block's target in watts read from the overview (the core computed it
 * against the ride's effective FTP; a steady block's wattage — the screen
 * projects no figure, ADR-0006) and its target as a `% FTP` from the same
 * block's per-mille (`heightPermille / 10`, the formatSharePercent
 * convention). A ramp block names its endpoints instead of the mean
 * (ISSUE-324): `124 → 158 W · 55–70 % FTP`, steady stays `203 W · 90 % FTP`.
 * A missing piece drops out; without an overview block the session's own
 * targetW stands in for the watts.
 */
export function wideBlockSub(
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null | undefined
): string {
  const parts: string[] = [];
  const block = currentOverviewBlock(dto, live);
  const ramp = rampEndpoints(block);
  if (ramp !== null) {
    parts.push(formatRampWatts(ramp.fromW, ramp.toW));
    parts.push(
      `${formatRampPercent(ramp.fromPermille, ramp.toPermille)} ${t("screens.workout.wide.ftpSuffix")}`
    );
    return parts.join(" · ");
  }
  const blockTargetW = block?.targetW;
  if (typeof blockTargetW === "number" && Number.isFinite(blockTargetW) && blockTargetW > 0) {
    parts.push(formatWatts(blockTargetW));
  } else if (dto !== null && dto.targetW !== null) {
    parts.push(formatWatts(dto.targetW));
  }
  const permille = block?.heightPermille;
  if (typeof permille === "number" && Number.isFinite(permille) && permille > 0) {
    parts.push(`${formatPercent(permille / 10)} ${t("screens.workout.wide.ftpSuffix")}`);
  }
  return parts.join(" · ");
}

/**
 * The control mode in force on the ride (WKT-18): the DTO's `controlMode`
 * word (`erg` or `sim`) when the core carries one, falling back to `enforcing`
 * (ERG while the core enforces the target, SIM when it does not) for a DTO
 * from before the switch. In SIM the target stays a reference.
 */
export function modeOf(
  dto: Partial<Pick<SessionStateDto, "enforcing" | "controlMode">> | null
): ControlMode {
  if (dto === null) return "erg";
  if (dto.controlMode === "erg" || dto.controlMode === "sim") return dto.controlMode;
  return dto.enforcing ? "erg" : "sim";
}

/**
 * The hint of a refused mode switch (operator report 2026-12-20): the notice
 * row's tone, headline and cause, carried in the reserved notice box (phone
 * status row / laptop rail) instead of the shell's error state. The core's
 * device refusals keep their own words — DEV-05 "no device connected" (no
 * trainer), DEV-01 (a read-only trainer whose missing characteristic the
 * message names) and §8.8 rule 5 (a trainer without simulation control) — and
 * any other failure (a real write fault with a connected trainer) quotes the
 * core's message under the `danger` tone.
 */
export interface ModeHint {
  readonly tone: NoticeTone;
  readonly label: string;
  readonly cause: string;
}

export function modeHintFor(error: Partial<ErrorDto> | null | undefined): ModeHint {
  const raw = typeof error?.message === "string" ? error.message.trim() : "";
  const message = raw.replace(/^unsupported:\s*/i, "").trim();
  const lower = message.toLowerCase();
  const label = t("screens.workout.modeError.label");
  if (lower.includes("no device connected")) {
    return { tone: "warning", label, cause: t("screens.workout.modeError.noDevice") };
  }
  if (lower.includes("simulation control")) {
    return { tone: "warning", label, cause: t("screens.workout.modeError.simUnsupported") };
  }
  if (lower.includes("read-only") || (lower.includes("ftms") && lower.includes("missing"))) {
    return { tone: "warning", label, cause: t("screens.workout.modeError.readOnly") };
  }
  return {
    tone: "danger",
    label,
    cause: message !== "" ? message : t("screens.workout.modeError.unknown")
  };
}

/**
 * The hint of a refused ride command (review 280, D3): the core's reason in
 * the reserved notice box while the ride stays mounted.
 */
export function commandHintFor(error: Partial<ErrorDto> | null | undefined): ModeHint {
  const message = typeof error?.message === "string" ? error.message.trim() : "";
  return {
    tone: "warning",
    label: t("screens.workout.commandError.label"),
    cause: message !== "" ? message : t("screens.workout.commandError.unknown")
  };
}

/**
 * The hint for a stretch of failed session polls (issue 287): the ride keeps its
 * last snapshot and the poll keeps retrying; this warning names the state in
 * the reserved notice box without the shell error screen.
 */
export function pollHintFor(): ModeHint {
  return {
    tone: "warning",
    label: t("screens.workout.pollError.label"),
    cause: t("screens.workout.pollError.cause")
  };
}

/**
 * The ERG-02 tolerance band half-width of the current target in whole watts,
 * `max(10 W, 5 % of target)` (ERG-02, §9.3, LIVE-01) — read straight from the
 * read contract (`LiveReadoutDto.toleranceW`), never computed here: the core
 * owns the one rule the D1 fault decision shares. `null` with no live readout,
 * no target, or a non-positive figure.
 */
export function liveToleranceW(live: LiveReadoutDto | null | undefined): number | null {
  if (live === null || live === undefined) return null;
  const figure = live.toleranceW;
  return typeof figure === "number" && Number.isFinite(figure) && figure > 0 ? figure : null;
}

/**
 * The LIVE-06 stale marker label: the metric's own label, and when the source
 * is stale ` · STALE <age>` (DSN-02 `POWER · STALE 18 s`).
 */
export function metricLabel(base: string, stale: boolean, ageMs: number | null): string {
  if (!stale) return base;
  return `${base} · ${t("common.stale")} ${formatAge(ageMs)}`;
}

/**
 * The SIM gear bounds and step of the free ride's gear stepper (WKT-26,
 * operator decision 2026-12-23): ten gear steps mirror `sb_domain::gear`
 * (`0..=9`, `0` = no resistance); the step is the UI's stepper step. The DTO
 * carries the gear level only (no bounds fields), so they live here as layout
 * constants; the ERG watt target takes its bounds and step from the DTO
 * (`freeTargetMinW/MaxW/StepW`).
 */
export const GEAR_MIN = 0;
export const GEAR_MAX = 9;
export const GEAR_STEP = 1;

/** The free-ride subtitle line for a mode: `Manual resistance` (SIM) or `Manual target` (ERG). */
export function freeRideSubtitle(mode: ControlMode): string {
  return t(
    mode === "erg" ? "screens.workout.manualTarget" : "screens.workout.manualResistance"
  );
}

/**
 * The DSN-14 paused card's one context line: `Sweet Spot · interval 6 of 7`
 * on a planned ride, `Free ride · Manual resistance` in SIM and
 * `Free ride · Manual target` in ERG (no interval, no block).
 */
export function pauseContext(dto: SessionStateDto | null): string {
  if (dto === null) return "";
  const freeRide = isFreeRide(dto);
  if (freeRide) {
    return `${t("screens.workout.freeRide")} · ${freeRideSubtitle(modeOf(dto))}`;
  }
  const name = intervalName(dto);
  const index = dto.blockIndex;
  const count = dto.blockCount;
  if (typeof index !== "number" || count <= 0) return name;
  const interval = `${t("screens.workout.intervalOf")} ${index + 1} ${t("screens.workout.of")} ${count}`;
  return name === "" ? interval : `${name} · ${interval}`;
}

/**
 * The seconds left on the 5 s lead-in as the resuming card prints them
 * (`Resuming in 3`, LIVE-12): the DTO's `leadInRemainingMs` rounded up to
 * whole seconds, clamped to 1…5; a missing readout means the full 5 s.
 * The lead-in track itself is the shared <sb-lead-in-countdown>.
 */
export function resumeSeconds(live: LiveReadoutDto | null | undefined): number {
  const ms = live?.leadInRemainingMs;
  if (typeof ms !== "number" || !Number.isFinite(ms)) return LEAD_IN_SEGMENTS;
  if (ms <= 0) return 1;
  return Math.min(LEAD_IN_SEGMENTS, Math.max(1, Math.ceil(ms / 1000)));
}

/** The header's block name: the DTO's block name, else the free ride word. */
export function workoutHeaderName(dto: SessionStateDto | null, freeRide: boolean): string {
  const name = headerBlockName(dto);
  if (name !== "") return name;
  return freeRide ? t("screens.workout.freeRide") : "";
}

/** The 1-based block index the header prints, or null when the DTO has none. */
export function headerBlockIndex(dto: SessionStateDto | null): number | null {
  const index = dto?.blockIndex ?? null;
  if (index === null) return null;
  return index + 1;
}

/** The free ride's ELAPSED row text: the ride time, or the not-available word. */
export function freeRideElapsedText(dto: SessionStateDto | null): string {
  if (dto === null) return t("common.notAvailable");
  if (typeof dto.elapsedMs !== "number") return t("common.notAvailable");
  if (!Number.isFinite(dto.elapsedMs)) return t("common.notAvailable");
  return formatDuration(dto.elapsedMs);
}

/** The wide topbar's ride name: the DTO's name, the block name, the free ride word. */
export function wideBaseName(dto: SessionStateDto | null, freeRide: boolean): string {
  const name = String(dto?.name ?? "").trim();
  if (name !== "") return name;
  const blockName = headerBlockName(dto);
  if (blockName !== "") return blockName;
  return freeRide ? t("screens.workout.freeRide") : "";
}

/**
 * Q6 (issue 348): after issue 349 drops the stepper label the wide topbar carries
 * the mode line, the same `Free ride · Manual …` context the pause card
 * prints, so the word resistance stays on the wide free ride.
 */
export function wideTopbarName(baseName: string, freeRide: boolean, mode: ControlMode): string {
  if (!freeRide || baseName === "") return baseName;
  return `${baseName} · ${freeRideSubtitle(mode)}`;
}

/** One cell of the wide `StatTrio` card. */
export interface WideMetricCell {
  readonly label: string;
  readonly value: string;
  readonly sub: string;
}

/** One metric cell: the stale-aware label, the figure and its unit word. */
export function wideMetricCell(
  labelText: string,
  reading: number | null,
  stale: boolean,
  ageMs: number | null,
  unit: string
): WideMetricCell {
  return {
    label: metricLabel(labelText, stale, ageMs),
    value: formatMetricValue(reading),
    sub: isFiniteNumber(reading) ? unit : ""
  };
}

/**
 * The third cell: the elapsed ride time on a free ride (SIM and ERG —
 * operator report 2026-12-20: the ride time was nowhere on the wide
 * screen in SIM; the manual resistance is the footer stepper).
 */
export function freeRideElapsedCell(elapsedMs: number): WideMetricCell {
  const label = t("screens.workout.elapsed");
  if (!isFiniteNumber(elapsedMs)) {
    return { label, value: t("common.notAvailable"), sub: "" };
  }
  return { label, value: formatDuration(elapsedMs), sub: t("screens.workout.unit.time") };
}

/**
 * The delta line reads against an existing target only (issue 348, Befund A):
 * on a SIM free ride before the first visit to ERG there is none, so the
 * line stays empty instead of measuring against a hidden target. A
 * manual target shows the plain `+x W`; the effective-FTP suffix belongs
 * to the planned ride.
 */
export function widePowerDelta(
  dto: SessionStateDto | null,
  powerW: number | null,
  targetW: number | null,
  hasTarget: boolean,
  freeRide: boolean
): string {
  if (freeRide) return powerDeltaLine(powerW, hasTarget ? targetW : null, null);
  return powerDeltaLine(powerW, targetW, dto?.effectiveFtpW ?? null);
}
