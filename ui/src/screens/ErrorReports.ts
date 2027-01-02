// <sb-screen-error-reports> — Error reports (PLT-25, DSN-09 Error reports
// section, approved 2026-12-26).
//
// Explains a failure without a terminal: the reports the app's capturers
// leave on this device are listed newest first (kind, time, one-line
// message), a row shows the full report text readable and selectable, and the
// actions are `Copy`, `Export` (the selected report), `Export all` (one text
// file) and `Delete all` (confirmed). The screen is reached from Diagnostics
// (`Error reports · <count>`) and from the startup-failure state — its three
// commands read the error-report directory directly, without the store, so it
// opens while `Startup::Failed`.
//
// One screen header (ScreenHeaderPhone compact, the LaptopShell header wide —
// except in the startup-failure wide composition, where the shell mounts no
// LaptopShell and the screen draws its own ScreenHeaderPhone), one action row,
// shared components — no copies. Every colour, type step,
// radius and spacing resolves from the token layer; the screen owns no copy
// (every word comes from the catalogue) and touches no Tauri global (every
// call goes through `ui/src/ipc.ts`). Nothing is uploaded.

import "./ErrorReports.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { DialogDanger } from "../components/DialogDanger";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { t } from "../copy/strings";
import {
  clearErrorReports,
  errorReports,
  exportErrorReports,
  pickExportDestination,
  toErrorDto,
  type DiagnosticsReportDto,
  type ErrorReportDto
} from "../ipc";
import { SbElement } from "../lib/element";
import type { ScreenContext } from "./screen";

/** The sb-action names the Error reports screen answers. */
export const ERROR_REPORTS_ACTIONS = {
  retry: "retryErrorReports",
  copy: "copyErrorReport",
  exportSelected: "exportErrorReport",
  exportAll: "exportAllErrorReports",
  deleteAll: "openDeleteErrorReports",
  confirmDelete: "confirmDeleteErrorReports",
  cancelDelete: "cancelDeleteErrorReports",
  dismissDelete: "dismissDeleteErrorReports"
} as const;

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

/**
 * The report's display kind: `Launch`, `Android crash`, `Rust panic` or
 * `Start error` (the four words of PLT-25; a `kotlin-init` death before the
 * first frame reads `Start error` like a `run()` error, and an unknown kind
 * reads `Report`).
 */
export function errorReportKindLabel(kind: string): string {
  switch (kind) {
    case "launch":
      return t("screens.errorReports.kind.launch");
    case "android-crash":
      return t("screens.errorReports.kind.androidCrash");
    case "rust-panic":
      return t("screens.errorReports.kind.rustPanic");
    case "start-error":
    case "kotlin-init":
      return t("screens.errorReports.kind.startError");
    default:
      return t("screens.errorReports.kind.report");
  }
}

/**
 * The report's one-line message: the `message:` line of the report text when
 * the writer wrote one, otherwise the first non-empty line that is not a
 * `kind:` header. Whitespace is collapsed and the line is cut at 140
 * characters so a stack trace never becomes the row.
 *
 * The launch breadcrumb (`kind === "launch"`) is the exception (PLT-25, issue
 * 563): `launch.log` appends one line per process start, so its FIRST line is
 * the oldest start the file still holds — the row names the NEWEST line, the
 * same process the report's time already reads (the reader takes the
 * timestamp from the newest line too). A breadcrumb with one line reads
 * unchanged.
 */
export function errorReportMessage(text: string, kind?: string): string {
  const lines = typeof text === "string" ? text.split(/\r?\n/) : [];
  let message = "";
  if (kind === "launch") {
    for (let index = lines.length - 1; index >= 0; index -= 1) {
      const trimmed = lines[index]!.trim();
      if (trimmed !== "") {
        message = trimmed;
        break;
      }
    }
  } else {
    for (const line of lines) {
      const trimmed = line.trim();
      if (trimmed === "" || trimmed.startsWith("kind:")) continue;
      if (trimmed.startsWith("message:")) {
        message = trimmed.slice("message:".length).trim();
        break;
      }
      if (message === "") message = trimmed;
    }
    if (message === "" && lines.length > 0) message = lines[0]!.trim();
  }
  const collapsed = message.replace(/\s+/g, " ").trim();
  return collapsed.length > 140 ? `${collapsed.slice(0, 137)}…` : collapsed;
}

/**
 * The report's time as `YYYY-MM-DD HH:MM` in the device's own timezone
 * (24-hour, PLT-19); `Unknown time` when the name carried no timestamp.
 */
export function errorReportTimeText(timestampMs: number | null | undefined): string {
  if (timestampMs === null || timestampMs === undefined || !Number.isFinite(timestampMs)) {
    return t("screens.errorReports.unknownTime");
  }
  const date = new Date(timestampMs);
  return (
    `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())} ` +
    `${pad2(date.getHours())}:${pad2(date.getMinutes())}`
  );
}

/**
 * The save dialog's suggested file name: `statsbiker-error-report-<stamp>.txt`
 * for one report and `statsbiker-error-reports-<stamp>.txt` for all of them
 * (local time; `now` exists for the tests).
 */
export function errorReportsExportName(
  reportFileName: string | null,
  now: Date = new Date()
): string {
  const stamp =
    `${now.getFullYear()}${pad2(now.getMonth() + 1)}${pad2(now.getDate())}` +
    `-${pad2(now.getHours())}${pad2(now.getMinutes())}${pad2(now.getSeconds())}`;
  const stem = reportFileName === null ? "statsbiker-error-reports" : "statsbiker-error-report";
  return `${stem}-${stamp}.txt`;
}

/** The written state line of an export: `Written <file> · <size> · <path>`. */
export function errorReportsWrittenText(result: DiagnosticsReportDto): string {
  const separator = t("screens.errorReports.export.separator");
  const parts = [
    `${t("screens.errorReports.export.writtenPrefix")} ${result.fileName}`,
    `${Math.max(0, Math.round(result.byteCount))} B`
  ];
  if (typeof result.place === "string" && result.place !== "") parts.push(result.place);
  return parts.join(separator);
}

/** Copy `text` to the clipboard; false when neither path is available. */
async function copyText(text: string): Promise<boolean> {
  try {
    if (typeof navigator !== "undefined" && navigator.clipboard?.writeText !== undefined) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fall through to the selection path.
  }
  try {
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.className = "sb-screen-error-reports__clipboard";
    document.body.append(area);
    area.select();
    const ok = typeof document.execCommand === "function" ? document.execCommand("copy") : false;
    area.remove();
    return ok === true;
  } catch {
    return false;
  }
}

interface ErrorReportsParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  content: HTMLDivElement;
  wideLayout: HTMLDivElement;
  listColumn: HTMLDivElement;
  detailColumn: HTMLDivElement;
  actions: HTMLDivElement;
  copyButton: ButtonSecondary;
  exportButton: ButtonPrimary;
  exportAllButton: ButtonSecondary;
  deleteButton: ButtonSecondary;
  list: HTMLDivElement;
  detailSection: HTMLDivElement;
  detailHint: HTMLParagraphElement;
  detailText: HTMLPreElement;
  status: HTMLParagraphElement;
  actionError: HTMLParagraphElement;
  loading: EmptyState;
  errorView: EmptyState;
  emptyView: EmptyState;
  dialogShell: DialogShell;
  dialog: DialogDanger;
}

let dialogSequence = 0;

export class ScreenErrorReports extends SbElement {
  static readonly observedAttributes = ["wide", "standalone"];
  static override readonly booleanAttributes = ["wide", "standalone"];

  #wide = false;
  // True when the shell renders this wide screen without its chrome (the
  // startup-failure state mounts no LaptopShell): the screen draws its own
  // ScreenHeaderPhone with back then.
  #standalone = false;
  #parts: ErrorReportsParts | null = null;
  #reports: ErrorReportDto[] | null = null;
  #errorMessage = "";
  #selected = 0;
  #busy = false;
  #status = "";
  #actionError = "";
  #confirmOpen = false;
  #loadToken = 0;
  #generation = 0;
  #arrangement = "";

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  disconnectedCallback(): void {
    this.#generation += 1;
  }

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

  /** True when the wide composition came without the shell chrome. */
  get standalone(): boolean {
    return this.#standalone;
  }

  set standalone(value: boolean) {
    const next = value === true;
    if (next === this.#standalone) return;
    this.#standalone = next;
    this.reflectBoolean("standalone", next);
    this.requestRender();
  }

  /** The last `error_reports` answer, or null before it arrived. */
  get reports(): ErrorReportDto[] | null {
    return this.#reports;
  }

  /** The failed read's message, or "". */
  get errorMessage(): string {
    return this.#errorMessage;
  }

  /** The index of the report shown in the detail panel. */
  get selected(): number {
    return this.#selected;
  }

  /** True while an export or the delete is in flight. */
  get busy(): boolean {
    return this.#busy;
  }

  /** True while the delete confirmation is open. */
  get confirmOpen(): boolean {
    return this.#confirmOpen;
  }

  /** The last action's one-line status ("" while none). */
  get statusText(): string {
    return this.#status;
  }

  /** The last action's one-line error ("" while none). */
  get actionError(): string {
    return this.#actionError;
  }

  /** Start the view: reset state, then read the reports. */
  begin(): void {
    this.#generation += 1;
    this.#reports = null;
    this.#errorMessage = "";
    this.#selected = 0;
    this.#busy = false;
    this.#status = "";
    this.#actionError = "";
    this.#confirmOpen = false;
    this.requestRender();
    this.load();
  }

  private load(): void {
    const token = ++this.#loadToken;
    errorReports().then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = "";
        this.#reports = Array.isArray(dto?.reports) ? dto.reports : [];
        this.#selected = 0;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = toErrorDto(error).message;
        this.#reports = null;
        this.requestRender();
      }
    );
  }

  private selectedReport(): ErrorReportDto | null {
    const reports = this.#reports;
    if (reports === null || reports.length === 0) return null;
    return reports[this.#selected] ?? reports[0] ?? null;
  }

  private copySelected(): void {
    const report = this.selectedReport();
    if (report === null) return;
    const generation = this.#generation;
    this.#actionError = "";
    void copyText(report.text).then((ok) => {
      if (generation !== this.#generation || !this.isConnected) return;
      // Copy success is silent (issue 800): no copied-to-the-clipboard line;
      // only a failure reports through the status and alert lines.
      if (ok) {
        this.#status = "";
      } else {
        this.#status = t("screens.errorReports.actions.copyFailed");
        this.#actionError = t("screens.errorReports.actions.copyFailed");
      }
      this.requestRender();
    });
  }

  private async runExport(fileName: string | null): Promise<void> {
    if (this.#busy) return;
    const generation = this.#generation;
    this.#busy = true;
    this.#status = "";
    this.#actionError = "";
    this.requestRender();
    try {
      const path = await pickExportDestination(errorReportsExportName(fileName));
      if (generation !== this.#generation || !this.isConnected) return;
      const chosen = typeof path === "string" ? path.trim() : "";
      if (chosen === "") {
        // A cancelled save dialog writes nothing and is not an error.
        this.#busy = false;
        this.requestRender();
        return;
      }
      const answer = await exportErrorReports(fileName, chosen);
      if (generation !== this.#generation || !this.isConnected) return;
      this.#busy = false;
      this.#status = errorReportsWrittenText(answer);
      this.requestRender();
    } catch (error: unknown) {
      if (generation !== this.#generation || !this.isConnected) return;
      this.#busy = false;
      this.#actionError = toErrorDto(error).message;
      this.requestRender();
    }
  }

  private openDeleteDialog(): void {
    if (this.#busy || this.#confirmOpen) return;
    if (this.#reports === null || this.#reports.length === 0) return;
    this.#confirmOpen = true;
    this.requestRender();
  }

  private closeDeleteDialog(): void {
    if (!this.#confirmOpen) return;
    this.#confirmOpen = false;
    this.requestRender();
  }

  private confirmDelete(): void {
    if (this.#busy) return;
    const generation = this.#generation;
    this.#busy = true;
    this.#actionError = "";
    this.#status = "";
    this.requestRender();
    clearErrorReports().then(
      (answer) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#busy = false;
        this.#confirmOpen = false;
        this.#reports = Array.isArray(answer?.reports) ? answer.reports : [];
        this.#selected = 0;
        this.#status = t("screens.errorReports.deleteConfirm.done");
        this.requestRender();
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#busy = false;
        this.#confirmOpen = false;
        this.#actionError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  protected render(): void {
    this.classList.add("sb-screen-error-reports");
    this.dataset.layout = this.#wide ? "wide" : "compact";
    const parts = this.ensureParts();
    if (!this.#wide || this.#standalone) {
      parts.header.applyProps({ title: t("screens.errorReports.title"), back: true });
    }
    this.compose(parts);
    this.renderBody(parts);
    this.renderDialog(parts);
  }

  /** Put the compact header or the wide two-column block under the host. */
  private compose(parts: ErrorReportsParts): void {
    const arrangement = this.#wide
      ? this.#standalone
        ? "wide-standalone"
        : "wide"
      : "compact";
    if (arrangement === this.#arrangement) return;
    this.#arrangement = arrangement;
    if (this.#wide) {
      parts.listColumn.append(parts.actions, parts.list, parts.status, parts.actionError);
      parts.detailColumn.append(parts.detailSection);
      parts.wideLayout.append(parts.listColumn, parts.detailColumn);
      parts.content.replaceChildren(parts.wideLayout);
      if (this.#standalone) this.replaceChildren(parts.header, parts.body);
      else this.replaceChildren(parts.body);
    } else {
      parts.content.replaceChildren(
        parts.actions,
        parts.list,
        parts.detailSection,
        parts.status,
        parts.actionError
      );
      this.replaceChildren(parts.header, parts.body);
    }
  }

  private renderBody(parts: ErrorReportsParts): void {
    const reports = this.#reports;
    const ready = reports !== null && this.#errorMessage === "";
    const loading = reports === null && this.#errorMessage === "";
    const error = this.#errorMessage !== "";
    const empty = ready && reports.length === 0;

    parts.content.hidden = !ready || empty;
    parts.loading.hidden = !loading;
    parts.errorView.hidden = !error;
    parts.emptyView.hidden = !empty;

    if (loading) {
      parts.loading.applyProps({
        title: t("screens.errorReports.loading.title"),
        body: t("screens.errorReports.loading.body"),
        actionLabel: ""
      });
    }
    if (error) {
      parts.errorView.applyProps({
        title: t("screens.errorReports.error.title"),
        body: this.#errorMessage,
        actionLabel: t("screens.errorReports.error.retry"),
        actionName: ERROR_REPORTS_ACTIONS.retry
      });
    }
    parts.emptyView.applyProps({
      title: t("screens.errorReports.empty.title"),
      body: t("screens.errorReports.empty.body"),
      actionLabel: ""
    });

    if (ready) {
      this.renderReady(parts, reports);
    } else {
      parts.list.replaceChildren();
    }
    parts.status.hidden = this.#status === "";
    parts.status.textContent = this.#status;
    parts.actionError.hidden = this.#actionError === "";
    parts.actionError.textContent = this.#actionError;
  }

  private renderReady(parts: ErrorReportsParts, reports: ErrorReportDto[]): void {
    parts.list.replaceChildren(...reports.map((report, index) => this.rowNode(report, index)));

    const selected = this.selectedReport();
    const hasReports = reports.length > 0;
    parts.detailHint.hidden = selected !== null;
    parts.detailHint.textContent = selected === null ? t("screens.errorReports.detailHint") : "";
    parts.detailSection.hidden = selected === null;
    parts.detailText.textContent = selected === null ? "" : selected.text;
    parts.detailSection.dataset.kind = selected === null ? "" : selected.kind;

    parts.copyButton.applyProps({
      label: t("screens.errorReports.actions.copy"),
      action: ERROR_REPORTS_ACTIONS.copy,
      disabled: !hasReports
    });
    parts.exportButton.applyProps({
      label: this.#busy
        ? t("screens.errorReports.actions.exporting")
        : t("screens.errorReports.actions.export"),
      action: ERROR_REPORTS_ACTIONS.exportSelected,
      disabled: !hasReports || this.#busy
    });
    parts.exportAllButton.applyProps({
      label: t("screens.errorReports.actions.exportAll"),
      action: ERROR_REPORTS_ACTIONS.exportAll,
      disabled: !hasReports || this.#busy
    });
    parts.deleteButton.applyProps({
      label: t("screens.errorReports.actions.deleteAll"),
      action: ERROR_REPORTS_ACTIONS.deleteAll,
      disabled: !hasReports || this.#busy
    });
  }

  private rowNode(report: ErrorReportDto, index: number): HTMLButtonElement {
    const row = document.createElement("button");
    row.type = "button";
    row.className = "sb-screen-error-reports__row";
    row.dataset.kind = typeof report.kind === "string" ? report.kind : "report";
    row.dataset.selected = String(index === this.#selected);
    const head = document.createElement("span");
    head.className = "sb-screen-error-reports__row-head";
    const kind = document.createElement("span");
    kind.className = "sb-screen-error-reports__row-kind";
    kind.textContent = errorReportKindLabel(report.kind);
    const time = document.createElement("span");
    time.className = "sb-screen-error-reports__row-time";
    time.textContent = errorReportTimeText(report.timestampMs);
    head.append(kind, time);
    const message = document.createElement("span");
    message.className = "sb-screen-error-reports__row-message";
    message.textContent = errorReportMessage(report.text, report.kind);
    row.append(head, message);
    row.addEventListener("click", () => {
      if (this.#selected === index) return;
      this.#selected = index;
      this.requestRender();
    });
    return row;
  }

  private renderDialog(parts: ErrorReportsParts): void {
    if (!this.#confirmOpen) {
      parts.dialogShell.remove();
      return;
    }
    parts.dialog.applyProps({
      title: t("screens.errorReports.deleteConfirm.title"),
      body: t("screens.errorReports.deleteConfirm.body"),
      primaryLabel: t("screens.errorReports.deleteConfirm.confirm"),
      primaryName: ERROR_REPORTS_ACTIONS.confirmDelete,
      secondaryLabel: t("screens.errorReports.deleteConfirm.cancel"),
      secondaryName: ERROR_REPORTS_ACTIONS.cancelDelete
    });
    if (parts.dialogShell.parentNode !== this) this.append(parts.dialogShell);
  }

  private ensureParts(): ErrorReportsParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-error-reports__header");

    const body = document.createElement("div");
    body.className = "sb-screen-error-reports__body";
    const content = document.createElement("div");
    content.className = "sb-screen-error-reports__content";

    const wideLayout = document.createElement("div");
    wideLayout.className = "sb-screen-error-reports__wide";
    const listColumn = document.createElement("div");
    listColumn.className = "sb-screen-error-reports__col";
    const detailColumn = document.createElement("div");
    detailColumn.className = "sb-screen-error-reports__col";

    const actions = document.createElement("div");
    actions.className = "sb-screen-error-reports__actions";
    const copyButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    const exportButton = document.createElement("sb-button-primary") as ButtonPrimary;
    const exportAllButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    const deleteButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    actions.append(copyButton, exportButton, exportAllButton, deleteButton);

    const list = document.createElement("div");
    list.className = "sb-screen-error-reports__list";
    list.setAttribute("role", "list");
    list.setAttribute("aria-label", t("screens.errorReports.listLabel"));

    const detailSection = document.createElement("div");
    detailSection.className = "sb-screen-error-reports__detail";
    const detailHead = document.createElement("div");
    detailHead.className = "sb-screen-error-reports__section-head";
    const detailLabel = document.createElement("sb-section-label") as SectionLabel;
    detailLabel.applyProps({ label: t("screens.errorReports.detailLabel") });
    detailHead.append(detailLabel);
    const detailHint = document.createElement("p");
    detailHint.className = "sb-screen-error-reports__note";
    detailHint.textContent = t("screens.errorReports.detailHint");
    const detailText = document.createElement("pre");
    detailText.className = "sb-screen-error-reports__text";
    detailSection.append(detailHead, detailHint, detailText);

    const status = document.createElement("p");
    status.className = "sb-screen-error-reports__status";
    status.setAttribute("role", "status");
    status.hidden = true;
    const actionError = document.createElement("p");
    actionError.className = "sb-screen-error-reports__action-error";
    actionError.setAttribute("role", "alert");
    actionError.hidden = true;

    const loading = document.createElement("sb-empty-state") as EmptyState;
    loading.classList.add("sb-screen-error-reports__loading");
    loading.hidden = true;
    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-error-reports__error");
    errorView.hidden = true;
    const emptyView = document.createElement("sb-empty-state") as EmptyState;
    emptyView.classList.add("sb-screen-error-reports__empty");
    emptyView.hidden = true;

    body.append(content, loading, errorView, emptyView);

    const dialogShell = document.createElement("sb-dialog-shell") as DialogShell;
    dialogShell.classList.add("sb-screen-error-reports__dialog-shell");
    dialogShell.dismissName = ERROR_REPORTS_ACTIONS.dismissDelete;
    const dialog = document.createElement("sb-dialog-danger") as DialogDanger;
    dialog.classList.add("sb-screen-error-reports__dialog");
    dialog.id = `sb-screen-error-reports-dialog-${++dialogSequence}`;
    dialogShell.cardSlot.append(dialog);

    this.#parts = {
      header,
      body,
      content,
      wideLayout,
      listColumn,
      detailColumn,
      actions,
      copyButton,
      exportButton,
      exportAllButton,
      deleteButton,
      list,
      detailSection,
      detailHint,
      detailText,
      status,
      actionError,
      loading,
      errorView,
      emptyView,
      dialogShell,
      dialog
    };
    return this.#parts;
  }

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    switch (name) {
      case ERROR_REPORTS_ACTIONS.retry:
        this.load();
        break;
      case ERROR_REPORTS_ACTIONS.copy:
        this.copySelected();
        break;
      case ERROR_REPORTS_ACTIONS.exportSelected: {
        const report = this.selectedReport();
        if (report !== null) void this.runExport(report.fileName);
        break;
      }
      case ERROR_REPORTS_ACTIONS.exportAll:
        void this.runExport(null);
        break;
      case ERROR_REPORTS_ACTIONS.deleteAll:
        this.openDeleteDialog();
        break;
      case ERROR_REPORTS_ACTIONS.confirmDelete:
        this.confirmDelete();
        break;
      case ERROR_REPORTS_ACTIONS.cancelDelete:
      case ERROR_REPORTS_ACTIONS.dismissDelete:
        this.closeDeleteDialog();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };
}

if (!customElements.get("sb-screen-error-reports")) {
  customElements.define("sb-screen-error-reports", ScreenErrorReports);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenErrorReports | null = null;

/** Render the error-reports route into the shell's screen host and read the reports. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-error-reports") as ScreenErrorReports;
  screen.className = "sb-screen sb-screen-error-reports";
  screen.dataset.route = ctx.route;
  screen.wide = ctx.wide === true;
  screen.standalone = ctx.standalone === true;
  active = screen;
  root.replaceChildren(screen);
  screen.begin();
}

/** The screen is DTO-driven through its own read; no poll DTO. */
export function update(_dto: unknown): void {
  // No DTO-backed state beyond the screen's own `error_reports` answer.
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
