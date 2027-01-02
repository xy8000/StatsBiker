// <sb-screen-error-reports> DOM tests (PLT-25, DSN-09 Error reports section,
// approved 2026-12-26): the screen over a scripted transport — empty state,
// one report, many reports with selection, Copy, Export one / Export all
// through the save dialog and `export_error_reports`, Delete all behind the
// confirmation, the read error with Retry, the wide two-column composition,
// and the Diagnostics entry row `Error reports · <count>`.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type DiagnosticsReportDto,
  type ErrorReportDto,
  type Transport
} from "../ipc";
import {
  ERROR_REPORTS_ACTIONS,
  ScreenErrorReports,
  errorReportKindLabel,
  errorReportMessage,
  errorReportTimeText,
  errorReportsExportName,
  errorReportsWrittenText
} from "./ErrorReports";
import * as ErrorReports from "./ErrorReports";
import * as Diagnostics from "./Diagnostics";
import type { ScreenContext } from "./screen";

const flush = async (turns = 40): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

type Override = (args?: Record<string, unknown>) => unknown;

interface Mounted {
  readonly root: HTMLElement;
  readonly screen: ScreenErrorReports;
  readonly calls: Call[];
}

function report(
  fileName: string,
  kind: string,
  timestampMs: number | null,
  text: string
): ErrorReportDto {
  return { fileName, kind, timestampMs, text };
}

const PANIC = report(
  "rust-panic-1798284737000.txt",
  "rust-panic",
  1798284737000,
  "kind: rust-panic\ntimestamp: 1798284737000\nthread: main\nmessage: boom\n"
);
const LAUNCH = report(
  "launch.log",
  "launch",
  1798284700000,
  "1798284700000 launch pid=4242 version=0.1.19\n"
);
const ANDROID = report(
  "android-1798284730000-main.txt",
  "android-crash",
  1798284730000,
  "kind: android-crash\ntimestamp: 1798284730000\nexception: java.lang.UnsatisfiedLinkError\nmessage: dlopen failed\n"
);

const EXPORT_ANSWER: DiagnosticsReportDto = {
  format: "text",
  fileName: "statsbiker-error-reports-20261226-123200.txt",
  byteCount: 420,
  place: "/home/athlete/Downloads/statsbiker-error-reports-20261226-123200.txt"
};

async function mountScreen(
  overrides: Record<string, Override> = {},
  wide = false,
  standalone = false
): Promise<Mounted> {
  const inner = createFixtureTransport("default");
  const calls: Call[] = [];
  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    const override = overrides[command];
    if (override !== undefined) {
      try {
        return Promise.resolve(override(args));
      } catch (error: unknown) {
        return Promise.reject(error);
      }
    }
    return inner(command, args);
  };
  setTransport(transport);
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = {
    route: "errorReports",
    navigate: vi.fn() as ScreenContext["navigate"],
    wide,
    standalone
  };
  ErrorReports.mount(root, ctx);
  await flush();
  const screen = root.querySelector("sb-screen-error-reports") as ScreenErrorReports;
  return { root, screen, calls };
}

function rowButton(root: HTMLElement, index: number): HTMLButtonElement {
  const rows = root.querySelectorAll<HTMLButtonElement>(".sb-screen-error-reports__row");
  const row = rows[index];
  if (row === undefined) throw new Error(`no report row ${index}`);
  return row;
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("error report text helpers", () => {
  it("labels the four kinds and falls back to Report", () => {
    expect(errorReportKindLabel("launch")).toBe(t("screens.errorReports.kind.launch"));
    expect(errorReportKindLabel("android-crash")).toBe(t("screens.errorReports.kind.androidCrash"));
    expect(errorReportKindLabel("rust-panic")).toBe(t("screens.errorReports.kind.rustPanic"));
    expect(errorReportKindLabel("start-error")).toBe(t("screens.errorReports.kind.startError"));
    expect(errorReportKindLabel("kotlin-init")).toBe(t("screens.errorReports.kind.startError"));
    expect(errorReportKindLabel("unknown-kind")).toBe(t("screens.errorReports.kind.report"));
  });

  it("reads the one-line message from the report text", () => {
    expect(errorReportMessage(PANIC.text)).toBe("boom");
    expect(errorReportMessage(ANDROID.text)).toBe("dlopen failed");
    expect(errorReportMessage(LAUNCH.text)).toBe("1798284700000 launch pid=4242 version=0.1.19");
    expect(errorReportMessage("")).toBe("");
    expect(errorReportMessage("x".repeat(200))).toHaveLength(138);
  });

  /// PLT-25, issue 563: `launch.log` appends one line per process start, so a
  /// Launch row names the NEWEST start — the oldest line still in the file
  /// made the screen show a stale pid from an earlier process while the row's
  /// time already read the newest one.
  it("names the newest launch breadcrumb line for a Launch report, not the oldest", () => {
    const breadcrumb =
      "1798284700000 launch pid=16791 version=0.1.26\n" +
      "1798284737000 launch pid=22514 version=0.1.26\n";
    expect(errorReportMessage(breadcrumb, "launch")).toBe(
      "1798284737000 launch pid=22514 version=0.1.26"
    );
    // CRLF line ends and blank trailing lines do not hide the newest start.
    expect(
      errorReportMessage(
        "1798284700000 launch pid=1 version=0.1.26\r\n1798284737000 launch pid=2 version=0.1.26\r\n\r\n",
        "launch"
      )
    ).toBe("1798284737000 launch pid=2 version=0.1.26");
    // A one-line breadcrumb and an empty text read as before; a long line is
    // cut at the same 140-character row budget.
    expect(errorReportMessage(LAUNCH.text, "launch")).toBe(
      "1798284700000 launch pid=4242 version=0.1.19"
    );
    expect(errorReportMessage("", "launch")).toBe("");
    expect(errorReportMessage(`${"9".repeat(200)} launch pid=1 version=0.1.26\n`, "launch")).toHaveLength(
      138
    );
    // The other kinds keep their own rule (`message:` line, else first line).
    expect(errorReportMessage(PANIC.text, "rust-panic")).toBe("boom");
    expect(errorReportMessage(ANDROID.text, "android-crash")).toBe("dlopen failed");
  });

  it("formats the report time in local 24-hour time and names the missing one", () => {
    const stamp = new Date(2026, 11, 26, 12, 32, 0).getTime();
    expect(errorReportTimeText(stamp)).toBe("2026-12-26 12:32");
    expect(errorReportTimeText(null)).toBe(t("screens.errorReports.unknownTime"));
    expect(errorReportTimeText(undefined)).toBe(t("screens.errorReports.unknownTime"));
  });

  it("builds the suggested export file names and the written line", () => {
    const now = new Date(2026, 11, 26, 12, 32, 0);
    expect(errorReportsExportName(null, now)).toBe("statsbiker-error-reports-20261226-123200.txt");
    expect(errorReportsExportName("launch.log", now)).toBe(
      "statsbiker-error-report-20261226-123200.txt"
    );
    expect(errorReportsWrittenText(EXPORT_ANSWER)).toContain("Written");
    expect(errorReportsWrittenText(EXPORT_ANSWER)).toContain("420 B");
    expect(errorReportsWrittenText(EXPORT_ANSWER)).toContain(EXPORT_ANSWER.place);
  });
});

describe("the Error reports screen", () => {
  it("shows the honest empty state when no report exists", async () => {
    const { screen } = await mountScreen({ error_reports: () => ({ reports: [] }) });
    const empty = screen.querySelector<HTMLElement>(".sb-screen-error-reports__empty");
    expect(empty?.hidden).toBe(false);
    expect(screen.textContent).toContain(t("screens.errorReports.empty.title"));
    expect(screen.textContent).toContain(t("screens.errorReports.empty.body"));
    expect(screen.querySelectorAll(".sb-screen-error-reports__row")).toHaveLength(0);
  });

  it("shows one report with its kind, time, message and full selectable text", async () => {
    const { screen } = await mountScreen({ error_reports: () => ({ reports: [PANIC] }) });
    const rows = screen.querySelectorAll(".sb-screen-error-reports__row");
    expect(rows).toHaveLength(1);
    expect(rows[0]?.textContent).toContain(t("screens.errorReports.kind.rustPanic"));
    expect(rows[0]?.textContent).toContain("boom");
    const text = screen.querySelector<HTMLPreElement>(".sb-screen-error-reports__text");
    expect(text?.hidden).toBe(false);
    expect(text?.textContent).toBe(PANIC.text);
    expect(screen.querySelector<HTMLElement>(".sb-screen-error-reports__empty")?.hidden).toBe(true);
  });

  /// PLT-25, issue 563: the Launch row of a breadcrumb with several process
  /// starts names the newest one; the detail keeps every line verbatim.
  it("shows the newest launch breadcrumb line on the Launch row of a multi-start file", async () => {
    const multi = report(
      "launch.log",
      "launch",
      1798284737000,
      "1798284700000 launch pid=16791 version=0.1.26\n" +
        "1798284737000 launch pid=22514 version=0.1.26\n"
    );
    const { screen } = await mountScreen({ error_reports: () => ({ reports: [multi] }) });
    const rowMessage = screen.querySelector(".sb-screen-error-reports__row-message");
    expect(rowMessage?.textContent).toBe("1798284737000 launch pid=22514 version=0.1.26");
    expect(screen.querySelector<HTMLPreElement>(".sb-screen-error-reports__text")?.textContent).toBe(
      multi.text
    );
  });

  it("lists many reports newest first and switches the detail on a row tap", async () => {
    const { screen } = await mountScreen({
      error_reports: () => ({ reports: [PANIC, ANDROID, LAUNCH] })
    });
    const rows = screen.querySelectorAll<HTMLButtonElement>(".sb-screen-error-reports__row");
    expect(rows).toHaveLength(3);
    expect(rows[0]?.getAttribute("data-selected")).toBe("true");
    expect(screen.querySelector<HTMLPreElement>(".sb-screen-error-reports__text")?.textContent).toBe(
      PANIC.text
    );

    rowButton(screen, 1).dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await flush();
    expect(screen.querySelector<HTMLPreElement>(".sb-screen-error-reports__text")?.textContent).toBe(
      ANDROID.text
    );
    expect(rowButton(screen, 1).getAttribute("data-selected")).toBe("true");
    expect(rowButton(screen, 0).getAttribute("data-selected")).toBe("false");
  });

  it("exports the selected report through the save dialog and the command", async () => {
    const { screen, calls } = await mountScreen({
      error_reports: () => ({ reports: [PANIC, LAUNCH] }),
      pick_export_destination: () => "/home/athlete/Downloads/chosen.txt",
      export_error_reports: () => EXPORT_ANSWER
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.exportSelected },
        bubbles: true
      })
    );
    await flush();
    const pick = calls.find((call) => call.command === "pick_export_destination");
    expect(pick?.args?.suggestedFileName).toMatch(/^statsbiker-error-report-.*\.txt$/);
    const write = calls.find((call) => call.command === "export_error_reports");
    expect(write?.args).toEqual({
      reportFileName: PANIC.fileName,
      destinationPath: "/home/athlete/Downloads/chosen.txt"
    });
    const status = screen.querySelector<HTMLElement>(".sb-screen-error-reports__status");
    expect(status?.hidden).toBe(false);
    expect(status?.textContent).toContain("statsbiker-error-reports-20261226-123200.txt");
  });

  it("exports all reports as one text file when Export all is pressed", async () => {
    const { screen, calls } = await mountScreen({
      pick_export_destination: () => "/home/athlete/Downloads/all.txt",
      export_error_reports: () => EXPORT_ANSWER
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.exportAll },
        bubbles: true
      })
    );
    await flush();
    const write = calls.find((call) => call.command === "export_error_reports");
    expect(write?.args).toEqual({
      reportFileName: null,
      destinationPath: "/home/athlete/Downloads/all.txt"
    });
  });

  it("asks before deleting and clears only after the confirmation", async () => {
    const { screen, calls } = await mountScreen();
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.deleteAll },
        bubbles: true
      })
    );
    await flush();
    expect(screen.confirmOpen).toBe(true);
    expect(calls.find((call) => call.command === "clear_error_reports")).toBeUndefined();
    expect(screen.querySelector("sb-dialog-danger")).not.toBeNull();

    // Cancel keeps the reports.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.cancelDelete },
        bubbles: true
      })
    );
    await flush();
    expect(screen.confirmOpen).toBe(false);
    expect(calls.find((call) => call.command === "clear_error_reports")).toBeUndefined();
    expect(screen.reports).toHaveLength(2);

    // Confirm deletes and shows the empty state.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.deleteAll },
        bubbles: true
      })
    );
    await flush();
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.confirmDelete },
        bubbles: true
      })
    );
    await flush();
    expect(calls.filter((call) => call.command === "clear_error_reports")).toHaveLength(1);
    expect(screen.confirmOpen).toBe(false);
    expect(screen.reports).toEqual([]);
    expect(screen.querySelector<HTMLElement>(".sb-screen-error-reports__empty")?.hidden).toBe(false);
  });

  it("shows the read error with Retry and re-reads", async () => {
    let fail = true;
    const { screen } = await mountScreen({
      error_reports: () => {
        if (fail) throw { message: "the error-report directory is unreadable", retryable: false };
        return { reports: [PANIC] };
      }
    });
    expect(screen.querySelector<HTMLElement>(".sb-screen-error-reports__error")?.hidden).toBe(false);
    expect(screen.textContent).toContain("the error-report directory is unreadable");

    fail = false;
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.retry },
        bubbles: true
      })
    );
    await flush();
    expect(screen.errorMessage).toBe("");
    expect(screen.reports).toHaveLength(1);
  });

  it("renders the wide two-column composition inside the shell content", async () => {
    const { screen } = await mountScreen({}, true);
    expect(screen.getAttribute("data-layout")).toBe("wide");
    const wide = screen.querySelector<HTMLElement>(".sb-screen-error-reports__wide");
    expect(wide?.hidden).toBe(false);
    const columns = wide?.querySelectorAll(".sb-screen-error-reports__col") ?? [];
    expect(columns).toHaveLength(2);
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
  });

  it("draws its own header with back in the standalone wide composition", async () => {
    const { root, screen } = await mountScreen({}, true, true);
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.hasAttribute("standalone")).toBe(true);
    const header = screen.querySelector("sb-screen-header-phone");
    expect(header?.querySelector("h1")?.textContent).toBe(t("screens.errorReports.title"));
    const back = screen.querySelector<HTMLButtonElement>(".sb-screen-header-phone__back");
    expect(back).not.toBeNull();
    expect(back?.hidden).toBe(false);
    const columns = screen.querySelectorAll(".sb-screen-error-reports__col");
    expect(columns).toHaveLength(2);

    const seen: string[] = [];
    root.addEventListener("sb-action", (event) => {
      if (event.target === screen) return;
      seen.push((event as CustomEvent<{ name?: string }>).detail?.name ?? "");
    });
    back?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();
    expect(seen).toEqual(["back"]);

    // The standalone setter is idempotent: setting the value it already holds
    // reflects nothing and schedules no render.
    screen.removeAttribute("standalone");
    screen.standalone = false;
    expect(screen.hasAttribute("standalone")).toBe(false);
    screen.standalone = true;
    expect(screen.hasAttribute("standalone")).toBe(true);
    screen.standalone = true;
    expect(screen.hasAttribute("standalone")).toBe(true);
  });

  it("copies the selected report's text to the clipboard", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    const original = Object.getOwnPropertyDescriptor(navigator, "clipboard");
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true
    });
    try {
      const { screen } = await mountScreen({ error_reports: () => ({ reports: [PANIC] }) });
      screen.dispatchEvent(
        new CustomEvent("sb-action", {
          detail: { name: ERROR_REPORTS_ACTIONS.copy },
          bubbles: true
        })
      );
      await flush();
      expect(writeText).toHaveBeenCalledWith(PANIC.text);
      // Copy success is silent: no copied-to-the-clipboard line.
      expect(screen.statusText).toBe("");
      expect(screen.actionError).toBe("");
    } finally {
      if (original !== undefined) Object.defineProperty(navigator, "clipboard", original);
      else Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  it("reports a copy failure instead of claiming a copy", async () => {
    const original = Object.getOwnPropertyDescriptor(navigator, "clipboard");
    Object.defineProperty(navigator, "clipboard", { value: undefined, configurable: true });
    const originalExec = document.execCommand;
    Object.defineProperty(document, "execCommand", {
      value: () => false,
      configurable: true
    });
    try {
      const { screen } = await mountScreen({ error_reports: () => ({ reports: [PANIC] }) });
      screen.dispatchEvent(
        new CustomEvent("sb-action", {
          detail: { name: ERROR_REPORTS_ACTIONS.copy },
          bubbles: true
        })
      );
      await flush();
      expect(screen.statusText).toBe(t("screens.errorReports.actions.copyFailed"));
      expect(screen.actionError).toBe(t("screens.errorReports.actions.copyFailed"));
    } finally {
      if (original !== undefined) Object.defineProperty(navigator, "clipboard", original);
      else Reflect.deleteProperty(navigator, "clipboard");
      if (originalExec !== undefined) Object.defineProperty(document, "execCommand", originalExec);
      else Reflect.deleteProperty(document, "execCommand");
    }
  });

  it("writes nothing and reports no error when the save dialog is cancelled", async () => {
    const { screen, calls } = await mountScreen({
      pick_export_destination: () => ""
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.exportSelected },
        bubbles: true
      })
    );
    await flush();
    expect(calls.find((call) => call.command === "export_error_reports")).toBeUndefined();
    expect(screen.busy).toBe(false);
    expect(screen.actionError).toBe("");
    expect(screen.statusText).toBe("");
  });

  it("shows the failure of the export write and of the save dialog", async () => {
    const failedWrite = await mountScreen({
      pick_export_destination: () => "/home/athlete/Downloads/x.txt",
      export_error_reports: () => {
        throw { message: "could not write the export", retryable: false };
      }
    });
    failedWrite.screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.exportAll },
        bubbles: true
      })
    );
    await flush();
    expect(failedWrite.screen.busy).toBe(false);
    expect(failedWrite.screen.actionError).toBe("could not write the export");

    const failedDialog = await mountScreen({
      pick_export_destination: () => {
        throw { message: "the save dialog is unavailable", retryable: true };
      }
    });
    failedDialog.screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.exportSelected },
        bubbles: true
      })
    );
    await flush();
    expect(failedDialog.screen.busy).toBe(false);
    expect(failedDialog.screen.actionError).toBe("the save dialog is unavailable");
  });

  it("keeps the reports and shows the error when the delete fails", async () => {
    const { screen } = await mountScreen({
      clear_error_reports: () => {
        throw { message: "the error-report directory is unreadable", retryable: false };
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.deleteAll },
        bubbles: true
      })
    );
    await flush();
    expect(screen.confirmOpen).toBe(true);
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: ERROR_REPORTS_ACTIONS.confirmDelete },
        bubbles: true
      })
    );
    await flush();
    expect(screen.confirmOpen).toBe(false);
    expect(screen.busy).toBe(false);
    expect(screen.reports).toHaveLength(2);
    expect(screen.actionError).toBe("the error-report directory is unreadable");
  });
});

describe("the Diagnostics entry into Error reports", () => {
  it("shows `Error reports · <count>` and emits the route action", async () => {
    const inner = createFixtureTransport("default");
    setTransport(inner);
    const root = document.createElement("div");
    document.body.append(root);
    const ctx: ScreenContext = {
      route: "diagnostics",
      navigate: vi.fn() as ScreenContext["navigate"],
      wide: false
    };
    Diagnostics.mount(root, ctx);
    await flush();
    const row = root.querySelector<HTMLButtonElement>(
      ".sb-screen-diagnostics__error-row"
    ) as HTMLButtonElement | null;
    expect(row).not.toBeNull();
    expect(row?.textContent).toContain("Error reports");
    expect(row?.textContent).toContain("2");

    const seen: Array<{ name?: unknown; route?: unknown }> = [];
    root.addEventListener("sb-action", (event) => {
      seen.push((event as CustomEvent<{ name?: unknown; route?: unknown }>).detail);
    });
    row?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(seen.some((detail) => detail.route === "errorReports")).toBe(true);
  });
});

describe("error reports screen — edge paths", () => {
  const act = (screen: ScreenErrorReports, detail: unknown): void => {
    screen.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
  };

  it("treats a non-string report text as an empty message and drops an empty place", () => {
    expect(errorReportMessage(42 as unknown as string)).toBe("");
    const written = errorReportsWrittenText({ ...EXPORT_ANSWER, place: "" });
    expect(written).not.toContain(EXPORT_ANSWER.place);
    expect(written).toContain(EXPORT_ANSWER.fileName);
  });

  it("reads the selected index and tolerates malformed list fields", async () => {
    const { screen } = await mountScreen({
      error_reports: () => ({
        reports: [{ fileName: "x.txt", kind: 7, timestampMs: null, text: 5 }]
      })
    });
    expect(screen.selected).toBe(0);
    const row = screen.querySelector<HTMLButtonElement>(".sb-screen-error-reports__row");
    expect(row?.getAttribute("data-kind")).toBe("report");
    // A tap on the row that is already selected is a no-op.
    row?.click();
    await flush();
    expect(screen.selected).toBe(0);
  });

  it("drops a late list answer and a late list failure after unmount", async () => {
    let resolveRead!: (value: unknown) => void;
    const pending = new Promise<unknown>((resolve) => {
      resolveRead = resolve;
    });
    const first = await mountScreen({ error_reports: () => pending });
    ErrorReports.unmount();
    resolveRead({ reports: [{ fileName: "a.txt", kind: "launch", timestampMs: null, text: "x" }] });
    await flush();
    expect(first.screen.isConnected).toBe(false);

    let rejectRead!: (reason: unknown) => void;
    const pendingError = new Promise<unknown>((_resolve, reject) => {
      rejectRead = reject;
    });
    const second = await mountScreen({ error_reports: () => pendingError });
    ErrorReports.unmount();
    rejectRead({ message: "late reports failure", retryable: false });
    await flush();
    expect(second.screen.isConnected).toBe(false);
    // unmount() without a mount is safe.
    ErrorReports.unmount();
  });

  it("treats a malformed report list as empty and ignores copy/export without reports", async () => {
    const { screen } = await mountScreen({ error_reports: () => ({}) });
    expect(screen.querySelectorAll(".sb-screen-error-reports__row")).toHaveLength(0);
    act(screen, { name: ERROR_REPORTS_ACTIONS.copy });
    act(screen, { name: ERROR_REPORTS_ACTIONS.exportSelected });
    act(screen, { name: ERROR_REPORTS_ACTIONS.deleteAll });
    act(screen, { name: ERROR_REPORTS_ACTIONS.cancelDelete });
    act(screen, 7);
    act(screen, { name: "noSuchAction" });
    await flush();
    expect(screen.confirmOpen).toBe(false);
    expect(screen.busy).toBe(false);
    expect(screen.statusText).toBe("");
  });

  it("drops a copy status that lands after the screen disconnected", async () => {
    const { screen } = await mountScreen({
      error_reports: () => ({ reports: [PANIC] })
    });
    act(screen, { name: ERROR_REPORTS_ACTIONS.copy });
    screen.remove();
    await flush();
    expect(screen.statusText).toBe("");
  });

  it("renders no leaves footnote in compact or wide", async () => {
    const compact = await mountScreen({ error_reports: () => ({ reports: [PANIC] }) });
    expect(compact.screen.querySelector(".sb-screen-error-reports__leaves")).toBeNull();
    expect(compact.screen.textContent).not.toContain("Nothing is uploaded");
    const wide = await mountScreen({ error_reports: () => ({ reports: [PANIC] }) }, true);
    expect(wide.screen.querySelector(".sb-screen-error-reports__leaves")).toBeNull();
    expect(wide.screen.textContent).not.toContain("Nothing is uploaded");
  });

  it("ignores a second export while busy and a cancelled save dialog", async () => {
    let resolvePick!: (value: unknown) => void;
    const pending = new Promise<unknown>((resolve) => {
      resolvePick = resolve;
    });
    const { screen } = await mountScreen({
      error_reports: () => ({ reports: [PANIC] }),
      pick_export_destination: () => pending
    });
    act(screen, { name: ERROR_REPORTS_ACTIONS.exportAll });
    await flush();
    expect(screen.busy).toBe(true);
    act(screen, { name: ERROR_REPORTS_ACTIONS.exportAll });
    act(screen, { name: ERROR_REPORTS_ACTIONS.confirmDelete });
    await flush();
    resolvePick(null);
    await flush();
    expect(screen.busy).toBe(false);
    expect(screen.statusText).toBe("");
  });

  it("drops late save answers, late save failures and a non-string path", async () => {
    const pick = deferredValue();
    const first = await mountScreen({
      error_reports: () => ({ reports: [PANIC] }),
      pick_export_destination: () => pick.promise
    });
    act(first.screen, { name: ERROR_REPORTS_ACTIONS.exportSelected });
    await flush();
    first.screen.remove();
    pick.resolve("/tmp/x.txt");
    await flush();
    expect(first.screen.busy).toBe(true);

    const write = deferredValue();
    const second = await mountScreen({
      error_reports: () => ({ reports: [PANIC] }),
      pick_export_destination: () => "/tmp/x.txt",
      export_error_reports: () => write.promise
    });
    act(second.screen, { name: ERROR_REPORTS_ACTIONS.exportAll });
    await flush();
    second.screen.remove();
    write.resolve(EXPORT_ANSWER);
    await flush();
    expect(second.screen.busy).toBe(true);

    const fail = deferredValue();
    const third = await mountScreen({
      error_reports: () => ({ reports: [PANIC] }),
      pick_export_destination: () => "/tmp/x.txt",
      export_error_reports: () => fail.promise
    });
    act(third.screen, { name: ERROR_REPORTS_ACTIONS.exportAll });
    await flush();
    third.screen.remove();
    fail.reject({ message: "late export failure", retryable: false });
    await flush();
    expect(third.screen.actionError).toBe("");

    const badPath = await mountScreen({
      error_reports: () => ({ reports: [PANIC] }),
      pick_export_destination: () => 42
    });
    act(badPath.screen, { name: ERROR_REPORTS_ACTIONS.exportAll });
    await flush();
    expect(badPath.screen.busy).toBe(false);
    expect(badPath.screen.statusText).toBe("");
  });

  it("drops a late save-picker rejection after the screen disconnected", async () => {
    const pick = deferredValue();
    const { screen } = await mountScreen({
      error_reports: () => ({ reports: [PANIC] }),
      pick_export_destination: () => pick.promise
    });
    act(screen, { name: ERROR_REPORTS_ACTIONS.exportAll });
    await flush();
    screen.remove();
    pick.reject({ message: "late pick failure", retryable: false });
    await flush();
    expect(screen.actionError).toBe("");
  });

  it("drops late delete-all answers and failures and guards the confirmation", async () => {
    const clear = deferredValue();
    const first = await mountScreen({
      error_reports: () => ({ reports: [PANIC] }),
      clear_error_reports: () => clear.promise
    });
    act(first.screen, { name: ERROR_REPORTS_ACTIONS.deleteAll });
    await flush();
    expect(first.screen.confirmOpen).toBe(true);
    act(first.screen, { name: ERROR_REPORTS_ACTIONS.confirmDelete });
    await flush();
    act(first.screen, { name: ERROR_REPORTS_ACTIONS.confirmDelete });
    await flush();
    expect(first.screen.busy).toBe(true);
    first.screen.remove();
    clear.resolve({ reports: [] });
    await flush();
    expect(first.screen.busy).toBe(true);

    const clearFailed = deferredValue();
    const second = await mountScreen({
      error_reports: () => ({ reports: [PANIC] }),
      clear_error_reports: () => clearFailed.promise
    });
    act(second.screen, { name: ERROR_REPORTS_ACTIONS.deleteAll });
    act(second.screen, { name: ERROR_REPORTS_ACTIONS.cancelDelete });
    await flush();
    expect(second.screen.confirmOpen).toBe(false);
    act(second.screen, { name: ERROR_REPORTS_ACTIONS.deleteAll });
    await flush();
    act(second.screen, { name: ERROR_REPORTS_ACTIONS.confirmDelete });
    await flush();
    second.screen.remove();
    clearFailed.reject({ message: "late delete failure", retryable: false });
    await flush();
    expect(second.screen.actionError).toBe("");
  });
});

/** A deferred promise with a narrow resolve/reject signature. */
function deferredValue(): {
  promise: Promise<unknown>;
  resolve: (value: unknown) => void;
  reject: (reason: unknown) => void;
} {
  let resolve!: (value: unknown) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<unknown>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}
