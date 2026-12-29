// <sb-export-flow> — the export flow (UI-29, DATA-05, Q32 = c, DSN-11).
//
// One shared module used by both export entries: L11's dialog (layout
// `dialog`, 406 px card centred over the ride detail) and the phone's bottom
// sheet (layout `sheet`, 390 px card at the bottom, opened from 05 Summary's
// `⋯` menu row `Export ride · FIT`). The flow reads `export_preview` for the
// chosen format, shows the contents line (`50:00 · 2,997 samples · 6 laps ·
// FTP 225 W · HR max 185`), the FORMAT `SegmentedControlThree`
// (FIT / TCX / CSV), the one caption per format, the native save dialog state
// line and the `Cancel` / `Export FIT` actions.
//
// Pressing the export action first opens the OS save dialog through
// `pickExportDestination(preview.suggestedFileName)` (the shell answers it —
// the UI imports no dialog plugin and never touches the window's Tauri
// global); only a returned path calls `exportRide(rideId, format, path)`. A
// cancelled dialog (`null`) returns to the choice state, writes nothing and is
// not an error. While the synchronous write is in flight the action is
// disabled: there is no progress percentage and no Cancel while writing.
//
// Written state: success Notice (`FIT file written` / `412 KB · 2,997
// samples`), the file name, the full path (`place`) and `Done`. Failed state:
// danger Notice with the one-line reason, `Nothing was written · the ride is
// unchanged`, `Retry` / `Cancel`, where Retry re-opens the save dialog with
// the same suggested name and format. No Share and no Show in folder.
//
// Light DOM, class `.sb-export-flow` on the host. Props:
//   ride-id  the ride the flow exports (required before anything loads).
//   layout   `dialog` (default) or `sheet`.
//   format   initial format, `fit` (default) | `tcx` | `csv`.
//
// The owner appends the element when its export action fires; the flow emits
// `sb-action { name: "exportFlowClose" }` and removes itself when closed.

import "./ExportFlow.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { Notice } from "../components/Notice";
import { SectionLabel } from "../components/SectionLabel";
import { SegmentedControlThree } from "../components/SegmentedControlThree";
import { t, type StringKey } from "../copy/strings";
import {
  exportPreview,
  exportRide,
  pickExportDestination,
  toErrorDto,
  type ExportFormatDto,
  type ExportPreviewDto,
  type ExportResultDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatDuration } from "../lib/format";

/** The actions the flow emits or answers internally. */
export const EXPORT_FLOW_ACTIONS = {
  /** Bubbles to the owner when the flow closes (Cancel, Done, ✕, scrim, Escape). */
  close: "exportFlowClose",
  /** Internal: the FORMAT control changed (detail carries `index`). */
  format: "exportFlowFormat",
  /** Internal: the export action was pressed. */
  export: "exportFlowExport",
  /** Internal: Retry in the failed state. */
  retry: "exportFlowRetry",
  /** Internal: Cancel / the header Cancel. */
  cancel: "exportFlowCancel",
  /** Internal: Done in the written state. */
  done: "exportFlowDone"
} as const;

export type ExportFlowLayout = "dialog" | "sheet";

const FORMATS: readonly ExportFormatDto[] = ["fit", "tcx", "csv"];

const FORMAT_LABEL_KEYS: Readonly<Record<ExportFormatDto, StringKey>> = {
  fit: "screens.exportFlow.format.fit",
  tcx: "screens.exportFlow.format.tcx",
  csv: "screens.exportFlow.format.csv"
};

const FORMAT_CAPTION_KEYS: Readonly<Record<ExportFormatDto, StringKey>> = {
  fit: "screens.exportFlow.caption.fit",
  tcx: "screens.exportFlow.caption.tcx",
  csv: "screens.exportFlow.caption.csv"
};

/** Normalise any DTO / attribute spelling of a format to fit | tcx | csv. */
export function normaliseExportFormat(value: string | null | undefined): ExportFormatDto {
  const word = String(value ?? "")
    .trim()
    .toLowerCase();
  return word === "tcx" || word === "csv" ? word : "fit";
}

/** The format word as the segment / notice prints it: FIT, TCX, CSV. */
export function exportFormatLabel(format: ExportFormatDto): string {
  return t(FORMAT_LABEL_KEYS[format]);
}

/** The one caption under the FORMAT segment for each format. */
export function exportFormatCaption(format: ExportFormatDto): string {
  return t(FORMAT_CAPTION_KEYS[format]);
}

/** `2,997` — fixed grouping, no locale-dependent formatter (PLT-19, NFR-57). */
export function groupThousands(value: number): string {
  const safe = Number.isFinite(value) && value > 0 ? Math.round(value) : 0;
  const digits = String(safe);
  let out = "";
  for (let i = 0; i < digits.length; i += 1) {
    if (i > 0 && (digits.length - i) % 3 === 0) out += ",";
    out += digits.charAt(i);
  }
  return out;
}

/** Whole kilobytes as the written state prints the file size: `412 KB`. */
export function formatExportFileSize(byteCount: number): string {
  const safe = Number.isFinite(byteCount) && byteCount > 0 ? byteCount : 0;
  return `${Math.max(1, Math.round(safe / 1024))} KB`;
}

/** The choice state's contents line: `50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185`. */
export function formatExportContents(preview: ExportPreviewDto): string {
  const dot = t("screens.exportFlow.dot");
  const parts = [
    formatDuration(preview.durationMs),
    `${groupThousands(preview.sampleCount)} ${t("screens.exportFlow.samples")}`,
    `${groupThousands(preview.intervalCount)} ${t("screens.exportFlow.laps")}`,
    `${t("screens.exportFlow.ftp")} ${Math.round(preview.ftpW)}${t("screens.exportFlow.watts")}`
  ];
  if (preview.maxHrBpm !== null) {
    parts.push(`${t("screens.exportFlow.hrMax")} ${Math.round(preview.maxHrBpm)}`);
  }
  return parts.join(dot);
}

/** The export action's label for the chosen format: `Export FIT`. */
export function exportActionLabel(format: ExportFormatDto): string {
  return `${t("screens.exportFlow.exportAction")} ${exportFormatLabel(format)}`;
}

/** The written state's success notice label: `FIT file written`. */
export function exportWrittenLabel(format: ExportFormatDto): string {
  return `${exportFormatLabel(format)} ${t("screens.exportFlow.fileWritten")}`;
}

/** The written state's notice cause: `412 KB · 2,997 samples`. */
export function exportWrittenCause(result: ExportResultDto): string {
  return `${formatExportFileSize(result.byteCount)}${t("screens.exportFlow.dot")}${groupThousands(
    result.sampleCount
  )} ${t("screens.exportFlow.samples")}`;
}

/** The state line under the caption: `Native save dialog · <suggestedFileName>`. */
export function exportDestinationLine(suggestedFileName: string): string {
  return `${t("screens.exportFlow.destination")}${t("screens.exportFlow.dot")}${suggestedFileName}`;
}

type FlowState = "choice" | "written" | "failed";

export class ExportFlow extends SbElement {
  static readonly observedAttributes = ["ride-id", "layout", "format"];

  #rideId = "";
  #layout: ExportFlowLayout = "dialog";
  #format: ExportFormatDto = "fit";
  #state: FlowState = "choice";
  #preview: ExportPreviewDto | null = null;
  #previewLoading = false;
  #busy = false;
  #result: ExportResultDto | null = null;
  #errorMessage = "";
  #loadToken = 0;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  get rideId(): string {
    return this.#rideId;
  }

  set rideId(value: string) {
    const next = value ?? "";
    if (next === this.#rideId) return;
    this.#rideId = next;
    this.reflectString("ride-id", next);
    this.#preview = null;
    this.#previewLoading = false;
    this.#result = null;
    this.#errorMessage = "";
    this.#state = "choice";
    if (this.isConnected && next !== "") this.loadPreview();
    this.requestRender();
  }

  get layout(): ExportFlowLayout {
    return this.#layout;
  }

  set layout(value: string) {
    const next: ExportFlowLayout = String(value ?? "").trim().toLowerCase() === "sheet" ? "sheet" : "dialog";
    if (next === this.#layout) return;
    this.#layout = next;
    this.reflectString("layout", next);
    this.requestRender();
  }

  get format(): ExportFormatDto {
    return this.#format;
  }

  set format(value: string) {
    const next = normaliseExportFormat(value);
    if (next === this.#format) return;
    this.#format = next;
    this.reflectString("format", next);
    if (this.isConnected && this.#rideId !== "") this.loadPreview();
    this.requestRender();
  }

  /** True while the save dialog / write call is in flight. */
  get busy(): boolean {
    return this.#busy;
  }

  /** The written result, or null. */
  get result(): ExportResultDto | null {
    return this.#result;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
    if (this.#rideId !== "" && this.#preview === null && !this.#previewLoading) {
      this.loadPreview();
    }
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  /** The preview for the format on screen, or null while that read is in flight. */
  private currentPreview(): ExportPreviewDto | null {
    const preview = this.#preview;
    return preview !== null && preview.format === this.#format ? preview : null;
  }

  private loadPreview(): void {
    const rideId = this.#rideId;
    if (rideId === "") return;
    const format = this.#format;
    const token = ++this.#loadToken;
    this.#previewLoading = true;
    exportPreview(rideId, format).then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#preview = dto;
        this.#previewLoading = false;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#previewLoading = false;
        this.#errorMessage = toErrorDto(error).message;
        this.#state = "failed";
        this.requestRender();
      }
    );
  }

  private selectFormat(index: number): void {
    if (this.#busy) return;
    const next = FORMATS[index];
    if (next === undefined || next === this.#format) return;
    this.#format = next;
    this.reflectString("format", next);
    this.#errorMessage = "";
    this.#state = "choice";
    if (this.#rideId !== "") this.loadPreview();
    this.requestRender();
  }

  private async runExport(): Promise<void> {
    if (this.#busy) return;
    const preview = this.currentPreview();
    if (preview === null) {
      this.#state = "choice";
      this.loadPreview();
      this.requestRender();
      return;
    }
    const rideId = this.#rideId;
    if (rideId === "") return;
    this.#busy = true;
    this.#errorMessage = "";
    this.requestRender();
    try {
      const path = await pickExportDestination(preview.suggestedFileName);
      if (!this.isConnected) return;
      if (path === null) {
        // A cancelled save dialog writes nothing and is not an error.
        this.#busy = false;
        this.#state = "choice";
        this.#errorMessage = "";
        this.requestRender();
        return;
      }
      const result = await exportRide(rideId, this.#format, path);
      if (!this.isConnected) return;
      this.#busy = false;
      this.#result = result;
      this.#state = "written";
      this.requestRender();
    } catch (error: unknown) {
      if (!this.isConnected) return;
      this.#busy = false;
      this.#result = null;
      this.#errorMessage = toErrorDto(error).message;
      this.#state = "failed";
      this.requestRender();
    }
  }

  private retry(): void {
    if (this.#busy) return;
    this.#state = "choice";
    this.#errorMessage = "";
    this.#result = null;
    if (this.currentPreview() === null) {
      this.loadPreview();
      this.requestRender();
      return;
    }
    this.requestRender();
    void this.runExport();
  }

  private close(): void {
    if (this.#busy) return;
    this.emit("sb-action", { name: EXPORT_FLOW_ACTIONS.close });
    this.remove();
  }

  private readonly onAction = (event: Event): void => {
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const record = detail as { name?: unknown; index?: unknown };
    const name = record.name;
    switch (name) {
      case EXPORT_FLOW_ACTIONS.format:
        this.selectFormat(Number(record.index));
        break;
      case EXPORT_FLOW_ACTIONS.export:
        void this.runExport();
        break;
      case EXPORT_FLOW_ACTIONS.retry:
        this.retry();
        break;
      case EXPORT_FLOW_ACTIONS.cancel:
      case EXPORT_FLOW_ACTIONS.done:
        this.close();
        break;
      default:
        break;
    }
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.close();
  };

  private readonly onScrim = (): void => {
    this.close();
  };

  protected render(): void {
    this.classList.add("sb-export-flow");
    this.setAttribute("data-layout", this.#layout);
    this.setAttribute("data-state", this.#state);
    this.setAttribute("aria-busy", this.#busy || this.#previewLoading ? "true" : "false");

    const scrim = document.createElement("div");
    scrim.className = "sb-export-flow__scrim";
    scrim.setAttribute("data-role", "scrim");
    scrim.setAttribute("aria-hidden", "true");
    scrim.addEventListener("click", this.onScrim);

    const card = document.createElement("div");
    card.className = "sb-export-flow__card";
    card.setAttribute("role", "dialog");
    card.setAttribute("aria-modal", "true");
    card.setAttribute("aria-label", t("screens.exportFlow.title"));

    card.append(this.renderHeader());

    if (this.#state === "written") card.append(...this.renderWritten());
    else if (this.#state === "failed") card.append(...this.renderFailed());
    else card.append(...this.renderChoice());

    this.replaceChildren(scrim, card);
  }

  private renderHeader(): HTMLDivElement {
    const header = document.createElement("div");
    header.className = "sb-export-flow__header";

    const title = document.createElement("h2");
    title.className = "sb-export-flow__title";
    title.textContent = t("screens.exportFlow.title");

    const controls = document.createElement("div");
    controls.className = "sb-export-flow__header-actions";

    // The phone sheet seats Cancel beside the ✕ in the header (DSN-11).
    if (this.#layout === "sheet" && this.#state === "choice") {
      const cancel = document.createElement("button");
      cancel.type = "button";
      cancel.className = "sb-export-flow__header-cancel";
      cancel.textContent = t("common.cancel");
      cancel.disabled = this.#busy;
      cancel.addEventListener("click", () => this.close());
      controls.append(cancel);
    }

    const close = document.createElement("button");
    close.type = "button";
    close.className = "sb-export-flow__close";
    close.setAttribute("aria-label", t("screens.exportFlow.close"));
    close.textContent = "✕";
    close.disabled = this.#busy;
    close.addEventListener("click", () => this.close());
    controls.append(close);

    header.append(title, controls);
    return header;
  }

  private renderChoice(): HTMLElement[] {
    const nodes: HTMLElement[] = [];
    const display = this.currentPreview() ?? this.#preview;

    const contents = document.createElement("p");
    contents.className = "sb-export-flow__contents";
    contents.textContent = display === null ? "" : formatExportContents(display);
    nodes.push(contents);

    const formatLabel = document.createElement("sb-section-label") as SectionLabel;
    formatLabel.classList.add("sb-export-flow__format-label");
    formatLabel.applyProps({ label: t("screens.exportFlow.formatLabel") });

    const format = document.createElement("sb-segmented-control-three") as SegmentedControlThree;
    format.classList.add("sb-export-flow__format");
    format.applyProps({
      selected: FORMATS.indexOf(this.#format),
      firstLabel: exportFormatLabel("fit"),
      secondLabel: exportFormatLabel("tcx"),
      thirdLabel: exportFormatLabel("csv"),
      label: t("screens.exportFlow.formatLabel"),
      action: EXPORT_FLOW_ACTIONS.format
    });

    const caption = document.createElement("p");
    caption.className = "sb-export-flow__caption";
    caption.textContent = exportFormatCaption(this.#format);

    const destination = document.createElement("p");
    destination.className = "sb-export-flow__destination";
    destination.textContent =
      display === null ? "" : exportDestinationLine(display.suggestedFileName);
    destination.hidden = destination.textContent === "";

    const rule = document.createElement("div");
    rule.className = "sb-export-flow__rule";
    rule.setAttribute("aria-hidden", "true");

    const actions = document.createElement("div");
    actions.className = "sb-export-flow__actions";

    if (this.#layout === "dialog") {
      const cancel = document.createElement("sb-button-secondary") as ButtonSecondary;
      cancel.classList.add("sb-export-flow__cancel");
      cancel.applyProps({
        label: t("common.cancel"),
        action: EXPORT_FLOW_ACTIONS.cancel,
        disabled: this.#busy
      });
      actions.append(cancel);
    }

    const submit = document.createElement("sb-button-primary") as ButtonPrimary;
    submit.classList.add("sb-export-flow__submit");
    submit.applyProps({
      label: exportActionLabel(this.#format),
      action: EXPORT_FLOW_ACTIONS.export,
      disabled: this.#busy || this.currentPreview() === null
    });
    actions.append(submit);

    nodes.push(formatLabel, format, caption, destination, rule, actions);
    return nodes;
  }

  private renderWritten(): HTMLElement[] {
    const result = this.#result;
    if (result === null) return [];
    const nodes: HTMLElement[] = [];

    const notice = document.createElement("sb-notice") as Notice;
    notice.classList.add("sb-export-flow__notice");
    notice.applyProps({
      tone: "success",
      label: exportWrittenLabel(result.format),
      cause: exportWrittenCause(result)
    });

    const fileName = document.createElement("p");
    fileName.className = "sb-export-flow__file-name";
    fileName.textContent = result.fileName;

    const place = document.createElement("p");
    place.className = "sb-export-flow__place";
    place.textContent = result.place;

    const actions = document.createElement("div");
    actions.className = "sb-export-flow__actions";

    const done = document.createElement("sb-button-primary") as ButtonPrimary;
    done.classList.add("sb-export-flow__done");
    done.applyProps({
      label: t("screens.exportFlow.done"),
      action: EXPORT_FLOW_ACTIONS.done
    });
    actions.append(done);

    nodes.push(notice, fileName, place, actions);
    return nodes;
  }

  private renderFailed(): HTMLElement[] {
    const nodes: HTMLElement[] = [];

    const notice = document.createElement("sb-notice") as Notice;
    notice.classList.add("sb-export-flow__notice");
    notice.applyProps({
      tone: "danger",
      label: t("screens.exportFlow.failed.title"),
      cause: this.#errorMessage
    });

    const reassurance = document.createElement("p");
    reassurance.className = "sb-export-flow__reassurance";
    reassurance.textContent = t("screens.exportFlow.failed.reassurance");

    const actions = document.createElement("div");
    actions.className = "sb-export-flow__actions";

    const retry = document.createElement("sb-button-primary") as ButtonPrimary;
    retry.classList.add("sb-export-flow__retry");
    retry.applyProps({
      label: t("screens.exportFlow.failed.retry"),
      action: EXPORT_FLOW_ACTIONS.retry,
      disabled: this.#busy
    });

    const cancel = document.createElement("sb-button-secondary") as ButtonSecondary;
    cancel.classList.add("sb-export-flow__cancel");
    cancel.applyProps({
      label: t("screens.exportFlow.failed.cancel"),
      action: EXPORT_FLOW_ACTIONS.cancel,
      disabled: this.#busy
    });

    actions.append(retry, cancel);
    nodes.push(notice, reassurance, actions);
    return nodes;
  }
}

if (!customElements.get("sb-export-flow")) {
  customElements.define("sb-export-flow", ExportFlow);
}
