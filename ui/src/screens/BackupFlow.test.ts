// <sb-backup-flow> DOM tests (UI-44, DATA-10, DSN-08, Q32 = c): the shared
// backup and restore dialog — the backup choice state from `backup_preview`
// (store scope, replica note, key note, the native save dialog line, Cancel /
// Back up now), the save dialog with the core's suggested name followed by
// `backup_store(path)`, the written state (success notice, size · ride count,
// file name, full path, Done), the cancelled dialog (nothing written, no
// error), the failed write with Retry / Cancel, the restore flow (the open
// dialog `pick_backup_file`, the document's facts from `restore_preview`, the
// destructive confirmation naming the fresh-instance rule, `restore_backup`
// with `confirmed: true` and the report), the newer-format refusal naming the
// version with the store untouched, closing by Done / Cancel / Escape / scrim
// / ✕ (the close action carries `restored`), the in-flight guards and the
// late-answer guards.
//
// The token lint scans this file (it sits under ui/src): no colour literal
// and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import {
  BackupFlow,
  BACKUP_FLOW_ACTIONS,
  backupDestinationLine,
  backupWrittenCause,
  formatBackupFileSize,
  normaliseBackupFlowMode,
  restoreFactsLine,
  restoreReportCause,
  restoreSkippedLine
} from "./BackupFlow";
import {
  setTransport,
  type BackupPreviewDto,
  type BackupResultDto,
  type RestorePreviewDto,
  type RestoreResultDto
} from "../ipc";

const flush = async (turns = 12): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  command: string;
  args: Record<string, unknown>;
}

type Handler = (args: Record<string, unknown>) => unknown;

const PREVIEW: BackupPreviewDto = {
  suggestedFileName: "statsbiker-backup-20261224-223000.json"
};
const CHOICE = "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json";
const SOURCE = "/home/athlete/Backups/statsbiker-backup-20261218-090000.json";

function backupResult(overrides: Partial<BackupResultDto> = {}): BackupResultDto {
  return {
    fileName: "statsbiker-backup-20261224-223000.json",
    byteCount: 4128768,
    rideCount: 47,
    place: CHOICE,
    ...overrides
  };
}

function restoreFacts(overrides: Partial<RestorePreviewDto> = {}): RestorePreviewDto {
  return { formatVersion: 2, rides: 47, ...overrides };
}

function restoreReport(overrides: Partial<RestoreResultDto> = {}): RestoreResultDto {
  return {
    formatVersion: 2,
    rides: 47,
    templates: 8,
    settings: true,
    skippedOperational: 0,
    ...overrides
  };
}

const NEWER_ERROR = {
  message:
    "backup format version 3 is not supported by this app (it reads format version 2) — update the app if the file is newer",
  retryable: false
};

function installTransport(overrides: Record<string, Handler> = {}): Call[] {
  const calls: Call[] = [];
  const handlers: Record<string, Handler> = {
    backup_preview: () => PREVIEW,
    pick_export_destination: () => CHOICE,
    backup_store: () => backupResult(),
    pick_backup_file: () => SOURCE,
    restore_preview: () => restoreFacts(),
    restore_backup: () => restoreReport(),
    ...overrides
  };
  setTransport((command, args) => {
    const record = (args ?? {}) as Record<string, unknown>;
    calls.push({ command, args: record });
    const handler = handlers[command];
    if (handler === undefined) return Promise.reject(new Error(`no stub for ${command}`));
    return Promise.resolve().then(() => handler(record));
  });
  return calls;
}

function listener(): Array<Record<string, unknown>> {
  const events: Array<Record<string, unknown>> = [];
  document.body.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail === "object" && detail !== null) {
      events.push(detail as Record<string, unknown>);
    }
  });
  return events;
}

function createFlow(mode?: "backup" | "restore"): BackupFlow {
  const flow = document.createElement("sb-backup-flow") as BackupFlow;
  if (mode !== undefined) flow.setAttribute("mode", mode);
  document.body.appendChild(flow);
  return flow;
}

function q<T extends HTMLElement = HTMLElement>(flow: BackupFlow, selector: string): T {
  const node = flow.querySelector<T>(selector);
  if (node === null) throw new Error(`missing ${selector}`);
  return node;
}

function notice(flow: BackupFlow): HTMLElement {
  return q(flow, "sb-notice");
}

/**
 * Dispatch an `sb-action` from an inner element so the flow's own
 * `event.target === this` re-emit guard does not swallow it (the contract
 * buttons emit that way).
 */
function emitInner(flow: BackupFlow, detail: unknown): void {
  const card = q(flow, ".sb-backup-flow__card");
  card.dispatchEvent(new CustomEvent("sb-action", { bubbles: true, detail }));
}

function text(flow: BackupFlow): string {
  return flow.textContent ?? "";
}

beforeEach(() => {
  setTransport(null);
});

afterEach(() => {
  setTransport(null);
  document.body.replaceChildren();
});

describe("backup flow helpers (UI-44)", () => {
  it("normalises the mode word and formats the file size and report lines", () => {
    expect(normaliseBackupFlowMode("restore")).toBe("restore");
    expect(normaliseBackupFlowMode(" RESTORE ")).toBe("restore");
    expect(normaliseBackupFlowMode("backup")).toBe("backup");
    expect(normaliseBackupFlowMode(null)).toBe("backup");
    expect(normaliseBackupFlowMode("")).toBe("backup");

    expect(formatBackupFileSize(4128768)).toBe("3.9 MB");
    expect(formatBackupFileSize(500_000)).toBe("488 KB");
    expect(formatBackupFileSize(129_000_000_0)).toBe("1.2 GB");
    expect(formatBackupFileSize(12)).toBe("1 KB");
    expect(formatBackupFileSize(0)).toBe("1 KB");
    expect(formatBackupFileSize(Number.NaN)).toBe("1 KB");

    expect(backupWrittenCause(backupResult())).toBe("3.9 MB · 47 rides");
    expect(backupDestinationLine("statsbiker-backup-x.json")).toBe(
      "Native save dialog · statsbiker-backup-x.json"
    );
    expect(restoreFactsLine(restoreFacts())).toBe("Format version 2 · 47 rides");
    expect(restoreFactsLine(restoreFacts({ formatVersion: 1, rides: 3 }))).toBe(
      "Format version 1 · 3 rides"
    );
    expect(restoreReportCause(restoreReport())).toBe("Format version 2 · 47 rides · 8 templates");
    expect(restoreSkippedLine(restoreReport())).toBe("");
    expect(restoreSkippedLine(restoreReport({ skippedOperational: 3 }))).toBe(
      "3 operational rows skipped"
    );
    expect(
      restoreSkippedLine(restoreReport({ skippedOperational: Number.NaN as unknown as number }))
    ).toBe("");
  });
});

describe("BackupFlow — backup mode", () => {
  it("reads backup_preview on connect and renders the store scope, the notes and the dialog line", async () => {
    let releasePreview!: (value: BackupPreviewDto) => void;
    const calls = installTransport({
      backup_preview: () =>
        new Promise<BackupPreviewDto>((resolve) => {
          releasePreview = resolve;
        })
    });
    const flow = createFlow();
    // The first render runs before the preview answers: the primary action is
    // disabled while the suggested name is unknown.
    for (let i = 0; i < 6; i += 1) await Promise.resolve();
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__backup")?.getAttribute("disabled")).toBe(
      ""
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__destination")?.hidden).toBe(true);
    expect(flow.getAttribute("aria-busy")).toBe("true");

    releasePreview(PREVIEW);
    await flush();

    expect(calls.filter((call) => call.command === "backup_preview")).toHaveLength(1);
    expect(flow.getAttribute("data-mode")).toBe("backup");
    expect(flow.getAttribute("data-state")).toBe("choose");
    expect(flow.querySelector(".sb-backup-flow__title")?.textContent).toBe(
      t("screens.backupFlow.backup.title")
    );
    expect(text(flow)).toContain(t("screens.backupFlow.backup.lead"));
    expect(text(flow)).toContain(t("screens.backupFlow.backup.replica"));
    expect(text(flow)).toContain(t("screens.backupFlow.backup.key"));
    expect(flow.querySelector(".sb-backup-flow__destination")?.textContent).toBe(
      "Native save dialog · statsbiker-backup-20261224-223000.json"
    );
    expect(text(flow)).not.toContain("%");
    expect(text(flow).toLowerCase()).not.toContain("share");
    expect(text(flow).toLowerCase()).not.toContain("show in folder");
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__backup")?.getAttribute("label")).toBe(
      "Back up now"
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__backup")?.getAttribute("disabled")).toBe(
      null
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__cancel")?.getAttribute("label")).toBe(
      "Cancel"
    );
  });

  it("opens the save dialog with the core's suggested name, then backs up only with the returned path", async () => {
    const calls = installTransport({
      backup_store: (args) =>
        backupResult({
          fileName: "my-backup.json",
          place: String(args.destinationPath).replace("statsbiker-backup-20261224-223000", "my-backup")
        })
    });
    const events = listener();
    const flow = createFlow();
    await flush();

    q(flow, ".sb-backup-flow__backup").click();
    await flush();

    const afterPreview = calls.filter((call) => call.command !== "backup_preview");
    expect(afterPreview).toEqual([
      {
        command: "pick_export_destination",
        args: { suggestedFileName: "statsbiker-backup-20261224-223000.json" }
      },
      { command: "backup_store", args: { destinationPath: CHOICE } }
    ]);

    expect(flow.getAttribute("data-state")).toBe("written");
    expect(flow.getAttribute("data-mode")).toBe("backup");
    const noticeEl = notice(flow);
    expect(noticeEl.getAttribute("tone")).toBe("success");
    expect(noticeEl.getAttribute("label")).toBe("Backup written");
    expect(noticeEl.getAttribute("cause")).toBe("3.9 MB · 47 rides");
    expect(flow.querySelector(".sb-backup-flow__file-name")?.textContent).toBe("my-backup.json");
    expect(flow.querySelector(".sb-backup-flow__place")?.textContent).toBe(
      "/home/athlete/Downloads/my-backup.json"
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__done")?.getAttribute("label")).toBe(
      "Done"
    );
    expect(flow.result?.rideCount).toBe(47);

    // Done closes the flow: the close action bubbles with `restored: false`
    // and the element removes itself.
    q(flow, ".sb-backup-flow__done").click();
    await flush();
    expect(flow.isConnected).toBe(false);
    expect(events).toContainEqual({ name: BACKUP_FLOW_ACTIONS.close, restored: false });
  });

  it("returns to the choice state when the save dialog is cancelled, writing nothing and showing no error", async () => {
    const calls = installTransport({ pick_export_destination: () => null });
    const flow = createFlow();
    await flush();

    q(flow, ".sb-backup-flow__backup").click();
    await flush();

    expect(calls.some((call) => call.command === "backup_store")).toBe(false);
    expect(flow.isConnected).toBe(true);
    expect(flow.getAttribute("data-state")).toBe("choose");
    expect(flow.querySelector("sb-notice")).toBeNull();
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__backup")?.getAttribute("disabled")).toBe(
      null
    );
  });

  it("renders the failed write with the reason and the reassurance, and Retry re-opens the dialog with the same name", async () => {
    let attempts = 0;
    const calls = installTransport({
      backup_store: () => {
        attempts += 1;
        if (attempts === 1) throw { message: "disk full", retryable: false };
        return backupResult();
      }
    });
    const flow = createFlow();
    await flush();

    q(flow, ".sb-backup-flow__backup").click();
    await flush();

    expect(flow.getAttribute("data-state")).toBe("failed");
    const noticeEl = notice(flow);
    expect(noticeEl.getAttribute("tone")).toBe("danger");
    expect(noticeEl.getAttribute("label")).toBe("Could not write the backup");
    expect(noticeEl.getAttribute("cause")).toBe("disk full");
    expect(flow.querySelector(".sb-backup-flow__reassurance")?.textContent).toBe(
      "Nothing was written · the store is unchanged"
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__retry")?.getAttribute("label")).toBe(
      "Retry"
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__cancel")?.getAttribute("label")).toBe(
      "Cancel"
    );
    expect(flow.result).toBeNull();

    q(flow, ".sb-backup-flow__retry").click();
    await flush();

    expect(calls.filter((call) => call.command === "pick_export_destination")).toEqual([
      {
        command: "pick_export_destination",
        args: { suggestedFileName: "statsbiker-backup-20261224-223000.json" }
      },
      {
        command: "pick_export_destination",
        args: { suggestedFileName: "statsbiker-backup-20261224-223000.json" }
      }
    ]);
    expect(flow.getAttribute("data-state")).toBe("written");
    expect(notice(flow).getAttribute("tone")).toBe("success");
  });

  it("renders a failed backup_preview read as the failed state and Retry re-reads the preview before any dialog", async () => {
    let attempts = 0;
    const calls = installTransport({
      backup_preview: () => {
        attempts += 1;
        if (attempts === 1) throw { message: "clock unavailable", retryable: false };
        return PREVIEW;
      }
    });
    const flow = createFlow();
    await flush();

    expect(flow.getAttribute("data-state")).toBe("failed");
    expect(notice(flow).getAttribute("label")).toBe("Could not write the backup");
    expect(notice(flow).getAttribute("cause")).toBe("clock unavailable");
    expect(calls.some((call) => call.command === "pick_export_destination")).toBe(false);

    q(flow, ".sb-backup-flow__retry").click();
    await flush();

    expect(calls.filter((call) => call.command === "backup_preview")).toHaveLength(2);
    expect(calls.some((call) => call.command === "pick_export_destination")).toBe(false);
    expect(flow.getAttribute("data-state")).toBe("choose");
    expect(flow.querySelector(".sb-backup-flow__destination")?.textContent).toBe(
      "Native save dialog · statsbiker-backup-20261224-223000.json"
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__backup")?.getAttribute("disabled")).toBe(
      null
    );
  });

  it("keeps the action disabled and issues one dialog call while the dialog or the write is in flight", async () => {
    let releasePick!: (value: string | null) => void;
    const calls = installTransport({
      pick_export_destination: () =>
        new Promise<string | null>((resolve) => {
          releasePick = resolve;
        })
    });
    const flow = createFlow();
    await flush();

    const submit = q(flow, ".sb-backup-flow__backup");
    submit.click();
    await flush();
    expect(flow.busy).toBe(true);
    expect(flow.getAttribute("aria-busy")).toBe("true");
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__backup")?.getAttribute("disabled")).toBe(
      ""
    );
    // A second press and a Cancel / Escape while busy issue nothing.
    flow.querySelector<HTMLElement>(".sb-backup-flow__backup")?.click();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    q(flow, ".sb-backup-flow__cancel").click();
    await flush();
    expect(calls.filter((call) => call.command === "pick_export_destination")).toHaveLength(1);
    expect(flow.isConnected).toBe(true);
    expect(flow.getAttribute("data-state")).toBe("choose");

    releasePick(CHOICE);
    await flush();
    expect(flow.getAttribute("data-state")).toBe("written");
    expect(flow.busy).toBe(false);
  });

  it("drops a late answer after the flow was removed", async () => {
    let releasePick!: (value: string | null) => void;
    const calls = installTransport({
      pick_export_destination: () =>
        new Promise<string | null>((resolve) => {
          releasePick = resolve;
        })
    });
    const flow = createFlow();
    await flush();
    q(flow, ".sb-backup-flow__backup").click();
    await flush();
    flow.remove();
    releasePick(CHOICE);
    await flush();
    expect(calls.some((call) => call.command === "backup_store")).toBe(false);
    expect(flow.getAttribute("data-state")).toBe("choose");
  });

  it("closes without writing on Cancel, Escape and the scrim, and a second Escape listener is dropped with the element", async () => {
    const events = listener();
    const calls = installTransport();
    const flow = createFlow();
    await flush();

    q(flow, ".sb-backup-flow__cancel").click();
    await flush();
    expect(flow.isConnected).toBe(false);
    expect(events.filter((event) => event.name === BACKUP_FLOW_ACTIONS.close)).toHaveLength(1);

    // Escape on a mounted flow closes it; after removal the listener is gone.
    const second = createFlow();
    await flush();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await flush();
    expect(second.isConnected).toBe(false);
    // Escape with no flow connected emits no further close.
    const before = events.length;
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(events.length).toBe(before);
    // A non-Escape key is ignored.
    const third = createFlow();
    await flush();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }));
    await flush();
    expect(third.isConnected).toBe(true);

    q(third, ".sb-backup-flow__scrim").click();
    await flush();
    expect(third.isConnected).toBe(false);
    expect(calls.some((call) => call.command === "backup_store")).toBe(false);
  });

  it("closes from the ✕ control", async () => {
    installTransport();
    const flow = createFlow();
    await flush();
    q(flow, ".sb-backup-flow__close").click();
    await flush();
    expect(flow.isConnected).toBe(false);
  });
});

describe("BackupFlow — restore mode", () => {
  it("renders the choose state with the fresh-instance rule and offers Cancel and Choose file…", async () => {
    const calls = installTransport();
    const flow = createFlow("restore");
    await flush();

    expect(calls).toEqual([]);
    expect(flow.getAttribute("data-mode")).toBe("restore");
    expect(flow.getAttribute("data-state")).toBe("choose");
    expect(flow.querySelector(".sb-backup-flow__title")?.textContent).toBe(
      t("screens.backupFlow.restore.title")
    );
    expect(text(flow)).toContain("the store must hold no rides");
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__choose")?.getAttribute("label")).toBe(
      "Choose file…"
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__cancel")?.getAttribute("label")).toBe(
      "Cancel"
    );
    expect(flow.querySelector("sb-notice")).toBeNull();
  });

  it("reads nothing when the open dialog is cancelled, and stays in the choose state", async () => {
    const calls = installTransport({ pick_backup_file: () => null });
    const flow = createFlow("restore");
    await flush();

    q(flow, ".sb-backup-flow__choose").click();
    await flush();

    expect(calls).toEqual([{ command: "pick_backup_file", args: {} }]);
    expect(flow.getAttribute("data-state")).toBe("choose");
    expect(flow.querySelector("sb-notice")).toBeNull();
  });

  it("reads the document's facts, renders the destructive confirmation naming the fresh-instance rule, and restores only on confirm", async () => {
    const calls = installTransport();
    const events = listener();
    const flow = createFlow("restore");
    await flush();

    q(flow, ".sb-backup-flow__choose").click();
    await flush();

    expect(calls).toEqual([
      { command: "pick_backup_file", args: {} },
      { command: "restore_preview", args: { sourcePath: SOURCE } }
    ]);
    expect(flow.getAttribute("data-state")).toBe("confirm");
    expect(flow.querySelector(".sb-backup-flow__source")?.textContent).toBe(SOURCE);
    expect(flow.querySelector(".sb-backup-flow__facts")?.textContent).toBe(
      "Format version 2 · 47 rides"
    );
    expect(flow.querySelector(".sb-backup-flow__rule-text")?.textContent).toBe(
      "Into a fresh instance, not merged into this store."
    );
    expect(text(flow)).toContain("Same ride IDs and summaries; samples spot-checked.");
    expect(flow.querySelector(".sb-backup-flow__destructive")?.textContent).toContain(
      "a store that already holds rides is refused"
    );
    expect(text(flow)).toContain(t("screens.backupFlow.restore.confirm.key"));
    // Nothing is restored before the confirmation.
    expect(calls.some((call) => call.command === "restore_backup")).toBe(false);

    q(flow, ".sb-backup-flow__restore").click();
    await flush();

    expect(calls.filter((call) => call.command === "restore_backup")).toEqual([
      { command: "restore_backup", args: { sourcePath: SOURCE, confirmed: true } }
    ]);
    expect(flow.getAttribute("data-state")).toBe("written");
    const noticeEl = notice(flow);
    expect(noticeEl.getAttribute("tone")).toBe("success");
    expect(noticeEl.getAttribute("label")).toBe("Backup restored");
    expect(noticeEl.getAttribute("cause")).toBe("Format version 2 · 47 rides · 8 templates");
    expect(flow.querySelector(".sb-backup-flow__report-settings")?.textContent).toBe(
      "Store settings restored"
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__report-skipped")?.hidden).toBe(true);
    expect(flow.querySelector(".sb-backup-flow__place")?.textContent).toBe(SOURCE);
    expect(flow.report?.templates).toBe(8);

    // The close after a successful restore carries `restored: true`.
    q(flow, ".sb-backup-flow__done").click();
    await flush();
    expect(flow.isConnected).toBe(false);
    expect(events).toContainEqual({ name: BACKUP_FLOW_ACTIONS.close, restored: true });
  });

  it("renders the report's settings and skipped lines for a document without settings and with skipped rows", async () => {
    installTransport({
      restore_preview: () => restoreFacts({ formatVersion: 1, rides: 3 }),
      restore_backup: () =>
        restoreReport({ formatVersion: 1, rides: 3, templates: 0, settings: false, skippedOperational: 3 })
    });
    const flow = createFlow("restore");
    await flush();
    q(flow, ".sb-backup-flow__choose").click();
    await flush();
    expect(flow.querySelector(".sb-backup-flow__facts")?.textContent).toBe(
      "Format version 1 · 3 rides"
    );
    q(flow, ".sb-backup-flow__restore").click();
    await flush();
    expect(notice(flow).getAttribute("cause")).toBe("Format version 1 · 3 rides · 0 templates");
    expect(flow.querySelector(".sb-backup-flow__report-settings")?.textContent).toBe(
      "No store settings in the file"
    );
    const skipped = q(flow, ".sb-backup-flow__report-skipped");
    expect(skipped.hidden).toBe(false);
    expect(skipped.textContent).toBe("3 operational rows skipped");
  });

  it("renders the refusal naming the version for a newer-format document, leaves the store untouched and offers another file", async () => {
    let newer = true;
    const calls = installTransport({
      pick_backup_file: () => "/home/athlete/Backups/newer.json",
      restore_preview: () => {
        if (newer) throw NEWER_ERROR;
        return restoreFacts();
      }
    });
    const flow = createFlow("restore");
    await flush();
    q(flow, ".sb-backup-flow__choose").click();
    await flush();

    expect(calls).toEqual([
      { command: "pick_backup_file", args: {} },
      { command: "restore_preview", args: { sourcePath: "/home/athlete/Backups/newer.json" } }
    ]);
    expect(flow.getAttribute("data-state")).toBe("failed");
    const noticeEl = notice(flow);
    expect(noticeEl.getAttribute("tone")).toBe("danger");
    expect(noticeEl.getAttribute("label")).toBe("Could not read that backup");
    expect(noticeEl.getAttribute("cause")).toContain("format version 3");
    expect(noticeEl.getAttribute("cause")).toContain("format version 2");
    expect(text(flow)).toContain("Nothing was written · the store is unchanged");
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__choose-again")?.getAttribute("label")).toBe(
      "Choose another file…"
    );
    expect(calls.some((call) => call.command === "restore_backup")).toBe(false);
    // The store is untouched: no restore call was made and none is offered
    // from the refusal (only another file or Cancel).
    expect(flow.querySelector(".sb-backup-flow__retry")).toBeNull();

    // `Choose another file…` re-opens the dialog directly; a readable file
    // then reaches the confirmation.
    newer = false;
    q(flow, ".sb-backup-flow__choose-again").click();
    await flush();
    expect(calls.filter((call) => call.command === "pick_backup_file")).toHaveLength(2);
    expect(calls.some((call) => call.command === "restore_backup")).toBe(false);
    expect(flow.getAttribute("data-state")).toBe("confirm");
  });

  it("renders the core's refusal when the restore itself fails and Retry re-calls restore_backup with the same path", async () => {
    let attempts = 0;
    const calls = installTransport({
      restore_backup: () => {
        attempts += 1;
        if (attempts === 1)
          throw {
            message: "restore is into a fresh instance only: the open data directory already holds 3 ride(s)",
            retryable: false
          };
        return restoreReport();
      }
    });
    const flow = createFlow("restore");
    await flush();
    q(flow, ".sb-backup-flow__choose").click();
    await flush();
    q(flow, ".sb-backup-flow__restore").click();
    await flush();

    expect(flow.getAttribute("data-state")).toBe("failed");
    const noticeEl = notice(flow);
    expect(noticeEl.getAttribute("tone")).toBe("danger");
    expect(noticeEl.getAttribute("label")).toBe("Could not restore the backup");
    expect(noticeEl.getAttribute("cause")).toContain("fresh instance only");
    expect(flow.querySelector(".sb-backup-flow__reassurance")?.textContent).toBe(
      "Nothing was written · the store is unchanged"
    );
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__retry")?.getAttribute("label")).toBe(
      "Retry"
    );

    q(flow, ".sb-backup-flow__retry").click();
    await flush();

    expect(calls.filter((call) => call.command === "restore_backup")).toEqual([
      { command: "restore_backup", args: { sourcePath: SOURCE, confirmed: true } },
      { command: "restore_backup", args: { sourcePath: SOURCE, confirmed: true } }
    ]);
    expect(flow.getAttribute("data-state")).toBe("written");
  });

  it("stays in the choose state and opens one dialog at a time while the picker is in flight", async () => {
    let releasePick!: (value: string | null) => void;
    const calls = installTransport({
      pick_backup_file: () =>
        new Promise<string | null>((resolve) => {
          releasePick = resolve;
        })
    });
    const flow = createFlow("restore");
    await flush();
    q(flow, ".sb-backup-flow__choose").click();
    await flush();
    expect(flow.busy).toBe(true);
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__choose")?.getAttribute("disabled")).toBe(
      ""
    );
    flow.querySelector<HTMLElement>(".sb-backup-flow__choose")?.click();
    await flush();
    expect(calls.filter((call) => call.command === "pick_backup_file")).toHaveLength(1);

    releasePick(SOURCE);
    await flush();
    expect(flow.getAttribute("data-state")).toBe("confirm");
    expect(flow.busy).toBe(false);
  });

  it("resets the flow when the mode changes and loads the backup preview for backup mode", async () => {
    const calls = installTransport();
    const flow = createFlow("restore");
    await flush();
    q(flow, ".sb-backup-flow__choose").click();
    await flush();
    expect(flow.getAttribute("data-state")).toBe("confirm");

    // restore -> backup: the state resets and backup_preview is read.
    flow.mode = "backup";
    await flush();
    expect(flow.getAttribute("data-mode")).toBe("backup");
    expect(flow.getAttribute("data-state")).toBe("choose");
    expect(calls.filter((call) => call.command === "backup_preview")).toHaveLength(1);
    expect(flow.querySelector<HTMLElement>(".sb-backup-flow__backup")?.getAttribute("disabled")).toBe(
      null
    );

    // backup -> restore: the facts are dropped and the choose state renders.
    flow.mode = "restore";
    await flush();
    expect(flow.getAttribute("data-mode")).toBe("restore");
    expect(flow.getAttribute("data-state")).toBe("choose");
    expect(flow.querySelector(".sb-backup-flow__facts")).toBeNull();

    // An unchanged mode is a no-op.
    const before = calls.length;
    flow.mode = "restore";
    await flush();
    expect(calls.length).toBe(before);
  });

  it("drops a late restore_preview answer after the element was removed", async () => {
    let releaseFacts!: (value: RestorePreviewDto) => void;
    const calls = installTransport({
      restore_preview: () =>
        new Promise<RestorePreviewDto>((resolve) => {
          releaseFacts = resolve;
        })
    });
    const flow = createFlow("restore");
    await flush();
    q(flow, ".sb-backup-flow__choose").click();
    await flush();
    flow.remove();
    releaseFacts(restoreFacts());
    await flush();
    expect(flow.getAttribute("data-state")).toBe("choose");
    expect(calls.some((call) => call.command === "restore_backup")).toBe(false);
  });

  it("drops a late restore_backup answer after the element was removed", async () => {
    let releaseReport!: (value: RestoreResultDto) => void;
    installTransport({
      restore_backup: () =>
        new Promise<RestoreResultDto>((resolve) => {
          releaseReport = resolve;
        })
    });
    const flow = createFlow("restore");
    await flush();
    q(flow, ".sb-backup-flow__choose").click();
    await flush();
    q(flow, ".sb-backup-flow__restore").click();
    await flush();
    flow.remove();
    releaseReport(restoreReport());
    await flush();
    expect(flow.getAttribute("data-state")).toBe("confirm");
    expect(flow.report).toBeNull();
  });

  it("ignores an unknown action detail and a bare action without a name", async () => {
    installTransport();
    const flow = createFlow();
    await flush();
    emitInner(flow, { name: "somethingElse" });
    emitInner(flow, null);
    emitInner(flow, undefined);
    await flush();
    expect(flow.isConnected).toBe(true);
    expect(flow.getAttribute("data-state")).toBe("choose");
  });

  it("guards the restore and backup actions dispatched while nothing is loaded or while a call is in flight", async () => {
    // Restore: the destructive action in the choose state has no facts yet and
    // lands back in the choose state without a restore call.
    const restoreCalls = installTransport();
    const restore = createFlow("restore");
    await flush();
    emitInner(restore, { name: BACKUP_FLOW_ACTIONS.restore });
    await flush();
    expect(restore.getAttribute("data-state")).toBe("choose");
    expect(restoreCalls.some((call) => call.command === "restore_backup")).toBe(false);

    // Backup: the backup action while the preview is still pending re-reads the
    // preview and never opens the dialog.
    let releasePreview!: (value: BackupPreviewDto) => void;
    let previewCalls = 0;
    const backupCalls = installTransport({
      backup_preview: () => {
        previewCalls += 1;
        if (previewCalls === 1) {
          return new Promise<BackupPreviewDto>((resolve) => {
            releasePreview = resolve;
          });
        }
        return PREVIEW;
      }
    });
    const backup = createFlow();
    for (let i = 0; i < 6; i += 1) await Promise.resolve();
    emitInner(backup, { name: BACKUP_FLOW_ACTIONS.backup });
    await flush();
    expect(previewCalls).toBe(2);
    expect(backupCalls.some((call) => call.command === "pick_export_destination")).toBe(false);
    expect(backup.getAttribute("data-state")).toBe("choose");
    releasePreview(PREVIEW);
    await flush();

    // The busy guards: a synthetic action while a call is pending issues nothing.
    let releasePick!: (value: string | null) => void;
    const busyCalls = installTransport({
      pick_export_destination: () =>
        new Promise<string | null>((resolve) => {
          releasePick = resolve;
        })
    });
    q(backup, ".sb-backup-flow__backup").click();
    await flush();
    emitInner(backup, { name: BACKUP_FLOW_ACTIONS.backup });
    emitInner(backup, { name: BACKUP_FLOW_ACTIONS.retry });
    await flush();
    expect(busyCalls.filter((call) => call.command === "pick_export_destination")).toHaveLength(1);
    releasePick(null);
    await flush();
    expect(backup.getAttribute("data-state")).toBe("choose");

    let releaseSource!: (value: string | null) => void;
    const sourceCalls = installTransport({
      pick_backup_file: () =>
        new Promise<string | null>((resolve) => {
          releaseSource = resolve;
        })
    });
    const second = createFlow("restore");
    await flush();
    q(second, ".sb-backup-flow__choose").click();
    await flush();
    emitInner(second, { name: BACKUP_FLOW_ACTIONS.chooseFile });
    await flush();
    expect(sourceCalls.filter((call) => call.command === "pick_backup_file")).toHaveLength(1);
    releaseSource(null);
    await flush();
    expect(second.getAttribute("data-state")).toBe("choose");

    let releaseRestore!: (value: RestoreResultDto) => void;
    const confirmCalls = installTransport({
      restore_backup: () =>
        new Promise<RestoreResultDto>((resolve) => {
          releaseRestore = resolve;
        })
    });
    const third = createFlow("restore");
    await flush();
    q(third, ".sb-backup-flow__choose").click();
    await flush();
    q(third, ".sb-backup-flow__restore").click();
    await flush();
    emitInner(third, { name: BACKUP_FLOW_ACTIONS.restore });
    emitInner(third, { name: BACKUP_FLOW_ACTIONS.retry });
    await flush();
    expect(confirmCalls.filter((call) => call.command === "restore_backup")).toHaveLength(1);
    releaseRestore(restoreReport());
    await flush();
    expect(third.getAttribute("data-state")).toBe("written");
  });

  it("drops every late answer after the flow was removed and supersedes an older preview read", async () => {
    // Late preview success and error.
    let releasePreview: (value: BackupPreviewDto) => void = () => {};
    let failPreview: (error: unknown) => void = () => {};
    let mode = 0;
    installTransport({
      backup_preview: () => {
        mode += 1;
        return new Promise<BackupPreviewDto>((resolve, reject) => {
          if (mode === 1) releasePreview = resolve;
          else if (mode === 2) failPreview = reject;
          else resolve(PREVIEW);
        });
      }
    });
    const pending = createFlow();
    for (let i = 0; i < 6; i += 1) await Promise.resolve();
    pending.remove();
    releasePreview(PREVIEW);
    await flush();
    expect(pending.getAttribute("data-state")).toBe("choose");

    const failing = createFlow();
    for (let i = 0; i < 6; i += 1) await Promise.resolve();
    failing.remove();
    failPreview({ message: "late", retryable: false });
    await flush();
    expect(failing.getAttribute("data-state")).toBe("choose");

    // A second preview read supersedes an older pending one.
    let releaseFirst!: (value: BackupPreviewDto) => void;
    let calls = 0;
    const superseded = installTransport({
      backup_preview: () => {
        calls += 1;
        if (calls === 1) {
          return new Promise<BackupPreviewDto>((resolve) => {
            releaseFirst = resolve;
          });
        }
        return { suggestedFileName: "statsbiker-backup-second.json" };
      }
    });
    const flow = createFlow();
    for (let i = 0; i < 6; i += 1) await Promise.resolve();
    flow.mode = "restore";
    await flush();
    flow.mode = "backup";
    await flush();
    releaseFirst({ suggestedFileName: "statsbiker-backup-first.json" });
    await flush();
    expect(flow.querySelector(".sb-backup-flow__destination")?.textContent).toBe(
      "Native save dialog · statsbiker-backup-second.json"
    );
    expect(superseded.filter((call) => call.command === "backup_preview")).toHaveLength(2);

    // Late answers after the flow was removed: after backup_store, after
    // pick_backup_file, after restore_preview and after restore_backup.
    let releaseBackup!: (value: BackupResultDto) => void;
    installTransport({
      backup_store: () =>
        new Promise<BackupResultDto>((resolve) => {
          releaseBackup = resolve;
        })
    });
    const back = createFlow();
    await flush();
    q(back, ".sb-backup-flow__backup").click();
    await flush();
    back.remove();
    releaseBackup(backupResult());
    await flush();
    expect(back.getAttribute("data-state")).toBe("choose");
    expect(back.result).toBeNull();

    let releaseSource!: (value: string | null) => void;
    installTransport({
      pick_backup_file: () =>
        new Promise<string | null>((resolve) => {
          releaseSource = resolve;
        })
    });
    const picker = createFlow("restore");
    await flush();
    q(picker, ".sb-backup-flow__choose").click();
    await flush();
    picker.remove();
    releaseSource(SOURCE);
    await flush();
    expect(picker.getAttribute("data-state")).toBe("choose");

    let releaseFacts!: (value: RestorePreviewDto) => void;
    const previewCalls: Call[] = installTransport({
      restore_preview: () =>
        new Promise<RestorePreviewDto>((resolve) => {
          releaseFacts = resolve;
        })
    });
    const reader = createFlow("restore");
    await flush();
    q(reader, ".sb-backup-flow__choose").click();
    await flush();
    reader.remove();
    releaseFacts(restoreFacts());
    await flush();
    expect(reader.getAttribute("data-state")).toBe("choose");
    expect(previewCalls.some((call) => call.command === "restore_backup")).toBe(false);

    // Late failures after the flow was removed: a rejected backup write, a
    // rejected facts read and a rejected restore.
    let failBackup!: (error: unknown) => void;
    installTransport({
      backup_store: () =>
        new Promise<BackupResultDto>((_resolve, reject) => {
          failBackup = reject;
        })
    });
    const writeFail = createFlow();
    await flush();
    q(writeFail, ".sb-backup-flow__backup").click();
    await flush();
    writeFail.remove();
    failBackup({ message: "disk full", retryable: false });
    await flush();
    expect(writeFail.getAttribute("data-state")).toBe("choose");

    let failFacts!: (error: unknown) => void;
    installTransport({
      restore_preview: () =>
        new Promise<RestorePreviewDto>((_resolve, reject) => {
          failFacts = reject;
        })
    });
    const readFail = createFlow("restore");
    await flush();
    q(readFail, ".sb-backup-flow__choose").click();
    await flush();
    readFail.remove();
    failFacts({ message: "late read failure", retryable: false });
    await flush();
    expect(readFail.getAttribute("data-state")).toBe("choose");

    let failRestore!: (error: unknown) => void;
    installTransport({
      restore_backup: () =>
        new Promise<RestoreResultDto>((_resolve, reject) => {
          failRestore = reject;
        })
    });
    const restoreFail = createFlow("restore");
    await flush();
    q(restoreFail, ".sb-backup-flow__choose").click();
    await flush();
    q(restoreFail, ".sb-backup-flow__restore").click();
    await flush();
    restoreFail.remove();
    failRestore({ message: "late restore failure", retryable: false });
    await flush();
    expect(restoreFail.getAttribute("data-state")).toBe("confirm");
  });
});
