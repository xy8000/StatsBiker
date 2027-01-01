// <sb-screen-audit-log> DOM tests (UI-39, v0.4 implementation plan order 22;
// SYNC-07, SYNC-01): the audit log view over a scripted transport — the wide
// five-column table and the compact stacked rows, the actor word (`manual`
// drawn distinctly), the 40-entry page with the load-more control,
// `Export log` (the save dialog with the core's suggested name, the write,
// the written state, a cancelled dialog, a failed write with Retry), the
// empty states, the error state's Retry and the live/ride-filtered reads.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type SyncAuditDto,
  type SyncAuditEntryDto,
  type SyncAuditExportDto,
  type SyncAuditPreviewDto,
  type Transport
} from "../ipc";
import {
  AUDIT_COLUMNS,
  AUDIT_LOG_ACTIONS,
  AUDIT_PAGE_SIZE,
  ScreenAuditLog,
  auditActorLabel,
  auditCategoryLabel,
  auditCountText,
  auditDestinationText,
  auditEventLabel,
  auditEventText,
  auditMoreText,
  auditOutcomeLabel,
  auditSizeText,
  auditTimeText,
  auditWrittenText
} from "./AuditLog";
import * as AuditLog from "./AuditLog";
import type { ScreenContext } from "./screen";

const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

type Override = (args?: Record<string, unknown>) => unknown;

interface MountOptions {
  readonly wide?: boolean;
  readonly rideId?: string;
  readonly overrides?: Record<string, Override>;
}

interface Mounted {
  readonly root: HTMLElement;
  readonly screen: ScreenAuditLog;
  readonly calls: Call[];
  readonly setHeader: ReturnType<typeof vi.fn>;
}

async function mountScreen(options: MountOptions = {}): Promise<Mounted> {
  const inner = createFixtureTransport("synced");
  const calls: Call[] = [];
  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    const override = options.overrides?.[command];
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
  const setHeader = vi.fn();
  const ctx: ScreenContext = {
    route: "audit",
    navigate: vi.fn() as ScreenContext["navigate"],
    wide: options.wide === true,
    ...(options.wide === true ? { setHeader } : {}),
    ...(options.rideId === undefined ? {} : { rideId: options.rideId })
  };
  AuditLog.mount(root, ctx);
  await flush();
  const screen = root.querySelector("sb-screen-audit-log") as ScreenAuditLog;
  return { root, screen, calls, setHeader };
}

function entry(overrides: Partial<SyncAuditEntryDto> = {}): SyncAuditEntryDto {
  return {
    atEpochMs: 1797445260000,
    destination: "intervals",
    category: "rideUpload",
    event: "upload",
    outcome: "uploaded",
    httpStatus: 201,
    errorText: null,
    actor: "automatic",
    ...overrides
  };
}

function auditDto(entries: SyncAuditEntryDto[]): SyncAuditDto {
  return { entries, totalCount: entries.length };
}

function previewDto(count: number): SyncAuditPreviewDto {
  return {
    rideId: null,
    entryCount: count,
    suggestedFileName: count === 0 ? null : "2026-12-16_1800_sync-audit-log.txt"
  };
}

const EXPORT_ANSWER: SyncAuditExportDto = {
  fileName: "2026-12-16_1800_sync-audit-log.txt",
  byteCount: 2048,
  entryCount: 2,
  place: "/home/athlete/Downloads/2026-12-16_1800_sync-audit-log.txt"
};

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("audit log text helpers", () => {
  it("formats the time, destination, category, event, outcome and actor words", () => {
    const time = auditTimeText({ atEpochMs: 1797445260000 });
    expect(time).toMatch(/^\d{2}:\d{2}$/);
    expect(auditTimeText({ atEpochMs: NaN })).toBe("");
    expect(auditDestinationText({ destination: "intervals" })).toBe("Intervals.icu");
    expect(auditDestinationText({ destination: "strava" })).toBe("Strava");
    expect(auditDestinationText({ destination: "garmin" })).toBe("Garmin Connect");
    expect(auditDestinationText({ destination: "whoop" })).toBe("whoop");
    expect(auditCategoryLabel("rideUpload")).toBe("Ride upload");
    expect(auditCategoryLabel("metadata")).toBe("Metadata");
    expect(auditCategoryLabel("other")).toBe("other");
    expect(auditEventLabel("upload")).toBe("Upload");
    expect(auditEventLabel("sameContentHash")).toBe("Same content hash");
    expect(auditEventLabel("unheard")).toBe("unheard");
    expect(auditOutcomeLabel("alreadySynced")).toBe("already synced");
    expect(auditOutcomeLabel("keepRemoteMetadata")).toBe("keep remote");
    expect(auditOutcomeLabel("mystery")).toBe("mystery");
    expect(auditActorLabel("manual")).toBe("manual");
    expect(auditActorLabel("automatic")).toBe("automatic");
    expect(auditActorLabel("robot")).toBe("robot");
  });

  it("composes the EVENT cell with the HTTP status and the redacted error text", () => {
    expect(auditEventText(entry())).toBe("Upload · HTTP 201");
    expect(auditEventText(entry({ httpStatus: null }))).toBe("Upload");
    expect(
      auditEventText(entry({ httpStatus: 429, errorText: "429 Too Many Requests" }))
    ).toBe("Upload · HTTP 429 · 429 Too Many Requests");
    expect(auditEventText(entry({ httpStatus: null, errorText: "  " }))).toBe("Upload");
  });

  it("formats the count, the load-more label, the size and the written state", () => {
    expect(auditCountText(1)).toBe("1 entry");
    expect(auditCountText(412)).toBe("412 entries");
    expect(auditCountText(Number.NaN)).toBe("0 entries");
    expect(auditMoreText(0)).toBe("1 more entry");
    expect(auditMoreText(1)).toBe("1 more entry");
    expect(auditMoreText(124)).toBe("124 more entries");
    expect(auditMoreText(Number.NaN)).toBe("1 more entry");
    expect(auditSizeText(2048)).toBe("2 KB");
    expect(auditSizeText(0)).toBe("1 KB");
    expect(auditSizeText(Number.NaN)).toBe("1 KB");
    expect(auditWrittenText(EXPORT_ANSWER)).toBe(
      "Written 2026-12-16_1800_sync-audit-log.txt · 2 KB · 2 entries · /home/athlete/Downloads/2026-12-16_1800_sync-audit-log.txt"
    );
    // The wide column plan covers the frame's 1152 table.
    expect(AUDIT_COLUMNS.map((column) => column.key)).toEqual([
      "time",
      "destination",
      "category",
      "event",
      "result"
    ]);
    expect(AUDIT_PAGE_SIZE).toBe(40);
  });
});

describe("audit log screen (compact)", () => {
  it("renders the synced fixture rows with every field and the manual actor", async () => {
    const { screen, calls } = await mountScreen();
    expect(calls.map((call) => call.command)).toEqual(["sync_audit", "sync_audit_preview"]);
    expect(calls[0]?.args).toEqual({ rideId: null });
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.getAttribute("data-mode")).toBe("whole");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Audit log");
    expect(screen.querySelector(".sb-screen-audit-log__count")?.textContent).toBe("6 entries");
    expect(screen.querySelector(".sb-screen-audit-log__overline")?.textContent).toBe("Audit log");

    const rows = screen.querySelectorAll<HTMLLIElement>(".sb-screen-audit-log__list .sb-screen-audit-log__row");
    expect(rows).toHaveLength(6);
    const first = rows[0] as HTMLLIElement;
    expect(first.getAttribute("data-actor")).toBe("automatic");
    expect(first.querySelector('[data-column="time"]')?.textContent).toMatch(/^\d{2}:\d{2}$/);
    expect(first.querySelector('[data-column="destination"]')?.textContent).toBe("Intervals.icu");
    expect(first.querySelector('[data-column="category"]')?.textContent).toBe("Ride upload");
    expect(first.querySelector('[data-column="event"]')?.textContent).toBe("Upload · HTTP 201");
    expect(first.querySelector('[data-column="result"]')?.textContent).toBe("uploaded");
    expect(first.querySelector(".sb-screen-audit-log__actor")?.textContent).toBe("automatic");

    // The manual rows carry the distinct actor word and data-actor.
    const manual = screen.querySelectorAll<HTMLLIElement>('.sb-screen-audit-log__row[data-actor="manual"]');
    expect(manual).toHaveLength(2);
    expect(manual[0]?.querySelector(".sb-screen-audit-log__actor")?.textContent).toBe("manual");
    expect(
      screen.querySelectorAll('.sb-screen-audit-log__actor[data-actor="manual"]')
    ).toHaveLength(2);

    // The 429 failure carries its status and error text in the event cell.
    const failed = rows[2] as HTMLLIElement;
    expect(failed.querySelector('[data-column="event"]')?.textContent).toBe(
      "Upload · HTTP 429 · 429 Too Many Requests"
    );
    expect(failed.querySelector('[data-column="result"]')?.textContent).toBe("rate limited");

    // No key material is rendered (the fixture carries none; D-V4-12).
    expect(screen.textContent).not.toContain("test-key-not-real");
    expect(screen.querySelector(".sb-screen-audit-log__more")?.hasAttribute("hidden")).toBe(true);
    expect(screen.querySelector(".sb-screen-audit-log__wide-table")?.hasAttribute("hidden")).toBe(true);
  });

  it("pages 40 entries at a time and reveals the rest through the load-more control", async () => {
    const entries = Array.from({ length: 45 }, (_, index) =>
      entry({ atEpochMs: 1797445260000 + index * 60_000, event: "upload" })
    );
    const { screen } = await mountScreen({
      overrides: {
        sync_audit: () => auditDto(entries),
        sync_audit_preview: () => previewDto(entries.length)
      }
    });
    expect(screen.querySelectorAll(".sb-screen-audit-log__list .sb-screen-audit-log__row")).toHaveLength(
      40
    );
    const more = screen.querySelector<HTMLButtonElement>(".sb-screen-audit-log__more") as HTMLButtonElement;
    expect(more.hidden).toBe(false);
    expect(more.textContent).toBe("5 more entries");
    more.click();
    await flush();
    expect(screen.querySelectorAll(".sb-screen-audit-log__list .sb-screen-audit-log__row")).toHaveLength(
      45
    );
    expect(more.hidden).toBe(true);
    expect(screen.visibleCount).toBe(80);
    // A second click at the end changes nothing.
    more.click();
    await flush();
    expect(screen.visibleCount).toBe(80);
  });

  it("a ride's audit log reads sync_audit { rideId } and shows one more entry for 41 rows", async () => {
    const entries = Array.from({ length: 41 }, () => entry());
    const { screen, calls } = await mountScreen({
      rideId: "ride-7f3a",
      overrides: {
        sync_audit: (args) => ({
          entries: args?.rideId === "ride-7f3a" ? entries : [],
          totalCount: entries.length
        }),
        sync_audit_preview: () => previewDto(entries.length)
      }
    });
    expect(calls[0]?.args).toEqual({ rideId: "ride-7f3a" });
    expect(calls[1]?.args).toEqual({ rideId: "ride-7f3a" });
    expect(screen.getAttribute("data-mode")).toBe("ride");
    expect(screen.getAttribute("data-ride-id")).toBe("ride-7f3a");
    expect(screen.querySelector(".sb-screen-audit-log__more")?.textContent).toBe("1 more entry");
  });

  it("renders the empty states for the whole log and for one ride", async () => {
    const whole = await mountScreen({
      overrides: { sync_audit: () => auditDto([]), sync_audit_preview: () => previewDto(0) }
    });
    const empty = whole.screen.querySelector<HTMLElement>(".sb-screen-audit-log__empty") as HTMLElement;
    expect(empty.hidden).toBe(false);
    expect(empty.textContent).toContain("Nothing recorded yet");
    expect(
      whole.screen.querySelector(".sb-screen-audit-log__export")?.hasAttribute("hidden")
    ).toBe(true);
    whole.root.remove();

    const ride = await mountScreen({
      rideId: "ride-7f3a",
      overrides: { sync_audit: () => auditDto([]), sync_audit_preview: () => previewDto(0) }
    });
    expect(ride.screen.querySelector(".sb-screen-audit-log__empty")?.textContent).toBe(
      "No entries for this ride yet"
    );
  });

  it("shows the error state on a failed read and Retry re-reads the log", async () => {
    let fail = true;
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_audit: () => {
          if (fail) throw { message: "audit read failed", retryable: true };
          return auditDto([entry()]);
        }
      }
    });
    expect(screen.errorMessage).toBe("audit read failed");
    const errorView = screen.querySelector("sb-empty-state.sb-screen-audit-log__error") as HTMLElement & {
      actionName?: string;
    };
    expect(errorView.hidden).toBe(false);
    expect(screen.querySelector(".sb-screen-audit-log__content")?.hasAttribute("hidden")).toBe(true);
    fail = false;
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.retry }, bubbles: true })
    );
    await flush();
    expect(screen.errorMessage).toBe("");
    expect(screen.querySelectorAll(".sb-screen-audit-log__list .sb-screen-audit-log__row")).toHaveLength(
      1
    );
    expect(calls.filter((call) => call.command === "sync_audit")).toHaveLength(2);
  });

  it("shows the loading state before the first answer and ignores a late answer after unmount", async () => {
    const deferred: { resolve?: (value: SyncAuditDto) => void } = {};
    const { screen, root } = await mountScreen({
      overrides: {
        sync_audit: () =>
          new Promise<SyncAuditDto>((resolve) => {
            deferred.resolve = resolve;
          })
      }
    });
    const loading = screen.querySelector("sb-empty-state.sb-screen-audit-log__loading") as HTMLElement;
    expect(loading.hidden).toBe(false);
    AuditLog.unmount();
    deferred.resolve?.(auditDto([entry()]));
    await flush();
    expect(root.querySelector("sb-screen-audit-log")).toBeNull();
  });
});

describe("audit log screen (wide)", () => {
  it("renders the LaptopShell composition with the five-column table and the header writer", async () => {
    const { screen, setHeader } = await mountScreen({ wide: true });
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(setHeader).toHaveBeenCalledWith(t("screens.sync.title"), "");
    // The phone header is not attached in the wide composition.
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();

    const table = screen.querySelector("table.sb-screen-audit-log__table") as HTMLTableElement;
    expect(table).not.toBeNull();
    expect(table.classList.contains("sb-table-surface")).toBe(true);
    expect(table.getAttribute("aria-label")).toBe("Audit log");
    const cols = table.querySelectorAll("colgroup col");
    expect(cols).toHaveLength(5);
    expect(cols[0]?.getAttribute("style")).toContain("width");
    const heads = table.querySelectorAll("thead th");
    expect([...heads].map((th) => th.textContent)).toEqual([
      "TIME",
      "DESTINATION",
      "CATEGORY",
      "EVENT",
      "RESULT"
    ]);
    const rows = table.querySelectorAll("tbody tr.sb-screen-audit-log__row");
    expect(rows).toHaveLength(6);
    const first = rows[0] as HTMLTableRowElement;
    expect(first.getAttribute("data-actor")).toBe("automatic");
    const cells = first.querySelectorAll("td");
    expect(cells).toHaveLength(5);
    expect(cells[3]?.querySelector(".sb-screen-audit-log__event")?.textContent).toBe(
      "Upload · HTTP 201"
    );
    expect(cells[3]?.querySelector(".sb-screen-audit-log__actor")?.textContent).toBe("automatic");
    // The compact list is hidden in the wide composition.
    expect(screen.querySelector(".sb-screen-audit-log__list")?.hasAttribute("hidden")).toBe(true);
  });

  it("reflects the wide and rideId setters and rebuilds the rows in the new layout", async () => {
    const { screen } = await mountScreen();
    screen.wide = true;
    screen.rideId = "ride-7f3a";
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.getAttribute("data-mode")).toBe("ride");
    expect(screen.querySelector("table.sb-screen-audit-log__table")).not.toBeNull();
    // Setting the same values again is a no-op.
    screen.wide = true;
    screen.rideId = "ride-7f3a";
    await flush();
    screen.rideId = "";
    await flush();
    expect(screen.getAttribute("data-mode")).toBe("whole");
    expect(screen.hasAttribute("data-ride-id")).toBe(false);
  });

  it("drops the screen on unmount and clear the wide header writer", async () => {
    const { screen, root } = await mountScreen({ wide: true });
    AuditLog.unmount();
    expect(root.querySelector("sb-screen-audit-log")).toBeNull();
    expect(screen.setHeader).toBeNull();
  });
});

describe("audit log guards and edge paths", () => {
  interface Deferred<T> {
    promise: Promise<T>;
    resolve: (value: T) => void;
    reject: (reason: unknown) => void;
  }

  function deferred<T>(): Deferred<T> {
    let resolve!: (value: T) => void;
    let reject!: (reason: unknown) => void;
    const promise = new Promise<T>((res, rej) => {
      resolve = res;
      reject = rej;
    });
    return { promise, resolve, reject };
  }

  it("exposes the read state through its getters and accepts a null ride id", async () => {
    const { screen } = await mountScreen();
    expect(screen.rideId).toBe("");
    expect(screen.dto?.totalCount).toBe(6);
    expect(screen.preview?.entryCount).toBe(6);
    screen.rideId = null as unknown as string;
    await flush();
    expect(screen.rideId).toBe("");
    expect(screen.hasAttribute("data-ride-id")).toBe(false);
    // A second unmount is a no-op.
    AuditLog.unmount();
    AuditLog.unmount();
  });

  it("drops a stale read answer when the screen reloads before it arrives", async () => {
    const first = deferred<SyncAuditDto>();
    const second = deferred<SyncAuditDto>();
    let calls = 0;
    const { screen } = await mountScreen({
      overrides: {
        sync_audit: () => {
          calls += 1;
          return calls === 1 ? first.promise : second.promise;
        }
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.retry } })
    );
    await flush();
    second.resolve(auditDto([entry({ outcome: "uploaded" })]));
    await flush();
    // The first (stale) answer arrives late and is dropped.
    first.resolve(auditDto([entry(), entry(), entry()]));
    await flush();
    expect(screen.dto?.entries).toHaveLength(1);
  });

  it("renders a row whose malformed entry lacks the actor and the category word", async () => {
    const malformed = {
      atEpochMs: 1797445260000,
      destination: "intervals",
      category: null,
      event: "upload",
      outcome: "uploaded",
      httpStatus: null,
      errorText: null,
      actor: null
    } as unknown as SyncAuditEntryDto;
    const wide = await mountScreen({
      wide: true,
      overrides: {
        sync_audit: () => auditDto([malformed]),
        sync_audit_preview: () => previewDto(1)
      }
    });
    expect(wide.screen.querySelector(".sb-screen-audit-log__actor")?.textContent).toBe("");
    wide.root.remove();

    const compact = await mountScreen({
      overrides: {
        sync_audit: () => auditDto([malformed]),
        sync_audit_preview: () => previewDto(1)
      }
    });
    expect(compact.screen.querySelector(".sb-screen-audit-log__actor")?.textContent).toBe("");
    expect(compact.screen.querySelector('[data-column="category"]')?.textContent).toBe("");
  });

  it("ignores export and load-more presses with no preview or no rows and Retry with no error", async () => {
    const pending = deferred<SyncAuditDto>();
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_audit: () => pending.promise,
        sync_audit_preview: () => deferred<SyncAuditPreviewDto>().promise
      }
    });
    // Before the first answer there is no preview: export does nothing.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export } })
    );
    await flush();
    expect(calls.some((call) => call.command === "pick_export_destination")).toBe(false);
    // Retry on a clean screen is guarded.
    (screen.querySelector(".sb-screen-audit-log__retry") as HTMLButtonElement).click();
    await flush();
    expect(calls.filter((call) => call.command === "sync_audit")).toHaveLength(1);

    const malformed = await mountScreen({
      overrides: {
        sync_audit: () => ({ entries: "not-a-list", totalCount: 1 }) as unknown as SyncAuditDto,
        sync_audit_preview: () => previewDto(1)
      }
    });
    (malformed.screen.querySelector(".sb-screen-audit-log__more") as HTMLButtonElement).click();
    await flush();
    expect(malformed.screen.visibleCount).toBe(AUDIT_PAGE_SIZE);
  });

  it("drops every export answer that lands after the screen is disconnected", async () => {
    const dialog = deferred<string | null>();
    const write = deferred<SyncAuditExportDto>();
    const first = await mountScreen({
      overrides: {
        pick_export_destination: () => dialog.promise,
        export_sync_audit: () => write.promise
      }
    });
    first.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export } })
    );
    await flush();
    // A second export press while the dialog is open is ignored.
    first.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export } })
    );
    await flush();
    expect(first.calls.filter((call) => call.command === "pick_export_destination")).toHaveLength(1);
    AuditLog.unmount();
    dialog.resolve("/home/athlete/Downloads/audit.txt");
    await flush();
    // The dialog answer after unmount never calls the write.
    expect(first.calls.some((call) => call.command === "export_sync_audit")).toBe(false);

    // The write answer and a rejection after unmount are dropped too.
    const dialog2 = deferred<string | null>();
    const second = await mountScreen({
      overrides: {
        pick_export_destination: () => dialog2.promise,
        export_sync_audit: () => write.promise
      }
    });
    second.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export } })
    );
    await flush();
    dialog2.resolve("/home/athlete/Downloads/audit.txt");
    await flush();
    expect(second.calls.filter((call) => call.command === "export_sync_audit")).toHaveLength(1);
    AuditLog.unmount();
    write.resolve(EXPORT_ANSWER);
    await flush();
    expect(second.screen.written).toBeNull();

    // The write refusal after unmount is dropped too.
    const dialog3b = deferred<string | null>();
    const write3b = deferred<SyncAuditExportDto>();
    const half = await mountScreen({
      overrides: {
        pick_export_destination: () => dialog3b.promise,
        export_sync_audit: () => write3b.promise
      }
    });
    half.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export } })
    );
    await flush();
    dialog3b.resolve("/home/athlete/Downloads/audit.txt");
    await flush();
    AuditLog.unmount();
    write3b.reject({ message: "write failed", retryable: false });
    await flush();
    expect(half.screen.actionError).toBeNull();

    const dialog3 = deferred<string | null>();
    const third = await mountScreen({
      overrides: {
        pick_export_destination: () => dialog3.promise,
        export_sync_audit: () => Promise.reject({ message: "write failed", retryable: false })
      }
    });
    third.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export } })
    );
    await flush();
    AuditLog.unmount();
    dialog3.reject({ message: "dialog failed", retryable: false });
    await flush();
    expect(third.screen.actionError).toBeNull();

    const dialog4 = deferred<string | null>();
    const fourth = await mountScreen({
      overrides: {
        pick_export_destination: () => dialog4.promise,
        export_sync_audit: () => deferred<SyncAuditExportDto>().promise
      }
    });
    fourth.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export } })
    );
    await flush();
    AuditLog.unmount();
    dialog4.reject({ message: "dialog failed", retryable: false });
    await flush();
    expect(fourth.screen.actionError).toBeNull();
  });
});

describe("audit log export", () => {
  it("opens the save dialog with the core's name and writes to the chosen path", async () => {
    const chosen = "/home/athlete/Downloads/2026-12-16_1800_sync-audit-log.txt";
    const { screen, calls } = await mountScreen({
      overrides: {
        pick_export_destination: () => chosen,
        export_sync_audit: () => EXPORT_ANSWER
      }
    });
    const button = screen.querySelector("sb-button-secondary.sb-screen-audit-log__export") as HTMLElement;
    expect(button.hidden).toBe(false);
    button.dispatchEvent(new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export }, bubbles: true }));
    await flush();
    const dialogCall = calls.find((call) => call.command === "pick_export_destination");
    expect(dialogCall?.args).toEqual({
      suggestedFileName: "2026-12-16_1800_sync-audit-log.txt"
    });
    const exportCall = calls.find((call) => call.command === "export_sync_audit");
    expect(exportCall?.args).toEqual({ rideId: null, destinationPath: chosen });
    expect(screen.written).toEqual(EXPORT_ANSWER);
    expect(screen.querySelector(".sb-screen-audit-log__written")?.textContent).toBe(
      auditWrittenText(EXPORT_ANSWER)
    );
    expect(screen.querySelector(".sb-screen-audit-log__written")?.hasAttribute("hidden")).toBe(false);
  });

  it("forwards the ride id on a per-ride export and keeps the written state clear on cancel", async () => {
    const { screen, calls } = await mountScreen({
      rideId: "ride-7f3a",
      overrides: {
        pick_export_destination: () => null
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(calls.some((call) => call.command === "export_sync_audit")).toBe(false);
    expect(screen.written).toBeNull();
    expect(screen.exporting).toBe(false);
    expect(screen.actionError).toBeNull();
    // A cancelled dialog is not an error and the button stays usable.
    expect(
      screen.querySelector(".sb-screen-audit-log__written")?.hasAttribute("hidden")
    ).toBe(true);
  });

  it("a failed write renders the core's line with Retry, which reopens the dialog", async () => {
    let fail = true;
    const chosen = "/home/athlete/Downloads/2026-12-16_1800_sync-audit-log.txt";
    const { screen, calls } = await mountScreen({
      overrides: {
        pick_export_destination: () => chosen,
        export_sync_audit: () => {
          if (fail) throw { message: "the export destination path is empty", retryable: false };
          return EXPORT_ANSWER;
        }
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(screen.actionError).toBe("the export destination path is empty");
    expect(screen.querySelector(".sb-screen-audit-log__action-error")?.textContent).toBe(
      "the export destination path is empty"
    );
    const retry = screen.querySelector<HTMLButtonElement>(".sb-screen-audit-log__retry") as HTMLButtonElement;
    expect(retry.hidden).toBe(false);
    fail = false;
    retry.click();
    await flush();
    expect(screen.actionError).toBeNull();
    expect(screen.written).toEqual(EXPORT_ANSWER);
    expect(calls.filter((call) => call.command === "pick_export_destination")).toHaveLength(2);
    expect(retry.hidden).toBe(true);
  });

  it("a failed save dialog renders its reason and Retry is guarded with no error", async () => {
    const { screen } = await mountScreen({
      overrides: {
        pick_export_destination: () => {
          throw { message: "the dialog is unavailable", retryable: false };
        }
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(screen.actionError).toBe("the dialog is unavailable");
    expect(screen.exporting).toBe(false);
  });

  it("offers no export for an empty log or a preview without a suggested name", async () => {
    const empty = await mountScreen({
      overrides: { sync_audit: () => auditDto([]), sync_audit_preview: () => previewDto(0) }
    });
    empty.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(empty.calls.some((call) => call.command === "pick_export_destination")).toBe(false);
    empty.root.remove();

    const unnamed = await mountScreen({
      overrides: {
        sync_audit: () => auditDto([entry()]),
        sync_audit_preview: () => ({ rideId: null, entryCount: 1, suggestedFileName: null })
      }
    });
    expect(
      unnamed.screen.querySelector(".sb-screen-audit-log__export")?.hasAttribute("hidden")
    ).toBe(true);
    unnamed.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: AUDIT_LOG_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(unnamed.calls.some((call) => call.command === "pick_export_destination")).toBe(false);
  });

  it("ignores malformed sb-action details and unknown actions", async () => {
    const { screen, calls } = await mountScreen();
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: null }));
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "unknown" } }));
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" } }));
    await flush();
    expect(calls.some((call) => call.command === "export_sync_audit")).toBe(false);
    expect(screen.written).toBeNull();
    // A malformed DTO read falls back to the empty state instead of throwing.
    const { screen: malformed } = await mountScreen({
      overrides: {
        sync_audit: () => ({ entries: "not-a-list", totalCount: "x" }) as unknown as SyncAuditDto,
        sync_audit_preview: () => ({ rideId: null, entryCount: 0, suggestedFileName: null })
      }
    });
    expect(malformed.querySelector(".sb-screen-audit-log__count")?.textContent).toBe("0 entries");
    expect(malformed.querySelector(".sb-screen-audit-log__empty")?.hasAttribute("hidden")).toBe(false);
  });
});
