// <sb-screen-sync> — the ATHLETE VALUES control, the proposal dialog and the
// Garmin Connect destination tile (UI-49, v0.4 implementation plan order 50;
// SYNC-15, SYNC-10, DSN-07 `DESTINATIONS` + `cmp / segmented-3`, NFR-45):
//
//   - the ATHLETE VALUES block renders from the status's `athleteValues`
//     record: the overline, the three-way control with the stored direction
//     active (`Download` is the default when the path is enabled, the
//     requirement governing over the frame's `Two-way` active, plan §6 item
//     1), the athlete record line (`FTP 250 W · Local · 09:12`) and the
//     proposal entry row;
//   - a press on a segment writes the `metadata` switch, then
//     `set_athlete_value_direction { direction }`; an opening direction then
//     runs one `sync_athlete_values {}`; `Off` makes no read;
//   - the proposal entry row opens `<sb-athlete-value-dialog>`: the proposed
//     value, its source and instants, the conflict statement with both values
//     when the status carries one; `Accept` calls
//     `accept_athlete_value_proposal {}`, `Decline` calls
//     `decline_athlete_value_proposal {}`, close / Escape write nothing; a
//     refused answer stays in the open dialog;
//   - the `Garmin Connect` tile renders its state word and its fixed
//     `Pull-only · JSON, FIT` identity line, and its queue row prints the
//     last import run's counts; a status without a Garmin record draws
//     neither;
//   - no key character is rendered anywhere (the account name is the only
//     identity text).
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type AthleteValuesDto,
  type GarminImportDto,
  type SyncStatusDto,
  type Transport
} from "../ipc";
import {
  athleteDirectionIndex,
  athleteDirectionLabel,
  athleteDirectionWord,
  athleteRecordText,
  athleteValueSourceLabel,
  garminQueueRowMeta,
  garminQueueRowVisible,
  proposalEntryLabel
} from "../lib/syncWords";
import {
  SYNC_ACTIONS,
  ScreenSync,
  athleteDirectionOf,
  athleteProposalLabel,
  athleteSelectedIndex,
  athleteValuesOf,
  garminImportOf,
  garminQueueMeta
} from "./Sync";
import * as Sync from "./Sync";
import type { ScreenContext } from "./screen";

const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

const pad2 = (value: number): string => String(value).padStart(2, "0");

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

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

async function statusWith(overrides: Partial<SyncStatusDto> = {}): Promise<SyncStatusDto> {
  const base = (await createFixtureTransport("default")("sync_status")) as SyncStatusDto;
  return { ...base, ...overrides };
}

function directionButtons(screen: ScreenSync): HTMLButtonElement[] {
  return [
    ...screen.querySelectorAll<HTMLButtonElement>(
      ".sb-screen-sync__athlete sb-segmented-control-three button"
    )
  ];
}

function dialogButton(screen: ScreenSync, selector: string): HTMLButtonElement | null {
  return screen.querySelector<HTMLButtonElement>(`sb-athlete-value-dialog ${selector}`);
}

function defaultValues(): AthleteValuesDto {
  return {
    destination: "intervals",
    direction: "download",
    switchOn: true,
    localFtpW: 250,
    record: { destination: "intervals", ftpW: 250, source: "local", atEpochMs: 1797444000000 },
    proposal: {
      destination: "intervals",
      valueW: 270,
      source: "intervals",
      fetchedAtEpochMs: 1797445300000,
      currentLocalW: 250,
      remoteUpdatedAtEpochMs: 1797444900000
    },
    conflict: {
      localFtpW: 250,
      localSource: "local",
      localAtEpochMs: 1797444000000,
      remoteFtpW: 270,
      remoteAtEpochMs: 1797444900000,
      newer: "remote",
      winner: "local"
    }
  };
}

function defaultGarmin(): GarminImportDto {
  return {
    destination: "garmin",
    state: "synced",
    lastRunAtEpochMs: 1797445400000,
    importedCount: 2,
    duplicateCount: 1,
    unparsableCount: 0,
    failedCount: 0,
    credential: { saved: true, lastFour: "9a4d", state: "saved" }
  };
}

afterEach(() => {
  Sync.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("sync screen — ATHLETE VALUES helpers (UI-49, SYNC-15)", () => {
  it("reads the direction word and the segment index both ways", () => {
    expect(athleteDirectionIndex("off")).toBe(0);
    expect(athleteDirectionIndex("download")).toBe(1);
    expect(athleteDirectionIndex("twoWay")).toBe(2);
    expect(athleteDirectionIndex("mystery")).toBe(0);
    expect(athleteDirectionWord(0)).toBe("off");
    expect(athleteDirectionWord(1)).toBe("download");
    expect(athleteDirectionWord(2)).toBe("twoWay");
    expect(athleteDirectionWord(9)).toBe("off");
    expect(athleteDirectionLabel("off")).toBe("Off");
    expect(athleteDirectionLabel("download")).toBe("Download");
    expect(athleteDirectionLabel("twoWay")).toBe("Two-way");
    expect(Sync.athleteActionWord(2)).toBe("twoWay");
  });

  it("builds the athlete record line from the stored source and instant", () => {
    const values = defaultValues();
    expect(athleteRecordText(values)).toBe(
      `FTP 250 W · Local · ${clockOf(1797444000000)}`
    );
    // No record: the 200 W default — no clock, the source word `Default`.
    expect(
      athleteRecordText({ ...values, localFtpW: 200, record: null })
    ).toBe("FTP 200 W · Default");
    // An accepted Intervals.icu value names the destination.
    expect(
      athleteRecordText({
        ...values,
        localFtpW: 270,
        record: { destination: "intervals", ftpW: 270, source: "intervals", atEpochMs: 1797445300000 }
      })
    ).toBe(`FTP 270 W · Intervals.icu · ${clockOf(1797445300000)}`);
  });

  it("prints the proposal entry row label only while a proposal is on the table", () => {
    const values = defaultValues();
    expect(proposalEntryLabel(values)).toBe("Intervals.icu proposes FTP 270 W · Review ›");
    expect(proposalEntryLabel({ ...values, proposal: null })).toBe("");
    expect(proposalEntryLabel(null)).toBe("");
  });

  it("derives the screen's athlete-value selectors from the status", async () => {
    const base = await statusWith();
    expect(athleteDirectionOf(base)).toBe("download");
    expect(athleteSelectedIndex(base)).toBe(1);
    expect(athleteValuesOf(base)).toEqual(defaultValues());
    expect(athleteProposalLabel(base)).toBe("Intervals.icu proposes FTP 270 W · Review ›");
    expect(athleteRecordText(athleteValuesOf(base) as AthleteValuesDto)).toBe(
      `FTP 250 W · Local · ${clockOf(1797444000000)}`
    );
    // No athlete-value record: off, index 0, nothing proposed.
    const without = { ...base, athleteValues: null };
    expect(athleteDirectionOf(without)).toBe("off");
    expect(athleteSelectedIndex(without)).toBe(0);
    expect(athleteValuesOf(without)).toBeNull();
    expect(athleteProposalLabel(without)).toBe("");
  });

  it("builds the Garmin queue row meta from the last run's counts", async () => {
    expect(garminQueueMeta(await statusWith())).toBe(
      `2 imported · 1 duplicate · last import ${clockOf(1797445400000)}`
    );
    expect(
      garminQueueRowMeta({
        ...defaultGarmin(),
        importedCount: 3,
        duplicateCount: 2,
        unparsableCount: 1,
        failedCount: 4
      })
    ).toBe(
      `3 imported · 2 duplicates · 1 unreadable · 4 failed · last import ${clockOf(1797445400000)}`
    );
    // No run: nothing to print, no clock.
    expect(
      garminQueueRowMeta({
        ...defaultGarmin(),
        lastRunAtEpochMs: null,
        importedCount: 0,
        duplicateCount: 0
      })
    ).toBe("");
    expect(garminQueueRowMeta(null)).toBe("");
    // Visibility: notConfigured with no run draws no row.
    expect(
      garminQueueRowVisible({ ...defaultGarmin(), state: "notConfigured", lastRunAtEpochMs: null })
    ).toBe(false);
    expect(garminQueueRowVisible(defaultGarmin())).toBe(true);
    expect(garminQueueRowVisible(null)).toBe(false);
    expect(garminImportOf(await statusWith())).toEqual(defaultGarmin());
  });
});

describe("ScreenSync ATHLETE VALUES control (UI-49, SYNC-15)", () => {
  it("renders the overline, the three-way control with Download active and the record line", async () => {
    const { screen } = await mountScreen();

    const block = screen.querySelector<HTMLElement>(".sb-screen-sync__athlete");
    expect(block?.hidden).toBe(false);
    expect(
      block?.querySelector("sb-section-label")?.textContent?.toUpperCase()
    ).toBe("ATHLETE VALUES");

    const buttons = directionButtons(screen);
    expect(buttons.map((button) => button.textContent)).toEqual(["Off", "Download", "Two-way"]);
    // The requirement governs over the frame's Two-way active: Download is
    // the default when the path is enabled (plan §6 item 1).
    expect(buttons[0]?.getAttribute("aria-pressed")).toBe("false");
    expect(buttons[1]?.getAttribute("aria-pressed")).toBe("true");
    expect(buttons[2]?.getAttribute("aria-pressed")).toBe("false");

    expect(screen.querySelector(".sb-screen-sync__athlete-record")?.textContent).toBe(
      `FTP 250 W · Local · ${clockOf(1797444000000)}`
    );
    const entry = screen.querySelector<HTMLElement>(".sb-screen-sync__proposal");
    expect(entry?.hidden).toBe(false);
    expect(entry?.textContent).toBe("Intervals.icu proposes FTP 270 W · Review ›");
  });

  it("hides the whole block when the status carries no athlete-value record", async () => {
    const base = await statusWith();
    const { screen } = await mountScreen({
      overrides: { sync_status: () => ({ ...base, athleteValues: null }) }
    });
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__athlete")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-sync__athlete-record")?.textContent).toBe("");
    const entry = screen.querySelector<HTMLElement>(".sb-screen-sync__proposal");
    expect(entry?.hidden).toBe(true);
    expect(entry?.textContent).toBe("");
  });

  it("writes the metadata switch, the direction and one read when turning to Two-way", async () => {
    const { screen, calls } = await mountScreen();

    click(directionButtons(screen)[2]);
    await flush();

    expect(calls.slice(1).map((call) => call.command)).toEqual([
      "set_sync_switch",
      "set_athlete_value_direction",
      "sync_athlete_values"
    ]);
    expect(calls[1]?.args).toEqual({ kind: "metadata", enabled: true });
    expect(calls[2]?.args).toEqual({ direction: "twoWay" });

    const buttons = directionButtons(screen);
    expect(buttons[2]?.getAttribute("aria-pressed")).toBe("true");
    expect(buttons[1]?.getAttribute("aria-pressed")).toBe("false");
    expect(screen.athleteBusy).toBe(false);
  });

  it("turning Off writes the switch and the direction but runs no read", async () => {
    const values = { ...defaultValues(), direction: "twoWay" };
    const status = await statusWith({ athleteValues: values });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status }
    });

    click(directionButtons(screen)[0]);
    await flush();

    expect(calls.slice(1).map((call) => call.command)).toEqual([
      "set_sync_switch",
      "set_athlete_value_direction"
    ]);
    expect(calls[1]?.args).toEqual({ kind: "metadata", enabled: false });
    expect(calls[2]?.args).toEqual({ direction: "off" });
    expect(directionButtons(screen)[0]?.getAttribute("aria-pressed")).toBe("true");
  });

  it("ignores a press on the active segment", async () => {
    const { screen, calls } = await mountScreen();

    click(directionButtons(screen)[1]);
    await flush();

    expect(calls.map((call) => call.command)).toEqual(["sync_status"]);
  });

  it("ignores a second press while the chain runs", async () => {
    let release: (value: unknown) => void = () => {};
    const pending = new Promise((resolve) => {
      release = resolve;
    });
    const status = await statusWith();
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_athlete_value_direction: () => pending
      }
    });

    click(directionButtons(screen)[2]);
    await flush();
    expect(screen.athleteBusy).toBe(true);
    const afterFirst = calls.length;
    click(directionButtons(screen)[0]);
    await flush();
    expect(calls.length).toBe(afterFirst);

    release({ ...defaultValues(), direction: "twoWay" });
    await flush();
    expect(screen.athleteBusy).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__athlete")?.hidden).toBe(false);
  });

  it("shows the action error and clears the busy guard when the direction write fails", async () => {
    const status = await statusWith();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_athlete_value_direction: () => {
          throw { message: "direction refused", retryable: false };
        }
      }
    });

    click(directionButtons(screen)[2]);
    await flush();

    expect(screen.athleteBusy).toBe(false);
    const line = screen.querySelector<HTMLElement>(".sb-screen-sync__action-error");
    expect(line?.hidden).toBe(false);
    expect(line?.textContent).toBe("direction refused");
    // The control keeps the stored direction.
    expect(directionButtons(screen)[1]?.getAttribute("aria-pressed")).toBe("true");
  });

  it("states the redacted reason of a failed athlete-value run", async () => {
    const status = await statusWith();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        sync_athlete_values: () => ({
          outcome: "failed",
          errorText: "Intervals.icu did not answer the athlete read",
          values: { ...defaultValues(), direction: "twoWay" }
        })
      }
    });

    click(directionButtons(screen)[2]);
    await flush();

    const line = screen.querySelector<HTMLElement>(".sb-screen-sync__action-error");
    expect(line?.hidden).toBe(false);
    expect(line?.textContent).toBe("Intervals.icu did not answer the athlete read");
    expect(directionButtons(screen)[2]?.getAttribute("aria-pressed")).toBe("true");
  });
});

describe("ScreenSync athlete-value proposal dialog (UI-49, SYNC-15, NFR-45)", () => {
  it("opens the dialog from the entry row with the value, source, instants and both conflict sides", async () => {
    const { screen } = await mountScreen();

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();

    const dialog = screen.querySelector("sb-athlete-value-dialog");
    expect(dialog).not.toBeNull();
    expect(screen.proposalOpen).toBe(true);
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.sync.athleteValues.dialog.title")
    );
    expect(dialog?.querySelector("sb-section-label")?.textContent?.toUpperCase()).toBe(
      "INTERVALS.ICU · PROPOSED VALUE"
    );
    expect(dialog?.querySelector(".sb-athlete-value-dialog__value")?.textContent).toBe("270 W");
    const meta = dialog?.querySelector(".sb-athlete-value-dialog__meta")?.textContent ?? "";
    expect(meta).toContain("Source Intervals.icu");
    expect(meta).toContain(`fetched ${clockOf(1797445300000)}`);
    expect(meta).toContain(`updated ${clockOf(1797444900000)}`);

    // The conflict statement: both values with their instants and who wins
    // (NFR-45 — the local value stays until the athlete accepts).
    const conflict = dialog?.querySelector<HTMLElement>(".sb-athlete-value-dialog__conflict");
    expect(conflict?.hidden).toBe(false);
    const values = [
      ...(conflict?.querySelectorAll(".sb-athlete-value-dialog__side-value") ?? [])
    ].map((node) => node.textContent);
    expect(values[0]).toBe(`250 W · Local · ${clockOf(1797444000000)}`);
    expect(values[1]).toBe(`270 W · updated ${clockOf(1797444900000)}`);
    const statements = [
      ...(conflict?.querySelectorAll(".sb-athlete-value-dialog__statement") ?? [])
    ].map((node) => node.textContent);
    expect(statements).toEqual([
      t("screens.sync.athleteValues.dialog.newerRemote"),
      t("screens.sync.athleteValues.dialog.winnerLocal")
    ]);
  });

  it("Accept calls accept_athlete_value_proposal, closes and shows the accepted record", async () => {
    const { screen, calls } = await mountScreen();

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();
    click(dialogButton(screen, "sb-button-primary"));
    await flush();

    expect(calls.map((call) => call.command)).toEqual([
      "sync_status",
      "accept_athlete_value_proposal"
    ]);
    expect(screen.proposalOpen).toBe(false);
    expect(screen.proposalBusy).toBe(false);
    expect(screen.querySelector("sb-athlete-value-dialog")).toBeNull();
    expect(screen.querySelector(".sb-screen-sync__athlete-record")?.textContent).toBe(
      `FTP 270 W · Intervals.icu · ${clockOf(1797445300000)}`
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__proposal")?.hidden).toBe(true);
  });

  it("Decline calls decline_athlete_value_proposal, closes and leaves the stored value", async () => {
    const { screen, calls } = await mountScreen();

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();
    click(dialogButton(screen, "sb-button-secondary"));
    await flush();

    expect(calls.map((call) => call.command)).toEqual([
      "sync_status",
      "decline_athlete_value_proposal"
    ]);
    expect(screen.proposalOpen).toBe(false);
    expect(screen.querySelector("sb-athlete-value-dialog")).toBeNull();
    expect(screen.querySelector(".sb-screen-sync__athlete-record")?.textContent).toBe(
      `FTP 250 W · Local · ${clockOf(1797444000000)}`
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__proposal")?.hidden).toBe(true);
  });

  it("keeps the dialog open with the refusal line when the write is refused", async () => {
    const { screen } = await mountScreen({
      overrides: {
        accept_athlete_value_proposal: () => {
          throw { message: "the value is outside 150-400 W", retryable: false };
        }
      }
    });

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();
    click(dialogButton(screen, "sb-button-primary"));
    await flush();

    expect(screen.proposalOpen).toBe(true);
    expect(screen.proposalBusy).toBe(false);
    expect(screen.proposalFailure).toBe("the value is outside 150-400 W");
    const dialog = screen.querySelector("sb-athlete-value-dialog");
    const failure = dialog?.querySelector<HTMLElement>(".sb-athlete-value-dialog__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe("the value is outside 150-400 W");
    // The stored value is untouched.
    expect(screen.querySelector(".sb-screen-sync__athlete-record")?.textContent).toBe(
      `FTP 250 W · Local · ${clockOf(1797444000000)}`
    );
  });

  it("close and Escape close the dialog without writing", async () => {
    const { screen, calls } = await mountScreen();

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();
    click(dialogButton(screen, ".sb-dialog-form__close"));
    await flush();
    expect(screen.proposalOpen).toBe(false);
    expect(screen.querySelector("sb-athlete-value-dialog")).toBeNull();

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.proposalOpen).toBe(false);
    expect(calls.map((call) => call.command)).toEqual(["sync_status"]);
  });

  it("does not open the dialog when the status carries no proposal", async () => {
    const base = await statusWith();
    const status = { ...base, athleteValues: { ...defaultValues(), proposal: null } };
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });

    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__proposal")?.hidden).toBe(true);
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.proposal }, bubbles: true })
    );
    await flush();
    expect(screen.proposalOpen).toBe(false);
    expect(screen.querySelector("sb-athlete-value-dialog")).toBeNull();
  });
});

describe("ScreenSync Garmin Connect destination tile (UI-49, SYNC-10)", () => {
  it("renders the destination tile with its state word and the Pull-only identity line", async () => {
    const { screen } = await mountScreen();

    const tile = screen.querySelector<HTMLElement>(
      ".sb-screen-sync__destination[data-destination='garmin']"
    );
    expect(tile).not.toBeNull();
    expect(tile?.hidden).toBe(false);
    expect(tile?.querySelector(".sb-screen-sync__destination-name")?.textContent).toBe(
      "Garmin Connect"
    );
    const state = tile?.querySelector<HTMLElement>(".sb-screen-sync__destination-state");
    expect(state?.textContent).toBe("Synced");
    expect(state?.getAttribute("data-state")).toBe("synced");
    expect(state?.getAttribute("data-tone")).toBe("success");
    expect(tile?.querySelector(".sb-screen-sync__destination-synced")?.textContent).toBe(
      "Pull-only · JSON, FIT"
    );

    // Its queue row: the same label and the last run's counts.
    const row = screen.querySelector("sb-queue-row[data-destination='garmin']");
    expect(row).not.toBeNull();
    expect(row?.querySelector(".sb-queue-row__label")?.textContent).toBe("Garmin Connect");
    expect(row?.querySelector(".sb-queue-row__meta")?.textContent).toBe(
      `2 imported · 1 duplicate · last import ${clockOf(1797445400000)}`
    );
    expect(row?.querySelector("sb-sync-state-chip .sb-sync-state-chip__label")?.textContent).toBe(
      "Synced"
    );
    // The Garmin row is not actionless only: it carries no ride id and no
    // open action (nothing to resolve).
    expect(row?.hasAttribute("data-ride-id")).toBe(false);
    expect(row?.hasAttribute("role")).toBe(false);
  });

  it("renders the failed state word and tone of the last run", async () => {
    const status = await statusWith({
      garminImport: {
        ...defaultGarmin(),
        state: "failed",
        importedCount: 0,
        duplicateCount: 0,
        unparsableCount: 1,
        failedCount: 1
      }
    });
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });

    const tile = screen.querySelector<HTMLElement>(
      ".sb-screen-sync__destination[data-destination='garmin']"
    );
    expect(tile?.querySelector(".sb-screen-sync__destination-state")?.textContent).toBe("Failed");
    expect(
      tile?.querySelector(".sb-screen-sync__destination-state")?.getAttribute("data-tone")
    ).toBe("danger");
    const row = screen.querySelector("sb-queue-row[data-destination='garmin']");
    expect(row?.querySelector(".sb-queue-row__meta")?.textContent).toBe(
      `1 unreadable · 1 failed · last import ${clockOf(1797445400000)}`
    );
    expect(row?.querySelector("sb-sync-state-chip .sb-sync-state-chip__label")?.textContent).toBe(
      "Failed"
    );
  });

  it("draws neither the tile nor the queue row when the status carries no Garmin record", async () => {
    const base = await statusWith();
    const { screen } = await mountScreen({
      overrides: { sync_status: () => ({ ...base, garminImport: null }) }
    });
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-sync__destination[data-destination='garmin']")
        ?.hidden
    ).toBe(true);
    expect(screen.querySelector("sb-queue-row[data-destination='garmin']")).toBeNull();
  });

  it("draws no queue row while Garmin is not configured and has no run", async () => {
    const status = await statusWith({
      garminImport: {
        ...defaultGarmin(),
        state: "notConfigured",
        lastRunAtEpochMs: null,
        importedCount: 0,
        duplicateCount: 0
      }
    });
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });

    const tile = screen.querySelector<HTMLElement>(
      ".sb-screen-sync__destination[data-destination='garmin']"
    );
    expect(tile?.hidden).toBe(false);
    expect(tile?.querySelector(".sb-screen-sync__destination-state")?.textContent).toBe(
      "Not configured"
    );
    expect(tile?.querySelector(".sb-screen-sync__destination-synced")?.textContent).toBe(
      "Pull-only · JSON, FIT"
    );
    expect(screen.querySelector("sb-queue-row[data-destination='garmin']")).toBeNull();
  });

  it("renders the Garmin tile and the athlete block on the wide layout too", async () => {
    const { screen } = await mountScreen({ wide: true });

    const tile = screen.querySelector<HTMLElement>(
      ".sb-screen-sync__destination[data-destination='garmin']"
    );
    expect(tile?.hidden).toBe(false);
    expect(tile?.querySelector(".sb-screen-sync__destination-synced")?.textContent).toBe(
      "Pull-only · JSON, FIT"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__athlete")?.hidden).toBe(false);
    expect(directionButtons(screen)).toHaveLength(3);
  });
});

describe("ScreenSync athlete values — edges and late answers (UI-49)", () => {
  it("prints an unknown athlete-value source word as-is", () => {
    expect(athleteValueSourceLabel("whoop")).toBe("whoop");
  });

  it("keeps the stored record when a run answer carries no values object", async () => {
    const status = await statusWith();
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        sync_athlete_values: () => ({ outcome: "unchanged", errorText: null, values: null })
      }
    });

    click(directionButtons(screen)[2]);
    await flush();

    expect(screen.athleteBusy).toBe(false);
    expect(screen.querySelector(".sb-screen-sync__athlete-record")?.textContent).toBe(
      `FTP 250 W · Local · ${clockOf(1797444000000)}`
    );
    expect(directionButtons(screen)[2]?.getAttribute("aria-pressed")).toBe("true");
  });

  it("drops an accept answer that arrives after unmount", async () => {
    let release: (value: unknown) => void = () => {};
    const pending = new Promise((resolve) => {
      release = resolve;
    });
    const { screen } = await mountScreen({
      overrides: { accept_athlete_value_proposal: () => pending }
    });

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();
    click(dialogButton(screen, "sb-button-primary"));
    await flush();
    expect(screen.proposalBusy).toBe(true);

    Sync.unmount();
    release({ ...defaultValues(), proposal: null, conflict: null });
    await flush();
    // The answer was dropped: the guard and the open dialog state are untouched.
    expect(screen.proposalBusy).toBe(true);
    expect(screen.proposalOpen).toBe(true);
  });

  it("drops a decline answer that arrives after unmount", async () => {
    let release: (value: unknown) => void = () => {};
    const pending = new Promise((resolve) => {
      release = resolve;
    });
    const { screen } = await mountScreen({
      overrides: { decline_athlete_value_proposal: () => pending }
    });

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();
    click(dialogButton(screen, "sb-button-secondary"));
    await flush();
    expect(screen.proposalBusy).toBe(true);

    Sync.unmount();
    release({ ...defaultValues(), proposal: null, conflict: null });
    await flush();
    expect(screen.proposalBusy).toBe(true);
    expect(screen.proposalOpen).toBe(true);
  });

  it("drops an accept refusal that arrives after unmount", async () => {
    let fail: (reason: unknown) => void = () => {};
    const pending = new Promise((_resolve, reject) => {
      fail = reject;
    });
    const { screen } = await mountScreen({
      overrides: { accept_athlete_value_proposal: () => pending }
    });

    click(screen.querySelector(".sb-screen-sync__proposal"));
    await flush();
    click(dialogButton(screen, "sb-button-primary"));
    await flush();
    expect(screen.proposalBusy).toBe(true);

    Sync.unmount();
    fail({ message: "the value is outside 150-400 W", retryable: false });
    await flush();
    // The refusal was dropped: the guard and the open dialog state are untouched.
    expect(screen.proposalBusy).toBe(true);
    expect(screen.proposalFailure).toBe("");
  });
});
