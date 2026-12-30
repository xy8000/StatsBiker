// <sb-screen-sync> — the Strava destination row and the Field mapping sheet
// (UI-48, v0.4 implementation plan order 46; SYNC-11, SYNC-12, DSN-07
// `DESTINATIONS` + `Field mapping — Strava — phone`):
//
//   - the destination list renders BOTH destinations from `sync_status`:
//     Intervals.icu (the row the screen always drew) and Strava with its own
//     state word, its tone bubble and the identity line of its newest upload
//     (`upload 2847193642 · ride 8f3c2a1b`), or `synced HH:MM` before the
//     first upload; a status without a Strava row draws no Strava row;
//   - the `Field mapping · Strava · 3 of 4` entry row prints the core's count
//     and is hidden when the status carries no mapping record;
//   - the entry opens the `<sb-field-mapping-sheet>` with the four rows and
//     the count (`3 of 4 fields sent`);
//   - toggling a field calls `set_field_mapping { destination, field, enabled }`
//     with the row's field word and the asked-for value, and the count of the
//     sheet and of the entry row follows the core's answer;
//   - a refused write stays in the open sheet; a second press while the write
//     runs is ignored; close / scrim / Escape write nothing; a late answer is
//     dropped after unmount.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type ErrorDto,
  type FieldMappingDto,
  type SyncDestinationRowDto,
  type SyncStatusDto,
  type Transport
} from "../ipc";
import { FIELD_MAPPING_ACTIONS } from "../lib/fieldMappingSheet";
import {
  ScreenSync,
  SYNC_ACTIONS,
  destinationIdentityText,
  destinationRow,
  destinationRows,
  fieldMappingEntryLabel,
  fieldMappingLabel
} from "./Sync";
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
      ? { setHeader: vi.fn(), setHeaderAction: vi.fn(), setFooterAction: vi.fn() }
      : {})
  };
  Sync.mount(root, ctx);
  await flush();
  const screen = root.querySelector("sb-screen-sync") as ScreenSync;
  return { screen, calls };
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

/** The default fixture's status with the given overrides. */
async function statusWith(overrides: Partial<SyncStatusDto> = {}): Promise<SyncStatusDto> {
  const base = (await createFixtureTransport("default")("sync_status")) as SyncStatusDto;
  return { ...base, ...overrides };
}

function defaultMapping(): FieldMappingDto {
  return {
    destination: "strava",
    fields: [
      { field: "name", source: "Ride title", enabled: true },
      { field: "description", source: "Ride notes", enabled: false },
      { field: "privacy", source: "Private", enabled: true },
      { field: "sportType", source: "Ride", enabled: true }
    ],
    enabledCount: 3,
    fieldCount: 4
  };
}

/** Apply one opt-out to a mapping record the way the core's commit does. */
function applyToggle(base: FieldMappingDto, field: string, enabled: boolean): FieldMappingDto {
  const fields = base.fields.map((entry) =>
    entry.field === field ? { ...entry, enabled } : { ...entry }
  );
  return {
    ...base,
    fields,
    enabledCount: fields.filter((entry) => entry.enabled === true).length
  };
}

function mappingWith(field: string, enabled: boolean): FieldMappingDto {
  return applyToggle(defaultMapping(), field, enabled);
}

async function openSheet(screen: ScreenSync): Promise<Element> {
  click(screen.querySelector(".sb-screen-sync__field-mapping"));
  await flush();
  const sheet = screen.querySelector("sb-field-mapping-sheet");
  if (sheet === null) throw new Error("the Field mapping sheet did not open");
  return sheet;
}

afterEach(() => {
  setTransport(null);
  document.body.replaceChildren();
});

describe("sync screen destination list helpers", () => {
  it("reads the destination rows and builds their identity line", () => {
    const strava: SyncDestinationRowDto = {
      destination: "strava",
      state: "synced",
      lastSyncedAtEpochMs: 1797444900000,
      queuedCount: 0,
      remoteId: "2847193642",
      rideId: "8f3c2a1b",
      credential: { saved: true, lastFour: "3b1c", state: "saved" },
      link: {
        ownerDeviceId: "9c1f0b2c3d4e5f60718293a4b5c6d8f3",
        ownerDeviceName: "Laptop",
        connectedThroughCluster: false,
        ownedHere: true,
        canConnectHere: false
      }
    };
    expect(destinationIdentityText(strava)).toBe("upload 2847193642 · ride 8f3c2a1b");
    // Before the first upload the identity line falls back to `synced HH:MM`.
    const clock = destinationIdentityText({ ...strava, remoteId: null, rideId: null });
    expect(clock).toMatch(/^synced \d{2}:\d{2}$/);
    // Nothing uploaded and no instant: no second line.
    expect(
      destinationIdentityText({
        ...strava,
        lastSyncedAtEpochMs: null,
        remoteId: null,
        rideId: null
      })
    ).toBe("");
    // A half identity (a remote id without its ride) is not printed as one.
    expect(destinationIdentityText({ ...strava, rideId: null })).toMatch(/^synced \d{2}:\d{2}$/);
  });

  it("reads the rows defensively and labels the entry row from the core's counts", async () => {
    const status = await statusWith();
    expect(destinationRows(status).map((row) => row.destination)).toEqual([
      "intervals",
      "strava"
    ]);
    expect(destinationRow(status, "strava")?.remoteId).toBe("2847193642");
    expect(destinationRow(status, "garmin")).toBeNull();
    expect(destinationRow({ ...status, destinations: [] }, "strava")).toBeNull();
    expect(fieldMappingLabel(status)).toBe("Field mapping · Strava · 3 of 4");
    expect(fieldMappingLabel({ ...status, fieldMapping: null })).toBe("");
    expect(fieldMappingEntryLabel("strava", 4, 4)).toBe("Field mapping · Strava · 4 of 4");
  });
});

describe("ScreenSync destination list (UI-48, SYNC-11)", () => {
  it("renders both destinations from sync_status with their own state and identity", async () => {
    const { screen } = await mountScreen();

    const rows = screen.querySelectorAll<HTMLElement>("section.sb-screen-sync__provider");
    expect(rows).toHaveLength(3);
    expect(rows[0]?.getAttribute("data-destination")).toBe("intervals");
    expect(rows[1]?.getAttribute("data-destination")).toBe("strava");
    expect(rows[2]?.getAttribute("data-destination")).toBe("garmin");

    // The Intervals.icu row: the primary destination, unchanged.
    expect(rows[0]?.querySelector(".sb-screen-sync__destination-name")?.textContent).toBe(
      "Intervals.icu"
    );
    expect(rows[0]?.querySelector(".sb-screen-sync__destination-state")?.textContent).toBe(
      "Queued"
    );

    // The Strava row: its own state word, tone bubble and the upload identity
    // line of the DSN-07 2026-12-12 frame.
    const strava = rows[1] as HTMLElement;
    expect(strava.hidden).toBe(false);
    expect(strava.querySelector(".sb-screen-sync__destination-name")?.textContent).toBe("Strava");
    const state = strava.querySelector<HTMLElement>(".sb-screen-sync__destination-state");
    expect(state?.textContent).toBe("Synced");
    expect(state?.getAttribute("data-state")).toBe("synced");
    expect(state?.getAttribute("data-tone")).toBe("success");
    expect(strava.querySelector(".sb-screen-sync__destination-synced")?.textContent).toBe(
      "upload 2847193642 · ride 8f3c2a1b"
    );

    // The `DESTINATIONS` overline names the block.
    const overline = screen.querySelector(".sb-screen-sync__destinations-label");
    expect(overline?.textContent).toBe("Destinations");
  });

  it("carries the Strava state word and tone of every D-V4-9 state", async () => {
    for (const [word, label, tone] of [
      ["queued", "Queued", "warning"],
      ["uploading", "Uploading", ""],
      ["failed", "Failed", "danger"],
      ["notConfigured", "Not configured", ""]
    ] as const) {
      const status = await statusWith({
        destinations: [
          {
            destination: "intervals",
            state: "queued",
            lastSyncedAtEpochMs: null,
            queuedCount: 1,
            remoteId: null,
            rideId: null,
            credential: { saved: true, lastFour: "7f2a", state: "saved" },
            link: {
              ownerDeviceId: "9c1f0b2c3d4e5f60718293a4b5c6d8f3",
              ownerDeviceName: "Laptop",
              connectedThroughCluster: false,
              ownedHere: true,
              canConnectHere: false
            }
          },
          {
            destination: "strava",
            state: word,
            lastSyncedAtEpochMs: null,
            queuedCount: 0,
            remoteId: null,
            rideId: null,
            credential: { saved: false, lastFour: null, state: "none" },
            link: {
              ownerDeviceId: null,
              ownerDeviceName: null,
              connectedThroughCluster: false,
              ownedHere: false,
              canConnectHere: true
            }
          }
        ]
      });
      const { screen } = await mountScreen({
        overrides: { sync_status: () => status }
      });
      const strava = screen.querySelector<HTMLElement>(
        "section.sb-screen-sync__provider[data-destination='strava']"
      ) as HTMLElement;
      const state = strava.querySelector<HTMLElement>(".sb-screen-sync__destination-state");
      expect(state?.textContent).toBe(label);
      expect(state?.getAttribute("data-tone")).toBe(tone === "" ? null : tone);
      // Nothing uploaded: no identity line at all.
      const identity = strava.querySelector<HTMLElement>(".sb-screen-sync__destination-synced");
      expect(identity?.hidden).toBe(true);
      expect(identity?.textContent).toBe("");
    }
  });

  it("draws no Strava row when the status carries no such destination", async () => {
    const status = await statusWith({
      destinations: [
        {
          destination: "intervals",
          state: "queued",
          lastSyncedAtEpochMs: null,
          queuedCount: 1,
          remoteId: null,
          rideId: null,
          credential: { saved: true, lastFour: "7f2a", state: "saved" },
          link: {
            ownerDeviceId: "9c1f0b2c3d4e5f60718293a4b5c6d8f3",
            ownerDeviceName: "Laptop",
            connectedThroughCluster: false,
            ownedHere: true,
            canConnectHere: false
          }
        }
      ]
    });
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });
    const rows = screen.querySelectorAll<HTMLElement>("section.sb-screen-sync__provider");
    expect(rows).toHaveLength(3);
    expect(rows[1]?.hidden).toBe(true);
    // The Garmin tile is the default fixture record, not a Strava row.
    expect(rows[2]?.hidden).toBe(false);
  });
});

describe("ScreenSync Field mapping entry and sheet (UI-48, SYNC-12)", () => {
  it("prints `Field mapping · Strava · 3 of 4` and opens the sheet with the four rows", async () => {
    const { screen, calls } = await mountScreen();

    const entry = screen.querySelector<HTMLElement>(".sb-screen-sync__field-mapping");
    expect(entry?.hidden).toBe(false);
    expect(entry?.textContent).toBe("Field mapping · Strava · 3 of 4");
    expect(screen.querySelector("sb-field-mapping-sheet")).toBeNull();
    // The entry row is mounted from the status: no extra read on mount.
    expect(calls.map((call) => call.command)).toEqual(["sync_status"]);

    click(entry);
    await flush();
    const sheet = await openSheet(screen);
    expect(screen.fieldMappingOpen).toBe(true);

    // The sheet: title, overline, four rows, count line.
    expect(sheet.querySelector(".sb-dialog-form__title")?.textContent).toBe("Field mapping");
    expect(sheet.querySelector("sb-section-label")?.textContent).toBe("Strava · Fields sent");
    const rows = Array.from(sheet.querySelectorAll("sb-toggle-row"));
    expect(rows.map((row) => row.getAttribute("data-field"))).toEqual([
      "name",
      "description",
      "privacy",
      "sportType"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-toggle-row__meta")?.textContent)).toEqual([
      "Ride title",
      "Ride notes",
      "Private",
      "Ride"
    ]);
    expect(sheet.querySelector(".sb-field-mapping-sheet__count")?.textContent).toBe(
      "3 of 4 fields sent"
    );
    // Opening the sheet sends nothing.
    expect(calls.map((call) => call.command)).toEqual(["sync_status"]);
  });

  it("hides the entry row when the status carries no mapping record", async () => {
    const status = await statusWith({ fieldMapping: null });
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });
    const entry = screen.querySelector<HTMLElement>(".sb-screen-sync__field-mapping");
    expect(entry?.hidden).toBe(true);
    expect(entry?.textContent).toBe("");
    // A press on the hidden row opens nothing.
    click(entry);
    await flush();
    expect(screen.querySelector("sb-field-mapping-sheet")).toBeNull();
  });

  it("toggling a field calls set_field_mapping and the count follows the answer", async () => {
    let current = defaultMapping();
    const { screen, calls } = await mountScreen({
      overrides: {
        set_field_mapping: (args) => {
          current = applyToggle(
            current,
            typeof args?.field === "string" ? args.field : "",
            args?.enabled === true
          );
          return current;
        }
      }
    });

    click(screen.querySelector(".sb-screen-sync__field-mapping"));
    await flush();
    const sheet = await openSheet(screen);

    // Description is off by default: its press asks for on.
    const description = sheet.querySelector<HTMLElement>('[data-field="description"]');
    click(description?.querySelector<HTMLElement>(".sb-switch__control") ?? null);
    await flush();

    const call = calls.find((entry) => entry.command === "set_field_mapping");
    expect(call?.args).toEqual({ destination: "strava", field: "description", enabled: true });
    expect(calls.filter((entry) => entry.command === "set_field_mapping")).toHaveLength(1);

    // The count follows: the sheet's count line and the entry row both read
    // `4 of 4` from the core's answer.
    expect(sheet.querySelector(".sb-field-mapping-sheet__count")?.textContent).toBe(
      "4 of 4 fields sent"
    );
    expect(screen.querySelector(".sb-screen-sync__field-mapping")?.textContent).toBe(
      "Field mapping · Strava · 4 of 4"
    );
    expect(
      sheet
        .querySelector<HTMLElement>('[data-field="description"] .sb-switch__control')
        ?.getAttribute("aria-checked")
    ).toBe("true");
    // The sheet stays open while the athlete works through the fields.
    expect(screen.fieldMappingOpen).toBe(true);

    // Turning `name` off sends the asked-for false and the count falls back.
    const name = sheet.querySelector<HTMLElement>('[data-field="name"]');
    click(name?.querySelector<HTMLElement>(".sb-switch__control") ?? null);
    await flush();
    expect(
      calls.filter((entry) => entry.command === "set_field_mapping")[1]?.args
    ).toEqual({ destination: "strava", field: "name", enabled: false });
    expect(screen.querySelector(".sb-screen-sync__field-mapping")?.textContent).toBe(
      "Field mapping · Strava · 3 of 4"
    );
  });

  it("a refused write stays in the open sheet and leaves the count alone", async () => {
    const refused: ErrorDto = {
      message: 'unknown field mapping field "sport"',
      retryable: false
    };
    const { screen, calls } = await mountScreen({
      overrides: {
        set_field_mapping: () => {
          throw refused;
        }
      }
    });

    click(screen.querySelector(".sb-screen-sync__field-mapping"));
    await flush();
    const sheet = await openSheet(screen);
    const sport = sheet.querySelector<HTMLElement>('[data-field="sportType"]');
    click(sport?.querySelector<HTMLElement>(".sb-switch__control") ?? null);
    await flush();

    expect(calls.filter((entry) => entry.command === "set_field_mapping")).toHaveLength(1);
    expect(screen.fieldMappingOpen).toBe(true);
    expect(screen.fieldMappingFailure).toBe(refused.message);
    const failure = sheet.querySelector<HTMLElement>(".sb-field-mapping-sheet__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe(refused.message);
    expect(screen.querySelector(".sb-screen-sync__field-mapping")?.textContent).toBe(
      "Field mapping · Strava · 3 of 4"
    );
    // The screen's action-error line is not the sheet's.
    expect(screen.actionError).toBeNull();
  });

  it("ignores a second press while the write runs and drops a late answer after unmount", async () => {
    const pending: { resolve?: (value: FieldMappingDto) => void } = {};
    const { screen, calls } = await mountScreen({
      overrides: {
        set_field_mapping: () =>
          new Promise<FieldMappingDto>((resolve) => {
            pending.resolve = resolve;
          })
      }
    });

    click(screen.querySelector(".sb-screen-sync__field-mapping"));
    await flush();
    const sheet = await openSheet(screen);
    const description = sheet.querySelector<HTMLElement>('[data-field="description"]');
    click(description?.querySelector<HTMLElement>(".sb-switch__control") ?? null);
    await flush();
    expect(screen.fieldMappingBusy).toBe(true);

    // A second press while the first write runs sends nothing.
    click(description?.querySelector<HTMLElement>(".sb-switch__control") ?? null);
    await flush();
    expect(calls.filter((entry) => entry.command === "set_field_mapping")).toHaveLength(1);

    // Leaving the route drops the answer: nothing is written into the screen.
    Sync.unmount();
    pending.resolve?.(mappingWith("description", true));
    await flush();
    expect(screen.dto?.fieldMapping?.enabledCount).toBe(3);
  });

  it("drops a refused write that arrives after unmount", async () => {
    const pending: { reject?: (reason: unknown) => void } = {};
    const { screen } = await mountScreen({
      overrides: {
        set_field_mapping: () =>
          new Promise<FieldMappingDto>((_resolve, reject) => {
            pending.reject = reject;
          })
      }
    });

    click(screen.querySelector(".sb-screen-sync__field-mapping"));
    await flush();
    const sheet = await openSheet(screen);
    const description = sheet.querySelector<HTMLElement>('[data-field="description"]');
    click(description?.querySelector<HTMLElement>(".sb-switch__control") ?? null);
    await flush();
    expect(screen.fieldMappingBusy).toBe(true);

    // The refusal lands after the screen is gone: nothing is written into it.
    Sync.unmount();
    pending.reject?.({ message: 'unknown field mapping field "description"', retryable: false });
    await flush();
    expect(screen.fieldMappingBusy).toBe(true);
    expect(screen.fieldMappingFailure).toBe("");
  });

  it("closes without a write on the close control, the scrim and Escape", async () => {
    const { screen, calls } = await mountScreen();
    click(screen.querySelector(".sb-screen-sync__field-mapping"));
    await flush();
    let sheet = await openSheet(screen);

    click(sheet.querySelector(".sb-dialog-form__close"));
    await flush();
    expect(screen.fieldMappingOpen).toBe(false);
    expect(screen.querySelector("sb-field-mapping-sheet")).toBeNull();

    click(screen.querySelector(".sb-screen-sync__field-mapping"));
    await flush();
    sheet = await openSheet(screen);
    click(sheet.querySelector("sb-dialog-shell"));
    await flush();
    expect(screen.fieldMappingOpen).toBe(false);

    click(screen.querySelector(".sb-screen-sync__field-mapping"));
    await flush();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await flush();
    expect(screen.fieldMappingOpen).toBe(false);
    expect(calls.filter((entry) => entry.command === "set_field_mapping")).toHaveLength(0);
  });

  it("ignores a toggle event that carries no field word", async () => {
    const { screen, calls } = await mountScreen();
    click(screen.querySelector(".sb-screen-sync__field-mapping"));
    await flush();
    await openSheet(screen);

    // An sb-action from the sheet's host (no [data-field] row above it).
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: FIELD_MAPPING_ACTIONS.toggle, checked: true },
        bubbles: true
      })
    );
    await flush();
    expect(calls.filter((entry) => entry.command === "set_field_mapping")).toHaveLength(0);
    // The screen's own entry action is still its own.
    expect(SYNC_ACTIONS.fieldMapping).toBe("syncFieldMapping");
    expect(t("screens.sync.fieldMapping.entry")).toBe("Field mapping");
  });
});
