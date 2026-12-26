// <sb-screen-sync> sheet wiring tests (UI-40, v0.4 implementation plan order
// 23; SYNC-05, SYNC-06, SYNC-08): a `conflict` queue row reads
// `sync_conflict(rideId)` and opens the conflict sheet; each of its three
// choices calls `resolve_conflict` with its contract literal (`keepLocal`,
// `keepRemoteMetadata`, `detach`) and closes on the core's answer; a `failed`
// queue row opens the retry-and-repair sheet whose `Retry now` calls
// `sync_now` and whose `Repair` calls `repair_ride(rideId)`; refusals stay in
// the open sheet, close / scrim / Escape write nothing, and late answers are
// dropped.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type SyncConflictDto,
  type SyncQueueRowDto,
  type SyncStatusDto,
  type Transport
} from "../ipc";
import {
  CONFLICT_ACTIONS,
  conflictFieldName,
  conflictFieldValue
} from "../lib/conflictSheet";
import { UPLOAD_FAILED_ACTIONS } from "../lib/uploadFailedSheet";
import { ScreenSync, SYNC_ACTIONS } from "./Sync";
import * as Sync from "./Sync";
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
  readonly overrides?: Record<string, Override>;
}

interface Mounted {
  readonly root: HTMLElement;
  readonly screen: ScreenSync;
  readonly calls: Call[];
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
  const ctx: ScreenContext = {
    route: "sync",
    navigate: vi.fn() as ScreenContext["navigate"],
    wide: options.wide === true,
    ...(options.wide === true
      ? { setHeader: vi.fn(), setHeaderAction: vi.fn() }
      : {})
  };
  Sync.mount(root, ctx);
  await flush();
  const screen = root.querySelector("sb-screen-sync") as ScreenSync;
  return { root, screen, calls };
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function conflictRow(overrides: Partial<SyncQueueRowDto> = {}): SyncQueueRowDto {
  return {
    rideId: "ride-7f3a",
    startedAtEpochMs: 1797444000000,
    workoutName: "Sweet Spot 60",
    destination: "intervals",
    state: "conflict",
    attempts: 0,
    nextAttemptAtEpochMs: null,
    httpStatus: null,
    errorText: null,
    ...overrides
  };
}

function failedRow(overrides: Partial<SyncQueueRowDto> = {}): SyncQueueRowDto {
  return {
    rideId: "ride-9c2b",
    startedAtEpochMs: 1797444600000,
    workoutName: "Over-Under 3 × 12",
    destination: "intervals",
    state: "failed",
    attempts: 4,
    nextAttemptAtEpochMs: 1797445320000,
    httpStatus: 429,
    errorText: "429 Too Many Requests",
    ...overrides
  };
}

function conflictRecord(overrides: Partial<SyncConflictDto> = {}): SyncConflictDto {
  return {
    rideId: "ride-7f3a",
    destination: "intervals",
    reason: "remoteEdited",
    fields: [
      { field: "name", localValue: "Sweet Spot 60", remoteValue: "Sweet Spot" },
      { field: "startTime", localValue: "08:12", remoteValue: "08:15" }
    ],
    detectedAtEpochMs: 1797445300000,
    ...overrides
  };
}

async function statusWith(
  rows: readonly SyncQueueRowDto[],
  overrides: Partial<SyncStatusDto> = {}
): Promise<SyncStatusDto> {
  const base = (await createFixtureTransport("default")("sync_status")) as SyncStatusDto;
  return {
    ...base,
    state: "failed",
    queuedCount: 3,
    conflictCount: 1,
    queue: [...rows],
    ...overrides
  };
}

function commandNames(calls: readonly Call[]): string[] {
  return calls.map((call) => call.command);
}

afterEach(() => {
  Sync.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("sync screen — actionable queue rows", () => {
  it("makes only the conflict and failed rows buttons and ends their meta with open ›", async () => {
    const status = await statusWith([
      { ...conflictRow(), state: "queued", rideId: "ride-q1" },
      conflictRow(),
      failedRow()
    ]);
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });

    const rows = [...screen.querySelectorAll("sb-queue-row[data-ride-id]")];
    expect(rows).toHaveLength(3);
    expect(rows[0]?.getAttribute("role")).toBeNull();
    expect(rows[1]?.getAttribute("role")).toBe("button");
    expect(rows[1]?.getAttribute("action")).toBe(SYNC_ACTIONS.openConflict);
    expect(rows[1]?.querySelector(".sb-queue-row__meta")?.textContent).toContain(
      t("screens.sync.queueOpen")
    );
    expect(rows[2]?.getAttribute("role")).toBe("button");
    expect(rows[2]?.getAttribute("action")).toBe(SYNC_ACTIONS.openFailed);
    expect(rows[2]?.querySelector(".sb-queue-row__meta")?.textContent).toContain(
      t("screens.sync.queueOpen")
    );
    expect(screen.querySelector("sb-conflict-sheet")).toBeNull();
    expect(screen.querySelector("sb-upload-failed-sheet")).toBeNull();
  });

  it("ignores an open action that carries no ride row", async () => {
    const status = await statusWith([conflictRow(), failedRow()]);
    const { screen, calls } = await mountScreen({ overrides: { sync_status: () => status } });

    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.openConflict }, bubbles: true })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.openFailed }, bubbles: true })
    );
    await flush();

    expect(screen.conflictOpen).toBe(false);
    expect(screen.failedOpen).toBe(false);
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });
});

describe("sync screen — the conflict sheet", () => {
  it("reads sync_conflict for the row's ride id and renders every differing field", async () => {
    const status = await statusWith([conflictRow()]);
    const record = conflictRecord();
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, sync_conflict: () => record }
    });

    click(screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
    await flush();

    expect(calls.find((call) => call.command === "sync_conflict")?.args).toEqual({
      rideId: "ride-7f3a"
    });
    expect(screen.conflictOpen).toBe(true);
    expect(screen.conflictDto).toEqual(record);
    const sheet = screen.querySelector("sb-conflict-sheet");
    expect(sheet).not.toBeNull();
    expect(sheet?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.sync.conflict.title")
    );
    const rows = [...(sheet?.querySelectorAll(".sb-conflict-sheet__field") ?? [])];
    expect(rows).toHaveLength(2);
    expect(rows.map((row) => row.querySelector(".sb-conflict-sheet__field-name")?.textContent)).toEqual(
      record.fields.map((field) => conflictFieldName(field))
    );
    expect(
      rows.map((row) => row.querySelector(".sb-conflict-sheet__field-local")?.textContent)
    ).toEqual(record.fields.map((field) => conflictFieldValue(field.localValue)));
    expect(
      rows.map((row) => row.querySelector(".sb-conflict-sheet__field-remote")?.textContent)
    ).toEqual(record.fields.map((field) => conflictFieldValue(field.remoteValue)));
    expect(sheet?.querySelector(".sb-conflict-sheet__reason")?.textContent).toBe(
      t("screens.sync.conflict.reasonEdited")
    );
    // Opening the sheet sits over the screen; the sheet is a child of the screen.
    expect(sheet?.parentElement).toBe(screen);
  });

  it("sends the three resolve_conflict literals and closes on the core's answer", async () => {
    const status = await statusWith([conflictRow()]);
    const record = conflictRecord();
    for (const [selector, literal] of [
      ["sb-button-primary", "keepLocal"],
      ["sb-button-secondary", "keepRemoteMetadata"],
      [".sb-conflict-sheet__detach", "detach"]
    ] as const) {
      const base = await mountScreen({
        overrides: {
          sync_status: () => status,
          sync_conflict: () => record,
          resolve_conflict: () => status
        }
      });
      click(base.screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
      await flush();
      const sheet = base.screen.querySelector("sb-conflict-sheet");
      click(sheet?.querySelector(selector) ?? null);
      await flush();

      const resolve = base.calls.find((call) => call.command === "resolve_conflict");
      expect(resolve?.args).toEqual({ rideId: "ride-7f3a", choice: literal });
      expect(base.screen.conflictOpen).toBe(false);
      expect(base.screen.querySelector("sb-conflict-sheet")).toBeNull();
      expect(base.screen.conflictDto).toBeNull();
      // The answered status re-renders the screen (the queue rows come back).
      expect(base.screen.querySelectorAll("sb-queue-row[data-ride-id]")).toHaveLength(1);
      Sync.unmount();
      document.body.replaceChildren();
    }
  });

  it("keeps the sheet open with the refusal line when resolve_conflict fails", async () => {
    const status = await statusWith([conflictRow()]);
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        sync_conflict: () => conflictRecord(),
        resolve_conflict: () => {
          throw new Error("conflict already closed");
        }
      }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
    await flush();
    click(screen.querySelector("sb-conflict-sheet sb-button-primary"));
    await flush();

    expect(screen.conflictOpen).toBe(true);
    const failure = screen.querySelector<HTMLElement>(".sb-conflict-sheet__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe("conflict already closed");
    // The choices are usable again after the refusal.
    expect(screen.querySelector<HTMLButtonElement>(".sb-conflict-sheet__detach")?.disabled).toBe(
      false
    );
  });

  it("shows the sync_conflict refusal on the screen's action-error line, not a sheet", async () => {
    const status = await statusWith([conflictRow()]);
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        sync_conflict: () => {
          throw new Error("no conflict recorded");
        }
      }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
    await flush();

    expect(screen.conflictOpen).toBe(false);
    expect(screen.querySelector("sb-conflict-sheet")).toBeNull();
    expect(screen.actionError).toBe("no conflict recorded");
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__action-error")?.textContent).toBe(
      "no conflict recorded"
    );
  });

  it("issues one resolve call when the same choice is pressed twice while busy", async () => {
    const status = await statusWith([conflictRow()]);
    let release!: (value: SyncStatusDto) => void;
    const pending = new Promise<SyncStatusDto>((resolve) => {
      release = resolve;
    });
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => status,
        sync_conflict: () => conflictRecord(),
        resolve_conflict: () => pending
      }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
    await flush();
    click(screen.querySelector("sb-conflict-sheet sb-button-primary"));
    click(screen.querySelector("sb-conflict-sheet sb-button-primary"));
    await flush();

    expect(calls.filter((call) => call.command === "resolve_conflict")).toHaveLength(1);
    // The sheet's primary and detach are disabled while busy; Escape is ignored.
    expect(
      screen.querySelector<HTMLElement>("sb-conflict-sheet sb-button-primary")?.hasAttribute(
        "disabled"
      )
    ).toBe(true);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    await flush();
    expect(screen.conflictOpen).toBe(true);

    release(status);
    await flush();
    expect(screen.conflictOpen).toBe(false);
  });

  it("closes the conflict sheet on close, scrim and Escape without calling the core", async () => {
    const status = await statusWith([conflictRow()]);
    for (const trigger of ["close", "scrim", "escape"] as const) {
      const base = await mountScreen({
        overrides: {
          sync_status: () => status,
          sync_conflict: () => conflictRecord(),
          resolve_conflict: () => status
        }
      });
      click(base.screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
      await flush();
      const sheet = base.screen.querySelector("sb-conflict-sheet");
      if (trigger === "close") click(sheet?.querySelector(".sb-dialog-form__close") ?? null);
      else if (trigger === "scrim") click(sheet?.querySelector("sb-dialog-shell") ?? null);
      else document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
      await flush();

      expect(base.screen.conflictOpen).toBe(false);
      expect(base.screen.querySelector("sb-conflict-sheet")).toBeNull();
      expect(commandNames(base.calls)).toEqual(["sync_status", "sync_conflict"]);
      Sync.unmount();
      document.body.replaceChildren();
    }
  });

  it("drops a late sync_conflict answer after the screen unmounted", async () => {
    const status = await statusWith([conflictRow()]);
    let release!: (value: SyncConflictDto) => void;
    const pending = new Promise<SyncConflictDto>((resolve) => {
      release = resolve;
    });
    const { screen } = await mountScreen({
      overrides: { sync_status: () => status, sync_conflict: () => pending }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
    await flush();
    Sync.unmount();
    release(conflictRecord());
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.conflictOpen).toBe(false);
  });

  it("drops a late resolve answer and a late refusal after the screen unmounted", async () => {
    const status = await statusWith([conflictRow()]);
    for (const answer of ["resolve", "reject"] as const) {
      let release!: (value: SyncStatusDto) => void;
      let fail!: (reason: Error) => void;
      const pending = new Promise<SyncStatusDto>((resolve, reject) => {
        release = resolve;
        fail = reject;
      });
      const base = await mountScreen({
        overrides: {
          sync_status: () => status,
          sync_conflict: () => conflictRecord(),
          resolve_conflict: () => pending
        }
      });
      click(base.screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
      await flush();
      click(base.screen.querySelector("sb-conflict-sheet sb-button-primary"));
      await flush();
      Sync.unmount();
      if (answer === "resolve") release(status);
      else fail(new Error("late refusal"));
      await flush();
      expect(base.screen.isConnected).toBe(false);
      expect(base.screen.conflictOpen).toBe(true);
      expect(base.screen.actionError).toBeNull();
    }
  });
});

describe("sync screen — the upload-failed retry-and-repair sheet", () => {
  it("opens on a failed row with the DTO's status, attempts and queued count", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    const { screen, calls } = await mountScreen({ overrides: { sync_status: () => status } });

    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();

    // No extra read: the row is already in the status.
    expect(commandNames(calls)).toEqual(["sync_status"]);
    expect(screen.failedOpen).toBe(true);
    expect(screen.failedRideId).toBe("ride-9c2b");
    const sheet = screen.querySelector("sb-upload-failed-sheet");
    expect(sheet).not.toBeNull();
    const body = sheet?.querySelector(".sb-dialog-form__body")?.textContent ?? "";
    expect(body).toMatch(/^HTTP 429 · next attempt \d{2}:\d{2} \(in [^)]+\)$/);
    expect(sheet?.querySelector(".sb-upload-failed-sheet__attempts")?.textContent).toBe(
      "Attempts 4"
    );
    expect(sheet?.querySelector(".sb-upload-failed-sheet__queued")?.textContent).toBe(
      "3 rides waiting"
    );
    expect(sheet?.querySelector(".sb-upload-failed-sheet__footnote")?.textContent).toBe(
      t("screens.sync.failed.footnote")
    );
    expect(sheet?.querySelector("progress")).toBeNull();
    expect(sheet?.querySelector("[role='progressbar']")).toBeNull();
  });

  it("Retry now calls sync_now and closes on the core's answer", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    const answered = await statusWith([failedRow({ state: "queued", rideId: "ride-9c2b" })], {
      queuedCount: 1,
      state: "queued"
    });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, sync_now: () => answered }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    click(screen.querySelector("sb-upload-failed-sheet sb-button-primary"));
    await flush();

    expect(calls.filter((call) => call.command === "sync_now")).toHaveLength(1);
    expect(screen.failedOpen).toBe(false);
    expect(screen.querySelector("sb-upload-failed-sheet")).toBeNull();
    expect(screen.dto?.queuedCount).toBe(1);
    expect(screen.querySelector(".sb-screen-sync__state-line")?.textContent).toBe(
      "1 conflict · 1 waiting"
    );
  });

  it("Repair calls repair_ride with the row's ride id and closes on the answer", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    const answered = await statusWith([failedRow({ state: "queued", rideId: "ride-9c2b" })], {
      queuedCount: 1,
      state: "queued"
    });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, repair_ride: () => answered }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    click(screen.querySelector("sb-upload-failed-sheet sb-button-secondary"));
    await flush();

    const repair = calls.find((call) => call.command === "repair_ride");
    expect(repair?.args).toEqual({ rideId: "ride-9c2b" });
    expect(screen.failedOpen).toBe(false);
    expect(screen.querySelector("sb-upload-failed-sheet")).toBeNull();
    expect(screen.dto?.queuedCount).toBe(1);
  });

  it("keeps the sheet open with the refusal line when the command fails", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        repair_ride: () => {
          throw new Error("ride not finalised");
        },
        sync_now: () => {
          throw new Error("no credential saved");
        }
      }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    click(screen.querySelector("sb-upload-failed-sheet sb-button-secondary"));
    await flush();
    expect(screen.failedOpen).toBe(true);
    expect(
      screen.querySelector(".sb-upload-failed-sheet__failure")?.textContent
    ).toBe("ride not finalised");

    click(screen.querySelector("sb-upload-failed-sheet sb-button-primary"));
    await flush();
    expect(screen.failedOpen).toBe(true);
    expect(
      screen.querySelector(".sb-upload-failed-sheet__failure")?.textContent
    ).toBe("no credential saved");
  });

  it("issues one command when pressed twice while busy and ignores close meanwhile", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    let release!: (value: SyncStatusDto) => void;
    const pending = new Promise<SyncStatusDto>((resolve) => {
      release = resolve;
    });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, repair_ride: () => pending }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    click(screen.querySelector("sb-upload-failed-sheet sb-button-secondary"));
    click(screen.querySelector("sb-upload-failed-sheet sb-button-secondary"));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    await flush();

    expect(calls.filter((call) => call.command === "repair_ride")).toHaveLength(1);
    expect(screen.failedOpen).toBe(true);
    release(status);
    await flush();
    expect(screen.failedOpen).toBe(false);
  });

  it("closes the upload-failed sheet on close, scrim and Escape without a command", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    for (const trigger of ["close", "scrim", "escape"] as const) {
      const base = await mountScreen({ overrides: { sync_status: () => status } });
      click(base.screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
      await flush();
      const sheet = base.screen.querySelector("sb-upload-failed-sheet");
      if (trigger === "close") click(sheet?.querySelector(".sb-dialog-form__close") ?? null);
      else if (trigger === "scrim") click(sheet?.querySelector("sb-dialog-shell") ?? null);
      else document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
      await flush();

      expect(base.screen.failedOpen).toBe(false);
      expect(base.screen.querySelector("sb-upload-failed-sheet")).toBeNull();
      expect(commandNames(base.calls)).toEqual(["sync_status"]);
      Sync.unmount();
      document.body.replaceChildren();
    }
  });

  it("ignores a failed row whose ride id is not in the status queue", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });
    const row = screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']");
    row?.setAttribute("data-ride-id", "ride-unknown");
    click(row);
    await flush();
    expect(screen.failedOpen).toBe(false);
    expect(screen.querySelector("sb-upload-failed-sheet")).toBeNull();
  });

  it("drops a late repair answer and a late refusal after the screen unmounted", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    for (const answer of ["resolve", "reject"] as const) {
      let release!: (value: SyncStatusDto) => void;
      let fail!: (reason: Error) => void;
      const pending = new Promise<SyncStatusDto>((resolve, reject) => {
        release = resolve;
        fail = reject;
      });
      const base = await mountScreen({
        overrides: { sync_status: () => status, repair_ride: () => pending }
      });
      click(base.screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
      await flush();
      click(base.screen.querySelector("sb-upload-failed-sheet sb-button-secondary"));
      await flush();
      Sync.unmount();
      if (answer === "resolve") release(status);
      else fail(new Error("late repair refusal"));
      await flush();
      expect(base.screen.isConnected).toBe(false);
      expect(base.screen.failedOpen).toBe(true);
      expect(base.screen.conflictDto).toBeNull();
    }
  });

  it("drops a late sync_now answer after the screen unmounted", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    let release!: (value: SyncStatusDto) => void;
    const pending = new Promise<SyncStatusDto>((resolve) => {
      release = resolve;
    });
    const { screen } = await mountScreen({
      overrides: { sync_status: () => status, sync_now: () => pending }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    click(screen.querySelector("sb-upload-failed-sheet sb-button-primary"));
    await flush();
    Sync.unmount();
    release(status);
    await flush();
    expect(screen.isConnected).toBe(false);
  });

  it("attaches the sheets in the wide composition too and clears them when a read fails", async () => {
    const status = await statusWith([conflictRow(), failedRow()], { queuedCount: 3 });
    const { screen } = await mountScreen({
      wide: true,
      overrides: { sync_status: () => status, sync_conflict: () => conflictRecord() }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
    await flush();
    expect(screen.querySelector("sb-conflict-sheet")?.parentElement).toBe(screen);
    click(screen.querySelector("sb-conflict-sheet .sb-dialog-form__close"));
    await flush();
    expect(screen.querySelector("sb-conflict-sheet")).toBeNull();

    // A later status refresh without the rows drops the open sheet state.
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    expect(screen.failedOpen).toBe(true);
    const empty = await statusWith([], { queuedCount: 0, conflictCount: 0, state: "synced" });
    const { screen: other, calls } = await mountScreen({
      overrides: { sync_status: () => empty }
    });
    expect(other.failedOpen).toBe(false);
    expect(calls.map((call) => call.command)).toEqual(["sync_status"]);
  });

  it("a conflict row does not open the upload-failed sheet and vice versa", async () => {
    const status = await statusWith([conflictRow(), failedRow()], { queuedCount: 3 });
    const { screen } = await mountScreen({
      overrides: { sync_status: () => status, sync_conflict: () => conflictRecord() }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    expect(screen.failedOpen).toBe(true);
    expect(screen.conflictOpen).toBe(false);
    expect(screen.querySelector("sb-conflict-sheet")).toBeNull();
    // Opening the conflict row clears the failed sheet's ride id.
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
    await flush();
    expect(screen.conflictOpen).toBe(true);
    expect(screen.failedOpen).toBe(false);
    expect(screen.querySelector("sb-upload-failed-sheet")).toBeNull();
  });
});

describe("sync screen — sheet edge paths", () => {
  it("drops a late sync_conflict refusal after the screen unmounted", async () => {
    const status = await statusWith([conflictRow()]);
    let fail!: (reason: Error) => void;
    const pending = new Promise<SyncConflictDto>((_resolve, reject) => {
      fail = reject;
    });
    const { screen } = await mountScreen({
      overrides: { sync_status: () => status, sync_conflict: () => pending }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-7f3a']"));
    await flush();
    Sync.unmount();
    fail(new Error("late conflict refusal"));
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.conflictOpen).toBe(false);
    expect(screen.actionError).toBeNull();
  });

  it("drops a late sync_now refusal after the screen unmounted", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    let fail!: (reason: Error) => void;
    const pending = new Promise<SyncStatusDto>((_resolve, reject) => {
      fail = reject;
    });
    const { screen } = await mountScreen({
      overrides: { sync_status: () => status, sync_now: () => pending }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    click(screen.querySelector("sb-upload-failed-sheet sb-button-primary"));
    await flush();
    Sync.unmount();
    fail(new Error("late retry refusal"));
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.failedOpen).toBe(true);
  });

  it("closes the failed sheet when a refreshed status no longer carries its row", async () => {
    const status = await statusWith([failedRow()], { queuedCount: 3 });
    const empty = await statusWith([], { queuedCount: 0, conflictCount: 0, state: "synced" });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, sync_now: () => empty }
    });
    click(screen.querySelector("sb-queue-row[data-ride-id='ride-9c2b']"));
    await flush();
    expect(screen.failedOpen).toBe(true);

    // The header's Sync now answers a status without the failed row.
    click(screen.querySelector(".sb-screen-header-phone__action"));
    await flush();

    expect(calls.filter((call) => call.command === "sync_now")).toHaveLength(1);
    expect(screen.failedOpen).toBe(false);
    expect(screen.failedRideId).toBeNull();
    expect(screen.querySelector("sb-upload-failed-sheet")).toBeNull();
  });
});

describe("sync screen — sheet action constants", () => {
  it("uses the documented action names", () => {
    expect(SYNC_ACTIONS.openConflict).toBe("openConflict");
    expect(SYNC_ACTIONS.openFailed).toBe("openFailed");
    expect(CONFLICT_ACTIONS).toEqual({
      keepLocal: "conflictKeepLocal",
      keepRemote: "conflictKeepRemote",
      detach: "conflictDetach",
      close: "conflictClose"
    });
    expect(UPLOAD_FAILED_ACTIONS).toEqual({
      retryNow: "failedRetryNow",
      repair: "failedRepair",
      close: "failedClose"
    });
  });
});
