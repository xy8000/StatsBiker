// <sb-screen-workout> — 04 Workout, the gauge screen (plan §3 order 16, UI-12;
// LIVE-01, LIVE-04, LIVE-06, LIVE-10, LIVE-11, NTC-02, NFR-59).
//
// The compact/medium composition of the phone frame `04 Workout (gauge)`:
//   - the ride header (`<sb-ride-header>`): the current block's name, the
//     drawn `INTERVAL n / m` and the target in watts 32/600 (LIVE-01 header
//     rule — no separate target mark, no repeated target in the list);
//   - the gauge (`<sb-gauge>`, UI-11) with the notice badge (`NoticeBadge`,
//     contract `cmp / notice-badge`) in its free upper-right space (NTC-02):
//     the badge shows while `live.notices` holds a standing or active entry
//     and is hidden otherwise; it is absolutely placed so showing or hiding
//     it never moves the gauge (NFR-27);
//   - the zone progress bar (`<sb-zone-progress-bar>`, UI-11) directly under
//     the gauge, fed from `live.overview` and `live.progressPermille`;
//   - the four-row / ten-number body of LIVE-01, measured from the master
//     (`stats` 358 x 274 at 16, 404): the `NOW` / `AVG` captions, then POWER,
//     HEART RATE and CADENCE each as current left / interval average right,
//     then `INTERVAL LEFT` and `WORKOUT LEFT` as one value each. A missing
//     source reads `N.A.` in its cell (no unit) and the row stays in place —
//     the four-row pattern is identical on every ride (LIVE-01);
//   - the LIVE-06 stale marker: a stale source's label becomes
//     `POWER · STALE 18 s` (DSN-02 Stale — phone workout) and its current
//     value dims to color.text.secondary; the other sources keep updating and
//     the marker clears on the next fresh poll;
//   - no graph element at this width (Q16 = a: the graph lives in the wide
//     L03 composition, UI-20) and cadence is a number only (LIVE-10).
//
// The screen is a pure function of the SessionStateDto the shell polls every
// 100 ms (UI-06): `update(dto)` stores it and re-renders; the module exports
// `mount`, `update` and `unmount` like every screen. It computes no domain
// figure (ADR-0006): the numbers are the DTO's, the strings are the catalogue.
//
// Recorded contract gaps (PR body):
//   - RC-02's LiveReadoutDto carries no tolerance field, so the gauge's
//     tolerance band half width comes from `gaugeToleranceW(targetW)` — a
//     stand-in for ERG-02's `max(10 W, 5 %)` that the gauge itself never
//     computes (UI-11). Follow-up card t_eb98a601 asks BE-04 for the field;
//     when the DTO carries `toleranceW`, `liveToleranceW(live)` wins.
//   - The contract's laptop readout masters (`StatPower`, `StatTarget`,
//     `StatTrio`, `CurrentBlock`, `OverviewStrip`) land in this card as
//     components and are mounted by the wide composition (UI-20); the phone
//     frame `04` draws its own 358 x 274 stats block (this file), the zone
//     bar and the header — the master's children are header, gauge,
//     progress-bar, stats, spacer, bottom-bar (fixes-2026-12-15-bottom-bar-
//     duplicates.md).
//   - Card UI-12 puts the target in the ride header at 32/600; the newer
//     2026-12-14 scale-stepper pass moves it into the spacer band beside the
//     ScaleStepper (UI-13) and the mode switch into the header.
//
// The screen mounts no controls: the scale stepper, the ERG|SIM switch, the
// action bar, the paused / resuming states and the free-ride variant are
// card UI-13. A free ride's `live.freeRide` already greys the gauge (WKT-26)
// and asks the bar for its neutral elapsed form (LIVE-11).

import "./Workout.css";
import { NoticeBadge, type NoticeTone } from "../components/NoticeBadge";
import { t } from "../copy/strings";
import type { LiveReadoutDto, NoticeDto, SessionStateDto } from "../ipc";
import { SbElement } from "../lib/element";
import { formatAge, formatDuration, formatMetricValue } from "../lib/format";
import { Gauge } from "../ride/Gauge";
import { RideHeader } from "../ride/RideHeader";
import { ZoneProgressBar } from "../ride/ZoneProgressBar";
import type { ScreenContext } from "./screen";

/** The sb-action name the notice badge emits (the notice surfaces are UI-14). */
export const WORKOUT_ACTIONS = {
  notice: "notice"
} as const;

const NOTICE_TONES: readonly NoticeTone[] = ["danger", "info", "success", "warning"];
const RESOLVED_STATE = "resolved";
const DEFAULT_NOTICE_TONE: NoticeTone = "warning";

/** One active notice as the badge shows it: its tone and how many are open. */
export interface NoticeSummary {
  readonly tone: NoticeTone;
  readonly count: number;
}

/** The badge tone of a DTO severity word; an unknown word is a warning. */
export function noticeTone(severity: string | null | undefined): NoticeTone {
  const word = String(severity ?? "").trim().toLowerCase();
  return (NOTICE_TONES as readonly string[]).includes(word)
    ? (word as NoticeTone)
    : DEFAULT_NOTICE_TONE;
}

/**
 * A notice is active while it stands or has not been resolved yet (NTC-01,
 * NTC-02): a standing entry keeps the badge up after its 8 s announcement,
 * a raised / escalated / acknowledged one is still open, a resolved one is
 * gone.
 */
export function isActiveNotice(notice: NoticeDto): boolean {
  return notice.standing === true || notice.state !== RESOLVED_STATE;
}

/**
 * What the notice badge shows for the DTO's notices: null when nothing is
 * standing or active (the badge is hidden), else the tone of the primary
 * notice (a standing one first) and the number of active notices.
 */
export function noticeSummary(
  notices: ReadonlyArray<NoticeDto> | null | undefined
): NoticeSummary | null {
  const active = Array.isArray(notices) ? notices.filter(isActiveNotice) : [];
  if (active.length === 0) return null;
  const primary = active.find((notice) => notice.standing === true) ?? active[0];
  return { tone: noticeTone(primary?.severity), count: active.length };
}

/**
 * The ride header's block name: the running block's label (`plan.blocks` at
 * `blockIndex`), else the workout name, else "". LIVE-04 puts the current
 * block's name in the header (the 04 frame draws the workout name there; the
 * DSN-15 state frames draw the block label).
 */
export function headerBlockName(dto: SessionStateDto | null): string {
  if (dto === null) return "";
  const blocks = dto.plan?.blocks ?? [];
  const index = dto.blockIndex;
  if (typeof index === "number" && index >= 0 && index < blocks.length) {
    const label = String(blocks[index]?.label ?? "").trim();
    if (label !== "") return label;
  }
  return dto.name ?? "";
}

/**
 * The ride header's target label: `TARGET · ENFORCED IN ERG` while the core
 * enforces the target, `TARGET · NOT ENFORCED` otherwise, and "" without a
 * target (free ride — the header's target block is then hidden).
 */
export function headerTargetLabel(
  dto: Pick<SessionStateDto, "targetW" | "enforcing"> | null
): string {
  if (dto === null || dto.targetW === null) return "";
  const base = t("screens.workout.target");
  const state = dto.enforcing ? t("screens.workout.enforcedInErg") : t("screens.workout.notEnforced");
  return `${base} · ${state}`;
}

/**
 * Stand-in for ERG-02's tolerance band half width — `max(10 W, 5 % of the
 * target)` — until the read contract carries it (LIVE-01, follow-up card
 * t_eb98a601 for BE-04). The gauge takes the figure as a geometry input and
 * never computes it (UI-11); the screen supplies it so the success band is
 * drawn at its real width. Delete this helper once the DTO has the field.
 */
export function gaugeToleranceW(targetW: number | null | undefined): number | null {
  if (typeof targetW !== "number" || !Number.isFinite(targetW) || targetW <= 0) return null;
  return Math.max(10, targetW * 0.05);
}

/**
 * A tolerance figure on the live DTO when the read contract carries one
 * (BE-04). Runtime read so the screen is ready the day the field lands; null
 * while RC-02's LiveReadoutDto has no such property.
 */
export function liveToleranceW(live: LiveReadoutDto | null | undefined): number | null {
  if (live === null || live === undefined) return null;
  const candidate = (live as unknown as Record<string, unknown>)["toleranceW"];
  return typeof candidate === "number" && Number.isFinite(candidate) && candidate > 0
    ? candidate
    : null;
}

/**
 * The LIVE-06 stale marker label: the metric's own label, and when the source
 * is stale ` · STALE <age>` (DSN-02 `POWER · STALE 18 s`).
 */
export function metricLabel(base: string, stale: boolean, ageMs: number | null): string {
  if (!stale) return base;
  return `${base} · ${t("screens.workout.stale")} ${formatAge(ageMs)}`;
}

interface FigureParts {
  root: HTMLSpanElement;
  value: HTMLSpanElement;
  unit: HTMLSpanElement;
}

interface MetricRowParts {
  row: HTMLDivElement;
  label: HTMLSpanElement;
  current: FigureParts;
  average: FigureParts;
}

interface TimeRowParts {
  row: HTMLDivElement;
  label: HTMLSpanElement;
  cell: FigureParts;
}

interface WorkoutParts {
  header: RideHeader;
  gaugeRegion: HTMLDivElement;
  gauge: Gauge;
  badge: NoticeBadge;
  bar: ZoneProgressBar;
  stats: HTMLElement;
  power: MetricRowParts;
  heartRate: MetricRowParts;
  cadence: MetricRowParts;
  intervalLeft: TimeRowParts;
  workoutLeft: TimeRowParts;
}

function makeFigure(className: string): FigureParts {
  const root = document.createElement("span");
  root.className = className;

  const value = document.createElement("span");
  value.className = "sb-screen-workout__value";

  const unit = document.createElement("span");
  unit.className = "sb-screen-workout__unit";

  root.append(value, unit);
  return { root, value, unit };
}

function makeMetricRow(metric: string, labelText: string): MetricRowParts {
  const row = document.createElement("div");
  row.className = "sb-screen-workout__row";
  row.setAttribute("data-metric", metric);

  const label = document.createElement("span");
  label.className = "sb-screen-workout__label";
  label.textContent = labelText;

  const values = document.createElement("div");
  values.className = "sb-screen-workout__values";

  const current = makeFigure("sb-screen-workout__current");
  const average = makeFigure("sb-screen-workout__average");
  values.append(current.root, average.root);

  row.append(label, values);
  return { row, label, current, average };
}

function makeTimeRow(metric: string, labelText: string): TimeRowParts {
  const row = document.createElement("div");
  row.className = "sb-screen-workout__row sb-screen-workout__row-time";
  row.setAttribute("data-metric", metric);

  const label = document.createElement("span");
  label.className = "sb-screen-workout__label";
  label.textContent = labelText;

  const values = document.createElement("div");
  values.className = "sb-screen-workout__values";

  const cell = makeFigure("sb-screen-workout__average");
  values.append(cell.root);

  row.append(label, values);
  return { row, label, cell };
}

export class ScreenWorkout extends SbElement {
  #dto: SessionStateDto | null = null;
  #parts: WorkoutParts | null = null;

  /** The SessionStateDto the screen renders, or null before the first poll. */
  get dto(): SessionStateDto | null {
    return this.#dto;
  }

  set dto(value: SessionStateDto | null) {
    this.#dto = value;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-screen-workout");
    const parts = this.ensureParts();
    const dto = this.#dto;
    const live = dto?.live ?? null;

    // The ride header (LIVE-01, LIVE-04).
    parts.header.applyProps({
      blockName: headerBlockName(dto),
      blockIndex:
        dto?.blockIndex === null || dto?.blockIndex === undefined ? null : dto.blockIndex + 1,
      blockCount: dto?.blockCount ?? null,
      targetLabel: headerTargetLabel(dto),
      targetW: dto?.targetW ?? null
    });

    // The gauge (UI-11) — greyed on a free ride (WKT-26); the tolerance band
    // half width from the read contract, or the ERG-02 stand-in until it lands.
    parts.gauge.applyProps({
      powerW: live?.powerW ?? null,
      targetW: dto?.targetW ?? null,
      toleranceW: liveToleranceW(live) ?? gaugeToleranceW(dto?.targetW ?? null),
      effectiveFtpW: dto?.effectiveFtpW ?? null,
      greyed: live?.freeRide === true
    });

    // The notice badge in the gauge's free upper-right space (NTC-02).
    const notice = noticeSummary(live?.notices);
    parts.badge.hidden = notice === null;
    if (notice !== null) {
      parts.badge.applyProps({
        tone: notice.tone,
        count: notice.count > 1 ? notice.count : null
      });
    }

    // The zone progress bar directly under the gauge (LIVE-11).
    parts.bar.applyProps({
      segments: (live?.overview ?? []).map((block) => ({
        zone: block.zone,
        durationS: block.durationS
      })),
      progressPermille: live?.progressPermille ?? 0,
      freeRide: live?.freeRide === true
    });

    // The four-row / ten-number body (LIVE-01) with the LIVE-06 stale markers.
    const intervalAvg = live?.intervalAvg;
    this.renderMetric(
      parts.power,
      t("screens.workout.metric.power"),
      live?.powerW ?? null,
      intervalAvg?.powerW ?? null,
      t("screens.workout.unit.power"),
      live?.powerStale === true,
      live?.powerAgeMs ?? null
    );
    this.renderMetric(
      parts.heartRate,
      t("screens.workout.metric.heartRate"),
      live?.heartRateBpm ?? null,
      intervalAvg?.heartRateBpm ?? null,
      t("screens.workout.unit.heartRate"),
      live?.heartRateStale === true,
      live?.heartRateAgeMs ?? null
    );
    this.renderMetric(
      parts.cadence,
      t("screens.workout.metric.cadence"),
      live?.cadenceRpm ?? null,
      intervalAvg?.cadenceRpm ?? null,
      t("screens.workout.unit.cadence"),
      live?.cadenceStale === true,
      live?.cadenceAgeMs ?? null
    );

    this.renderTime(parts.intervalLeft, live, live?.blockRemainingMs ?? null);
    this.renderTime(parts.workoutLeft, live, live?.workoutRemainingMs ?? null);
  }

  private renderMetric(
    row: MetricRowParts,
    label: string,
    current: number | null,
    average: number | null,
    unit: string,
    stale: boolean,
    ageMs: number | null
  ): void {
    row.row.setAttribute("data-stale", stale ? "true" : "false");
    row.label.textContent = metricLabel(label, stale, ageMs);
    this.renderFigure(row.current, current, unit);
    this.renderFigure(row.average, average, unit);
  }

  private renderFigure(figure: FigureParts, reading: number | null, unit: string): void {
    const value = formatMetricValue(reading);
    figure.value.textContent = value;
    // A missing source reads N.A. and carries no unit (LIVE-01: `N.A.`, no
    // unit, never 0); the cell keeps its box so the row never collapses.
    const unitHidden = reading === null || reading === undefined || !Number.isFinite(reading);
    figure.unit.hidden = unitHidden;
    figure.unit.textContent = unitHidden ? "" : unit;
  }

  private renderTime(row: TimeRowParts, live: LiveReadoutDto | null, ms: number | null): void {
    const hasReading = live !== null && typeof ms === "number" && Number.isFinite(ms);
    row.cell.value.textContent = hasReading ? formatDuration(ms ?? 0) : t("common.notAvailable");
    row.cell.unit.hidden = !hasReading;
    row.cell.unit.textContent = hasReading ? t("screens.workout.unit.time") : "";
  }

  private ensureParts(): WorkoutParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-ride-header") as RideHeader;
    header.classList.add("sb-screen-workout__header");

    const gaugeRegion = document.createElement("div");
    gaugeRegion.className = "sb-screen-workout__gauge-region";

    const gauge = document.createElement("sb-gauge") as Gauge;

    const badge = document.createElement("sb-notice-badge") as NoticeBadge;
    badge.classList.add("sb-screen-workout__badge");
    badge.applyProps({ action: WORKOUT_ACTIONS.notice });
    badge.hidden = true;

    gaugeRegion.append(gauge, badge);

    const bar = document.createElement("sb-zone-progress-bar") as ZoneProgressBar;
    bar.classList.add("sb-screen-workout__bar");

    const stats = document.createElement("section");
    stats.className = "sb-screen-workout__stats";

    const captions = document.createElement("div");
    captions.className = "sb-screen-workout__captions";

    const captionNow = document.createElement("span");
    captionNow.className = "sb-screen-workout__caption sb-screen-workout__caption-now";
    captionNow.textContent = t("screens.workout.captions.now");

    const captionAvg = document.createElement("span");
    captionAvg.className = "sb-screen-workout__caption sb-screen-workout__caption-avg";
    captionAvg.textContent = t("screens.workout.captions.avg");

    captions.append(captionNow, captionAvg);

    const power = makeMetricRow("power", t("screens.workout.metric.power"));
    const heartRate = makeMetricRow("heartRate", t("screens.workout.metric.heartRate"));
    const cadence = makeMetricRow("cadence", t("screens.workout.metric.cadence"));
    const intervalLeft = makeTimeRow("intervalLeft", t("screens.workout.metric.intervalLeft"));
    const workoutLeft = makeTimeRow("workoutLeft", t("screens.workout.metric.workoutLeft"));

    stats.append(
      captions,
      power.row,
      heartRate.row,
      cadence.row,
      intervalLeft.row,
      workoutLeft.row
    );

    this.replaceChildren(header, gaugeRegion, bar, stats);

    this.#parts = {
      header,
      gaugeRegion,
      gauge,
      badge,
      bar,
      stats,
      power,
      heartRate,
      cadence,
      intervalLeft,
      workoutLeft
    };
    return this.#parts;
  }
}

if (!customElements.get("sb-screen-workout")) {
  customElements.define("sb-screen-workout", ScreenWorkout);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenWorkout | null = null;

/** Render the workout screen into the shell's screen host (no read of its own). */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  screen.className = "sb-screen sb-screen-workout";
  screen.setAttribute("data-route", ctx.route);
  active = screen;
  root.replaceChildren(screen);
}

/** Accept the polled SessionStateDto (the shell owns the 100 ms poll). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as SessionStateDto;
}

/** Remove everything mount created; a late poll answer finds no active screen. */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
