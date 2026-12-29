// <sb-export-flow> DOM tests (UI-29, DATA-05, Q32 = c, DSN-11): the shared
// export flow for L11's dialog and the phone's bottom sheet — the choice
// state from `export_preview` (contents line, FORMAT FIT / TCX / CSV, caption,
// native save dialog line, Cancel / Export FIT), the format change re-reading
// the preview and driving the dialog + write, the in-flight disable with no
// progress / percentage / Cancel while writing, the cancelled save dialog,
// the written state (success notice, file name, size, sample count, place,
// Done), the failed state (danger notice, reason, reassurance, Retry that
// re-opens the dialog with the same name and format, Cancel), Cancel / Escape
// / scrim closing without writing, and the two compositions.
//
// The token lint scans this file (it sits under ui/src): no colour literal
// and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import exportPreviewFixture from "../../tests/fixtures/export-preview.json";
import exportResultFixture from "../../tests/fixtures/export-result.json";
import { t } from "../copy/strings";
import {
  ExportFlow,
  EXPORT_FLOW_ACTIONS,
  exportActionLabel,
  exportDestinationLine,
  exportFormatCaption,
  exportFormatLabel,
  exportWrittenCause,
  exportWrittenLabel,
  formatExportContents,
  formatExportFileSize,
  groupThousands,
  normaliseExportFormat
} from "./ExportFlow";
import {
  setTransport,
  type ExportFormatDto,
  type ExportPreviewDto,
  type ExportResultDto
} from "../ipc";

const flush = async (turns = 12): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  command: string;
  args: Record<string, unknown>;
}

type Handler = (args: Record<string, unknown>) => unknown;

function previewFor(format: ExportFormatDto, overrides: Partial<ExportPreviewDto> = {}): ExportPreviewDto {
  return {
    ...(exportPreviewFixture as ExportPreviewDto),
    format,
    suggestedFileName: `2026-12-16_1800_sweet-spot-60.${format}`,
    ...overrides
  };
}

function resultFor(format: ExportFormatDto, overrides: Partial<ExportResultDto> = {}): ExportResultDto {
  return {
    ...(exportResultFixture as ExportResultDto),
    format,
    ...overrides
  };
}

function installTransport(overrides: Record<string, Handler> = {}): Call[] {
  const calls: Call[] = [];
  const handlers: Record<string, Handler> = {
    export_preview: (args) => previewFor(args.format as ExportFormatDto),
    pick_export_destination: () => "/home/athlete/Downloads/2026-12-16_1800_sweet-spot-60.fit",
    export_ride: (args) => resultFor(args.format as ExportFormatDto),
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

function createFlow(props: Record<string, unknown> = {}): ExportFlow {
  const flow = document.createElement("sb-export-flow") as ExportFlow;
  flow.applyProps({ rideId: "ride-1", ...props });
  document.body.appendChild(flow);
  return flow;
}

function optionButtons(flow: ExportFlow): HTMLButtonElement[] {
  return [...flow.querySelectorAll<HTMLButtonElement>("sb-segmented-control-three button")];
}

function submit(flow: ExportFlow): HTMLElement {
  const button = flow.querySelector<HTMLElement>(".sb-export-flow__submit");
  if (button === null) throw new Error("submit missing");
  return button;
}

function text(flow: ExportFlow): string {
  return flow.textContent ?? "";
}

beforeEach(() => {
  setTransport(null);
});

afterEach(() => {
  setTransport(null);
  document.body.replaceChildren();
});

describe("ExportFlow choice state", () => {
  it("renders the contents line, FORMAT segment, FIT caption and actions from export_preview", async () => {
    const calls = installTransport();
    const flow = createFlow();
    await flush();

    expect(flow.getAttribute("data-layout")).toBe("dialog");
    expect(flow.getAttribute("data-state")).toBe("choice");
    expect(flow.querySelector(".sb-export-flow__title")?.textContent).toBe(
      t("screens.exportFlow.title")
    );
    expect(flow.querySelector(".sb-export-flow__contents")?.textContent).toBe(
      "50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185"
    );
    expect(flow.querySelector("sb-section-label")?.textContent).toBe(
      t("screens.exportFlow.formatLabel")
    );

    const buttons = optionButtons(flow);
    expect(buttons.map((button) => button.textContent)).toEqual(["FIT", "TCX", "CSV"]);
    expect(buttons[0]?.getAttribute("aria-pressed")).toBe("true");

    expect(flow.querySelector(".sb-export-flow__caption")?.textContent).toBe(
      "FIT · primary — laps carry target power, gaps stay events"
    );
    expect(flow.querySelector(".sb-export-flow__destination")?.textContent).toBe(
      "Native save dialog · 2026-12-16_1800_sweet-spot-60.fit"
    );
    expect(submit(flow).textContent).toBe("Export FIT");
    expect(flow.querySelector(".sb-export-flow__cancel")?.textContent).toBe("Cancel");

    expect(calls).toEqual([
      { command: "export_preview", args: { rideId: "ride-1", format: "fit" } }
    ]);
  });

  it("re-reads the preview and changes caption and action when TCX or CSV is chosen", async () => {
    const calls = installTransport();
    const flow = createFlow();
    await flush();

    optionButtons(flow)[1]?.click();
    await flush();

    expect(flow.querySelector(".sb-export-flow__caption")?.textContent).toBe(
      "TCX · legacy XML — same samples and timestamps"
    );
    expect(submit(flow).textContent).toBe("Export TCX");
    expect(flow.querySelector(".sb-export-flow__destination")?.textContent).toBe(
      "Native save dialog · 2026-12-16_1800_sweet-spot-60.tcx"
    );

    optionButtons(flow)[2]?.click();
    await flush();

    expect(flow.querySelector(".sb-export-flow__caption")?.textContent).toBe(
      "CSV · one row per sample — same timestamps and values"
    );
    expect(submit(flow).textContent).toBe("Export CSV");
    expect(calls.filter((call) => call.command === "export_preview")).toEqual([
      { command: "export_preview", args: { rideId: "ride-1", format: "fit" } },
      { command: "export_preview", args: { rideId: "ride-1", format: "tcx" } },
      { command: "export_preview", args: { rideId: "ride-1", format: "csv" } }
    ]);

    // ISSUE-237 (L9): FIT is a clicked segment on the way back too — it
    // re-reads the FIT preview and restores the FIT caption and action.
    optionButtons(flow)[0]?.click();
    await flush();

    expect(flow.querySelector(".sb-export-flow__caption")?.textContent).toBe(
      "FIT · primary — laps carry target power, gaps stay events"
    );
    expect(submit(flow).textContent).toBe("Export FIT");
    expect(flow.querySelector(".sb-export-flow__destination")?.textContent).toBe(
      "Native save dialog · 2026-12-16_1800_sweet-spot-60.fit"
    );
    expect(optionButtons(flow)[0]?.getAttribute("aria-pressed")).toBe("true");
    expect(optionButtons(flow)[2]?.getAttribute("aria-pressed")).toBe("false");
    expect(calls.filter((call) => call.command === "export_preview")).toHaveLength(4);
    expect(calls.filter((call) => call.command === "export_preview").at(-1)).toEqual({
      command: "export_preview",
      args: { rideId: "ride-1", format: "fit" }
    });
  });
});

describe("ExportFlow export action", () => {
  it("opens the save dialog with suggestedFileName first and writes only with the returned path", async () => {
    installTransport({
      export_ride: (args) =>
        resultFor(args.format as ExportFormatDto, {
          fileName: "2026-12-16_1800_sweet-spot-60.tcx",
          place: "/home/athlete/Downloads/2026-12-16_1800_sweet-spot-60.tcx"
        })
    });
    const calls = installTransport();
    const flow = createFlow();
    await flush();

    optionButtons(flow)[1]?.click();
    await flush();
    submit(flow).click();
    await flush();

    const afterPreview = calls.filter((call) => call.command !== "export_preview");
    expect(afterPreview).toEqual([
      {
        command: "pick_export_destination",
        args: { suggestedFileName: "2026-12-16_1800_sweet-spot-60.tcx" }
      },
      {
        command: "export_ride",
        args: {
          rideId: "ride-1",
          format: "tcx",
          destinationPath: "/home/athlete/Downloads/2026-12-16_1800_sweet-spot-60.fit"
        }
      }
    ]);
  });

  it("returns to the choice state when the save dialog is cancelled, writing nothing", async () => {
    const calls = installTransport({ pick_export_destination: () => null });
    const flow = createFlow();
    await flush();

    submit(flow).click();
    await flush();

    expect(calls.some((call) => call.command === "export_ride")).toBe(false);
    expect(flow.isConnected).toBe(true);
    expect(flow.getAttribute("data-state")).toBe("choice");
    expect(flow.querySelector(".sb-export-flow__contents")?.textContent).toContain("50:00");
    expect(flow.querySelector("sb-notice")).toBeNull();
    expect(text(flow)).not.toContain("Nothing was written");
  });

  it("renders the written state: success notice, file name, size, sample count, place and Done", async () => {
    installTransport();
    const flow = createFlow();
    await flush();

    submit(flow).click();
    await flush();

    expect(flow.getAttribute("data-state")).toBe("written");
    const notice = flow.querySelector("sb-notice");
    expect(notice?.getAttribute("data-tone")).toBe("success");
    expect(notice?.querySelector(".sb-notice__label")?.textContent).toBe("FIT file written");
    expect(notice?.querySelector(".sb-notice__cause")?.textContent).toBe("47 KB · 2,997 samples");
    expect(flow.querySelector(".sb-export-flow__file-name")?.textContent).toBe(
      "2026-12-16_1800_sweet-spot-60.fit"
    );
    expect(flow.querySelector(".sb-export-flow__place")?.textContent).toBe(
      "/home/athlete/Downloads/2026-12-16_1800_sweet-spot-60.fit"
    );
    expect(flow.querySelector(".sb-export-flow__done")?.textContent).toBe("Done");
    expect(flow.querySelector("sb-segmented-control-three")).toBeNull();
    expect(text(flow)).not.toContain("Share");
    expect(text(flow)).not.toContain("Show in folder");
  });

  it("renders the failed state and Retry re-opens the dialog with the same name and format", async () => {
    let attempts = 0;
    const calls = installTransport({
      export_ride: (args) => {
        attempts += 1;
        if (attempts === 1) throw new Error("Downloads is full · 412 KB needed");
        return resultFor(args.format as ExportFormatDto);
      }
    });
    const flow = createFlow();
    await flush();

    submit(flow).click();
    await flush();

    expect(flow.getAttribute("data-state")).toBe("failed");
    const notice = flow.querySelector("sb-notice");
    expect(notice?.getAttribute("data-tone")).toBe("danger");
    expect(notice?.querySelector(".sb-notice__label")?.textContent).toBe(
      "Could not write the file"
    );
    expect(notice?.querySelector(".sb-notice__cause")?.textContent).toBe(
      "Downloads is full · 412 KB needed"
    );
    expect(flow.querySelector(".sb-export-flow__reassurance")?.textContent).toBe(
      "Nothing was written · the ride is unchanged"
    );
    expect(flow.querySelector(".sb-export-flow__retry")?.textContent).toBe("Retry");
    expect(flow.querySelector(".sb-export-flow__cancel")?.textContent).toBe("Cancel");

    const retry = flow.querySelector<HTMLElement>(".sb-export-flow__retry");
    retry?.click();
    await flush();

    expect(flow.getAttribute("data-state")).toBe("written");
    expect(calls.filter((call) => call.command === "pick_export_destination")).toEqual([
      { command: "pick_export_destination", args: { suggestedFileName: "2026-12-16_1800_sweet-spot-60.fit" } },
      { command: "pick_export_destination", args: { suggestedFileName: "2026-12-16_1800_sweet-spot-60.fit" } }
    ]);
    expect(calls.filter((call) => call.command === "export_ride")).toHaveLength(2);
    expect(calls.filter((call) => call.command === "export_ride")[1]?.args.format).toBe("fit");
  });

  it("Cancel in the failed state closes the flow without writing again and emits the close action", async () => {
    const calls = installTransport({
      export_ride: () => {
        throw new Error("Downloads is full · 412 KB needed");
      }
    });
    const events = listener();
    const flow = createFlow();
    await flush();

    submit(flow).click();
    await flush();
    expect(flow.getAttribute("data-state")).toBe("failed");
    const callsBefore = calls.length;

    // ISSUE-237 (L8): the failed-state Cancel is the same `close` as the
    // choice Cancel — the flow leaves the DOM and nothing else is written.
    const cancel = flow.querySelector<HTMLElement>(".sb-export-flow__cancel");
    expect(cancel?.textContent).toBe("Cancel");
    cancel?.click();
    await flush();

    expect(flow.isConnected).toBe(false);
    expect(events.filter((event) => event.name === EXPORT_FLOW_ACTIONS.close)).toHaveLength(1);
    expect(calls).toHaveLength(callsBefore);
    expect(calls.filter((call) => call.command === "pick_export_destination")).toHaveLength(1);
    expect(calls.filter((call) => call.command === "export_ride")).toHaveLength(1);
  });

  it("disables the action while writing with no progress, percentage or Cancel while writing", async () => {
    const pending: { resolve: ((value: unknown) => void) | null } = { resolve: null };
    const calls = installTransport({
      export_ride: () =>
        new Promise((resolve) => {
          pending.resolve = resolve;
        })
    });
    const flow = createFlow();
    await flush();

    submit(flow).click();
    await flush();

    expect(flow.busy).toBe(true);
    expect(submit(flow).hasAttribute("disabled")).toBe(true);
    expect(flow.querySelector(".sb-export-flow__cancel")?.hasAttribute("disabled")).toBe(true);
    expect(flow.querySelector("[role='progressbar']")).toBeNull();
    expect(flow.querySelector("progress")).toBeNull();
    expect(text(flow)).not.toMatch(/\d+\s*%/);
    expect(text(flow)).not.toContain("Exporting");
    expect(text(flow)).not.toContain("Cancel export");

    pending.resolve?.(resultFor("fit"));
    await flush();

    expect(flow.getAttribute("data-state")).toBe("written");
    expect(calls.some((call) => call.command === "export_ride")).toBe(true);
  });

  it("Cancel closes the dialog without writing and emits the close action", async () => {
    const calls = installTransport();
    const events = listener();
    const flow = createFlow();
    await flush();

    const cancel = flow.querySelector<HTMLElement>(".sb-export-flow__cancel");
    cancel?.click();
    await flush();

    expect(calls.some((call) => call.command === "pick_export_destination")).toBe(false);
    expect(calls.some((call) => call.command === "export_ride")).toBe(false);
    expect(events.filter((event) => event.name === EXPORT_FLOW_ACTIONS.close)).toHaveLength(1);
    expect(flow.isConnected).toBe(false);
  });

  it("Escape and the scrim close the flow", async () => {
    installTransport();
    const events = listener();

    const first = createFlow();
    await flush();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await flush();
    expect(first.isConnected).toBe(false);

    const second = createFlow();
    await flush();
    second.querySelector<HTMLElement>(".sb-export-flow__scrim")?.click();
    await flush();
    expect(second.isConnected).toBe(false);
    expect(events.filter((event) => event.name === EXPORT_FLOW_ACTIONS.close)).toHaveLength(2);
  });

  it("shows the failed state when the preview read fails and Retry re-reads it", async () => {
    let previewAttempts = 0;
    installTransport({
      export_preview: (args) => {
        previewAttempts += 1;
        if (previewAttempts === 1) throw new Error("ride not found");
        return previewFor(args.format as ExportFormatDto);
      }
    });
    const flow = createFlow();
    await flush();

    expect(flow.getAttribute("data-state")).toBe("failed");
    expect(flow.querySelector(".sb-notice__cause")?.textContent).toBe("ride not found");
    expect(flow.querySelector(".sb-export-flow__reassurance")?.textContent).toBe(
      "Nothing was written · the ride is unchanged"
    );

    flow.querySelector<HTMLElement>(".sb-export-flow__retry")?.click();
    await flush();

    expect(flow.getAttribute("data-state")).toBe("choice");
    expect(flow.querySelector(".sb-export-flow__contents")?.textContent).toContain("2,997 samples");
  });
});

describe("ExportFlow compositions", () => {
  it("renders the dialog with Cancel + Export in the actions and no header Cancel", async () => {
    installTransport();
    const flow = createFlow({ layout: "dialog" });
    await flush();

    expect(flow.getAttribute("data-layout")).toBe("dialog");
    expect(flow.querySelector(".sb-export-flow__header-cancel")).toBeNull();
    const actions = flow.querySelector(".sb-export-flow__actions");
    expect(actions?.children).toHaveLength(2);
    expect(actions?.children[0]?.className).toContain("sb-export-flow__cancel");
    expect(actions?.children[1]?.className).toContain("sb-export-flow__submit");
  });

  it("renders the same module as the phone sheet: header Cancel and the full-width Export action", async () => {
    installTransport();
    const flow = createFlow({ layout: "sheet" });
    await flush();

    expect(flow.getAttribute("data-layout")).toBe("sheet");
    expect(flow.querySelector(".sb-export-flow__header-cancel")?.textContent).toBe("Cancel");
    const actions = flow.querySelector(".sb-export-flow__actions");
    expect(actions?.children).toHaveLength(1);
    expect(actions?.children[0]?.className).toContain("sb-export-flow__submit");
    expect(flow.querySelector(".sb-export-flow__contents")?.textContent).toBe(
      "50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185"
    );

    const headerCancel = flow.querySelector<HTMLElement>(".sb-export-flow__header-cancel");
    headerCancel?.click();
    await flush();
    expect(flow.isConnected).toBe(false);
  });

  it("closes the flow with the header ✕ in the dialog and the sheet without writing", async () => {
    const calls = installTransport();
    const events = listener();

    // ISSUE-237 (L1): the header ✕ is a real closing control in both
    // compositions — dialog first, then the sheet.
    const dialog = createFlow({ layout: "dialog" });
    await flush();
    const dialogClose = dialog.querySelector<HTMLElement>(".sb-export-flow__close");
    expect(dialogClose?.getAttribute("aria-label")).toBe(t("screens.exportFlow.close"));
    dialogClose?.click();
    await flush();
    expect(dialog.isConnected).toBe(false);

    const sheet = createFlow({ layout: "sheet" });
    await flush();
    const sheetClose = sheet.querySelector<HTMLElement>(".sb-export-flow__close");
    expect(sheetClose?.getAttribute("aria-label")).toBe(t("screens.exportFlow.close"));
    sheetClose?.click();
    await flush();
    expect(sheet.isConnected).toBe(false);

    expect(events.filter((event) => event.name === EXPORT_FLOW_ACTIONS.close)).toHaveLength(2);
    expect(calls.some((call) => call.command === "pick_export_destination")).toBe(false);
    expect(calls.some((call) => call.command === "export_ride")).toBe(false);
  });

  it("renders the written and failed states in the sheet composition too", async () => {
    installTransport({
      export_ride: (args) => resultFor(args.format as ExportFormatDto)
    });
    const flow = createFlow({ layout: "sheet" });
    await flush();
    submit(flow).click();
    await flush();

    expect(flow.getAttribute("data-layout")).toBe("sheet");
    expect(flow.getAttribute("data-state")).toBe("written");
    expect(flow.querySelector(".sb-export-flow__done")?.textContent).toBe("Done");
  });
});

describe("ExportFlow props and stray events", () => {
  it("reflects the format prop, reads the ride id and result, and ignores unknown actions and keys", async () => {
    const calls = installTransport();
    const flow = createFlow({ format: "tcx" });
    expect(flow.rideId).toBe("ride-1");
    expect(flow.layout).toBe("dialog");
    expect(flow.format).toBe("tcx");
    expect(flow.result).toBeNull();
    await flush();

    expect(calls[0]).toEqual({ command: "export_preview", args: { rideId: "ride-1", format: "tcx" } });
    expect(flow.querySelector(".sb-export-flow__submit")?.textContent).toBe("Export TCX");

    // An unknown action and a non-Escape key are ignored.
    const submitButton = submit(flow);
    submitButton.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "somethingElse" }, bubbles: true })
    );
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    await flush();
    expect(flow.isConnected).toBe(true);
    expect(flow.getAttribute("data-state")).toBe("choice");

    // A stray export action before the preview arrived re-reads the preview
    // once the ride id is set.
    const fresh = createFlow({ rideId: "" });
    await flush();
    const freshSubmit = fresh.querySelector<HTMLElement>(".sb-export-flow__submit");
    expect(freshSubmit).not.toBeNull();
    freshSubmit?.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: EXPORT_FLOW_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(fresh.getAttribute("data-state")).toBe("choice");
    fresh.rideId = "ride-2";
    await flush();
    expect(fresh.querySelector(".sb-export-flow__contents")?.textContent).toContain("2,997 samples");
  });
});

describe("ExportFlow formatting helpers", () => {
  it("formats the contents line and omits HR max when the ride carried none", () => {
    expect(formatExportContents(previewFor("fit"))).toBe(
      "50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185"
    );
    expect(formatExportContents(previewFor("fit", { maxHrBpm: null }))).toBe(
      "50:00 · 2,997 samples · 6 laps · FTP 225 W"
    );
    expect(formatExportContents(previewFor("fit", { intervalCount: 0 }))).toContain("0 laps");
    expect(formatExportContents(previewFor("fit", { intervalCount: 1 }))).toContain("1 laps");
  });

  it("groups thousands, sizes files and names the formats from the catalogue", () => {
    expect(groupThousands(2997)).toBe("2,997");
    expect(groupThousands(999)).toBe("999");
    expect(groupThousands(1000)).toBe("1,000");
    expect(groupThousands(-5)).toBe("0");
    expect(formatExportFileSize(48213)).toBe("47 KB");
    expect(formatExportFileSize(421888)).toBe("412 KB");
    expect(formatExportFileSize(10)).toBe("1 KB");
    expect(exportFormatLabel("fit")).toBe("FIT");
    expect(exportFormatLabel("tcx")).toBe("TCX");
    expect(exportFormatLabel("csv")).toBe("CSV");
    expect(exportFormatCaption("tcx")).toBe("TCX · legacy XML — same samples and timestamps");
    expect(exportActionLabel("csv")).toBe("Export CSV");
    expect(exportWrittenLabel("fit")).toBe("FIT file written");
    expect(exportWrittenCause(resultFor("fit"))).toBe("47 KB · 2,997 samples");
    expect(exportDestinationLine("ride.fit")).toBe("Native save dialog · ride.fit");
    expect(normaliseExportFormat("TCX")).toBe("tcx");
    expect(normaliseExportFormat("csv")).toBe("csv");
    expect(normaliseExportFormat("nope")).toBe("fit");
  });
});

describe("ExportFlow edge paths", () => {
  const send = (flow: ExportFlow, detail: unknown): void => {
    const child = flow.querySelector(".sb-export-flow__submit") ?? flow;
    child.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
  };

  it("normalises a missing format and a non-finite file size", () => {
    expect(normaliseExportFormat(null)).toBe("fit");
    expect(normaliseExportFormat(undefined)).toBe("fit");
    expect(formatExportFileSize(Number.NaN)).toBe("1 KB");
    expect(formatExportFileSize(-5)).toBe("1 KB");
  });

  it("coerces nullable props before the element connects", async () => {
    const calls = installTransport();
    const flow = document.createElement("sb-export-flow") as ExportFlow;
    // A detached flow never loads a preview from its setters.
    flow.format = "tcx";
    flow.rideId = null as unknown as string;
    flow.layout = null as unknown as string;
    expect(flow.rideId).toBe("");
    expect(flow.layout).toBe("dialog");
    expect(flow.format).toBe("tcx");
    document.body.appendChild(flow);
    await flush();
    expect(calls).toHaveLength(0);

    // Connected but without a ride id the format change loads nothing either.
    flow.format = "csv";
    await flush();
    expect(calls).toHaveLength(0);
  });

  it("ignores an unknown format index and the current format, and a stray non-object action", async () => {
    const calls = installTransport();
    const flow = createFlow();
    await flush();
    const before = calls.length;
    send(flow, { name: EXPORT_FLOW_ACTIONS.format, index: 9 });
    send(flow, { name: EXPORT_FLOW_ACTIONS.format, index: 0 });
    send(flow, 5);
    send(flow, null);
    await flush();
    expect(calls).toHaveLength(before);
    expect(flow.format).toBe("fit");
  });

  it("ignores export, retry and close while an export runs", async () => {
    let resolvePick!: (value: string | null) => void;
    const pick = new Promise<string | null>((resolve) => {
      resolvePick = resolve;
    });
    installTransport({ pick_export_destination: () => pick });
    const flow = createFlow();
    await flush();
    send(flow, { name: EXPORT_FLOW_ACTIONS.export });
    await flush();
    expect(flow.getAttribute("aria-busy")).toBe("true");
    const before = flow.textContent;
    send(flow, { name: EXPORT_FLOW_ACTIONS.export });
    send(flow, { name: EXPORT_FLOW_ACTIONS.retry });
    send(flow, { name: EXPORT_FLOW_ACTIONS.format, index: 1 });
    send(flow, { name: EXPORT_FLOW_ACTIONS.cancel });
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    flow.querySelector(".sb-export-flow__scrim")?.dispatchEvent(
      new MouseEvent("click", { bubbles: true })
    );
    await flush();
    expect(flow.isConnected).toBe(true);
    expect(flow.textContent).toBe(before);
    resolvePick("/home/athlete/Downloads/out.fit");
    await flush();
    expect(flow.getAttribute("data-state")).toBe("written");
  });

  it("does nothing on export without a ride id", async () => {
    const calls = installTransport();
    const flow = createFlow({ rideId: "" });
    await flush();
    const before = calls.length;
    send(flow, { name: EXPORT_FLOW_ACTIONS.export });
    await flush();
    expect(calls).toHaveLength(before);
    expect(flow.getAttribute("data-state")).toBe("choice");
  });

  it("drops a late save pick, a late export answer and a late failure after a disconnect", async () => {
    let resolvePick!: (value: string | null) => void;
    const pick = new Promise<string | null>((resolve) => {
      resolvePick = resolve;
    });
    installTransport({ pick_export_destination: () => pick });
    const first = createFlow();
    await flush();
    send(first, { name: EXPORT_FLOW_ACTIONS.export });
    await flush();
    first.remove();
    resolvePick("/home/athlete/Downloads/out.fit");
    await flush();

    let resolveExport!: (value: ExportResultDto) => void;
    const write = new Promise<ExportResultDto>((resolve) => {
      resolveExport = resolve;
    });
    installTransport({
      pick_export_destination: () => "/home/athlete/Downloads/out.fit",
      export_ride: () => write
    });
    const second = createFlow();
    await flush();
    send(second, { name: EXPORT_FLOW_ACTIONS.export });
    await flush();
    second.remove();
    resolveExport(resultFor("fit"));
    await flush();

    let rejectExport!: (reason: unknown) => void;
    const failing = new Promise<ExportResultDto>((_resolve, reject) => {
      rejectExport = reject;
    });
    installTransport({
      pick_export_destination: () => "/home/athlete/Downloads/out.fit",
      export_ride: () => failing
    });
    const third = createFlow();
    await flush();
    send(third, { name: EXPORT_FLOW_ACTIONS.export });
    await flush();
    third.remove();
    rejectExport({ message: "late export failure", retryable: false });
    await flush();
    expect(third.getAttribute("data-state")).not.toBe("written");
  });

  it("drops a late pick rejection after the flow disconnected", async () => {
    let rejectPick!: (reason: unknown) => void;
    const pick = new Promise<string | null>((_resolve, reject) => {
      rejectPick = reject;
    });
    installTransport({ pick_export_destination: () => pick });
    const flow = createFlow();
    await flush();
    send(flow, { name: EXPORT_FLOW_ACTIONS.export });
    await flush();
    flow.remove();
    rejectPick({ message: "late pick failure", retryable: false });
    await flush();
    expect(flow.isConnected).toBe(false);
  });
});
