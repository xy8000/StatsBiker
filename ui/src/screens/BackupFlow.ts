// <sb-backup-flow> — the backup and restore flow (UI-44, DATA-10, DSN-08,
// Q32 = c).
//
// One shared dialog used by both Settings compositions (the phone 09 Settings
// and the wide L07 Settings): the `Backup & restore` card's `Back up now` and
// `Restore…` actions mount it with `mode="backup"` and `mode="restore"` (the
// export flow's pattern, UI-29).
//
// **Backup** (`mode="backup"`): reads `backup_preview` for the core's
// suggested file name (`statsbiker-backup-YYYYMMDD-HHMMSS.json` — the UI
// formats no date), shows the store's whole-document scope, the
// `A replica is not a backup: a deletion replicates.` note (DATA-10) and the
// `A backup carries no API key — sync asks for it again.` note (D-V4-12). The
// primary action opens the native OS save dialog through
// `pickExportDestination(suggestedFileName)`; only a returned path calls
// `backupStore(path)` (atomic write, one synchronous answer). A cancelled
// dialog (`null`) returns to the choice state, writes nothing and is not an
// error. **Written state:** success Notice (`Backup written`, size · ride
// count), the file name, the full path (`place`) and `Done`. **Failed state:**
// danger Notice with the one-line reason, `Nothing was written · the store is
// unchanged`, `Retry` (re-opens the dialog with the same suggested name) and
// `Cancel`. No progress percentage, no Share, no Show in folder.
//
// **Restore** (`mode="restore"`): the choice state offers `Choose file…`,
// which opens the native OS open dialog (`pickBackupFile`, the `pick_backup_file`
// command UI-44 adds). A cancelled dialog reads nothing and is not an error.
// The chosen document's facts are read with `restorePreview(path)` — its
// `format_version` and ride count — without writing anything; a document whose
// `format_version` is newer than this app reads is refused by the core before
// any write, and the refusal renders with the core's message naming the
// version. **Confirmation state:** the facts (`Format version 2 · 47 rides`),
// the destructive statement and the fresh-instance rule (`Into a fresh
// instance, not merged into this store.`), the `Same ride IDs and summaries;
// samples spot-checked.` line (DATA-10) and the no-key note; `Cancel` and the
// danger primary `Restore`. Confirm calls `restoreBackup(path, true)` and
// renders the report (**written state**: success Notice `Backup restored`,
// `Format version 2 · 47 rides · 8 templates`, the settings line, the skipped
// operational count when any, `Done`). A restore the core refuses renders the
// danger Notice with its message, `Nothing was written · the store is
// unchanged`, `Retry` and `Cancel`; a document that could not be read renders
// the refusal with `Choose another file…` and `Cancel` instead.
//
// Closing (Done, Cancel, ✕, scrim, Escape) emits
// `sb-action { name: "backupFlowClose", restored }` on the host — `restored`
// is `true` only after a successful restore, so the owner can re-read its
// data and drop the dialog. The element removes itself.
//
// Light DOM, class `.sb-backup-flow` on the host. Props:
//   mode   `backup` (default) | `restore`.

import "./BackupFlow.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { Notice } from "../components/Notice";
import { t } from "../copy/strings";
import {
  backupPreview,
  backupStore,
  pickBackupFile,
  pickExportDestination,
  restoreBackup,
  restorePreview,
  toErrorDto,
  type BackupPreviewDto,
  type BackupResultDto,
  type RestorePreviewDto,
  type RestoreResultDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { groupThousands } from "./ExportFlow";

/** The mode word the host carries (`backup` | `restore`). */
export type BackupFlowMode = "backup" | "restore";

/** The actions the flow emits or answers internally. */
export const BACKUP_FLOW_ACTIONS = {
  /** Bubbles to the owner when the flow closes (Done, Cancel, ✕, scrim, Escape). */
  close: "backupFlowClose",
  /** Internal: the backup primary action (`Back up now`). */
  backup: "backupFlowBackup",
  /** Internal: the restore source picker (`Choose file…`). */
  chooseFile: "backupFlowChooseFile",
  /** Internal: the restore refusal's `Choose another file…`. */
  chooseAnother: "backupFlowChooseAnother",
  /** Internal: the destructive confirmation's `Restore`. */
  restore: "backupFlowRestore",
  /** Internal: Retry in a failed state. */
  retry: "backupFlowRetry",
  /** Internal: Cancel. */
  cancel: "backupFlowCancel",
  /** Internal: Done in a written / restored state. */
  done: "backupFlowDone"
} as const;

/** The states the flow renders. */
export type BackupFlowState = "choose" | "confirm" | "written" | "failed";

/** What went wrong in the failed state: the backup write, the document read or the restore itself. */
type FailureKind = "write" | "read" | "restore";

/** Normalise any attribute / DTO spelling of the mode to backup | restore. */
export function normaliseBackupFlowMode(value: string | null | undefined): BackupFlowMode {
  const word = String(value ?? "")
    .trim()
    .toLowerCase();
  return word === "restore" ? "restore" : "backup";
}

/** Whole file size as the written state prints it: `3.9 MB`, `500 KB`. */
export function formatBackupFileSize(byteCount: number): string {
  const safe = Number.isFinite(byteCount) && byteCount > 0 ? byteCount : 0;
  const gib = 1024 * 1024 * 1024;
  const mib = 1024 * 1024;
  if (safe >= gib) return `${(safe / gib).toFixed(1)} GB`;
  if (safe >= mib) return `${(safe / mib).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(safe / 1024))} KB`;
}

/** The written state's success notice cause: `3.9 MB · 47 rides`. */
export function backupWrittenCause(result: BackupResultDto): string {
  return `${formatBackupFileSize(result.byteCount)}${t("screens.backupFlow.dot")}${groupThousands(
    result.rideCount
  )} ${t("screens.backupFlow.backup.rides")}`;
}

/** The state line under the backup lead: `Native save dialog · <suggestedFileName>`. */
export function backupDestinationLine(suggestedFileName: string): string {
  return `${t("screens.backupFlow.backup.destination")}${t("screens.backupFlow.dot")}${suggestedFileName}`;
}

/** The confirmation facts line: `Format version 2 · 47 rides`. */
export function restoreFactsLine(facts: RestorePreviewDto): string {
  const dot = t("screens.backupFlow.dot");
  return `${t("screens.backupFlow.restore.facts.formatVersion")} ${Math.round(
    facts.formatVersion
  )}${dot}${groupThousands(facts.rides)} ${t("screens.backupFlow.restore.facts.rides")}`;
}

/** The restored report's notice cause: `Format version 2 · 47 rides · 8 templates`. */
export function restoreReportCause(report: RestoreResultDto): string {
  const dot = t("screens.backupFlow.dot");
  return [
    `${t("screens.backupFlow.restore.facts.formatVersion")} ${Math.round(report.formatVersion)}`,
    `${groupThousands(report.rides)} ${t("screens.backupFlow.restore.facts.rides")}`,
    `${groupThousands(report.templates)} ${t("screens.backupFlow.restore.restored.templates")}`
  ].join(dot);
}

/** The skipped-operational line, or "" when the document carried none. */
export function restoreSkippedLine(report: RestoreResultDto): string {
  const skipped = Number.isFinite(report.skippedOperational)
    ? Math.max(0, Math.round(report.skippedOperational))
    : 0;
  if (skipped === 0) return "";
  return `${groupThousands(skipped)} ${t("screens.backupFlow.restore.restored.skipped")}`;
}

export class BackupFlow extends SbElement {
  static readonly observedAttributes = ["mode"];

  #mode: BackupFlowMode = "backup";
  #state: BackupFlowState = "choose";
  #failure: FailureKind = "write";
  #preview: BackupPreviewDto | null = null;
  #previewLoading = false;
  #busy = false;
  #result: BackupResultDto | null = null;
  #facts: RestorePreviewDto | null = null;
  #factsLine = "";
  #sourcePath = "";
  #report: RestoreResultDto | null = null;
  #errorMessage = "";
  #loadToken = 0;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  get mode(): BackupFlowMode {
    return this.#mode;
  }

  set mode(value: string) {
    const next = normaliseBackupFlowMode(value);
    if (next === this.#mode) return;
    this.#mode = next;
    this.reflectString("mode", next);
    this.#reset();
    if (this.isConnected && next === "backup") this.loadPreview();
    this.requestRender();
  }

  /** True while a dialog / write / restore call is in flight. */
  get busy(): boolean {
    return this.#busy;
  }

  /** The written backup result, or null. */
  get result(): BackupResultDto | null {
    return this.#result;
  }

  /** The restore report, or null. */
  get report(): RestoreResultDto | null {
    return this.#report;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
    if (this.#mode === "backup" && this.#preview === null && !this.#previewLoading) {
      this.loadPreview();
    }
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  /** Clear every read and result for the other mode. */
  #reset(): void {
    this.#loadToken += 1;
    this.#state = "choose";
    this.#failure = "write";
    this.#preview = null;
    this.#previewLoading = false;
    this.#busy = false;
    this.#result = null;
    this.#facts = null;
    this.#factsLine = "";
    this.#sourcePath = "";
    this.#report = null;
    this.#errorMessage = "";
  }

  private loadPreview(): void {
    const token = ++this.#loadToken;
    this.#previewLoading = true;
    backupPreview().then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#preview = dto;
        this.#previewLoading = false;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#previewLoading = false;
        this.#failure = "write";
        this.#errorMessage = toErrorDto(error).message;
        this.#state = "failed";
        this.requestRender();
      }
    );
  }

  /** `Back up now`: the OS save dialog with the core's name, then the write. */
  private async runBackup(): Promise<void> {
    if (this.#busy) return;
    const preview = this.#preview;
    if (preview === null) {
      this.#state = "choose";
      this.loadPreview();
      this.requestRender();
      return;
    }
    this.#busy = true;
    this.#errorMessage = "";
    this.requestRender();
    try {
      const path = await pickExportDestination(preview.suggestedFileName);
      if (!this.isConnected) return;
      if (path === null) {
        // A cancelled save dialog writes nothing and is not an error.
        this.#busy = false;
        this.#state = "choose";
        this.#errorMessage = "";
        this.requestRender();
        return;
      }
      const result = await backupStore(path);
      if (!this.isConnected) return;
      this.#busy = false;
      this.#result = result;
      this.#state = "written";
      this.requestRender();
    } catch (error: unknown) {
      if (!this.isConnected) return;
      this.#busy = false;
      this.#result = null;
      this.#failure = "write";
      this.#errorMessage = toErrorDto(error).message;
      this.#state = "failed";
      this.requestRender();
    }
  }

  /** Restore's `Choose file…`: the OS open dialog, then the document's facts. */
  private async chooseSource(): Promise<void> {
    if (this.#busy) return;
    this.#busy = true;
    this.#errorMessage = "";
    this.requestRender();
    try {
      const path = await pickBackupFile();
      if (!this.isConnected) return;
      if (path === null) {
        // A cancelled open dialog reads nothing and is not an error.
        this.#busy = false;
        this.#state = "choose";
        this.#errorMessage = "";
        this.requestRender();
        return;
      }
      this.#sourcePath = path;
      const facts = await restorePreview(path);
      if (!this.isConnected) return;
      this.#busy = false;
      this.#facts = facts;
      this.#factsLine = restoreFactsLine(facts);
      this.#state = "confirm";
      this.requestRender();
    } catch (error: unknown) {
      if (!this.isConnected) return;
      this.#busy = false;
      this.#facts = null;
      this.#factsLine = "";
      this.#failure = "read";
      this.#errorMessage = toErrorDto(error).message;
      this.#state = "failed";
      this.requestRender();
    }
  }

  /** The destructive confirmation's `Restore`: `restore_backup(path, true)`. */
  private async runRestore(): Promise<void> {
    if (this.#busy) return;
    const facts = this.#facts;
    const sourcePath = this.#sourcePath;
    if (facts === null) {
      this.#state = "choose";
      this.requestRender();
      return;
    }
    this.#busy = true;
    this.#errorMessage = "";
    this.requestRender();
    try {
      const report = await restoreBackup(sourcePath, true);
      if (!this.isConnected) return;
      this.#busy = false;
      this.#report = report;
      this.#state = "written";
      this.requestRender();
    } catch (error: unknown) {
      if (!this.isConnected) return;
      this.#busy = false;
      this.#report = null;
      this.#failure = "restore";
      this.#errorMessage = toErrorDto(error).message;
      this.#state = "failed";
      this.requestRender();
    }
  }

  /** Retry in a failed state: the same action again (or re-read the preview). */
  private retry(): void {
    if (this.#busy) return;
    if (this.#mode === "backup") {
      if (this.#preview === null) {
        this.#state = "choose";
        this.#errorMessage = "";
        this.loadPreview();
        this.requestRender();
        return;
      }
      this.#state = "choose";
      this.#errorMessage = "";
      this.#result = null;
      this.requestRender();
      void this.runBackup();
      return;
    }
    this.#state = "confirm";
    this.#errorMessage = "";
    this.#report = null;
    this.requestRender();
    void this.runRestore();
  }

  /** True once a restore succeeded: the owner re-reads its data on this close. */
  private restored(): boolean {
    return this.#mode === "restore" && this.#state === "written";
  }

  private close(): void {
    if (this.#busy) return;
    this.emit("sb-action", {
      name: BACKUP_FLOW_ACTIONS.close,
      restored: this.restored()
    });
    this.remove();
  }

  private readonly onAction = (event: Event): void => {
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const record = detail as { name?: unknown };
    switch (record.name) {
      case BACKUP_FLOW_ACTIONS.backup:
        void this.runBackup();
        break;
      case BACKUP_FLOW_ACTIONS.chooseFile:
      case BACKUP_FLOW_ACTIONS.chooseAnother:
        void this.chooseSource();
        break;
      case BACKUP_FLOW_ACTIONS.restore:
        void this.runRestore();
        break;
      case BACKUP_FLOW_ACTIONS.retry:
        this.retry();
        break;
      case BACKUP_FLOW_ACTIONS.cancel:
      case BACKUP_FLOW_ACTIONS.done:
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
    this.classList.add("sb-backup-flow");
    this.dataset.mode = this.#mode;
    this.dataset.state = this.#state;
    this.setAttribute("aria-busy", this.#busy || this.#previewLoading ? "true" : "false");

    const scrim = document.createElement("div");
    scrim.className = "sb-backup-flow__scrim";
    scrim.dataset.role = "scrim";
    scrim.setAttribute("aria-hidden", "true");
    scrim.addEventListener("click", this.onScrim);

    const card = document.createElement("div");
    card.className = "sb-backup-flow__card";
    card.setAttribute("role", "dialog");
    card.setAttribute("aria-modal", "true");
    card.setAttribute("aria-label", this.titleText());

    card.append(this.renderHeader());

    if (this.#state === "written") {
      card.append(...(this.#mode === "backup" ? this.renderBackupWritten() : this.renderRestoreReport()));
    } else if (this.#state === "failed") {
      card.append(...this.renderFailed());
    } else if (this.#mode === "restore") {
      card.append(...(this.#state === "confirm" ? this.renderConfirm() : this.renderRestoreChoose()));
    } else {
      card.append(...this.renderBackupChoose());
    }

    this.replaceChildren(scrim, card);
  }

  private titleText(): string {
    return this.#mode === "restore"
      ? t("screens.backupFlow.restore.title")
      : t("screens.backupFlow.backup.title");
  }

  private renderHeader(): HTMLDivElement {
    const header = document.createElement("div");
    header.className = "sb-backup-flow__header";

    const title = document.createElement("h2");
    title.className = "sb-backup-flow__title";
    title.textContent = this.titleText();

    const controls = document.createElement("div");
    controls.className = "sb-backup-flow__header-actions";

    const close = document.createElement("button");
    close.type = "button";
    close.className = "sb-backup-flow__close";
    close.setAttribute("aria-label", t("screens.backupFlow.close"));
    close.textContent = "✕";
    close.disabled = this.#busy;
    close.addEventListener("click", () => this.close());
    controls.append(close);

    header.append(title, controls);
    return header;
  }

  private paragraph(className: string, text: string): HTMLParagraphElement {
    const node = document.createElement("p");
    node.className = className;
    node.textContent = text;
    return node;
  }

  private rule(): HTMLDivElement {
    const rule = document.createElement("div");
    rule.className = "sb-backup-flow__rule";
    rule.setAttribute("aria-hidden", "true");
    return rule;
  }

  private actions(...children: HTMLElement[]): HTMLDivElement {
    const actions = document.createElement("div");
    actions.className = "sb-backup-flow__actions";
    actions.append(...children);
    return actions;
  }

  private primary(label: string, action: string, className: string, disabled: boolean): ButtonPrimary {
    const button = document.createElement("sb-button-primary") as ButtonPrimary;
    button.classList.add("sb-backup-flow__submit", className);
    button.applyProps({ label, action, disabled });
    return button;
  }

  private secondary(label: string, action: string, className: string): ButtonSecondary {
    const button = document.createElement("sb-button-secondary") as ButtonSecondary;
    button.classList.add(className);
    button.applyProps({ label, action, disabled: this.#busy });
    return button;
  }

  private renderBackupChoose(): HTMLElement[] {
    const nodes: HTMLElement[] = [];
    nodes.push(
      this.paragraph("sb-backup-flow__lead", t("screens.backupFlow.backup.lead")),
      this.paragraph("sb-backup-flow__note", t("screens.backupFlow.backup.replica")),
      this.paragraph("sb-backup-flow__note", t("screens.backupFlow.backup.key"))
    );
    const destination = this.paragraph(
      "sb-backup-flow__destination",
      this.#preview === null ? "" : backupDestinationLine(this.#preview.suggestedFileName)
    );
    destination.hidden = destination.textContent === "";
    nodes.push(
      destination,
      this.rule(),
      this.actions(
        this.secondary(
          t("screens.backupFlow.backup.failed.cancel"),
          BACKUP_FLOW_ACTIONS.cancel,
          "sb-backup-flow__cancel"
        ),
        this.primary(
          t("screens.backupFlow.backup.action"),
          BACKUP_FLOW_ACTIONS.backup,
          "sb-backup-flow__backup",
          this.#busy || this.#preview === null
        )
      )
    );
    return nodes;
  }

  private renderRestoreChoose(): HTMLElement[] {
    return [
      this.paragraph("sb-backup-flow__lead", t("screens.backupFlow.restore.lead")),
      this.rule(),
      this.actions(
        this.secondary(
          t("screens.backupFlow.restore.cancel"),
          BACKUP_FLOW_ACTIONS.cancel,
          "sb-backup-flow__cancel"
        ),
        this.primary(
          t("screens.backupFlow.restore.choose"),
          BACKUP_FLOW_ACTIONS.chooseFile,
          "sb-backup-flow__choose",
          this.#busy
        )
      )
    ];
  }

  private renderConfirm(): HTMLElement[] {
    return [
      this.paragraph("sb-backup-flow__source", this.#sourcePath),
      this.paragraph("sb-backup-flow__facts", this.#factsLine),
      this.paragraph("sb-backup-flow__rule-text", t("screens.backupFlow.restore.confirm.rule")),
      this.paragraph("sb-backup-flow__note", t("screens.backupFlow.restore.confirm.same")),
      this.paragraph(
        "sb-backup-flow__destructive",
        t("screens.backupFlow.restore.confirm.destructive")
      ),
      this.paragraph("sb-backup-flow__note", t("screens.backupFlow.restore.confirm.key")),
      this.rule(),
      this.actions(
        this.secondary(
          t("screens.backupFlow.restore.cancel"),
          BACKUP_FLOW_ACTIONS.cancel,
          "sb-backup-flow__cancel"
        ),
        this.primary(
          t("screens.backupFlow.restore.confirm.action"),
          BACKUP_FLOW_ACTIONS.restore,
          "sb-backup-flow__restore",
          this.#busy
        )
      )
    ];
  }

  private renderBackupWritten(): HTMLElement[] {
    const result = this.#result;
    if (result === null) return [];

    const notice = document.createElement("sb-notice") as Notice;
    notice.classList.add("sb-backup-flow__notice");
    notice.applyProps({
      tone: "success",
      label: t("screens.backupFlow.backup.written.title"),
      cause: backupWrittenCause(result)
    });

    return [
      notice,
      this.paragraph("sb-backup-flow__file-name", result.fileName),
      this.paragraph("sb-backup-flow__place", result.place),
      this.actions(
        this.primary(
          t("screens.backupFlow.backup.written.done"),
          BACKUP_FLOW_ACTIONS.done,
          "sb-backup-flow__done",
          false
        )
      )
    ];
  }

  private renderRestoreReport(): HTMLElement[] {
    const report = this.#report;
    if (report === null) return [];

    const notice = document.createElement("sb-notice") as Notice;
    notice.classList.add("sb-backup-flow__notice");
    notice.applyProps({
      tone: "success",
      label: t("screens.backupFlow.restore.restored.title"),
      cause: restoreReportCause(report)
    });

    const settings = this.paragraph(
      "sb-backup-flow__report-settings",
      report.settings
        ? t("screens.backupFlow.restore.restored.settings")
        : t("screens.backupFlow.restore.restored.noSettings")
    );

    const skippedText = restoreSkippedLine(report);
    const skipped = this.paragraph("sb-backup-flow__report-skipped", skippedText);
    skipped.hidden = skippedText === "";

    return [
      notice,
      settings,
      skipped,
      this.paragraph("sb-backup-flow__place", this.#sourcePath),
      this.actions(
        this.primary(
          t("screens.backupFlow.restore.restored.done"),
          BACKUP_FLOW_ACTIONS.done,
          "sb-backup-flow__done",
          false
        )
      )
    ];
  }

  private renderFailed(): HTMLElement[] {
    const backup = this.#mode === "backup";
    const readFailed = !backup && this.#failure === "read";

    let label = t("screens.backupFlow.restore.failed.title");
    if (backup) label = t("screens.backupFlow.backup.failed.title");
    else if (readFailed) label = t("screens.backupFlow.restore.readFailed.title");

    const notice = document.createElement("sb-notice") as Notice;
    notice.classList.add("sb-backup-flow__notice");
    notice.applyProps({
      tone: "danger",
      label,
      cause: this.#errorMessage
    });

    let reassuranceText = t("screens.backupFlow.restore.failed.reassurance");
    if (backup) reassuranceText = t("screens.backupFlow.backup.failed.reassurance");
    else if (readFailed) reassuranceText = t("screens.backupFlow.restore.readFailed.reassurance");
    const reassurance = this.paragraph("sb-backup-flow__reassurance", reassuranceText);

    let primary: ButtonPrimary;
    if (readFailed) {
      primary = this.primary(
        t("screens.backupFlow.restore.readFailed.chooseAnother"),
        BACKUP_FLOW_ACTIONS.chooseAnother,
        "sb-backup-flow__choose-again",
        this.#busy
      );
    } else {
      primary = this.primary(
        backup
          ? t("screens.backupFlow.backup.failed.retry")
          : t("screens.backupFlow.restore.failed.retry"),
        BACKUP_FLOW_ACTIONS.retry,
        "sb-backup-flow__retry",
        this.#busy
      );
    }

    const cancelLabel = backup
      ? t("screens.backupFlow.backup.failed.cancel")
      : t("screens.backupFlow.restore.failed.cancel");

    return [
      notice,
      reassurance,
      this.actions(primary, this.secondary(cancelLabel, BACKUP_FLOW_ACTIONS.cancel, "sb-backup-flow__cancel"))
    ];
  }
}

if (!customElements.get("sb-backup-flow")) {
  customElements.define("sb-backup-flow", BackupFlow);
}
