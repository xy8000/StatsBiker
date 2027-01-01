// <sb-screen-sync> DOM tests (UI-37, v0.4 implementation plan order 20):
// the L10 Sync / 12 Sync composition over the fixture and a scripted
// transport — the destination line, the ONE `Ride upload` switch row
// (Q49 = a), the queue rows with their chips and metas, the empty queue, the
// Q50 = c switch-on prompt (`Upload the N earlier rides?`), `Sync now`'s
// sync_now + sync_status re-read, the loading / error EmptyStates, the wide
// shell header writers and the guards on late or malformed input.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type SyncProbeDto,
  type SyncQueueRowDto,
  type SyncStatusDto,
  type SyncSwitchesDto,
  type Transport
} from "../ipc";
import {
  ScreenSync,
  SYNC_ACTIONS,
  aggregateStateLine,
  credentialActionLabel,
  credentialStateOf,
  credentialSummaryText,
  destinationLabel,
  destinationSyncedText,
  disconnectLabel,
  displayedState,
  isKeystoreUnavailable,
  normaliseProbeOutcome,
  promptTitle,
  queueRowLabel,
  queueRowMeta,
  rideUploadEnabled,
  screenBusy,
  stateWordLabel,
  syncStateTone
} from "./Sync";
import * as Sync from "./Sync";
import type { ScreenContext } from "./screen";
import type { SyncProvider } from "../lib/syncWords";

const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

const pad2 = (value: number): string => String(value).padStart(2, "0");

/** The 24-hour local clock time of an epoch, computed independently. */
function clockOf(epochMs: number): string {
  const date = new Date(epochMs);
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

type Override = (args?: Record<string, unknown>) => unknown;

interface MountOptions {
  readonly wide?: boolean;
  readonly provider?: SyncProvider;
  readonly overrides?: Record<string, Override>;
}

interface Mounted {
  readonly root: HTMLElement;
  readonly screen: ScreenSync;
  readonly calls: Call[];
  readonly setHeader: ReturnType<typeof vi.fn>;
  readonly setHeaderAction: ReturnType<typeof vi.fn>;
  readonly setFooterAction: ReturnType<typeof vi.fn>;
}

async function mountScreen(options: MountOptions = {}): Promise<Mounted> {
  const inner = createFixtureTransport("default");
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
  const setHeaderAction = vi.fn();
  const setFooterAction = vi.fn();
  const ctx: ScreenContext = {
    route: "sync",
    navigate: vi.fn() as ScreenContext["navigate"],
    wide: options.wide === true,
    ...(options.provider !== undefined ? { provider: options.provider } : {}),
    ...(options.wide === true ? { setHeader, setHeaderAction, setFooterAction } : {})
  };
  Sync.mount(root, ctx);
  await flush();
  const screen = root.querySelector("sb-screen-sync") as ScreenSync;
  return { root, screen, calls, setHeader, setHeaderAction, setFooterAction };
}

async function defaultStatus(): Promise<SyncStatusDto> {
  return (await createFixtureTransport("default")("sync_status")) as SyncStatusDto;
}

function switchesWith(rideUpload: boolean): SyncSwitchesDto {
  return {
    destination: "intervals",
    switches: [
      { kind: "metadata", enabled: false },
      { kind: "plannedWorkouts", enabled: false },
      { kind: "templateLibrary", enabled: false },
      { kind: "rideUpload", enabled: rideUpload }
    ]
  };
}

function row(overrides: Partial<SyncQueueRowDto> = {}): SyncQueueRowDto {
  return {
    rideId: "ride-1",
    startedAtEpochMs: 1797444000000,
    workoutName: "Sweet Spot 60",
    destination: "intervals",
    state: "queued",
    attempts: 1,
    nextAttemptAtEpochMs: 1797445320000,
    httpStatus: null,
    errorText: null,
    ...overrides
  };
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

interface Deferred<T> {
  readonly promise: Promise<T>;
  readonly resolve: (value: T) => void;
  readonly reject: (reason?: unknown) => void;
}

/** A promise whose resolver the test holds (the pending-read pattern). */
function deferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function commandNames(calls: readonly Call[]): string[] {
  return calls.map((call) => call.command);
}

afterEach(() => {
  Sync.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("sync screen helpers", () => {
  it("labels the destination and the state words from the catalogue", () => {
    expect(destinationLabel("intervals")).toBe("Intervals.icu");
    expect(destinationLabel("strava")).toBe("Strava");
    expect(destinationLabel("garmin")).toBe("Garmin Connect");
    expect(destinationLabel("whoop")).toBe("whoop");
    expect(stateWordLabel("notConfigured")).toBe("Not configured");
    expect(stateWordLabel("queued")).toBe("Queued");
    expect(stateWordLabel("uploading")).toBe("Uploading");
    expect(stateWordLabel("synced")).toBe("Synced");
    expect(stateWordLabel("conflict")).toBe("Conflict");
    expect(stateWordLabel("failed")).toBe("Failed");
    expect(stateWordLabel("mystery")).toBe("mystery");
  });

  it("builds the aggregate state line from the counts or the state word", async () => {
    const base = await defaultStatus();
    expect(aggregateStateLine(base)).toBe("1 waiting");

    expect(
      aggregateStateLine({ ...base, state: "conflict", queuedCount: 0, conflictCount: 1 })
    ).toBe("1 conflict");
    expect(
      aggregateStateLine({ ...base, state: "conflict", queuedCount: 3, conflictCount: 2 })
    ).toBe("2 conflicts · 3 waiting");
    expect(aggregateStateLine({ ...base, state: "synced", queuedCount: 0, conflictCount: 0 })).toBe(
      "Synced"
    );
    // Malformed counts never print NaN or a negative number.
    expect(
      aggregateStateLine({
        ...base,
        state: "queued",
        queuedCount: Number.NaN,
        conflictCount: -2
      })
    ).toBe("Queued");
  });

  it("derives the synced line only when a last-sync instant exists", async () => {
    const base = await defaultStatus();
    expect(destinationSyncedText(base)).toBe(`synced ${clockOf(base.lastSyncedAtEpochMs as number)}`);
    expect(destinationSyncedText({ ...base, lastSyncedAtEpochMs: null })).toBe("");
  });

  it("reads the rideUpload switch out of the four rows", async () => {
    const base = await defaultStatus();
    expect(rideUploadEnabled(base)).toBe(true);
    expect(rideUploadEnabled({ ...base, switches: switchesWith(false) })).toBe(false);
    expect(
      rideUploadEnabled({
        ...base,
        switches: {
          destination: "intervals",
          switches: [{ kind: "metadata", enabled: true }]
        }
      })
    ).toBe(false);
    expect(
      rideUploadEnabled({ ...base, switches: null as unknown as SyncSwitchesDto })
    ).toBe(false);
  });

  it("builds the queue row label and meta from the DTO fields", () => {
    expect(queueRowLabel(row({ workoutName: "Sweet Spot 60" }))).toBe("Sweet Spot 60");
    expect(queueRowLabel(row({ workoutName: null }))).toBe("—");
    expect(queueRowLabel(row({ workoutName: "" }))).toBe("—");

    const failed = row({
      startedAtEpochMs: 1797444000000,
      httpStatus: 429,
      nextAttemptAtEpochMs: 1797445320000,
      attempts: 2
    });
    const meta = queueRowMeta(failed);
    expect(meta).toContain("HTTP 429");
    expect(meta).toContain(`next attempt ${clockOf(1797445320000)}`);
    expect(meta).toContain("2 attempts");
    expect(meta.indexOf("HTTP 429")).toBeLessThan(meta.indexOf("next attempt"));
    expect(meta.indexOf("next attempt")).toBeLessThan(meta.indexOf("2 attempts"));

    const single = row({
      httpStatus: null,
      nextAttemptAtEpochMs: 1797445320000,
      attempts: 1
    });
    expect(queueRowMeta(single)).toContain(`next attempt ${clockOf(1797445320000)}`);
    expect(queueRowMeta(single)).toContain("1 attempt");
    expect(queueRowMeta(single)).not.toContain("HTTP");

    const bare = row({ httpStatus: null, nextAttemptAtEpochMs: null, attempts: 0 });
    expect(queueRowMeta(bare)).not.toContain("next attempt");
    expect(queueRowMeta(bare)).not.toContain("attempt");
    expect(queueRowMeta(bare)).not.toBe("");

    // A malformed count and start print no broken part.
    const odd = row({
      startedAtEpochMs: Number.NaN,
      httpStatus: null,
      nextAttemptAtEpochMs: Number.NaN,
      attempts: Number.NaN
    });
    expect(queueRowMeta(odd)).toBe("");
  });

  it("builds the singular and plural prompt titles", () => {
    expect(promptTitle(1)).toBe("Upload the 1 earlier ride?");
    expect(promptTitle(3)).toBe("Upload the 3 earlier rides?");
  });

  it("builds the Disconnect label with the queued count and without one", () => {
    const base = { destination: "intervals", state: "queued" } as SyncStatusDto;
    expect(disconnectLabel({ ...base, queuedCount: 0 })).toBe("Disconnect");
    expect(disconnectLabel({ ...base, queuedCount: 1 })).toBe("Disconnect · 1 ride unsynced");
    expect(disconnectLabel({ ...base, queuedCount: 2 })).toBe("Disconnect · 2 rides unsynced");
    expect(
      disconnectLabel({ ...base, queuedCount: Number.NaN as unknown as number })
    ).toBe("Disconnect");
  });
});

describe("sync screen compact composition", () => {
  it("mounts the header, the state line, the destination line, one switch row and the queue", async () => {
    const { screen, calls } = await mountScreen();

    expect(screen.classList.contains("sb-screen-sync")).toBe(true);
    expect(screen.getAttribute("data-route")).toBe("sync");
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.dto?.destination).toBe("intervals");
    expect(screen.errorMessage).toBe("");
    expect(screen.actionError).toBeNull();

    const header = screen.querySelector("sb-screen-header-phone");
    expect(header?.querySelector("h1")?.textContent).toBe("Sync");
    const back = screen.querySelector<HTMLElement>(".sb-screen-header-phone__back");
    expect(back?.hidden).toBe(false);
    const action = screen.querySelector<HTMLElement>(".sb-screen-header-phone__action");
    expect(action?.hidden).toBe(false);
    expect(action?.getAttribute("aria-label")).toBe("Sync now");
    expect(action?.textContent).toBe("⟳");

    // The aggregate state line under the header (compact only).
    const stateLine = screen.querySelector<HTMLElement>(".sb-screen-sync__state-line");
    expect(stateLine?.hidden).toBe(false);
    expect(stateLine?.textContent).toBe("1 waiting");

    // The destination line: Intervals.icu, the state word, `synced HH:MM`.
    expect(screen.querySelector(".sb-screen-sync__destination-name")?.textContent).toBe(
      "Intervals.icu"
    );
    const state = screen.querySelector(".sb-screen-sync__destination-state");
    expect(state?.textContent).toBe("Queued");
    expect(state?.getAttribute("data-state")).toBe("queued");
    const synced = screen.querySelector<HTMLElement>(".sb-screen-sync__destination-synced");
    expect(synced?.hidden).toBe(false);
    expect(synced?.textContent).toBe(`synced ${clockOf(1797445260000)}`);

    // Q49 = a: ONE switch row, Ride upload, on from the fixture.
    const toggles = screen.querySelectorAll("sb-toggle-row");
    expect(toggles).toHaveLength(1);
    expect(screen.querySelector(".sb-toggle-row__label")?.textContent).toBe("Ride upload");
    const control = screen.querySelector("sb-switch .sb-switch__control");
    expect(control?.getAttribute("aria-checked")).toBe("true");
    expect(control?.getAttribute("aria-label")).toBe("Ride upload");

    // The QUEUE section: label, one row with its chip and meta.
    expect(screen.querySelector(".sb-screen-sync__queue-label")?.textContent).toBe("Queue");
    // UI-49: the pull-only Garmin destination adds its own queue row after
    // the ride rows; the ride rows keep their `data-ride-id`.
    const rows = screen.querySelectorAll("sb-queue-row[data-ride-id]");
    expect(rows).toHaveLength(1);
    const garminRow = screen.querySelector("sb-queue-row.sb-screen-sync__garmin-row");
    expect(garminRow).not.toBeNull();
    expect(garminRow?.querySelector(".sb-queue-row__label")?.textContent).toBe(
      "Garmin Connect"
    );
    expect(screen.querySelectorAll("sb-queue-row")).toHaveLength(2);
    expect(rows[0]?.getAttribute("data-ride-id")).toBe("ride-7f3a");
    expect(rows[0]?.querySelector(".sb-queue-row__label")?.textContent).toBe("Sweet Spot 60");
    const meta = rows[0]?.querySelector(".sb-queue-row__meta")?.textContent ?? "";
    expect(meta).toContain("HTTP 429");
    expect(meta).toContain(`next attempt ${clockOf(1797445320000)}`);
    expect(meta).toContain("2 attempts");
    expect(rows[0]?.querySelector("sb-sync-state-chip .sb-sync-state-chip__label")?.textContent).toBe(
      "Queued"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__queue-empty")?.hidden).toBe(true);
    expect(rows[0]?.hasAttribute("role")).toBe(false);

    // The Disconnect button (UI-41, Q42 = a; per provider since #455) carries
    // the Intervals.icu count from `SyncStatusDto.queuedCount` — the default
    // fixture has one queued ride — and lives inside the Intervals.icu
    // section; the screen carries no global footer bar any more.
    const disconnect = screen.querySelector<HTMLButtonElement>(".sb-screen-sync__disconnect");
    expect(disconnect?.textContent).toBe("Disconnect · 1 ride unsynced");
    expect(disconnect?.hidden).toBe(false);
    const intervalsSection = screen.querySelector<HTMLElement>(
      "section.sb-screen-sync__provider[data-destination='intervals']"
    );
    expect(intervalsSection?.contains(disconnect ?? null)).toBe(true);
    expect(screen.querySelector(".sb-screen-sync__footer")).toBeNull();
    // No sheet exists before the button is pressed.
    expect(screen.querySelector("sb-disconnect-sheet")).toBeNull();

    // One read on mount, no command before a tap.
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("renders a queued, a failed (429) and a conflict row with their chips and metas", async () => {
    const base = await defaultStatus();
    const queued = row({ rideId: "ride-q", workoutName: "Sweet Spot 60", state: "queued", attempts: 0, nextAttemptAtEpochMs: null });
    const failed = row({
      rideId: "ride-f",
      workoutName: null,
      state: "failed",
      attempts: 4,
      nextAttemptAtEpochMs: 1797445320000,
      httpStatus: 429
    });
    const conflict = row({
      rideId: "ride-c",
      workoutName: "Over-Under 3 × 12",
      state: "conflict",
      attempts: 0,
      nextAttemptAtEpochMs: null
    });
    const status: SyncStatusDto = { ...base, queue: [queued, failed, conflict], queuedCount: 3 };
    const { screen } = await mountScreen({
      overrides: { sync_status: () => status }
    });

    const rows = screen.querySelectorAll("sb-queue-row[data-ride-id]");
    expect(rows).toHaveLength(3);
    expect(
      [
        ...screen.querySelectorAll(
          "sb-queue-row[data-ride-id] sb-sync-state-chip .sb-sync-state-chip__label"
        )
      ].map((node) => node.textContent)
    ).toEqual(["Queued", "Failed", "Conflict"]);
    expect(rows[0]?.querySelector(".sb-queue-row__label")?.textContent).toBe("Sweet Spot 60");
    expect(rows[1]?.querySelector(".sb-queue-row__label")?.textContent).toBe("—");
    const failedMeta = rows[1]?.querySelector(".sb-queue-row__meta")?.textContent ?? "";
    expect(failedMeta).toContain("HTTP 429");
    expect(failedMeta).toContain(`next attempt ${clockOf(1797445320000)}`);
    expect(failedMeta).toContain("4 attempts");
    const conflictMeta = rows[2]?.querySelector(".sb-queue-row__meta")?.textContent ?? "";
    expect(conflictMeta).not.toContain("next attempt");
    expect(conflictMeta).not.toContain("HTTP");
    expect(conflictMeta).not.toContain("attempt");
    expect(conflictMeta).not.toBe("");
    expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe("3 waiting");
  });

  it("shows the empty queue line and drops the synced phrase without a last sync", async () => {
    const base = await defaultStatus();
    // No Garmin record: the only queue is the ride queue (UI-49).
    const status: SyncStatusDto = {
      ...base,
      state: "synced",
      lastSyncedAtEpochMs: null,
      queuedCount: 0,
      conflictCount: 0,
      queue: [],
      garminImport: null
    };
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });

    const empty = screen.querySelector<HTMLElement>(".sb-screen-sync__queue-empty");
    expect(empty?.hidden).toBe(false);
    expect(empty?.textContent).toBe(t("screens.sync.queue.empty"));
    expect(screen.querySelectorAll("sb-queue-row")).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-sync__destination-state")?.textContent).toBe("Synced");
    const synced = screen.querySelector<HTMLElement>(".sb-screen-sync__destination-synced");
    expect(synced?.hidden).toBe(true);
    expect(synced?.textContent).toBe("");
    expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe("Synced");
  });

  it("keeps the empty line when a malformed DTO carries no queue array", async () => {
    const base = await defaultStatus();
    const status = {
      ...base,
      queue: null as unknown as SyncQueueRowDto[],
      garminImport: null
    };
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });

    expect(screen.querySelectorAll("sb-queue-row")).toHaveLength(0);
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__queue-empty")?.hidden).toBe(false);
  });

  it("calls sync_now and re-reads sync_status on Sync now", async () => {
    const { screen, calls } = await mountScreen();

    click(screen.querySelector(".sb-screen-header-phone__action"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "sync_now", "sync_status"]);
  });

  it("shows the action error line when sync_now fails and keeps the screen", async () => {
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_now: () => {
          throw { message: "sync_now failed", retryable: true };
        }
      }
    });

    click(screen.querySelector(".sb-screen-header-phone__action"));
    await flush();

    const error = screen.querySelector<HTMLElement>(".sb-screen-sync__action-error");
    expect(error?.hidden).toBe(false);
    expect(error?.textContent).toBe("sync_now failed");
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__content")?.hidden).toBe(false);
    expect(commandNames(calls)).toEqual(["sync_status", "sync_now"]);
  });

  it("runs one sync_now at a time", async () => {
    const pending = deferred<SyncStatusDto>();
    const status = await defaultStatus();
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_now: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-header-phone__action"));
    click(screen.querySelector(".sb-screen-header-phone__action"));
    await flush();
    expect(calls.filter((call) => call.command === "sync_now")).toHaveLength(1);

    pending.resolve(status);
    await flush();
    expect(commandNames(calls)).toEqual(["sync_status", "sync_now", "sync_status"]);
  });
});

describe("sync screen switch and the Q50 prompt", () => {
  it("switching off calls set_sync_switch with false, keeps the queue and re-reads", async () => {
    const base = await defaultStatus();
    let rideUpload = true;
    const status = (): SyncStatusDto => ({ ...base, switches: switchesWith(rideUpload) });
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => status(),
        set_sync_switch: (args) => {
          rideUpload = args?.enabled === true;
          return switchesWith(rideUpload);
        }
      }
    });
    expect(
      screen.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")
    ).toBe("true");

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "set_sync_switch", "sync_status"]);
    expect(calls[1]?.args).toEqual({ kind: "rideUpload", enabled: false });
    expect(
      screen.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")
    ).toBe("false");
    // Q51 = a: the queued row is still there after switching off.
    expect(screen.querySelectorAll("sb-queue-row[data-ride-id]")).toHaveLength(1);
  });

  it("switching on with no earlier rides writes the switch without asking", async () => {
    const base = await defaultStatus();
    let rideUpload = false;
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(rideUpload) }),
        set_sync_switch: (args) => {
          rideUpload = args?.enabled === true;
          return switchesWith(rideUpload);
        },
        sync_earlier_count: () => 0
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();

    expect(commandNames(calls)).toEqual([
      "sync_status",
      "sync_earlier_count",
      "set_sync_switch",
      "sync_status"
    ]);
    expect(calls[2]?.args).toEqual({ kind: "rideUpload", enabled: true });
    expect(screen.querySelector("sb-question-dialog")).toBeNull();
    expect(screen.promptEarlierCount).toBeNull();
    expect(
      screen.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")
    ).toBe("true");
  });

  it("asks Upload the N earlier rides? once and writes nothing until Upload is answered", async () => {
    const base = await defaultStatus();
    let rideUpload = false;
    const enqueued: SyncStatusDto = {
      ...base,
      queuedCount: 4,
      switches: switchesWith(true),
      queue: [
        row({ rideId: "ride-old-1" }),
        row({ rideId: "ride-old-2" }),
        row({ rideId: "ride-old-3" }),
        row({ rideId: "ride-7f3a" })
      ]
    };
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(rideUpload) }),
        set_sync_switch: (args) => {
          rideUpload = args?.enabled === true;
          return switchesWith(rideUpload);
        },
        sync_earlier_count: () => 3,
        enqueue_earlier_rides: () => enqueued
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();

    // The question is in the DOM, the switch is not written yet.
    const dialog = screen.querySelector("sb-question-dialog");
    expect(dialog).not.toBeNull();
    expect(screen.promptEarlierCount).toBe(3);
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Upload the 3 earlier rides?"
    );
    expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      t("screens.sync.prompt.body")
    );
    const buttons = [...(dialog?.querySelector(".sb-dialog-form__actions")?.children ?? [])];
    expect(buttons.map((button) => button.textContent)).toEqual(["Keep local", "Upload"]);
    expect(dialog?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    expect(commandNames(calls)).toEqual(["sync_status", "sync_earlier_count"]);
    expect(
      screen.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")
    ).toBe("false");

    // Upload: the switch is written, then the earlier rides are queued.
    click(dialog?.querySelector("sb-button-primary") ?? null);
    await flush();

    expect(commandNames(calls)).toEqual([
      "sync_status",
      "sync_earlier_count",
      "set_sync_switch",
      "enqueue_earlier_rides"
    ]);
    expect(calls[2]?.args).toEqual({ kind: "rideUpload", enabled: true });
    expect(calls[3]?.args).toEqual({ answer: "upload" });
    expect(screen.querySelector("sb-question-dialog")).toBeNull();
    expect(screen.promptEarlierCount).toBeNull();
    expect(screen.querySelectorAll("sb-queue-row[data-ride-id]")).toHaveLength(4);
    expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe("4 waiting");
  });

  it("Keep local writes the switch on, queues nothing and keeps the rides local", async () => {
    const base = await defaultStatus();
    let rideUpload = false;
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(rideUpload) }),
        set_sync_switch: (args) => {
          rideUpload = args?.enabled === true;
          return switchesWith(rideUpload);
        },
        sync_earlier_count: () => 1,
        enqueue_earlier_rides: () => {
          throw { message: "must not be called", retryable: false };
        }
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    const dialog = screen.querySelector("sb-question-dialog");
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Upload the 1 earlier ride?"
    );

    click(dialog?.querySelector("sb-button-secondary") ?? null);
    await flush();

    expect(commandNames(calls)).toEqual([
      "sync_status",
      "sync_earlier_count",
      "set_sync_switch",
      "sync_status"
    ]);
    expect(calls[2]?.args).toEqual({ kind: "rideUpload", enabled: true });
    expect(screen.querySelector("sb-question-dialog")).toBeNull();
    expect(
      screen.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")
    ).toBe("true");
  });

  it("dismissing the prompt by Escape or the scrim writes nothing and leaves the switch off", async () => {
    const base = await defaultStatus();
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(false) }),
        sync_earlier_count: () => 2
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    expect(screen.querySelector("sb-question-dialog")).not.toBeNull();

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    await flush();
    expect(screen.querySelector("sb-question-dialog")).toBeNull();
    expect(screen.promptEarlierCount).toBeNull();
    expect(commandNames(calls)).toEqual(["sync_status", "sync_earlier_count"]);
    expect(
      screen.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")
    ).toBe("false");

    // A second prompt dismissed by a scrim tap: same outcome.
    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    const shell = screen.querySelector("sb-question-dialog sb-dialog-shell");
    if (shell === null) throw new Error("question dialog shell missing");
    shell.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();
    expect(screen.querySelector("sb-question-dialog")).toBeNull();
    expect(commandNames(calls)).toEqual([
      "sync_status",
      "sync_earlier_count",
      "sync_earlier_count"
    ]);
  });

  it("ignores a second switch press while the count is in flight or the prompt is open", async () => {
    const base = await defaultStatus();
    const pending = deferred<number>();
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(false) }),
        sync_earlier_count: () => pending.promise
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    expect(calls.filter((call) => call.command === "sync_earlier_count")).toHaveLength(1);

    pending.resolve(2);
    await flush();
    expect(screen.promptEarlierCount).toBe(2);

    // The prompt is open: another press is ignored too.
    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    expect(calls.filter((call) => call.command === "sync_earlier_count")).toHaveLength(1);
    expect(calls.filter((call) => call.command === "set_sync_switch")).toHaveLength(0);
    expect(screen.promptEarlierCount).toBe(2);
  });

  it("shows the action error when the earlier-ride count fails", async () => {
    const base = await defaultStatus();
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(false) }),
        sync_earlier_count: () => {
          throw { message: "count failed", retryable: true };
        }
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();

    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__action-error")?.textContent).toBe(
      "count failed"
    );
    expect(screen.actionError).toBe("count failed");
    expect(screen.querySelector("sb-question-dialog")).toBeNull();
    expect(commandNames(calls)).toEqual(["sync_status", "sync_earlier_count"]);
  });

  it("shows the action error when set_sync_switch fails", async () => {
    const base = await defaultStatus();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(true) }),
        set_sync_switch: () => {
          throw { message: "switch failed", retryable: false };
        }
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();

    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__action-error")?.textContent).toBe(
      "switch failed"
    );
    expect(
      screen.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")
    ).toBe("true");
  });

  it("shows the action error when enqueue_earlier_rides fails", async () => {
    const base = await defaultStatus();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(false) }),
        set_sync_switch: () => switchesWith(true),
        sync_earlier_count: () => 2,
        enqueue_earlier_rides: () => {
          throw { message: "queue failed", retryable: false };
        }
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    click(screen.querySelector("sb-question-dialog sb-button-primary"));
    await flush();

    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__action-error")?.textContent).toBe(
      "queue failed"
    );
    expect(screen.querySelector("sb-question-dialog")).toBeNull();
  });
});

describe("sync screen loading and error states", () => {
  it("shows the loading EmptyState until sync_status answers", async () => {
    const pending = deferred<SyncStatusDto>();
    const status = await defaultStatus();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => pending.promise
      }
    });

    const loading = screen.querySelector<HTMLElement>("sb-empty-state.sb-screen-sync__loading");
    expect(loading?.hidden).toBe(false);
    expect(loading?.querySelector(".sb-empty-state__title")?.textContent).toBe(
      t("screens.sync.loading.title")
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__content")?.hidden).toBe(true);

    pending.resolve(status);
    await flush();
    expect(loading?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__content")?.hidden).toBe(false);
  });

  it("shows the error EmptyState with Retry and re-reads on Retry", async () => {
    let fail = true;
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => {
          if (fail) throw { message: "sync_status failed", retryable: true };
          return createFixtureTransport("default")("sync_status");
        }
      }
    });

    const errorView = screen.querySelector<HTMLElement>("sb-empty-state.sb-screen-sync__error");
    expect(errorView?.hidden).toBe(false);
    expect(screen.errorMessage).toBe("sync_status failed");
    expect(screen.dto).toBeNull();
    expect(errorView?.querySelector(".sb-empty-state__title")?.textContent).toBe(
      t("screens.sync.error.title")
    );
    expect(errorView?.querySelector(".sb-empty-state__body")?.textContent).toBe(
      "sync_status failed"
    );
    const retry = errorView?.querySelector<HTMLElement>(".sb-empty-state__action");
    expect(retry?.hidden).toBe(false);
    expect(retry?.textContent).toBe(t("screens.sync.error.retry"));
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__loading")?.hidden).toBe(true);

    fail = false;
    click(retry ?? null);
    await flush();

    expect(errorView?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__content")?.hidden).toBe(false);
    expect(commandNames(calls)).toEqual(["sync_status", "sync_status"]);
  });

  it("ignores an answer that lands after the screen unmounted", async () => {
    const pending = deferred<SyncStatusDto>();
    const status = await defaultStatus();
    const { root } = await mountScreen({
      overrides: {
        sync_status: () => pending.promise
      }
    });

    Sync.unmount();
    expect(root.querySelector("sb-screen-sync")).toBeNull();
    pending.resolve(status);
    await flush();
    expect(root.querySelector("sb-screen-sync")).toBeNull();
    expect(() => Sync.unmount()).not.toThrow();
  });

  it("drops a late sync_now answer and refusal that belong to a previous read", async () => {
    const base = await defaultStatus();
    const first = deferred<SyncStatusDto>();
    const second = deferred<SyncStatusDto>();
    let runs = 0;
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_now: () => {
          runs += 1;
          return runs === 1 ? first.promise : second.promise;
        }
      }
    });

    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.syncNow } }));
    await flush();
    // A fresh read restarts the surface generation; the stale answer is dropped.
    screen.begin();
    await flush();
    first.resolve({ ...base, queuedCount: 3, state: "queued" });
    await flush();
    expect(screen.dto?.queuedCount).toBe(1);
    expect(screen.actionError).toBeNull();

    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.syncNow } }));
    await flush();
    screen.begin();
    await flush();
    second.reject({ message: "late failure", retryable: true });
    await flush();
    expect(screen.actionError).toBeNull();
    expect(calls.filter((call) => call.command === "sync_now")).toHaveLength(2);
  });

  it("accepts update() without a DTO", async () => {
    const { screen } = await mountScreen();
    expect(() => Sync.update({ state: "queued" })).not.toThrow();
    expect(screen.isConnected).toBe(true);
  });
});

describe("sync screen wide composition", () => {
  it("attaches only the body, writes the shell header and subtitle and puts Sync now in the footer", async () => {
    const { screen, setHeader, setHeaderAction, setFooterAction } = await mountScreen({ wide: true });

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.firstElementChild).toBe(screen.querySelector(".sb-screen-sync__body"));
    expect(setHeader).toHaveBeenLastCalledWith("Sync", "1 waiting");
    // Operator finding V17-1: no header action; `Sync now` is the shell footer
    // primary, enabled while the screen is idle.
    expect(setHeaderAction).not.toHaveBeenCalled();
    expect(setFooterAction).toHaveBeenLastCalledWith(
      "Sync now",
      SYNC_ACTIONS.syncNow,
      false
    );
    // The subtitle carries the aggregate line, so the phone body line is hidden.
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__state-line")?.hidden).toBe(true);
  });

  it("disables the footer Sync now while a sync run is in flight and enables it after", async () => {
    const pending = deferred<SyncStatusDto>();
    const status = await defaultStatus();
    const { screen, setFooterAction } = await mountScreen({
      wide: true,
      overrides: { sync_now: () => pending.promise }
    });
    expect(setFooterAction).toHaveBeenLastCalledWith("Sync now", SYNC_ACTIONS.syncNow, false);

    // The shell forwards the footer primary's sb-action to the screen.
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.syncNow } }));
    await flush();
    expect(setFooterAction).toHaveBeenLastCalledWith("Sync now", SYNC_ACTIONS.syncNow, true);

    pending.resolve(status);
    await flush();
    expect(setFooterAction).toHaveBeenLastCalledWith("Sync now", SYNC_ACTIONS.syncNow, false);
  });

  it("answers the shell-forwarded Sync now action dispatched on the screen", async () => {
    const { screen, calls } = await mountScreen({ wide: true });

    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.syncNow } }));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "sync_now", "sync_status"]);
  });

  it("shows the Audit log link on the laptop only and routes it to the audit view (UI-39)", async () => {
    const wide = await mountScreen({ wide: true });
    const link = wide.screen.querySelector<HTMLButtonElement>(".sb-screen-sync__audit-link");
    expect(link?.hidden).toBe(false);
    expect(link?.textContent).toBe("Audit log ›");
    const routed: Array<Record<string, unknown>> = [];
    wide.root.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && "route" in detail) routed.push({ ...detail });
    });
    link?.click();
    await flush();
    expect(routed).toEqual([{ name: SYNC_ACTIONS.auditLog, route: "audit" }]);
    wide.root.remove();

    const compact = await mountScreen();
    const hidden = compact.screen.querySelector<HTMLButtonElement>(".sb-screen-sync__audit-link");
    expect(hidden?.hidden).toBe(true);
  });

  it("switches back to compact on the wide prop change and keeps the skeleton", async () => {
    const { screen, setFooterAction } = await mountScreen({ wide: true });
    const body = screen.querySelector(".sb-screen-sync__body");

    screen.wide = false;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.hasAttribute("wide")).toBe(false);
    expect(screen.firstElementChild).toBe(screen.querySelector("sb-screen-header-phone"));
    expect(screen.querySelector(".sb-screen-sync__body")).toBe(body);
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__state-line")?.hidden).toBe(false);
    // The compact composition clears the wide shell footer bar.
    expect(setFooterAction).toHaveBeenLastCalledWith("", "", false);

    // Setting the same value again is a no-op (no second render).
    const header = screen.querySelector("sb-screen-header-phone");
    screen.wide = false;
    await flush();
    expect(screen.querySelector("sb-screen-header-phone")).toBe(header);

    // A second render in the same layout keeps the attached children.
    screen.requestRender();
    await flush();
    expect(screen.firstElementChild).toBe(header);

    // A non-boolean value reads as false.
    screen.wide = "yes" as unknown as boolean;
    await flush();
    expect(screen.wide).toBe(false);
    expect(screen.getAttribute("data-layout")).toBe("compact");
  });

  it("keeps a wide header subtitle empty before the first answer", async () => {
    const pending = deferred<SyncStatusDto>();
    const { setHeader } = await mountScreen({
      wide: true,
      overrides: {
        sync_status: () => pending.promise
      }
    });

    expect(setHeader).toHaveBeenLastCalledWith("Sync", "");
    pending.resolve(await defaultStatus());
    await flush();
    expect(setHeader).toHaveBeenLastCalledWith("Sync", "1 waiting");
  });
});

describe("sync screen input guards", () => {
  it("ignores malformed and unknown sb-action events", async () => {
    const { screen, calls } = await mountScreen();

    screen.dispatchEvent(new CustomEvent("sb-action", { detail: null }));
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: 5 }));
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" } }));
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: {} }));
    // Prompt answers without an open prompt are ignored.
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.promptUpload } }));
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.promptKeepLocal } })
    );
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.promptDismiss } }));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("ignores a toggle before the first answer and a toggle without a checked value asks for off", async () => {
    const pending = deferred<SyncStatusDto>();
    const status = await defaultStatus();
    let firstAnswer = true;
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => {
          if (firstAnswer) {
            firstAnswer = false;
            return pending.promise;
          }
          return status;
        },
        set_sync_switch: () => switchesWith(false)
      }
    });

    // No DTO yet: the toggle is ignored.
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.toggle, checked: true } }));
    await flush();
    expect(calls.filter((call) => call.command === "set_sync_switch")).toHaveLength(0);

    pending.resolve(status);
    await flush();

    // A toggle action without `checked` asks for off (the safe direction).
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.toggle } }));
    await flush();
    expect(calls.find((call) => call.command === "set_sync_switch")?.args).toEqual({
      kind: "rideUpload",
      enabled: false
    });
  });

  it("keeps the question dialog attached across a wide/compact change while open", async () => {
    const base = await defaultStatus();
    const { screen } = await mountScreen({
      wide: true,
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(false) }),
        sync_earlier_count: () => 2
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    expect(screen.querySelector("sb-question-dialog")).not.toBeNull();

    screen.wide = false;
    await flush();
    expect(screen.lastElementChild?.tagName.toLowerCase()).toBe("sb-question-dialog");
    expect(screen.firstElementChild?.tagName.toLowerCase()).toBe("sb-screen-header-phone");

    screen.wide = true;
    await flush();
    expect(screen.lastElementChild?.tagName.toLowerCase()).toBe("sb-question-dialog");
    expect(screen.children).toHaveLength(2);
  });

  it("drops a late toggle answer after unmount without throwing", async () => {
    const base = await defaultStatus();
    const pending = deferred<number>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(false) }),
        sync_earlier_count: () => pending.promise
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    Sync.unmount();
    pending.resolve(1);
    await flush();
    expect(screen.isConnected).toBe(false);
  });

  it("drops a late failed toggle answer after unmount without throwing", async () => {
    const base = await defaultStatus();
    const pending = deferred<number>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => ({ ...base, switches: switchesWith(false) }),
        sync_earlier_count: () => pending.promise
      }
    });

    click(screen.querySelector("sb-switch .sb-switch__control"));
    await flush();
    Sync.unmount();
    pending.reject({ message: "late failure", retryable: true });
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.actionError).toBeNull();
  });
});

// ---- the credential surface (UI-38, SYNC-09, Q41 = a) ---------------------

type CredentialWord = "none" | "saved" | "rejected";

function withCredential(
  base: SyncStatusDto,
  state: CredentialWord,
  lastFour: string | null
): SyncStatusDto {
  return { ...base, credential: { saved: state !== "none", lastFour, state } };
}

function credentialDialog(screen: ScreenSync): Element {
  const dialog = screen.querySelector("sb-credential-dialog");
  if (dialog === null) throw new Error("credential dialog not attached");
  return dialog;
}

function credentialInput(screen: ScreenSync): HTMLInputElement {
  const input = credentialDialog(screen).querySelector<HTMLInputElement>(
    ".sb-credential-dialog__field"
  );
  if (input === null) throw new Error("credential field missing");
  return input;
}

function typeKey(screen: ScreenSync, value: string): void {
  const input = credentialInput(screen);
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

function dialogButton(screen: ScreenSync, label: string): Element {
  const dialog = credentialDialog(screen);
  const match = [...dialog.querySelectorAll(".sb-dialog-form__actions > *")].find(
    (button) => button.textContent === label
  );
  if (match === undefined) throw new Error(`dialog button missing: ${label}`);
  return match;
}

describe("sync screen credential helpers", () => {
  it("reads the credential record and normalises malformed DTOs", async () => {
    const base = await defaultStatus();
    expect(credentialStateOf(base)).toBe("saved");
    expect(credentialStateOf(withCredential(base, "none", null))).toBe("none");
    expect(credentialStateOf(withCredential(base, "rejected", "7f2a"))).toBe("rejected");

    const odd = { ...base, credential: null as unknown as SyncStatusDto["credential"] };
    expect(credentialStateOf(odd)).toBe("none");
    const oddState = {
      ...base,
      credential: { saved: true, lastFour: 42, state: "mystery" } as unknown as SyncStatusDto["credential"]
    };
    expect(credentialStateOf(oddState)).toBe("none");
  });

  it("builds the mask line and the trigger line for the three states without key characters", async () => {
    const base = await defaultStatus();

    expect(credentialSummaryText(withCredential(base, "none", null))).toBe("No key saved");
    // Operator finding V17-2: the saved and rejected lines print the mask word
    // only, even when the DTO carries the key's last four characters.
    const saved = credentialSummaryText(withCredential(base, "saved", "7f2a"));
    expect(saved).toBe("••••");
    expect(saved).not.toContain("7f2a");
    expect(credentialSummaryText(withCredential(base, "saved", null))).toBe("••••");
    const rejected = credentialSummaryText(withCredential(base, "rejected", "7f2a"));
    expect(rejected).toBe("HTTP 401 · Paused · ••••");
    expect(rejected).not.toContain("7f2a");
    expect(credentialSummaryText(withCredential(base, "rejected", null))).toBe(
      "HTTP 401 · Paused · ••••"
    );

    expect(credentialActionLabel(withCredential(base, "none", null))).toBe("Save key");
    expect(credentialActionLabel(withCredential(base, "saved", "7f2a"))).toBe("Replace key");
    expect(credentialActionLabel(withCredential(base, "rejected", "7f2a"))).toBe("Replace key");
  });

  it("recognises the core's keystore-unavailable refusal", () => {
    expect(isKeystoreUnavailable({ message: "secret store unavailable", retryable: false })).toBe(
      true
    );
    expect(
      isKeystoreUnavailable({ message: "Secret Store Unavailable (keyring)", retryable: false })
    ).toBe(true);
    expect(
      isKeystoreUnavailable({
        message: "the API key is too short: at least 4 characters are needed",
        retryable: false
      })
    ).toBe(false);
    expect(isKeystoreUnavailable({ message: "", retryable: false })).toBe(false);
  });
});

describe("sync screen credential surface", () => {
  it("shows the saved credential line and opens the saved surface, not a key field", async () => {
    const { screen, calls } = await mountScreen();

    expect(screen.querySelector(".sb-screen-sync__credential-label")?.textContent).toBe("API key");
    const value = screen.querySelector<HTMLElement>(".sb-screen-sync__credential-value");
    expect(value?.textContent).toBe("••••");
    expect(value?.getAttribute("data-credential-state")).toBe("saved");
    // No character of the stored key is rendered (Operator finding V17-2).
    expect(screen.textContent ?? "").not.toContain("7f2a");
    const action = screen.querySelector<HTMLElement>(".sb-screen-sync__credential-action");
    expect(action?.textContent).toBe("Replace key");
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();

    click(action);
    await flush();

    expect(screen.credentialOpen).toBe(true);
    expect(screen.credentialEntry).toBe(false);
    const dialog = credentialDialog(screen);
    expect(dialog.querySelector(".sb-credential-dialog__masked")?.textContent).toBe("••••");
    expect(screen.textContent ?? "").not.toContain("7f2a");
    expect(dialog.querySelector<HTMLElement>(".sb-credential-dialog__field")?.hidden).toBe(true);
    expect(dialog.querySelector("sb-button-primary")?.textContent).toBe("Replace key");
    expect(dialog.querySelector("sb-button-secondary")?.textContent).toBe("Turn sync off");
    // Opening the surface sends nothing.
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("renders the empty credential, saves a typed key and re-renders the mask without key characters", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const probe: SyncProbeDto = {
      status: saved,
      outcome: "accepted",
      httpStatus: 200,
      errorText: null
    };
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => saved,
        probe_credential: () => probe
      }
    });

    // The screen line: `No key saved` + `Save key`.
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );
    expect(screen.querySelector(".sb-screen-sync__credential-action")?.textContent).toBe(
      "Save key"
    );

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();

    expect(screen.credentialEntry).toBe(true);
    const dialog = credentialDialog(screen);
    expect(dialog.querySelector(".sb-credential-dialog__empty")?.textContent).toBe("No key saved");
    expect(dialog.querySelector(".sb-credential-dialog__purpose")?.textContent).toBe(
      t("screens.sync.credential.purpose")
    );
    const input = credentialInput(screen);
    expect(input.type).toBe("password");
    expect(input.hidden).toBe(false);

    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    // Saving closes the dialog and starts the connection attempt by itself
    // (Operator finding V17-3): status, then set_credential, then the probe.
    expect(commandNames(calls)).toEqual(["sync_status", "set_credential", "probe_credential"]);
    expect(calls[1]?.args).toEqual({ destination: "intervals", apiKey: "dummy-key-9f3c" });

    // The answer re-renders the bare mask on the screen line — never a
    // character of the saved key (Operator finding V17-2).
    expect(screen.credentialOpen).toBe(false);
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "••••"
    );
    expect(screen.querySelector(".sb-screen-sync__credential-action")?.textContent).toBe(
      "Replace key"
    );
    expect(screen.textContent ?? "").not.toContain("9f3c");

    // The typed key is gone from the DOM at once (never in a snapshot).
    expect(input.value).toBe("");
    expect(screen.innerHTML).not.toContain("dummy-key-9f3c");
    expect(screen.textContent ?? "").not.toContain("dummy-key-9f3c");
  });

  it("never logs the typed key (console calls and the rendered DOM stay clean)", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const spies = (["log", "info", "warn", "error", "debug"] as const).map((method) =>
      vi.spyOn(console, method).mockImplementation(() => undefined)
    );
    try {
      const { screen } = await mountScreen({
        overrides: {
          sync_status: () => empty,
          set_credential: () => saved
        }
      });
      click(screen.querySelector(".sb-screen-sync__credential-action"));
      await flush();
      typeKey(screen, "dummy-key-9f3c");
      click(dialogButton(screen, "Save key"));
      await flush();

      for (const spy of spies) {
        for (const call of spy.mock.calls) {
          expect(JSON.stringify(call)).not.toContain("dummy-key-9f3c");
        }
      }
      expect(screen.innerHTML).not.toContain("dummy-key-9f3c");
    } finally {
      for (const spy of spies) spy.mockRestore();
    }
  });

  it("sends nothing for an empty field and says what is missing", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => empty }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    click(dialogButton(screen, "Save key"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status"]);
    const refusal = credentialDialog(screen).querySelector<HTMLElement>(
      ".sb-credential-dialog__refusal"
    );
    expect(refusal?.hidden).toBe(false);
    expect(refusal?.textContent).toBe(t("screens.sync.credential.required"));
    expect(screen.credentialRefusal).toBe(t("screens.sync.credential.required"));

    // Whitespace-only is empty too.
    typeKey(screen, "   ");
    click(dialogButton(screen, "Save key"));
    await flush();
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("renders the keystore-unavailable refusal, keeps none and offers the retry", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => {
          throw { message: "secret store unavailable", retryable: false };
        }
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "set_credential"]);
    expect(screen.credentialRefusal).toBe(t("screens.sync.credential.noKeystore"));
    const dialog = credentialDialog(screen);
    const refusal = dialog.querySelector<HTMLElement>(".sb-credential-dialog__refusal");
    expect(refusal?.hidden).toBe(false);
    expect(refusal?.textContent).toBe(t("screens.sync.credential.noKeystore"));
    // The record stays `none`: the empty line and the entry form remain, the
    // field is empty again, and the retry is the still-present Save key.
    expect(dialog.querySelector(".sb-credential-dialog__empty")?.textContent).toBe("No key saved");
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );
    expect(credentialInput(screen).hidden).toBe(false);
    expect(credentialInput(screen).value).toBe("");
    expect(dialogButton(screen, "Save key").hasAttribute("disabled")).toBe(false);

    // The retry calls set_credential again.
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();
    expect(calls.filter((call) => call.command === "set_credential")).toHaveLength(2);
  });

  it("prints the core's own refusal for a key it rejected", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => {
          throw {
            message: "the API key is too short: at least 4 characters are needed",
            retryable: false
          };
        }
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "abc");
    click(dialogButton(screen, "Save key"));
    await flush();

    const refusal = credentialDialog(screen).querySelector<HTMLElement>(
      ".sb-credential-dialog__refusal"
    );
    expect(refusal?.textContent).toBe(
      "the API key is too short: at least 4 characters are needed"
    );
    expect(screen.credentialRefusal).not.toBe(t("screens.sync.credential.noKeystore"));
  });

  it("renders the rejected state with HTTP 401, the bare mask and the two actions", async () => {
    const base = await defaultStatus();
    const rejected = withCredential(base, "rejected", "7f2a");
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => rejected }
    });

    // The trigger line: the master's words over the bare mask, no key chars.
    const value = screen.querySelector<HTMLElement>(".sb-screen-sync__credential-value");
    expect(value?.textContent).toBe("HTTP 401 · Paused · ••••");
    expect(screen.textContent ?? "").not.toContain("7f2a");
    expect(value?.getAttribute("data-credential-state")).toBe("rejected");
    const action = screen.querySelector<HTMLElement>(".sb-screen-sync__credential-action");
    expect(action?.textContent).toBe("Replace key");
    expect(action?.getAttribute("data-credential-state")).toBe("rejected");

    click(action);
    await flush();

    const dialog = credentialDialog(screen);
    const rejectedLine = dialog.querySelector<HTMLElement>(".sb-credential-dialog__rejected");
    expect(rejectedLine?.hidden).toBe(false);
    expect(rejectedLine?.textContent).toContain("HTTP 401");
    expect(rejectedLine?.textContent).toContain("Paused");
    expect(dialog.querySelector(".sb-credential-dialog__masked")?.textContent).toBe("••••");
    expect(dialog.querySelector<HTMLElement>(".sb-credential-dialog__rejected-body")?.hidden).toBe(
      false
    );
    expect(dialog.querySelector<HTMLElement>(".sb-credential-dialog__field")?.hidden).toBe(true);
    expect(dialog.querySelector("sb-button-primary")?.textContent).toBe("Replace key");
    expect(dialog.querySelector("sb-button-secondary")?.textContent).toBe("Turn sync off");
    // No key material anywhere in the DOM: the DTO record is the only source
    // and its last four characters are never rendered (V17-2).
    expect(JSON.stringify(rejected.credential)).toBe(
      JSON.stringify({ saved: true, lastFour: "7f2a", state: "rejected" })
    );
    expect(dialog.querySelector<HTMLInputElement>("input")?.value).toBe("");
    expect(screen.textContent ?? "").not.toContain("apiKey");
    expect(screen.textContent ?? "").not.toContain("7f2a");
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("Replace key turns the rejected surface into the entry form and saves the new key", async () => {
    const base = await defaultStatus();
    const rejected = withCredential(base, "rejected", "7f2a");
    const saved = withCredential(base, "saved", "9f3c");
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => rejected,
        set_credential: () => saved
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    click(dialogButton(screen, "Replace key"));
    await flush();

    expect(screen.credentialEntry).toBe(true);
    const dialog = credentialDialog(screen);
    expect(dialog.querySelector<HTMLElement>(".sb-credential-dialog__field")?.hidden).toBe(false);
    // The stored key's mask stays visible over the field; the rejected line
    // stays as the context for the replacement.
    expect(dialog.querySelector(".sb-credential-dialog__masked")?.textContent).toBe("••••");
    expect(dialog.querySelector<HTMLElement>(".sb-credential-dialog__rejected")?.hidden).toBe(
      false
    );
    expect(dialog.querySelector("sb-button-primary")?.textContent).toBe("Save key");

    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "set_credential", "probe_credential"]);
    expect(calls[1]?.args).toEqual({ destination: "intervals", apiKey: "dummy-key-9f3c" });
    expect(screen.credentialOpen).toBe(false);
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "••••"
    );
    expect(screen.querySelector(".sb-screen-sync__credential-action")?.textContent).toBe(
      "Replace key"
    );
    expect(screen.textContent ?? "").not.toContain("9f3c");
  });

  it("Turn sync off calls set_sync_switch off, closes the surface and keeps the queue", async () => {
    const base = await defaultStatus();
    const rejected = withCredential(base, "rejected", "7f2a");
    let rideUpload = true;
    const status = (): SyncStatusDto => ({
      ...withCredential(base, "rejected", "7f2a"),
      switches: switchesWith(rideUpload)
    });
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => status(),
        set_sync_switch: (args) => {
          rideUpload = args?.enabled === true;
          return switchesWith(rideUpload);
        }
      }
    });
    expect(rejected.credential.state).toBe("rejected");

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    click(dialogButton(screen, "Turn sync off"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "set_sync_switch", "sync_status"]);
    expect(calls[1]?.args).toEqual({ kind: "rideUpload", enabled: false });
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
    expect(screen.credentialOpen).toBe(false);
    // Q51 = a: the queued row stays after switching off.
    expect(screen.querySelectorAll("sb-queue-row[data-ride-id]")).toHaveLength(1);
    expect(screen.querySelector("sb-switch .sb-switch__control")?.getAttribute("aria-checked")).toBe(
      "false"
    );
  });

  it("closes the surface from the close control, a scrim tap and Escape without a command", async () => {
    const { screen, calls } = await mountScreen();
    const open = async (): Promise<void> => {
      click(screen.querySelector(".sb-screen-sync__credential-action"));
      await flush();
      expect(screen.querySelector("sb-credential-dialog")).not.toBeNull();
    };

    await open();
    click(credentialDialog(screen).querySelector(".sb-dialog-form__close"));
    await flush();
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();

    await open();
    click(credentialDialog(screen).querySelector("sb-dialog-shell"));
    await flush();
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();

    await open();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();

    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("ignores a second Save key while the first is in flight", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const pending = deferred<SyncStatusDto>();
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    expect(calls.filter((call) => call.command === "set_credential")).toHaveLength(1);
    const primary = credentialDialog(screen).querySelector(".sb-dialog-form__actions > sb-button-primary");
    expect(primary?.hasAttribute("disabled")).toBe(true);
    expect(credentialInput(screen).disabled).toBe(true);

    // A second press and a stray Replace key while saving do nothing.
    click(primary);
    credentialDialog(screen).dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true, detail: { name: "credentialReplaceKey" } })
    );
    await flush();
    expect(calls.filter((call) => call.command === "set_credential")).toHaveLength(1);
    expect(screen.credentialEntry).toBe(true);

    pending.resolve(saved);
    await flush();
    expect(screen.credentialEntry).toBe(false);
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "••••"
    );
    expect(screen.textContent ?? "").not.toContain("9f3c");
  });

  it("ignores the trigger while busy and Turn sync off while busy", async () => {
    const base = await defaultStatus();
    const first = deferred<SyncStatusDto>();
    const second = deferred<SyncStatusDto>();
    let run = 0;
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_now: () => {
          run += 1;
          return run === 1 ? first.promise : second.promise;
        }
      }
    });

    // Sync now puts the screen in its busy state; the trigger does nothing.
    click(screen.querySelector(".sb-screen-header-phone__action"));
    await flush();
    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
    expect(screen.credentialOpen).toBe(false);

    first.resolve(base);
    await flush();
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();

    // Open the surface, start Sync now behind it, then press Turn sync off:
    // the switch write waits for the run.
    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    click(screen.querySelector(".sb-screen-header-phone__action"));
    await flush();
    click(dialogButton(screen, "Turn sync off"));
    await flush();
    expect(calls.some((call) => call.command === "set_sync_switch")).toBe(false);
    expect(screen.querySelector("sb-credential-dialog")).not.toBeNull();

    second.resolve(base);
    await flush();
    expect(calls.filter((call) => call.command === "sync_now")).toHaveLength(2);
  });

  it("ignores stray credential actions while the surface is closed", async () => {
    const { screen, calls } = await mountScreen();

    for (const name of ["credentialSaveKey", "credentialClose", "credentialReplaceKey"]) {
      screen.dispatchEvent(new CustomEvent("sb-action", { bubbles: true, detail: { name } }));
    }
    await flush();
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
    expect(screen.credentialOpen).toBe(false);
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("drops a late set_credential answer after unmount", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const pending = deferred<SyncStatusDto>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();
    Sync.unmount();
    pending.resolve(withCredential(base, "saved", "9f3c"));
    await flush();
    expect(screen.isConnected).toBe(false);
  });

  it("drops a late refused set_credential answer after unmount", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const pending = deferred<SyncStatusDto>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();
    Sync.unmount();
    pending.reject({ message: "secret store unavailable", retryable: false });
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.credentialRefusal).toBe("");
  });

  it("drops a set_credential answer that belongs to a previous read", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const pending = deferred<SyncStatusDto>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    // A fresh read restarts the surface generation; the stale answer is dropped.
    screen.begin();
    await flush();
    pending.resolve(withCredential(base, "saved", "aaaa"));
    await flush();
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );
    expect(screen.credentialOpen).toBe(false);
  });

  it("drops a set_credential refusal that belongs to a previous read", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const pending = deferred<SyncStatusDto>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    screen.begin();
    await flush();
    pending.reject({ message: "secret store unavailable", retryable: false });
    await flush();
    expect(screen.credentialRefusal).toBe("");
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );
  });

  it("works inside the wide composition with the dialog as the last child", async () => {
    const base = await defaultStatus();
    const rejected = withCredential(base, "rejected", "7f2a");
    const { screen } = await mountScreen({
      wide: true,
      overrides: { sync_status: () => rejected }
    });

    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "HTTP 401 · Paused · ••••"
    );
    expect(screen.textContent ?? "").not.toContain("7f2a");
    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();

    expect(screen.children).toHaveLength(2);
    expect(screen.lastElementChild?.tagName.toLowerCase()).toBe("sb-credential-dialog");
    click(credentialDialog(screen).querySelector(".sb-dialog-form__close"));
    await flush();
    expect(screen.children).toHaveLength(1);
    expect(screen.firstElementChild?.tagName.toLowerCase()).toBe("div");
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
  });
});

// ---- Operator findings V17-3 + V17-4 (2026-12-25) ---------------------------

describe("sync screen connection attempt after a saved key (V17-3)", () => {
  const destinationLine = (screen: ScreenSync): HTMLElement =>
    screen.querySelector<HTMLElement>(".sb-screen-sync__destination") as HTMLElement;

  it("saving a key starts the probe by itself: spinner while it runs, then the green synced bubble", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const synced: SyncStatusDto = {
      ...saved,
      state: "synced",
      queue: [],
      queuedCount: 0,
      conflictCount: 0,
      nextAttemptAtEpochMs: null
    };
    const pending = deferred<SyncProbeDto>();
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => saved,
        probe_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    // The probe runs on its own; the dialog is closed so the screen shows it.
    expect(commandNames(calls)).toEqual(["sync_status", "set_credential", "probe_credential"]);
    expect(screen.credentialOpen).toBe(false);
    expect(screen.probing).toBe(true);
    expect(screen.probeOutcome).toBeNull();
    const destination = destinationLine(screen);
    expect(destination.getAttribute("data-busy")).toBe("true");
    expect(destination.querySelector(".sb-screen-sync__spinner")?.getAttribute("aria-hidden")).toBe(
      "true"
    );
    const state = screen.querySelector<HTMLElement>(".sb-screen-sync__destination-state");
    // The state word is still the status word while the probe runs; the spinner
    // marks the work (no state word of the probe itself is invented).
    expect(state?.textContent).toBe("Queued");

    // 200 accepted → the synced state in the success tone, spinner off.
    pending.resolve({ status: synced, outcome: "accepted", httpStatus: 200, errorText: null });
    await flush();

    expect(screen.probing).toBe(false);
    expect(screen.probeOutcome).toBe("accepted");
    expect(destination.getAttribute("data-busy")).toBe("false");
    expect(state?.textContent).toBe("Synced");
    expect(state?.getAttribute("data-state")).toBe("synced");
    expect(state?.getAttribute("data-tone")).toBe("success");
    expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe("Synced");
    const error = screen.querySelector<HTMLElement>(".sb-screen-sync__action-error");
    expect(error?.hidden).toBe(true);
    expect(screen.textContent ?? "").not.toContain("9f3c");
  });

  it("a 401 rejection shows the existing rejected state in the danger tone", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const rejected: SyncStatusDto = {
      ...withCredential(base, "rejected", "9f3c"),
      state: "failed",
      queue: [],
      queuedCount: 0,
      conflictCount: 0,
      nextAttemptAtEpochMs: null
    };
    const pending = deferred<SyncProbeDto>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => saved,
        probe_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();
    expect(destinationLine(screen).getAttribute("data-busy")).toBe("true");

    pending.resolve({
      status: rejected,
      outcome: "rejected",
      httpStatus: 401,
      errorText: "401 Unauthorized: bad key"
    });
    await flush();

    expect(screen.probing).toBe(false);
    expect(screen.probeOutcome).toBe("rejected");
    expect(destinationLine(screen).getAttribute("data-busy")).toBe("false");
    const state = screen.querySelector<HTMLElement>(".sb-screen-sync__destination-state");
    expect(state?.textContent).toBe("Failed");
    expect(state?.getAttribute("data-state")).toBe("failed");
    expect(state?.getAttribute("data-tone")).toBe("danger");
    expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe("Failed");
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "HTTP 401 · Paused · ••••"
    );
    expect(screen.querySelector(".sb-screen-sync__credential-action")?.textContent).toBe(
      "Replace key"
    );
    expect(screen.textContent ?? "").not.toContain("9f3c");
    // The rejected state carries its own copy; the raw probe reason is not
    // repeated on the action-error line.
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__action-error")?.hidden).toBe(true);
  });

  it("a network or other failure shows the failed state with its redacted reason", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const stillSynced: SyncStatusDto = {
      ...saved,
      state: "synced",
      queue: [],
      queuedCount: 0,
      conflictCount: 0,
      nextAttemptAtEpochMs: null
    };
    const pending = deferred<SyncProbeDto>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => saved,
        probe_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    pending.resolve({
      status: stillSynced,
      outcome: "failed",
      httpStatus: null,
      errorText: "credential probe request failed: connection refused"
    });
    await flush();

    expect(screen.probeOutcome).toBe("failed");
    expect(screen.probeError).toBe("credential probe request failed: connection refused");
    const state = screen.querySelector<HTMLElement>(".sb-screen-sync__destination-state");
    expect(state?.textContent).toBe("Failed");
    expect(state?.getAttribute("data-state")).toBe("failed");
    expect(state?.getAttribute("data-tone")).toBe("danger");
    const error = screen.querySelector<HTMLElement>(".sb-screen-sync__action-error");
    expect(error?.hidden).toBe(false);
    expect(error?.textContent).toBe("credential probe request failed: connection refused");
    expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe("Failed");
    // A network failure does not reject the credential.
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
  });

  it("a refused probe command shows the failed state with the core's message", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => saved,
        probe_credential: () => {
          throw { message: "the probe task did not finish", retryable: true };
        }
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();

    expect(screen.probing).toBe(false);
    expect(screen.probeOutcome).toBe("failed");
    expect(screen.probeError).toBe("the probe task did not finish");
    const state = screen.querySelector<HTMLElement>(".sb-screen-sync__destination-state");
    expect(state?.getAttribute("data-state")).toBe("failed");
    expect(state?.getAttribute("data-tone")).toBe("danger");
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__action-error")?.textContent).toBe(
      "the probe task did not finish"
    );
  });

  it("drops a late probe answer after unmount", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const pending = deferred<SyncProbeDto>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => saved,
        probe_credential: () => pending.promise
      }
    });

    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();
    Sync.unmount();
    pending.resolve({ status: saved, outcome: "accepted", httpStatus: 200, errorText: null });
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.probeOutcome).toBeNull();
  });
});

describe("sync screen bubble tones and spinner (V17-4)", () => {
  it("maps the destination states onto the Devices tone words", () => {
    expect(syncStateTone("synced")).toBe("success");
    expect(syncStateTone("queued")).toBe("warning");
    expect(syncStateTone("conflict")).toBe("warning");
    expect(syncStateTone("failed")).toBe("danger");
    expect(syncStateTone("uploading")).toBe("");
    expect(syncStateTone("notConfigured")).toBe("");
    expect(syncStateTone("mystery")).toBe("");

    expect(normaliseProbeOutcome("accepted")).toBe("accepted");
    expect(normaliseProbeOutcome("rejected")).toBe("rejected");
    expect(normaliseProbeOutcome("failed")).toBe("failed");
    expect(normaliseProbeOutcome("mystery")).toBe("failed");
    expect(normaliseProbeOutcome(null)).toBe("failed");
  });

  it("derives the shown state word from the probe outcome without inventing one", async () => {
    const base = await defaultStatus();
    expect(displayedState({ ...base, state: "synced" }, null)).toBe("synced");
    expect(displayedState({ ...base, state: "synced" }, "accepted")).toBe("synced");
    expect(displayedState({ ...base, state: "synced" }, "failed")).toBe("failed");
    expect(displayedState({ ...base, state: "synced" }, "rejected")).toBe("failed");
    expect(displayedState({ ...base, state: "queued" }, null)).toBe("queued");

    expect(
      screenBusy({ ...base, state: "uploading" }, { busy: false, probing: false, credentialSaving: false })
    ).toBe(true);
    expect(
      screenBusy({ ...base, state: "synced" }, { busy: false, probing: true, credentialSaving: false })
    ).toBe(true);
    expect(
      screenBusy({ ...base, state: "synced" }, { busy: true, probing: false, credentialSaving: false })
    ).toBe(true);
    expect(
      screenBusy({ ...base, state: "synced" }, { busy: false, probing: false, credentialSaving: false })
    ).toBe(false);
  });

  it("renders the tone bubble and the spinner attribute for every destination state", async () => {
    const base = await defaultStatus();
    const cases: Array<[string, string, string]> = [
      ["synced", "success", "false"],
      ["queued", "warning", "false"],
      ["conflict", "warning", "false"],
      ["failed", "danger", "false"],
      ["uploading", "", "true"],
      ["notConfigured", "", "false"]
    ];
    for (const [word, tone, busy] of cases) {
      const { screen } = await mountScreen({
        overrides: { sync_status: () => ({ ...base, state: word }) }
      });
      const state = screen.querySelector<HTMLElement>(".sb-screen-sync__destination-state");
      expect(state?.getAttribute("data-state"), word).toBe(word);
      expect(state?.getAttribute("data-tone"), word).toBe(tone === "" ? null : tone);
      expect(
        screen.querySelector(".sb-screen-sync__destination")?.getAttribute("data-busy"),
        word
      ).toBe(busy);
      expect(screen.querySelector(".sb-screen-sync__spinner"), word).not.toBeNull();
      Sync.unmount();
      document.body.replaceChildren();
    }
  });

  it("shows the spinner beside the state while Sync now runs and hides it on the answer", async () => {
    const base = await defaultStatus();
    const pending = deferred<SyncStatusDto>();
    const { screen } = await mountScreen({
      overrides: { sync_now: () => pending.promise, sync_status: () => base }
    });
    const destination = screen.querySelector(".sb-screen-sync__destination");
    expect(destination?.getAttribute("data-busy")).toBe("false");

    click(screen.querySelector(".sb-screen-header-phone__action"));
    await flush();
    expect(destination?.getAttribute("data-busy")).toBe("true");

    pending.resolve(base);
    await flush();
    expect(destination?.getAttribute("data-busy")).toBe("false");
  });
});

describe("one Sync page per connection (issue 657)", () => {
  const providers = ["intervals", "strava", "garmin"] as const;

  function visibleSections(screen: ScreenSync): string[] {
    return providers.filter((destination) => {
      const section = screen.querySelector<HTMLElement>(
        `section.sb-screen-sync__provider[data-destination="${destination}"]`
      );
      return section !== null && !section.hidden;
    });
  }

  it("a direct mount without a provider keeps the unscoped page: every section and the aggregate line", async () => {
    const { screen } = await mountScreen();
    expect(screen.provider).toBeNull();
    expect(screen.hasAttribute("provider")).toBe(false);
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.sync.title")
    );
    expect(visibleSections(screen)).toEqual(["intervals", "strava", "garmin"]);
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-sync__destinations-label")?.hidden
    ).toBe(false);
    expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe("1 waiting");
    expect(screen.querySelectorAll("sb-queue-row[data-ride-id]")).toHaveLength(1);
    expect(screen.querySelectorAll("sb-queue-row.sb-screen-sync__garmin-row")).toHaveLength(1);
  });

  it("scopes the page to the route's provider: title, one section and that connection's queue", async () => {
    for (const provider of providers) {
      const { screen } = await mountScreen({ provider });
      expect(screen.provider).toBe(provider);
      expect(screen.getAttribute("provider")).toBe(provider);
      expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
        destinationLabel(provider)
      );
      expect(visibleSections(screen)).toEqual([provider]);
      // The DESTINATIONS overline names the list of all three; a scoped page
      // has no list.
      expect(
        screen.querySelector<HTMLElement>(".sb-screen-sync__destinations-label")?.hidden
      ).toBe(true);
      // The state line is the connection's own state word.
      const sectionState = screen.querySelector(
        `section.sb-screen-sync__provider[data-destination="${provider}"] .sb-screen-sync__destination-state`
      )?.textContent;
      expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe(sectionState);
      // The queue is the connection's own.
      expect(screen.querySelectorAll("sb-queue-row[data-ride-id]")).toHaveLength(
        provider === "intervals" ? 1 : 0
      );
      expect(screen.querySelectorAll("sb-queue-row.sb-screen-sync__garmin-row")).toHaveLength(
        provider === "garmin" ? 1 : 0
      );
      Sync.unmount();
      document.body.replaceChildren();
    }
  });

  it("scopes the wide shell header to the connection's name and state word", async () => {
    const { screen, setHeader } = await mountScreen({ wide: true, provider: "strava" });
    expect(screen.getAttribute("data-layout")).toBe("wide");
    const lastCall = setHeader.mock.calls.at(-1);
    expect(lastCall?.[0]).toBe(destinationLabel("strava"));
    expect(lastCall?.[1]).toBe(
      screen.querySelector(
        'section.sb-screen-sync__provider[data-destination="strava"] .sb-screen-sync__destination-state'
      )?.textContent
    );
    expect(visibleSections(screen)).toEqual(["strava"]);
  });

  it("normalises an unknown provider word to the unscoped page", async () => {
    const { screen } = await mountScreen({ provider: "bogus" as SyncProvider });
    expect(screen.provider).toBeNull();
    expect(screen.hasAttribute("provider")).toBe(false);
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.sync.title")
    );
    expect(visibleSections(screen)).toEqual(["intervals", "strava", "garmin"]);

    // Setting a valid word scopes the page in place; clearing it unscopes.
    screen.provider = "garmin";
    await flush();
    expect(visibleSections(screen)).toEqual(["garmin"]);
    expect(screen.getAttribute("provider")).toBe("garmin");
    screen.provider = null;
    await flush();
    expect(visibleSections(screen)).toEqual(["intervals", "strava", "garmin"]);
  });

  it("leaves the scoped section hidden when the status carries no such destination", async () => {
    const base = await defaultStatus();
    const withoutStrava: SyncStatusDto = {
      ...base,
      destinations: (base.destinations ?? []).filter((row) => row.destination !== "strava")
    };
    const { screen } = await mountScreen({
      provider: "strava",
      overrides: { sync_status: () => withoutStrava }
    });
    expect(screen.getAttribute("provider")).toBe("strava");
    expect(visibleSections(screen)).toEqual([]);
  });
});

describe("sync provider busy ring node identity (issue 731)", () => {
  const destinationLine = (screen: ScreenSync): HTMLElement =>
    screen.querySelector<HTMLElement>(".sb-screen-sync__destination") as HTMLElement;

  it("keeps the provider row's ring node across a re-render while busy", async () => {
    const base = await defaultStatus();
    const empty = withCredential(base, "none", null);
    const saved = withCredential(base, "saved", "9f3c");
    const pending = deferred<SyncProbeDto>();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => empty,
        set_credential: () => saved,
        probe_credential: () => pending.promise
      }
    });
    click(screen.querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "dummy-key-9f3c");
    click(dialogButton(screen, "Save key"));
    await flush();
    const destination = destinationLine(screen);
    const ring = destination.querySelector(".sb-screen-sync__spinner");
    expect(ring).not.toBeNull();
    expect(destination.getAttribute("data-busy")).toBe("true");

    screen.wide = true;
    await flush();
    expect(destinationLine(screen).querySelector(".sb-screen-sync__spinner")).toBe(ring);
    expect(destinationLine(screen).getAttribute("data-busy")).toBe("true");

    pending.resolve({ status: saved, outcome: "accepted", httpStatus: 200, errorText: null });
    await flush();
  });
});
