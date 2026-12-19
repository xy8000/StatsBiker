// <sb-screen-ride-detail> — L11 Ride details (plan §3 order 23, UI-27;
// DATA-04, DATA-05 entry, DATA-09 laptop delete, ANA-10, ANA-12; Q29 = a,
// Q30 = a, Q31 = a, Q35 = b).
//
// What the screen renders from the one ride detail read (`ride_detail`, the
// RC-05 `SummaryDto` with the ride's own snapshot fields and the five
// `hrZoneTimes` rows):
//   - the whole-ride `<sb-ride-graph variant="detail">` at 1152 x 520 (UI-27):
//     exactly two axes on one time axis, power solid from 0 W, heart rate on
//     the right axis at its observed range, the hover cursor enabled, no
//     third axis, no cadence trace, no legend, no plan fill (the read carries
//     `graph.points` only);
//   - the one facts line (laptop-screens.md L11): `1:04:12 · 171 W avg ·
//     268 W max · 512 kJ · SS 30:00 · 87 rpm · 142 bpm` — the DTO's stats
//     through the shared formatters, `N.A.` for a null stat. The RC-05 DTO
//     carries no separate "recorded" duration, so the line prints the ride's
//     `durationMs` once (recorded conflict in the PR body);
//   - the sources line, only on a merged ride opened from History (Q36 = b):
//     `Sources · <primary> + <duplicate>… · both raw logs kept, nothing
//     resampled` (the History row's `mergedFrom` ids travel through
//     ScreenContext — the RC-05 DTO carries no merge fields);
//   - the devices + sync line: one `role · name` per device, then one segment
//     per sync destination with its state word (`not configured` for the
//     v0.2 destination state);
//   - the snapshot line from the RC-05 fields (DATA-13): `Snapshot in this
//     ride · FTP 225 W · scale 100 % (n = 0, d = 0) · effective 225 W ·
//     HR max 185 (measured) · zones FTP Z1–Z7 · plan <checksum> · 2,997
//     samples` — every RC-05 field is rendered; `HR max not set` when null;
//   - the ANA-10 rule line under the snapshot (fixes-2026-12-16-l11-snapshot-rule.md);
//   - the five-band HR-zone time block (Q35 = b): one row per `hrZoneTimes`
//     entry — neutral chip, band label `<low>–<high> %`, the `<low>–<high>
//     bpm` range and the stored time as `mm:ss` — in neutral tokens only
//     (never a power-zone colour token); `HR max not set` when the list is
//     empty. It is the ONLY zone display on L11: no power-zone table and no
//     interval table exist on this screen (05 Summary keeps the power-zone
//     model and renders no HR-zone time);
//   - `Export` — the contract `ButtonSecondary` 200 x 40 at the bottom right
//     emitting `sb-action { name: "export", rideId }` (the export flow is
//     UI-29) — and `Delete…` (Q29 = a) opening the contract destructive
//     `DialogDanger` whose body is the requirement wording `export in the
//     ride detail first`; confirming calls `delete_ride { rideId, confirmed:
//     true }` and routes back to History with the tombstone's answer.
//
// Wide (>= 1200 px) is the L11 block inside the LaptopShell: one 1152 column
// (the R2 cap), the chart 40 px under the header, the lines below it and the
// actions at the bottom right. The shell header carries `Ride details`, the
// back chevron to History and the ride meta as its subtitle. Compact/medium
// keeps the contract `ScreenHeaderPhone` (back + `Ride details` + the ride
// meta as its subtitle) and stacks the same blocks in one column.
//
// State lives in the module: `mount(root, ctx)` creates the element, reads
// the ride (the shell passes the opened ride id; a direct route mount falls
// back to the newest ride of `ride_history`) and keeps the one read per
// mount; `unmount()` drops the element and ignores a late answer.

import "./RideDetail.css";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { DialogDanger } from "../components/DialogDanger";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { hrBandBpmRange, hrBandPercentRange } from "../components/HrZoneRow";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { t, type StringKey } from "../copy/strings";
import {
  deleteRide,
  rideDetail,
  rideHistory,
  toErrorDto,
  type ErrorDto,
  type HrZoneTimeDto,
  type SummaryDto
} from "../ipc";
import { SbElement } from "../lib/element";
import {
  formatCadence,
  formatDuration,
  formatHeartRate,
  formatKj,
  formatWatts
} from "../lib/format";
import { RideGraph } from "../ride/RideGraph";
import { EXPORT_FLOW_ACTIONS, ExportFlow } from "./ExportFlow";
import { formatHistoryWideDate } from "./History";
import {
  deviceChipLabel,
  summaryGraphPresence,
  summaryGraphSamples,
  summaryGraphTotalMs
} from "./Summary";
import type { ScreenContext } from "./screen";

/** The sb-action names the ride detail screen handles (and the shell may observe). */
export const RIDE_DETAIL_ACTIONS = {
  export: "export",
  delete: "delete",
  deleteConfirm: "deleteConfirm",
  deleteCancel: "deleteCancel",
  deleted: "deleted",
  retry: "retry"
} as const;

const SYNC_STATE_KEYS: Readonly<Record<string, StringKey>> = {
  notConfigured: "screens.rideDetail.devices.syncState.notConfigured",
  queued: "screens.rideDetail.devices.syncState.queued",
  uploading: "screens.rideDetail.devices.syncState.uploading",
  synced: "screens.rideDetail.devices.syncState.synced",
  conflict: "screens.rideDetail.devices.syncState.conflict",
  failed: "screens.rideDetail.devices.syncState.failed"
};

const HR_SOURCE_KEYS: Readonly<Record<string, StringKey>> = {
  measured: "screens.rideDetail.snapshot.source.measured",
  estimated: "screens.rideDetail.snapshot.source.estimated"
};

function finiteOrNull(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** The catalogue word of a destination sync state; an unknown word prints as-is. */
export function rideDetailSyncWord(state: string): string {
  const key = SYNC_STATE_KEYS[state];
  return key === undefined ? state : t(key);
}

/** The catalogue word of a stored max HR source; an unknown word prints as-is. */
export function maxHrSourceWord(source: string | null | undefined): string {
  if (source === null || source === undefined || source === "") return "";
  const key = HR_SOURCE_KEYS[source];
  return key === undefined ? source : t(key);
}

/**
 * The ride meta line (the compact header's subtitle and the wide header's
 * subtitle): `02 Dec 2026 · Sweet Spot 3 × 10` — the L12 date format and the
 * workout name, `—` for a plan-less or free ride (Q31 = a).
 */
export function formatRideDetailMeta(dto: SummaryDto): string {
  const date = formatHistoryWideDate(dto.startedAtEpochMs);
  const workout =
    typeof dto.workoutName === "string" && dto.workoutName.trim() !== ""
      ? dto.workoutName
      : t("screens.rideDetail.noWorkout");
  return date === "" ? workout : `${date}${t("screens.rideDetail.dot")}${workout}`;
}

/**
 * The facts line: duration, average and maximum power, work, the Sweet Spot
 * time, cadence and heart rate (`N.A.` through the shared formatters for a
 * null stat, never 0). The Sweet Spot slot reads `SS N.A.` when the ride has
 * no band to zone (a free ride or no power source).
 */
export function formatRideDetailFacts(dto: SummaryDto): string {
  const join = t("screens.rideDetail.facts.join");
  const sweetSpot =
    dto.sweetSpot === null || dto.sweetSpot === undefined
      ? t("common.notAvailable")
      : formatDuration(dto.sweetSpot.seconds * 1000);
  return [
    formatDuration(dto.durationMs),
    `${formatWatts(dto.avgPowerW)} ${t("screens.rideDetail.facts.avgSuffix")}`,
    `${formatWatts(dto.maxPowerW)} ${t("screens.rideDetail.facts.maxSuffix")}`,
    formatKj(dto.workKj),
    `${t("screens.rideDetail.facts.sweetSpot")} ${sweetSpot}`,
    formatCadence(dto.avgCadenceRpm),
    formatHeartRate(dto.avgHeartRateBpm)
  ].join(join);
}

/**
 * The devices + sync line: one `role · name` per device, then one segment per
 * sync destination with its state word (`Intervals.icu not configured`). A
 * ride with no devices and no destinations reads `No devices recorded`.
 */
export function formatRideDetailDevices(dto: SummaryDto): string {
  const devices = Array.isArray(dto.devices) ? dto.devices : [];
  const sync = Array.isArray(dto.sync) ? dto.sync : [];
  const segments: string[] = [];
  for (const device of devices) {
    const label = deviceChipLabel(device);
    if (label !== "") segments.push(label);
  }
  for (const entry of sync) {
    const destination = String(entry.destination ?? "").trim();
    const word = rideDetailSyncWord(String(entry.state ?? ""));
    segments.push(destination === "" ? word : `${destination} ${word}`);
  }
  return segments.length === 0
    ? t("screens.rideDetail.devices.noDevices")
    : segments.join(t("screens.rideDetail.dot"));
}

/**
 * The snapshot line from the ride's own RC-05 fields (DATA-13, ANA-10):
 * `Snapshot in this ride · FTP 225 W · scale 100 % (n = 0, d = 0) ·
 * effective 225 W · HR max 185 (measured) · zones FTP Z1–Z7 · plan
 * fnv1a64:… · 2,997 samples`. `HR max not set` when the ride carried none;
 * every RC-05 field is rendered, never today's settings.
 */
export function formatRideDetailSnapshot(dto: SummaryDto): string {
  const dot = t("screens.rideDetail.dot");
  const baseFtpW = finiteOrNull(dto.baseFtpW);
  const effectiveFtpW = finiteOrNull(dto.effectiveFtpW);
  const startScaleN = finiteOrNull(dto.startScaleN) ?? 0;
  const stepCount = finiteOrNull(dto.stepCount) ?? 0;
  const maxHrBpm = finiteOrNull(dto.maxHrBpm);
  const scalePercent = 100 + startScaleN;
  const hrPart =
    maxHrBpm === null
      ? t("screens.rideDetail.snapshot.hrMaxNotSet")
      : (() => {
          const source = maxHrSourceWord(dto.maxHrSource);
          const value = `${t("screens.rideDetail.snapshot.hrMax")} ${maxHrBpm}`;
          return source === ""
            ? value
            : `${value} ${t("screens.rideDetail.snapshot.valueOpen")}${source}${t("screens.rideDetail.snapshot.close")}`;
        })();

  const ftp = baseFtpW === null ? t("common.notAvailable") : `${baseFtpW} W`;
  const effective =
    effectiveFtpW === null ? t("common.notAvailable") : `${effectiveFtpW} W`;
  const parts: string[] = [
    t("screens.rideDetail.snapshot.prefix"),
    `${t("screens.rideDetail.snapshot.ftp")} ${ftp}`,
    `${t("screens.rideDetail.snapshot.scale")} ${scalePercent} % ${t("screens.rideDetail.snapshot.nOpen")}${startScaleN}${t("screens.rideDetail.snapshot.dSep")}${stepCount}${t("screens.rideDetail.snapshot.close")}`,
    `${t("screens.rideDetail.snapshot.effective")} ${effective}`,
    hrPart,
    `${t("screens.rideDetail.snapshot.zones")} ${dto.zoneModel}`
  ];
  const checksum = typeof dto.planChecksum === "string" ? dto.planChecksum.trim() : "";
  if (checksum !== "") {
    parts.push(`${t("screens.rideDetail.snapshot.plan")} ${checksum}`);
  }
  const samples = finiteOrNull(dto.sampleCount) ?? 0;
  parts.push(`${samples} ${t("screens.rideDetail.snapshot.samples")}`);
  return parts.join(dot);
}

/** The merged ride's sources line, or "" for an unmerged ride (Q36 = b). */
export function formatRideDetailSources(rideId: string, mergedFrom: readonly string[]): string {
  const merged = mergedFrom.filter((value) => typeof value === "string" && value !== "");
  if (merged.length === 0) return "";
  const dot = t("screens.rideDetail.dot");
  return [
    t("screens.rideDetail.sources.prefix"),
    [rideId, ...merged].join(" + "),
    t("screens.rideDetail.sources.kept")
  ].join(dot);
}

/** Both HR-band formatters live in the HrZoneRow contract module (UI-30,
 * Q35 = b): Settings' five band rows and L11's HR-zone time block print the
 * same band definition, so the labels come from one place. */
export function hrZoneBandLabel(zone: HrZoneTimeDto): string {
  return hrBandPercentRange(zone.lowPercent, zone.highPercent);
}

/** One HR band's bpm range: `93–111 bpm`. */
export function hrZoneBpmRange(zone: HrZoneTimeDto): string {
  return hrBandBpmRange(zone.lowBpm, zone.highBpm);
}

/** One HR band's stored time as the block prints it: `mm:ss`. */
export function hrZoneTime(zone: HrZoneTimeDto): string {
  return formatDuration(zone.durationMs);
}

interface RideDetailParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  graph: RideGraph;
  facts: HTMLParagraphElement;
  sources: HTMLParagraphElement;
  devices: HTMLParagraphElement;
  snapshot: HTMLParagraphElement;
  rule: HTMLParagraphElement;
  hrZones: HTMLElement;
  hrLabel: SectionLabel;
  hrList: HTMLUListElement;
  hrEmpty: HTMLParagraphElement;
  actions: HTMLDivElement;
  deleteButton: HTMLButtonElement;
  exportButton: ButtonSecondary;
  errorView: EmptyState;
  deleteShell: DialogShell;
  deleteDialog: DialogDanger;
  deleteError: HTMLParagraphElement;
}

export class ScreenRideDetail extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #dto: SummaryDto | null = null;
  #error: ErrorDto | null = null;
  #noRides = false;
  #wide = false;
  #parts: RideDetailParts | null = null;
  #deleteOpen = false;
  #deleteBusy = false;
  #deleteError: string | null = null;
  #mergedFrom: readonly string[] = [];
  #requestedRideId = "";
  #exportFlow: ExportFlow | null = null;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  get wide(): boolean {
    return this.#wide;
  }

  set wide(value: boolean) {
    const next = Boolean(value);
    if (next === this.#wide) return;
    this.#wide = next;
    this.reflectBoolean("wide", next);
    this.requestRender();
  }

  /** The ride id the shell opened ("" when the screen falls back to the newest). */
  get requestedRideId(): string {
    return this.#requestedRideId;
  }

  set requestedRideId(value: string) {
    this.#requestedRideId = value ?? "";
  }

  /** The duplicate ride ids a merged row named (Q36 = b). */
  get mergedFrom(): readonly string[] {
    return this.#mergedFrom;
  }

  set mergedFrom(value: readonly string[] | null) {
    this.#mergedFrom = Array.isArray(value) ? value : [];
  }

  /** The SummaryDto the screen renders, or null while the read is in flight. */
  get dto(): SummaryDto | null {
    return this.#dto;
  }

  set dto(value: SummaryDto | null) {
    this.#dto = value;
    if (value !== null) {
      this.#error = null;
      this.#noRides = false;
    }
    this.requestRender();
  }

  /** The failed ride detail read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    if (value !== null) this.#noRides = false;
    this.requestRender();
  }

  /** True when the history read came back empty (a direct route mount). */
  get noRides(): boolean {
    return this.#noRides;
  }

  set noRides(value: boolean) {
    this.#noRides = Boolean(value);
    if (this.#noRides) this.#error = null;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-screen-ride-detail");
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    if (this.#requestedRideId !== "") this.setAttribute("data-ride-id", this.#requestedRideId);
    const parts = this.ensureParts();
    this.applyLayout(parts);

    if (this.#noRides || this.#error !== null) {
      parts.body.hidden = true;
      parts.errorView.hidden = false;
      if (this.#noRides) {
        parts.errorView.applyProps({
          title: t("screens.rideDetail.empty.noRides.title"),
          body: t("screens.rideDetail.empty.noRides.body"),
          actionLabel: "",
          actionName: ""
        });
        this.setHeader?.(t("screens.rideDetail.title"), "");
      } else if (this.#error !== null) {
        parts.errorView.applyProps({
          title: t("app.error.title"),
          body: `${t("app.error.body")} (${this.#error.message})`,
          actionLabel: t("app.error.retry"),
          actionName: RIDE_DETAIL_ACTIONS.retry
        });
        this.setHeader?.(t("screens.rideDetail.title"), "");
      }
      this.renderDeleteDialog(parts);
      return;
    }

    parts.errorView.hidden = true;
    const dto = this.#dto;
    if (dto === null) {
      parts.body.hidden = true;
      this.renderDeleteDialog(parts);
      return;
    }
    parts.body.hidden = false;
    this.renderDto(parts, dto);
    this.renderDeleteDialog(parts);
  }

  private renderDto(parts: RideDetailParts, dto: SummaryDto): void {
    const meta = formatRideDetailMeta(dto);
    parts.header.applyProps({
      title: t("screens.rideDetail.title"),
      subtitle: meta,
      back: true
    });
    this.setHeader?.(t("screens.rideDetail.title"), meta);
    if (dto.rideId !== "") this.setAttribute("data-ride-id", dto.rideId);

    parts.facts.textContent = formatRideDetailFacts(dto);

    const sourcesText = formatRideDetailSources(dto.rideId, this.#mergedFrom);
    parts.sources.textContent = sourcesText;
    parts.sources.hidden = sourcesText === "";

    parts.devices.textContent = formatRideDetailDevices(dto);
    parts.snapshot.textContent = formatRideDetailSnapshot(dto);
    parts.rule.textContent = t("screens.rideDetail.rule");

    // The five-band HR-zone time block (Q35 = b): five neutral rows from the
    // DTO, or `HR max not set` when the ride carried no max HR.
    const zones = Array.isArray(dto.hrZoneTimes) ? dto.hrZoneTimes : [];
    if (zones.length === 0) {
      parts.hrList.replaceChildren();
      parts.hrList.hidden = true;
      parts.hrEmpty.textContent = t("screens.rideDetail.hrZones.empty");
      parts.hrEmpty.hidden = false;
    } else {
      parts.hrList.replaceChildren(...zones.map((zone) => this.createHrZoneRow(zone)));
      parts.hrList.hidden = false;
      parts.hrEmpty.hidden = true;
      parts.hrEmpty.textContent = "";
    }

    // The whole-ride graph (UI-27): attached only when the read carries a
    // trace; the detail variant draws two axes with the hover cursor enabled.
    const graph = dto.graph ?? null;
    const presence = summaryGraphPresence(graph);
    const graphAvailable = graph !== null && (presence.power || presence.heartRate);
    if (graphAvailable && graph !== null) {
      const totalMs = summaryGraphTotalMs(graph, dto.durationMs);
      parts.graph.applyProps({
        variant: "detail",
        samples: summaryGraphSamples(graph),
        totalMs
      });
      parts.graph.removeAttribute("hidden");
    } else {
      parts.graph.setAttribute("hidden", "");
    }

    const blocks: HTMLElement[] = [
      parts.graph,
      parts.facts,
      parts.sources,
      parts.devices,
      parts.snapshot,
      parts.rule,
      parts.hrZones,
      parts.actions
    ];
    parts.body.replaceChildren(...blocks);
    // The action buttons are live controls on the loaded ride.
    parts.exportButton.applyProps({
      label: t("screens.rideDetail.export"),
      action: RIDE_DETAIL_ACTIONS.export
    });
    parts.deleteButton.textContent = t("screens.rideDetail.deleteAction");
  }

  private createHrZoneRow(zone: HrZoneTimeDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-ride-detail__hr-zone";
    item.setAttribute("data-zone-index", String(zone.index));

    const chip = document.createElement("span");
    chip.className = "sb-screen-ride-detail__hr-chip";
    chip.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-screen-ride-detail__hr-name";
    name.textContent = hrZoneBandLabel(zone);

    const range = document.createElement("span");
    range.className = "sb-screen-ride-detail__hr-range";
    range.textContent = hrZoneBpmRange(zone);

    const time = document.createElement("span");
    time.className = "sb-screen-ride-detail__hr-time";
    time.textContent = hrZoneTime(zone);

    item.append(chip, name, range, time);
    return item;
  }

  private renderDeleteDialog(parts: RideDetailParts): void {
    if (!this.#deleteOpen || this.#dto === null) {
      parts.deleteShell.remove();
      return;
    }
    parts.deleteError.hidden = this.#deleteError === null;
    parts.deleteError.textContent = this.#deleteError ?? "";
    if (parts.deleteShell.parentElement !== this) this.append(parts.deleteShell);
  }

  /** Put the compact header or the wide L11 block under the host. */
  private applyLayout(parts: RideDetailParts): void {
    for (const node of [parts.header, parts.body, parts.errorView, parts.deleteShell]) {
      if (node.parentElement === this) this.removeChild(node);
    }
    if (this.#wide) this.append(parts.body, parts.errorView);
    else this.append(parts.header, parts.body, parts.errorView);
  }

  private ensureParts(): RideDetailParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-ride-detail__header");
    header.applyProps({ title: t("screens.rideDetail.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-ride-detail__body";

    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.classList.add("sb-screen-ride-detail__graph");
    graph.applyProps({ variant: "detail" });

    const facts = document.createElement("p");
    facts.className = "sb-screen-ride-detail__facts";

    const sources = document.createElement("p");
    sources.className = "sb-screen-ride-detail__sources";
    sources.hidden = true;

    const devices = document.createElement("p");
    devices.className = "sb-screen-ride-detail__devices";

    const snapshot = document.createElement("p");
    snapshot.className = "sb-screen-ride-detail__snapshot";

    const rule = document.createElement("p");
    rule.className = "sb-screen-ride-detail__rule";

    const hrZones = document.createElement("section");
    hrZones.className = "sb-screen-ride-detail__hr-zones";

    const hrLabel = document.createElement("sb-section-label") as SectionLabel;
    hrLabel.applyProps({ label: t("screens.rideDetail.hrZones.label") });

    const hrList = document.createElement("ul");
    hrList.className = "sb-screen-ride-detail__hr-list";

    const hrEmpty = document.createElement("p");
    hrEmpty.className = "sb-screen-ride-detail__hr-empty";
    hrEmpty.hidden = true;

    hrZones.append(hrLabel, hrList, hrEmpty);

    const actions = document.createElement("div");
    actions.className = "sb-screen-ride-detail__actions";

    const deleteButton = document.createElement("button");
    deleteButton.type = "button";
    deleteButton.className = "sb-screen-ride-detail__delete";
    deleteButton.textContent = t("screens.rideDetail.deleteAction");
    deleteButton.addEventListener("click", this.onDeleteRequested);

    const exportButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    exportButton.classList.add("sb-screen-ride-detail__export");
    exportButton.applyProps({
      label: t("screens.rideDetail.export"),
      action: RIDE_DETAIL_ACTIONS.export
    });

    actions.append(deleteButton, exportButton);

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-ride-detail__error");
    errorView.hidden = true;

    // The explicit destructive confirmation (Q29 = a): the requirement's
    // DialogDanger inside the contract DialogShell (the shell is the scrim).
    const deleteShell = document.createElement("sb-dialog-shell") as DialogShell;
    deleteShell.classList.add("sb-screen-ride-detail__delete-shell");
    deleteShell.dismissName = RIDE_DETAIL_ACTIONS.deleteCancel;

    const deleteDialog = document.createElement("sb-dialog-danger") as DialogDanger;
    deleteDialog.applyProps({
      title: t("screens.rideDetail.delete.title"),
      body: t("screens.rideDetail.delete.body"),
      primaryLabel: t("screens.rideDetail.delete.primary"),
      primaryName: RIDE_DETAIL_ACTIONS.deleteConfirm,
      secondaryLabel: t("screens.rideDetail.delete.secondary"),
      secondaryName: RIDE_DETAIL_ACTIONS.deleteCancel
    });

    const deleteError = document.createElement("p");
    deleteError.className = "sb-screen-ride-detail__delete-error";
    deleteError.setAttribute("role", "alert");
    deleteError.hidden = true;

    deleteShell.cardSlot.append(deleteDialog, deleteError);

    body.replaceChildren(graph, facts, sources, devices, snapshot, rule, hrZones, actions);

    this.#parts = {
      header,
      body,
      graph,
      facts,
      sources,
      devices,
      snapshot,
      rule,
      hrZones,
      hrLabel,
      hrList,
      hrEmpty,
      actions,
      deleteButton,
      exportButton,
      errorView,
      deleteShell,
      deleteDialog,
      deleteError
    };
    return this.#parts;
  }

  private readonly onDeleteRequested = (): void => {
    this.requestDelete();
  };

  private requestDelete(): void {
    const rideId = this.#dto?.rideId ?? "";
    if (rideId === "") return;
    // The action travels to the shell in every case; the confirmation dialog
    // opens over the detail and nothing is deleted until it is confirmed.
    this.emit("sb-action", { name: RIDE_DETAIL_ACTIONS.delete, rideId });
    this.#deleteError = null;
    this.#deleteOpen = true;
    this.requestRender();
  }

  private cancelDelete(): void {
    if (this.#deleteBusy || !this.#deleteOpen) return;
    this.#deleteOpen = false;
    this.#deleteError = null;
    this.requestRender();
  }

  private confirmDelete(): void {
    const rideId = this.#dto?.rideId ?? "";
    if (rideId === "" || this.#deleteBusy || !this.#deleteOpen) return;
    this.#deleteBusy = true;
    deleteRide(rideId, true).then(
      () => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#deleteOpen = false;
        this.#deleteError = null;
        this.emit("sb-action", { name: RIDE_DETAIL_ACTIONS.deleted, route: "history" });
      },
      (error: unknown) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#deleteError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  private openExportFlow(rideId: string): void {
    if (this.#exportFlow !== null) return;
    const flow = document.createElement("sb-export-flow") as ExportFlow;
    flow.classList.add("sb-screen-ride-detail__export-flow");
    flow.applyProps({ rideId, layout: "dialog" });
    this.#exportFlow = flow;
    this.append(flow);
  }

  private readonly onAction = (event: Event): void => {
    // Our own re-emits bubble back to the host; ignore them so the screen
    // never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    switch (name) {
      case RIDE_DETAIL_ACTIONS.export: {
        const rideId = this.#dto?.rideId ?? "";
        if (rideId === "") break;
        this.emit("sb-action", { name: RIDE_DETAIL_ACTIONS.export, rideId });
        // The export flow (UI-29, DSN-11): the shared dialog over the detail.
        this.openExportFlow(rideId);
        break;
      }
      case EXPORT_FLOW_ACTIONS.close:
        this.#exportFlow = null;
        break;
      case RIDE_DETAIL_ACTIONS.deleteConfirm:
        this.confirmDelete();
        break;
      case RIDE_DETAIL_ACTIONS.deleteCancel:
        this.cancelDelete();
        break;
      case RIDE_DETAIL_ACTIONS.retry:
        this.retry?.();
        break;
      default:
        // Unknown actions and `back` travel to the shell untouched.
        break;
    }
  };
}

if (!customElements.get("sb-screen-ride-detail")) {
  customElements.define("sb-screen-ride-detail", ScreenRideDetail);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenRideDetail | null = null;
let loadToken = 0;

function load(screen: ScreenRideDetail): void {
  const token = ++loadToken;
  const requested = screen.requestedRideId;
  const merged = screen.mergedFrom;
  const run = async (): Promise<void> => {
    let rideId = requested;
    let duplicates = merged;
    if (rideId === "") {
      // A direct route mount has no ride id yet: open the newest ride. With
      // no finished ride at all the screen renders the empty state.
      const history = await rideHistory({ range: "all", workoutId: null, sort: "newest" });
      if (token !== loadToken || active !== screen) return;
      const first = Array.isArray(history.rides) ? history.rides[0] : undefined;
      if (first === undefined) {
        screen.noRides = true;
        return;
      }
      rideId = first.rideId;
      duplicates = Array.isArray(first.mergedFrom) ? first.mergedFrom : [];
    }
    const dto = await rideDetail(rideId);
    if (token !== loadToken || active !== screen) return;
    screen.mergedFrom = duplicates;
    screen.requestedRideId = rideId;
    screen.dto = dto;
  };
  run().catch((error: unknown) => {
    if (token === loadToken && active === screen) screen.error = toErrorDto(error);
  });
}

/** Render the compact or the wide L11 Ride details block and read the ride. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const wide = ctx.wide === true;
  const screen = document.createElement("sb-screen-ride-detail") as ScreenRideDetail;
  screen.className = "sb-screen sb-screen-ride-detail";
  screen.setAttribute("data-route", ctx.route);
  screen.requestedRideId = ctx.rideId ?? "";
  screen.mergedFrom = ctx.mergedFrom ?? [];
  screen.setHeader = wide ? (ctx.setHeader ?? null) : null;
  screen.retry = () => load(screen);
  screen.wide = wide;
  active = screen;
  root.replaceChildren(screen);
  load(screen);
}

/** Accept a SummaryDto the shell or a test delivers (the read is the screen's own). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as SummaryDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  loadToken += 1;
  active.retry = null;
  active.setHeader = null;
  active.remove();
  active = null;
}
