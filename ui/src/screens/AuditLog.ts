// <sb-screen-audit-log> — the sync audit log view (UI-39, v0.4 implementation
// plan order 22; SYNC-07, SYNC-01, SYNC-05; DSN-07 `Audit log — laptop`).
//
// Built from the written record (Penpot is out of the infrastructure since
// 2026-12-20): `docs/penpot/dsn-07-sync.md` (the audit-log row), the
// 2026-12-15 responsive.md measure of the frame (1152 x 426 table at 264,115;
// columns TIME 120 / DESTINATION 170 / CATEGORY 210 / EVENT 470 / RESULT 120
// over 8/38 px gaps; the right-aligned count and the `Export log` button at
// the bottom right) and the card's scope:
//
//   - the wide view inside the LaptopShell (its back chevron returns to the
//     Sync surface): the `AUDIT LOG` overline with the count (`<N> entries`
//     from `SyncAuditDto.totalCount`) right-aligned, the five-column table
//     (header band + 48 px rows, 1 px rules) and `Export log` (contract
//     ButtonSecondary) at the bottom right;
//   - the compact view: the contract ScreenHeaderPhone `Audit log` with the
//     back control and a stacked row per entry (the same five fields);
//   - every row carries time (`HH:MM`), destination (`Intervals.icu`),
//     category, event (with `HTTP <status>` and the error text when the DTO
//     has them), result (the outcome word) and the actor word — `manual` is
//     drawn distinctly (SYNC-07);
//   - 40 entries at a time with the load-more control (`N more entries`);
//   - `Export log`: `sync_audit_preview { rideId }` supplies the core's
//     suggested name, `pick_export_destination { suggestedFileName }` is the
//     native save dialog (a cancelled dialog writes nothing and is not an
//     error) and `export_sync_audit { rideId, destinationPath }` writes the
//     plain text; the written state names file, size, rows and path, a
//     failure prints the core's line with `Retry`;
//   - `sync_audit { rideId }` is the whole log (`null`, from the Sync
//     screen's `Audit log ›` link) or one ride's rows (the per-ride link on
//     the ride detail / summary).
//
// No credential value can appear in a row: the DTO carries none and the
// fixture/tests assert it (D-V4-12).
//
// Every colour, type step, radius and spacing resolves from the token layer;
// no colour literal, no custom property defined locally, no `@media`.

import "./AuditLog.css";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { EmptyState } from "../components/EmptyState";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { t, type StringKey } from "../copy/strings";
import {
  exportSyncAudit,
  pickExportDestination,
  syncAudit,
  syncAuditPreview,
  toErrorDto,
  type SyncAuditDto,
  type SyncAuditEntryDto,
  type SyncAuditExportDto,
  type SyncAuditPreviewDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatClockTime } from "../lib/format";
import { destinationLabel } from "../lib/syncWords";
import type { ScreenContext } from "./screen";

/** The sb-action names the audit log screen answers. */
export const AUDIT_LOG_ACTIONS = {
  /** The error state's `Retry` — re-reads the log and the preview. */
  retry: "retryAuditLog",
  /** `Export log` — the save dialog, then the plain-text write. */
  export: "exportAuditLog"
} as const;

/** How many entries one page shows (`40 entries, scroll to load`, UI-39). */
export const AUDIT_PAGE_SIZE = 40;

/** The five columns of `DSN-07 · Audit log — laptop` over the 1152 table. */
export const AUDIT_COLUMNS: readonly {
  readonly key: AuditColumnKey;
  readonly labelKey: StringKey;
  /** Column width in px at the 1440 frame (col percentages are derived). */
  readonly plan: number;
}[] = [
  { key: "time", labelKey: "screens.auditLog.columns.time", plan: 128 },
  { key: "destination", labelKey: "screens.auditLog.columns.destination", plan: 178 },
  { key: "category", labelKey: "screens.auditLog.columns.category", plan: 218 },
  { key: "event", labelKey: "screens.auditLog.columns.event", plan: 508 },
  { key: "result", labelKey: "screens.auditLog.columns.result", plan: 120 }
];

export type AuditColumnKey = "time" | "destination" | "category" | "event" | "result";

/** The sum of the frame's column plan (the percentages are taken over it). */
const AUDIT_TABLE_PLAN_PX = AUDIT_COLUMNS.reduce((sum, column) => sum + column.plan, 0);

const CATEGORY_KEYS: Readonly<Record<string, StringKey>> = {
  metadata: "screens.auditLog.category.metadata",
  plannedWorkouts: "screens.auditLog.category.plannedWorkouts",
  templateLibrary: "screens.auditLog.category.templateLibrary",
  rideUpload: "screens.auditLog.category.rideUpload"
};

const EVENT_KEYS: Readonly<Record<string, StringKey>> = {
  queue: "screens.auditLog.event.queue",
  upload: "screens.auditLog.event.upload",
  auth: "screens.auditLog.event.auth",
  sameContentHash: "screens.auditLog.event.sameContentHash",
  repair: "screens.auditLog.event.repair",
  conflict: "screens.auditLog.event.conflict",
  resolve: "screens.auditLog.event.resolve"
};

const OUTCOME_KEYS: Readonly<Record<string, StringKey>> = {
  queued: "screens.auditLog.outcome.queued",
  uploaded: "screens.auditLog.outcome.uploaded",
  alreadySynced: "screens.auditLog.outcome.alreadySynced",
  authRejected: "screens.auditLog.outcome.authRejected",
  rateLimited: "screens.auditLog.outcome.rateLimited",
  failed: "screens.auditLog.outcome.failed",
  suppressed: "screens.auditLog.outcome.suppressed",
  remoteEdited: "screens.auditLog.outcome.remoteEdited",
  remoteMissing: "screens.auditLog.outcome.remoteMissing",
  keepLocal: "screens.auditLog.outcome.keepLocal",
  keepRemoteMetadata: "screens.auditLog.outcome.keepRemoteMetadata",
  detach: "screens.auditLog.outcome.detach"
};

const ACTOR_KEYS: Readonly<Record<string, StringKey>> = {
  automatic: "screens.auditLog.actor.automatic",
  manual: "screens.auditLog.actor.manual"
};

function lookup(map: Readonly<Record<string, StringKey>>, word: string): string {
  const key = map[word];
  return key === undefined ? word : t(key);
}

/** The row's time: `HH:MM` from `atEpochMs` ("" when unreadable). */
export function auditTimeText(entry: Pick<SyncAuditEntryDto, "atEpochMs">): string {
  return formatClockTime(entry.atEpochMs);
}

/** The destination word: `intervals` → `Intervals.icu`; unknown words as-is. */
export function auditDestinationText(entry: Pick<SyncAuditEntryDto, "destination">): string {
  return destinationLabel(entry.destination);
}

/** The category word as the screen prints it; unknown words as-is. */
export function auditCategoryLabel(word: string): string {
  return lookup(CATEGORY_KEYS, word);
}

/** The event word as the screen prints it; unknown words as-is. */
export function auditEventLabel(word: string): string {
  return lookup(EVENT_KEYS, word);
}

/** The outcome word as the screen prints it; unknown words as-is. */
export function auditOutcomeLabel(word: string): string {
  return lookup(OUTCOME_KEYS, word);
}

/** The actor word as the screen prints it; unknown words as-is. */
export function auditActorLabel(word: string): string {
  return lookup(ACTOR_KEYS, word);
}

/**
 * The EVENT cell: the event word, then `HTTP <status>` when the attempt
 * reached the server, then the redacted error text when the core recorded one
 * (`Upload · HTTP 429 · 429 Too Many Requests`). The DTO never carries a key.
 */
export function auditEventText(entry: Pick<SyncAuditEntryDto, "event" | "httpStatus" | "errorText">): string {
  const separator = t("screens.auditLog.separator");
  const parts: string[] = [auditEventLabel(entry.event)];
  if (entry.httpStatus !== null && entry.httpStatus !== undefined) {
    parts.push(`${t("screens.auditLog.http")} ${entry.httpStatus}`);
  }
  const error = typeof entry.errorText === "string" ? entry.errorText.trim() : "";
  if (error !== "") parts.push(error);
  return parts.join(separator);
}

/** The RESULT cell: the outcome word (`uploaded`, `rate limited`, …). */
export function auditResultText(entry: Pick<SyncAuditEntryDto, "outcome">): string {
  return auditOutcomeLabel(entry.outcome);
}

/** The count line `412 entries` / `1 entry` from `SyncAuditDto.totalCount`. */
export function auditCountText(totalCount: number): string {
  const count = Number.isFinite(totalCount) ? Math.max(0, Math.round(totalCount)) : 0;
  const unit = count === 1 ? t("screens.auditLog.count.entryOne") : t("screens.auditLog.count.entryOther");
  return `${count} ${unit}`;
}

/** The load-more label: `1 more entry` or `124 more entries`. */
export function auditMoreText(remaining: number): string {
  const count = Number.isFinite(remaining) ? Math.max(0, Math.round(remaining)) : 0;
  return count <= 1 ? t("screens.auditLog.moreOne") : `${count} ${t("screens.auditLog.moreOther")}`;
}

/** The size in whole KB (`>= 1`) of a written export (`4 KB`). */
export function auditSizeText(byteCount: number): string {
  const bytes = Number.isFinite(byteCount) ? Math.max(0, byteCount) : 0;
  const kb = Math.max(1, Math.round(bytes / 1024));
  return `${kb} ${t("screens.auditLog.sizeUnit")}`;
}

/** The written state: `Written <file> · <size> · <N> entries · <path>`. */
export function auditWrittenText(written: SyncAuditExportDto): string {
  const separator = t("screens.auditLog.separator");
  return [
    `${t("screens.auditLog.writtenPrefix")} ${written.fileName}`,
    auditSizeText(written.byteCount),
    auditCountText(written.entryCount),
    written.place
  ].join(separator);
}

interface AuditParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  content: HTMLDivElement;
  head: HTMLDivElement;
  overline: SectionLabel;
  count: HTMLSpanElement;
  wideTable: HTMLDivElement;
  list: HTMLUListElement;
  emptyView: HTMLParagraphElement;
  more: HTMLButtonElement;
  status: HTMLParagraphElement;
  written: HTMLParagraphElement;
  actionError: HTMLParagraphElement;
  exportRetry: HTMLButtonElement;
  exportButton: ButtonSecondary;
  loading: EmptyState;
  errorView: EmptyState;
}

export class ScreenAuditLog extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  #wide = false;
  #rideId = "";
  #parts: AuditParts | null = null;
  #dto: SyncAuditDto | null = null;
  #preview: SyncAuditPreviewDto | null = null;
  #errorMessage = "";
  #visible = AUDIT_PAGE_SIZE;
  #exporting = false;
  #written: SyncAuditExportDto | null = null;
  #actionError: string | null = null;
  #arrangement = "";
  #generation = 0;
  #loadToken = 0;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  disconnectedCallback(): void {
    this.#generation += 1;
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

  /** The ride the list is filtered to; "" means the whole log (`null`). */
  get rideId(): string {
    return this.#rideId;
  }

  set rideId(value: string) {
    const next = value ?? "";
    if (next === this.#rideId) return;
    this.#rideId = next;
    if (next === "") this.removeAttribute("data-ride-id");
    else this.reflectString("data-ride-id", next);
    this.requestRender();
  }

  /** The last `sync_audit` answer, or null before it arrived. */
  get dto(): SyncAuditDto | null {
    return this.#dto;
  }

  /** The last `sync_audit_preview` answer, or null before it arrived. */
  get preview(): SyncAuditPreviewDto | null {
    return this.#preview;
  }

  /** The failed read's message, or "". */
  get errorMessage(): string {
    return this.#errorMessage;
  }

  /** How many entries the current page shows (40 by default). */
  get visibleCount(): number {
    return this.#visible;
  }

  /** True while the save dialog or the write is in flight. */
  get exporting(): boolean {
    return this.#exporting;
  }

  /** The written state of the last export, or null. */
  get written(): SyncAuditExportDto | null {
    return this.#written;
  }

  /** The failed export's message line, or null. */
  get actionError(): string | null {
    return this.#actionError;
  }

  /** Start the view: reset state, then read the log and its export preview. */
  begin(): void {
    this.#generation += 1;
    this.#dto = null;
    this.#preview = null;
    this.#errorMessage = "";
    this.#visible = AUDIT_PAGE_SIZE;
    this.#exporting = false;
    this.#written = null;
    this.#actionError = null;
    this.requestRender();
    this.load();
  }

  protected render(): void {
    this.classList.add("sb-screen-audit-log");
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    this.setAttribute("data-mode", this.#rideId === "" ? "whole" : "ride");
    const parts = this.ensureParts();
    if (this.#wide) {
      // The LaptopShell owns the header and the rail; its back chevron returns
      // to the Sync surface. The frame itself carries the `AUDIT LOG`
      // overline and the count in the content column.
      this.setHeader?.(t("screens.sync.title"), "");
    } else {
      parts.header.applyProps({
        title: t("screens.auditLog.title"),
        back: true
      });
    }
    this.renderBody(parts);
    this.compose(parts);
  }

  // ---- reads / commands -----------------------------------------------------

  private rideIdOrNull(): string | null {
    return this.#rideId === "" ? null : this.#rideId;
  }

  private load(): void {
    const token = ++this.#loadToken;
    const rideId = this.rideIdOrNull();
    Promise.all([syncAudit(rideId), syncAuditPreview(rideId)]).then(
      ([dto, preview]) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = "";
        this.#dto = dto;
        this.#preview = preview;
        this.#visible = AUDIT_PAGE_SIZE;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = toErrorDto(error).message;
        this.#dto = null;
        this.#preview = null;
        this.requestRender();
      }
    );
  }

  /** `Export log`: the save dialog with the core's name, then the write. */
  private startExport(): void {
    const preview = this.#preview;
    if (this.#exporting || preview === null) return;
    const suggested = typeof preview.suggestedFileName === "string" ? preview.suggestedFileName : "";
    if (suggested === "") return;
    const generation = this.#generation;
    this.#exporting = true;
    this.#written = null;
    this.#actionError = null;
    this.requestRender();
    pickExportDestination(suggested).then(
      (path) => {
        if (generation !== this.#generation || !this.isConnected) return;
        const chosen = typeof path === "string" ? path.trim() : "";
        if (chosen === "") {
          // A cancelled save dialog writes nothing and is not an error.
          this.#exporting = false;
          this.requestRender();
          return;
        }
        exportSyncAudit(this.rideIdOrNull(), chosen).then(
          (answer) => {
            if (generation !== this.#generation || !this.isConnected) return;
            this.#exporting = false;
            this.#written = answer;
            this.requestRender();
          },
          (error: unknown) => {
            if (generation !== this.#generation || !this.isConnected) return;
            this.#exporting = false;
            this.#actionError = toErrorDto(error).message;
            this.requestRender();
          }
        );
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#exporting = false;
        this.#actionError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  // ---- rendering ------------------------------------------------------------

  private renderBody(parts: AuditParts): void {
    const dto = this.#dto;
    const ready = dto !== null && this.#errorMessage === "";
    const loading = dto === null && this.#errorMessage === "";
    const error = this.#errorMessage !== "";

    parts.content.hidden = !ready;
    parts.loading.hidden = !loading;
    parts.errorView.hidden = !error;

    if (loading) {
      parts.loading.applyProps({
        title: t("screens.auditLog.loading.title"),
        body: t("screens.auditLog.loading.body"),
        actionLabel: ""
      });
    }
    if (error) {
      parts.errorView.applyProps({
        title: t("screens.auditLog.error.title"),
        body: this.#errorMessage,
        actionLabel: t("screens.auditLog.error.retry"),
        actionName: AUDIT_LOG_ACTIONS.retry
      });
    }
    if (ready && dto !== null) {
      this.renderReady(parts, dto);
    } else {
      parts.wideTable.replaceChildren();
      parts.list.replaceChildren();
    }
  }

  private renderReady(parts: AuditParts, dto: SyncAuditDto): void {
    const entries = Array.isArray(dto.entries) ? dto.entries : [];
    parts.overline.applyProps({ label: t("screens.auditLog.overline") });
    parts.count.textContent = auditCountText(dto.totalCount);

    const page = entries.slice(0, this.#visible);
    parts.wideTable.hidden = !this.#wide;
    parts.list.hidden = this.#wide;

    if (page.length === 0) {
      parts.wideTable.replaceChildren();
      parts.list.replaceChildren();
      parts.emptyView.hidden = false;
      parts.emptyView.textContent =
        this.#rideId === ""
          ? `${t("screens.auditLog.empty.whole")}. ${t("screens.auditLog.empty.emptyBody")}`
          : t("screens.auditLog.empty.ride");
    } else {
      parts.emptyView.hidden = true;
      parts.emptyView.textContent = "";
      if (this.#wide) {
        parts.list.replaceChildren();
        parts.wideTable.replaceChildren(this.buildTable(page));
      } else {
        parts.wideTable.replaceChildren();
        parts.list.replaceChildren(...page.map((entry) => this.createCompactRow(entry)));
      }
    }

    const remaining = entries.length - page.length;
    parts.more.hidden = remaining <= 0;
    parts.more.textContent = remaining > 0 ? auditMoreText(remaining) : "";

    const suggested = typeof this.#preview?.suggestedFileName === "string"
      ? this.#preview.suggestedFileName
      : "";
    parts.exportButton.hidden = entries.length === 0 || suggested === "";
    parts.exportButton.applyProps({
      label: this.#exporting
        ? t("screens.auditLog.exporting")
        : t("screens.auditLog.export"),
      action: AUDIT_LOG_ACTIONS.export,
      disabled: this.#exporting
    });

    parts.written.hidden = this.#written === null;
    parts.written.textContent = this.#written === null ? "" : auditWrittenText(this.#written);
    parts.actionError.hidden = this.#actionError === null;
    parts.actionError.textContent = this.#actionError ?? "";
    parts.exportRetry.hidden = this.#actionError === null;
    parts.exportRetry.textContent = t("screens.auditLog.exportRetry");
  }

  /** The wide table of `DSN-07 · Audit log — laptop`. */
  private buildTable(entries: readonly SyncAuditEntryDto[]): HTMLTableElement {
    const table = document.createElement("table");
    table.className = "sb-screen-audit-log__table";
    table.setAttribute("aria-label", t("screens.auditLog.title"));

    const colgroup = document.createElement("colgroup");
    for (const column of AUDIT_COLUMNS) {
      const col = document.createElement("col");
      col.className = `sb-screen-audit-log__col-${column.key}`;
      col.style.setProperty("width", `${(column.plan / AUDIT_TABLE_PLAN_PX) * 100}%`);
      colgroup.append(col);
    }
    table.append(colgroup);

    const head = document.createElement("thead");
    const headRow = document.createElement("tr");
    headRow.className = "sb-screen-audit-log__head-row";
    for (const column of AUDIT_COLUMNS) {
      const th = document.createElement("th");
      th.scope = "col";
      th.className = "sb-screen-audit-log__head-cell";
      th.setAttribute("data-column", column.key);
      th.textContent = t(column.labelKey);
      headRow.append(th);
    }
    head.append(headRow);
    table.append(head);

    const body = document.createElement("tbody");
    for (const entry of entries) {
      body.append(this.createWideRow(entry));
    }
    table.append(body);
    return table;
  }

  private createWideRow(entry: SyncAuditEntryDto): HTMLTableRowElement {
    const actor = String(entry.actor ?? "");
    const row = document.createElement("tr");
    row.className = "sb-screen-audit-log__row";
    row.setAttribute("data-actor", actor);

    row.append(this.createCell("time", auditTimeText(entry)));
    row.append(this.createCell("destination", auditDestinationText(entry)));
    row.append(this.createCell("category", auditCategoryLabel(String(entry.category ?? ""))));

    const event = document.createElement("td");
    event.className = "sb-screen-audit-log__cell";
    event.setAttribute("data-column", "event");
    const eventText = document.createElement("span");
    eventText.className = "sb-screen-audit-log__event";
    eventText.textContent = auditEventText(entry);
    const actorSpan = document.createElement("span");
    actorSpan.className = "sb-screen-audit-log__actor";
    actorSpan.setAttribute("data-actor", actor);
    actorSpan.textContent = auditActorLabel(actor);
    event.append(eventText, actorSpan);
    row.append(event);

    row.append(this.createCell("result", auditResultText(entry)));
    return row;
  }

  private createCell(column: AuditColumnKey, text: string): HTMLTableCellElement {
    const cell = document.createElement("td");
    cell.className = "sb-screen-audit-log__cell";
    cell.setAttribute("data-column", column);
    cell.textContent = text;
    return cell;
  }

  /** One stacked compact row: the same five fields as the wide table. */
  private createCompactRow(entry: SyncAuditEntryDto): HTMLLIElement {
    const actor = String(entry.actor ?? "");
    const item = document.createElement("li");
    item.className = "sb-screen-audit-log__row";
    item.setAttribute("data-actor", actor);

    const top = document.createElement("span");
    top.className = "sb-screen-audit-log__row-line";
    const time = this.createField("time", auditTimeText(entry));
    const destination = this.createField("destination", auditDestinationText(entry));
    top.append(time, destination);

    const middle = document.createElement("span");
    middle.className = "sb-screen-audit-log__row-line";
    const category = this.createField("category", auditCategoryLabel(String(entry.category ?? "")));
    const event = this.createField("event", auditEventText(entry));
    middle.append(category, event);

    const bottom = document.createElement("span");
    bottom.className = "sb-screen-audit-log__row-line";
    const result = this.createField("result", auditResultText(entry));
    const actorSpan = document.createElement("span");
    actorSpan.className = "sb-screen-audit-log__actor";
    actorSpan.setAttribute("data-actor", actor);
    actorSpan.textContent = auditActorLabel(actor);
    bottom.append(result, actorSpan);

    item.append(top, middle, bottom);
    return item;
  }

  private createField(column: AuditColumnKey, text: string): HTMLSpanElement {
    const field = document.createElement("span");
    field.className = "sb-screen-audit-log__field";
    field.setAttribute("data-column", column);
    field.textContent = text;
    return field;
  }

  /** Attach the layout's children once per arrangement. */
  private compose(parts: AuditParts): void {
    const arrangement = this.#wide ? "wide" : "compact";
    if (arrangement === this.#arrangement) return;
    this.#arrangement = arrangement;
    this.replaceChildren(...(this.#wide ? [parts.body] : [parts.header, parts.body]));
  }

  private ensureParts(): AuditParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-audit-log__header");

    const body = document.createElement("div");
    body.className = "sb-screen-audit-log__body";

    const content = document.createElement("div");
    content.className = "sb-screen-audit-log__content";
    content.hidden = true;

    const head = document.createElement("div");
    head.className = "sb-screen-audit-log__head";

    const overline = document.createElement("sb-section-label") as SectionLabel;
    overline.classList.add("sb-screen-audit-log__overline");
    overline.applyProps({ label: t("screens.auditLog.overline") });

    const count = document.createElement("span");
    count.className = "sb-screen-audit-log__count";

    head.append(overline, count);

    const wideTable = document.createElement("div");
    wideTable.className = "sb-screen-audit-log__wide-table";
    wideTable.hidden = true;

    const list = document.createElement("ul");
    list.className = "sb-screen-audit-log__list";

    const emptyView = document.createElement("p");
    emptyView.className = "sb-screen-audit-log__empty";
    emptyView.hidden = true;

    const more = document.createElement("button");
    more.type = "button";
    more.className = "sb-screen-audit-log__more";
    more.hidden = true;
    more.addEventListener("click", () => this.revealMore());

    const status = document.createElement("div");
    status.className = "sb-screen-audit-log__status";

    const written = document.createElement("p");
    written.className = "sb-screen-audit-log__written";
    written.setAttribute("role", "status");
    written.hidden = true;

    const actionError = document.createElement("p");
    actionError.className = "sb-screen-audit-log__action-error";
    actionError.setAttribute("role", "alert");
    actionError.hidden = true;

    const exportRetry = document.createElement("button");
    exportRetry.type = "button";
    exportRetry.className = "sb-screen-audit-log__retry";
    exportRetry.hidden = true;
    exportRetry.addEventListener("click", () => this.retryExport());

    status.append(written, actionError, exportRetry);

    const exportButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    exportButton.classList.add("sb-screen-audit-log__export");
    exportButton.hidden = true;

    content.append(head, wideTable, list, emptyView, more, status, exportButton);

    const loading = document.createElement("sb-empty-state") as EmptyState;
    loading.classList.add("sb-screen-audit-log__loading");
    loading.hidden = true;

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-audit-log__error");
    errorView.hidden = true;

    body.append(content, loading, errorView);

    this.#parts = {
      header,
      body,
      content,
      head,
      overline,
      count,
      wideTable,
      list,
      emptyView,
      more,
      status,
      written,
      actionError,
      exportRetry,
      exportButton,
      loading,
      errorView
    };
    return this.#parts;
  }

  // ---- events ----------------------------------------------------------------

  /** Reveal the next page of entries (the load-more control). */
  private revealMore(): void {
    const entries = Array.isArray(this.#dto?.entries) ? (this.#dto as SyncAuditDto).entries : [];
    if (this.#visible >= entries.length) return;
    this.#visible += AUDIT_PAGE_SIZE;
    this.requestRender();
  }

  /** `Retry` on a failed export: clear the reason and reopen the dialog. */
  private retryExport(): void {
    if (this.#actionError === null) return;
    this.#actionError = null;
    this.startExport();
  }

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    switch (name) {
      case AUDIT_LOG_ACTIONS.retry:
        this.load();
        break;
      case AUDIT_LOG_ACTIONS.export:
        this.startExport();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };
}

if (!customElements.get("sb-screen-audit-log")) {
  customElements.define("sb-screen-audit-log", ScreenAuditLog);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenAuditLog | null = null;

/** Render the audit log route into the shell's screen host and read the log. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-audit-log") as ScreenAuditLog;
  screen.className = "sb-screen sb-screen-audit-log";
  screen.setAttribute("data-route", ctx.route);
  screen.wide = ctx.wide === true;
  screen.rideId = ctx.rideId ?? "";
  screen.setHeader = ctx.setHeader ?? null;
  active = screen;
  root.replaceChildren(screen);
  screen.begin();
}

/** The audit view is DTO-driven through its own reads; no poll DTO. */
export function update(_dto: unknown): void {
  // No DTO-backed state beyond the screen's own wrapper answers.
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.setHeader = null;
  active.remove();
  active = null;
}
