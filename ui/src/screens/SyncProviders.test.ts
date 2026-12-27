// <sb-screen-sync> per-provider sections (#455, Operator findings 1-4): every
// provider — Intervals.icu, Strava, Garmin Connect — owns one
// `section.sb-screen-sync__provider[data-destination]` holding its own
// destination row, its own credential line, its own options and its own
// Disconnect. `Save key` / `Save token` saves that provider's credential and
// probes it (`probe_credential { destination }`); `Disconnect` opens the sheet
// scoped to that provider and calls `disconnect { destination }`, leaving the
// other providers untouched.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type GarminImportDto,
  type SyncCredentialDto,
  type SyncDestinationRowDto,
  type SyncQueueRowDto,
  type SyncStatusDto,
  type Transport
} from "../ipc";
import { credentialCopyOf } from "../lib/credentialDialog";
import { disconnectFootnote, disconnectTitle } from "../lib/disconnectSheet";
import {
  SYNC_ACTIONS,
  aggregateStateLine,
  credentialActionLabel,
  credentialLineLabel,
  credentialRecordOf,
  credentialStateOf,
  credentialSummaryText,
  destinationCounts,
  destinationRows,
  destinationStateOf,
  disconnectLabel,
  displayedDestinationState,
  fieldMappingLabel,
  garminImportOf,
  garminQueueMeta,
  providerOf
} from "./Sync";
import { ScreenSync } from "./Sync";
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

async function mountScreen(options: MountOptions = {}): Promise<{
  screen: ScreenSync;
  calls: Call[];
}> {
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
    ...(options.wide === true ? { setHeader: vi.fn(), setHeaderAction: vi.fn() } : {})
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

async function defaultStatus(): Promise<SyncStatusDto> {
  return (await createFixtureTransport("default")("sync_status")) as SyncStatusDto;
}

/** One provider's section element. */
function section(screen: ScreenSync, destination: string): HTMLElement {
  const el = screen.querySelector<HTMLElement>(
    `section.sb-screen-sync__provider[data-destination='${destination}']`
  );
  if (el === null) throw new Error(`section missing: ${destination}`);
  return el;
}

const SAVED = (lastFour: string): SyncCredentialDto => ({
  saved: true,
  lastFour,
  state: "saved"
});

const NONE: SyncCredentialDto = { saved: false, lastFour: null, state: "none" };

/** The default fixture's status with some providers' credential records replaced. */
function withCredentials(
  base: SyncStatusDto,
  patch: { intervals?: SyncCredentialDto; strava?: SyncCredentialDto; garmin?: SyncCredentialDto }
): SyncStatusDto {
  const next = structuredClone(base) as SyncStatusDto;
  if (patch.intervals !== undefined) next.credential = { ...patch.intervals };
  if (patch.strava !== undefined) {
    const row = next.destinations.find((entry) => entry.destination === "strava");
    if (row !== undefined) row.credential = { ...patch.strava };
  }
  if (patch.garmin !== undefined && next.garminImport !== null) {
    next.garminImport.credential = { ...patch.garmin };
  }
  return next;
}

/** The credential dialog's action row button with the given label. */
function dialogButton(screen: ScreenSync, label: string): Element {
  const dialog = screen.querySelector("sb-credential-dialog");
  if (dialog === null) throw new Error("credential dialog is closed");
  const match = [...dialog.querySelectorAll(".sb-dialog-form__actions > *")].find(
    (button) => button.textContent === label
  );
  if (match === undefined) throw new Error(`dialog button missing: ${label}`);
  return match;
}

function typeKey(screen: ScreenSync, value: string): void {
  const input = screen.querySelector<HTMLInputElement>(".sb-credential-dialog__field");
  if (input === null) throw new Error("credential field missing");
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

function commandNames(calls: readonly Call[]): string[] {
  return calls.map((call) => call.command);
}

afterEach(() => {
  Sync.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("sync screen — one section per provider (issue 455)", () => {
  it("puts every provider's key line and options inside its own section", async () => {
    const { screen } = await mountScreen();
    const sections = [...screen.querySelectorAll<HTMLElement>("section.sb-screen-sync__provider")];
    expect(sections.map((node) => node.getAttribute("data-destination"))).toEqual([
      "intervals",
      "strava",
      "garmin"
    ]);

    const intervals = section(screen, "intervals");
    const strava = section(screen, "strava");
    const garmin = section(screen, "garmin");

    // Intervals.icu: its API key line, ATHLETE VALUES and the upload switch.
    expect(intervals.querySelector(".sb-screen-sync__credential-label")?.textContent).toBe(
      "API key"
    );
    expect(intervals.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
    expect(intervals.querySelector(".sb-screen-sync__credential-action")?.textContent).toBe(
      "Replace key"
    );
    expect(intervals.querySelector(".sb-screen-sync__athlete")).not.toBeNull();
    expect(intervals.querySelectorAll("sb-toggle-row")).toHaveLength(1);
    expect(intervals.querySelector(".sb-screen-sync__disconnect")).not.toBeNull();
    expect(intervals.querySelector(".sb-screen-sync__field-mapping")).toBeNull();

    // Strava: its access-token line and the Field mapping entry, nothing else.
    expect(strava.querySelector(".sb-screen-sync__credential-label")?.textContent).toBe(
      "OAuth access token"
    );
    expect(strava.querySelector(".sb-screen-sync__credential-action")?.textContent).toBe(
      "Replace token"
    );
    expect(strava.querySelector(".sb-screen-sync__field-mapping")?.textContent).toBe(
      "Field mapping · Strava · 3 of 4"
    );
    expect(strava.querySelector(".sb-screen-sync__destination-synced")?.textContent).toBe(
      "upload 2847193642 · ride 8f3c2a1b"
    );
    expect(strava.querySelector("sb-toggle-row")).toBeNull();
    expect(strava.querySelector(".sb-screen-sync__athlete")).toBeNull();

    // Garmin Connect: its personal API key line and the pull-only identity
    // line; no upload switch, no Field mapping entry.
    expect(garmin.querySelector(".sb-screen-sync__credential-label")?.textContent).toBe(
      "Personal API key"
    );
    expect(garmin.querySelector(".sb-screen-sync__credential-action")?.textContent).toBe(
      "Replace key"
    );
    expect(garmin.querySelector(".sb-screen-sync__destination-synced")?.textContent).toBe(
      "Pull-only · JSON, FIT"
    );
    expect(garmin.querySelector("sb-toggle-row")).toBeNull();
    expect(garmin.querySelector(".sb-screen-sync__field-mapping")).toBeNull();

    // Nothing of a provider sits outside its section any more.
    expect(screen.querySelectorAll(".sb-screen-sync__credential")).toHaveLength(3);
    for (const selector of [
      ".sb-screen-sync__credential",
      ".sb-screen-sync__athlete",
      ".sb-screen-sync__toggle",
      ".sb-screen-sync__field-mapping",
      ".sb-screen-sync__disconnect"
    ]) {
      for (const node of screen.querySelectorAll(selector)) {
        expect(node.closest("section.sb-screen-sync__provider"), selector).not.toBeNull();
      }
    }
  });

  it("shows each provider's Disconnect only while that provider holds a credential", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { strava: NONE });
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });

    expect(section(screen, "intervals").querySelector<HTMLElement>(".sb-screen-sync__disconnect")?.hidden).toBe(false);
    expect(section(screen, "strava").querySelector<HTMLElement>(".sb-screen-sync__disconnect")?.hidden).toBe(true);
    expect(section(screen, "garmin").querySelector<HTMLElement>(".sb-screen-sync__disconnect")?.hidden).toBe(false);
    expect(section(screen, "strava").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );
  });

  it("labels a fresh deployment with each provider's Save action word", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { intervals: NONE, strava: NONE, garmin: NONE });
    const { screen } = await mountScreen({ overrides: { sync_status: () => status } });

    expect(section(screen, "intervals").querySelector(".sb-screen-sync__credential-action")?.textContent).toBe("Save key");
    expect(section(screen, "strava").querySelector(".sb-screen-sync__credential-action")?.textContent).toBe("Save token");
    expect(section(screen, "garmin").querySelector(".sb-screen-sync__credential-action")?.textContent).toBe("Save key");
    expect(section(screen, "garmin").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );
  });

  it("connects Strava from its own token line: Save token → set_credential strava → probe_credential strava", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { strava: NONE });
    const saved = withCredentials(base, { strava: SAVED("9f3c") });
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_credential: () => saved,
        probe_credential: () => ({
          outcome: "accepted",
          httpStatus: 200,
          errorText: null,
          status: saved
        })
      }
    });

    click(section(screen, "strava").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    expect(screen.credentialOpen).toBe(true);
    expect(screen.credentialDestination).toBe("strava");
    const dialog = screen.querySelector("sb-credential-dialog") as HTMLElement;
    expect(dialog.querySelector(".sb-dialog-form__title")?.textContent).toBe("Strava access token");
    const input = dialog.querySelector<HTMLInputElement>(".sb-credential-dialog__field");
    expect(input?.placeholder).toBe("Strava access token");
    expect(input?.getAttribute("aria-label")).toBe("Access token");
    // Strava's dialog carries no `Turn sync off` (there is no upload switch).
    expect(dialog.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);

    typeKey(screen, "strava-token-9f3c");
    click(dialogButton(screen, "Save token"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "set_credential", "probe_credential"]);
    expect(calls[1]?.args).toEqual({ destination: "strava", apiKey: "strava-token-9f3c" });
    expect(calls[2]?.args).toEqual({ destination: "strava" });
    expect(screen.probeDestination).toBe("strava");
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
    // The strava line reads its own mask; the key never reaches the DOM.
    expect(section(screen, "strava").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
    expect(section(screen, "strava").querySelector(".sb-screen-sync__credential-action")?.textContent).toBe("Replace token");
    expect(screen.textContent ?? "").not.toContain("strava-token-9f3c");
  });

  it("connects Garmin Connect from its own personal API key line", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { garmin: NONE });
    const saved = withCredentials(base, { garmin: SAVED("4d1e") });
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_credential: () => saved,
        probe_credential: () => ({
          outcome: "accepted",
          httpStatus: 200,
          errorText: null,
          status: saved
        })
      }
    });

    click(section(screen, "garmin").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    expect(screen.credentialDestination).toBe("garmin");
    const dialog = screen.querySelector("sb-credential-dialog") as HTMLElement;
    expect(dialog.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Garmin personal API key"
    );
    expect(dialog.querySelector<HTMLInputElement>(".sb-credential-dialog__field")?.placeholder).toBe(
      "Garmin Connect personal API key"
    );
    expect(dialog.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);

    typeKey(screen, "garmin-key-4d1e");
    click(dialogButton(screen, "Save key"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "set_credential", "probe_credential"]);
    expect(calls[1]?.args).toEqual({ destination: "garmin", apiKey: "garmin-key-4d1e" });
    expect(calls[2]?.args).toEqual({ destination: "garmin" });
    // The Garmin row is the accepted, saved one; Intervals.icu stays as it was.
    expect(section(screen, "garmin").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
    expect(section(screen, "garmin").querySelector<HTMLElement>(".sb-screen-sync__disconnect")?.hidden).toBe(false);
    expect(section(screen, "intervals").querySelector(".sb-screen-sync__destination-state")?.textContent).toBe("Queued");
  });

  it("asks for the provider's key word when Save is pressed with an empty field", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { garmin: NONE });
    const { screen, calls } = await mountScreen({ overrides: { sync_status: () => status } });

    click(section(screen, "garmin").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    click(dialogButton(screen, "Save key"));
    await flush();

    const dialog = screen.querySelector("sb-credential-dialog") as HTMLElement;
    expect(dialog.querySelector(".sb-credential-dialog__refusal")?.textContent).toBe(
      "Enter the personal API key"
    );
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("a rejected Garmin probe shows Failed in that row only", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { garmin: NONE });
    const saved = withCredentials(base, { garmin: SAVED("4d1e") });
    const rejected = withCredentials(base, {
      garmin: { saved: true, lastFour: "4d1e", state: "rejected" }
    });
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_credential: () => saved,
        probe_credential: () => ({
          outcome: "rejected",
          httpStatus: 401,
          errorText: "401 Unauthorized: bad key",
          status: rejected
        })
      }
    });

    click(section(screen, "garmin").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "garmin-key-4d1e");
    click(dialogButton(screen, "Save key"));
    await flush();

    const garminState = section(screen, "garmin").querySelector(".sb-screen-sync__destination-state");
    expect(garminState?.textContent).toBe("Failed");
    expect(garminState?.getAttribute("data-tone")).toBe("danger");
    // The other providers keep their own state words.
    expect(section(screen, "intervals").querySelector(".sb-screen-sync__destination-state")?.textContent).toBe("Queued");
    expect(section(screen, "strava").querySelector(".sb-screen-sync__destination-state")?.textContent).toBe("Synced");
    expect(section(screen, "garmin").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "HTTP 401 · Paused · ••••"
    );
  });

  it("a failed Garmin probe states its redacted reason and keeps the saved key", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { garmin: NONE });
    const saved = withCredentials(base, { garmin: SAVED("4d1e") });
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_credential: () => saved,
        probe_credential: () => {
          throw { message: "connection refused", retryable: true };
        }
      }
    });

    click(section(screen, "garmin").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "garmin-key-4d1e");
    click(dialogButton(screen, "Save key"));
    await flush();

    const errorLine = screen.querySelector<HTMLElement>(".sb-screen-sync__action-error");
    expect(errorLine?.hidden).toBe(false);
    expect(errorLine?.textContent).toBe("connection refused");
    expect(section(screen, "garmin").querySelector(".sb-screen-sync__destination-state")?.textContent).toBe("Failed");
    expect(section(screen, "garmin").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
  });

  it("disconnects one provider from its own section and leaves the others untouched", async () => {
    const base = await defaultStatus();
    const cleared = withCredentials(base, { garmin: NONE });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => base, disconnect: () => cleared }
    });

    click(section(screen, "garmin").querySelector(".sb-screen-sync__disconnect"));
    await flush();
    expect(screen.disconnectOpen).toBe(true);
    expect(screen.disconnectDestination).toBe("garmin");
    const sheet = screen.querySelector("sb-disconnect-sheet") as HTMLElement;
    expect(sheet.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Disconnect Garmin Connect?"
    );
    expect(sheet.querySelector(".sb-disconnect-sheet__footnote")?.textContent).toBe(
      disconnectFootnote("garmin")
    );

    click(sheet.querySelector("sb-button-secondary"));
    await flush();
    expect(commandNames(calls)).toEqual(["sync_status", "disconnect"]);
    expect(calls[1]?.args).toEqual({ destination: "garmin" });
    expect(screen.disconnectOpen).toBe(false);
    // Garmin's line reads `No key saved` and loses its Disconnect; the two
    // other providers keep their masks and their buttons.
    expect(section(screen, "garmin").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );
    expect(section(screen, "garmin").querySelector<HTMLElement>(".sb-screen-sync__disconnect")?.hidden).toBe(true);
    expect(section(screen, "intervals").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
    expect(section(screen, "strava").querySelector<HTMLElement>(".sb-screen-sync__disconnect")?.hidden).toBe(false);
  });

  it("scopes the Strava sheet to Strava: its title, its footnote and its own counts", async () => {
    const base = await defaultStatus();
    const status = {
      ...base,
      queuedCount: 3,
      conflictCount: 1,
      destinations: base.destinations.map((row) =>
        row.destination === "strava" ? { ...row, queuedCount: 2 } : row
      )
    };
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, disconnect: () => status }
    });

    click(section(screen, "strava").querySelector(".sb-screen-sync__disconnect"));
    await flush();
    expect(screen.disconnectDestination).toBe("strava");
    const sheet = screen.querySelector("sb-disconnect-sheet") as HTMLElement;
    expect(sheet.querySelector(".sb-dialog-form__title")?.textContent).toBe("Disconnect Strava?");
    expect(sheet.querySelector(".sb-dialog-form__body")?.textContent).toContain(
      "2 rides are not uploaded yet."
    );
    expect(sheet.querySelector(".sb-disconnect-sheet__footnote")?.textContent).toBe(
      disconnectFootnote("strava")
    );

    click(sheet.querySelector("sb-button-secondary"));
    await flush();
    expect(calls[1]?.args).toEqual({ destination: "strava" });
  });

  it("emits the provider with the credential and disconnect actions a section raises", async () => {
    const { screen } = await mountScreen();
    const seen: unknown[] = [];
    screen.addEventListener("sb-action", (event) => {
      seen.push((event as CustomEvent<unknown>).detail);
    });
    click(section(screen, "garmin").querySelector(".sb-screen-sync__credential-action"));
    click(section(screen, "strava").querySelector(".sb-screen-sync__disconnect"));
    await flush();
    expect(seen).toContainEqual({ name: SYNC_ACTIONS.credential, destination: "garmin" });
    expect(seen).toContainEqual({ name: SYNC_ACTIONS.disconnect, destination: "strava" });
  });
});

describe("per-provider helper words (issue 455)", () => {
  it("tolerates malformed records and counts without inventing words", async () => {
    const base = await defaultStatus();
    const bare = {
      ...base,
      destinations: null as unknown as SyncDestinationRowDto[],
      conflictCount: Number.NaN as unknown as number,
      queuedCount: Number.NaN as unknown as number,
      garminImport: undefined as unknown as GarminImportDto | null,
      fieldMapping: {
        destination: null as unknown as string,
        fields: [],
        enabledCount: Number.NaN as unknown as number,
        fieldCount: Number.NaN as unknown as number
      }
    } as unknown as SyncStatusDto;
    expect(destinationRows(bare)).toEqual([]);
    expect(garminImportOf(bare)).toBeNull();
    expect(garminQueueMeta(bare)).toBe("");
    expect(aggregateStateLine(bare)).toBe("Queued");
    expect(fieldMappingLabel(bare)).toBe("Field mapping · Strava · 0 of 0");
  });

  it("maps a destination word to one of the three providers", () => {
    expect(providerOf("strava")).toBe("strava");
    expect(providerOf("garmin")).toBe("garmin");
    expect(providerOf("intervals")).toBe("intervals");
    expect(providerOf("whoop")).toBe("intervals");
    expect(providerOf(undefined)).toBe("intervals");
  });

  it("reads each provider's credential record and state from the status", async () => {
    const base = await defaultStatus();
    expect(credentialRecordOf(base, "intervals")?.lastFour).toBe("7f2a");
    expect(credentialRecordOf(base, "strava")?.lastFour).toBe("3b1c");
    expect(credentialRecordOf(base, "garmin")?.lastFour).toBe("9a4d");
    expect(credentialRecordOf(base, "whoop")).toEqual(base.credential);
    expect(credentialStateOf(base, "strava")).toBe("saved");
    expect(credentialStateOf(base, "garmin")).toBe("saved");
    expect(credentialSummaryText(base, "garmin")).toBe("••••");
    const bare = { ...base, destinations: [], garminImport: null, credential: null } as unknown as SyncStatusDto;
    expect(credentialRecordOf(bare, "strava")).toBeNull();
    expect(credentialRecordOf(bare, "garmin")).toBeNull();
    expect(credentialRecordOf(bare, "intervals")).toBeNull();
    expect(credentialStateOf(bare, "strava")).toBe("none");
    expect(credentialStateOf(bare, "garmin")).toBe("none");
  });

  it("names each provider's credential line and its Save/Replace action", async () => {
    const base = await defaultStatus();
    expect(credentialLineLabel("intervals")).toBe("API key");
    expect(credentialLineLabel("strava")).toBe("OAuth access token");
    expect(credentialLineLabel("garmin")).toBe("Personal API key");
    expect(credentialLineLabel("whoop")).toBe("API key");
    expect(credentialActionLabel(base, "strava")).toBe("Replace token");
    expect(credentialActionLabel(base, "garmin")).toBe("Replace key");
    expect(credentialActionLabel(base)).toBe("Replace key");
    const fresh = withCredentials(base, { strava: NONE, garmin: NONE });
    expect(credentialActionLabel(fresh, "strava")).toBe("Save token");
    expect(credentialActionLabel(fresh, "garmin")).toBe("Save key");
  });

  it("scopes the queue counts and the Disconnect label to one provider", async () => {
    const base = await defaultStatus();
    const template: SyncQueueRowDto = {
      rideId: "ride-x",
      startedAtEpochMs: 1797445200000,
      workoutName: null,
      destination: "intervals",
      state: "queued",
      attempts: 0,
      nextAttemptAtEpochMs: null,
      httpStatus: null,
      errorText: null
    };
    const status: SyncStatusDto = {
      ...base,
      queuedCount: 4,
      conflictCount: 2,
      destinations: base.destinations.map((row) =>
        row.destination === "strava" ? { ...row, queuedCount: 1 } : row
      ),
      queue: [
        { ...template, rideId: "ride-s1", destination: "strava", state: "conflict" },
        { ...template, rideId: "ride-s2", destination: "strava" },
        { ...template, rideId: "ride-g1", destination: "garmin" }
      ]
    };
    expect(destinationCounts(status, "intervals")).toEqual({ queued: 4, conflicts: 2 });
    expect(destinationCounts(status, "strava")).toEqual({ queued: 1, conflicts: 1 });
    expect(destinationCounts(status, "garmin")).toEqual({ queued: 1, conflicts: 0 });
    // No Strava row: the destination's own queue rows are counted instead.
    expect(destinationCounts({ ...status, destinations: [] }, "strava")).toEqual({
      queued: 2,
      conflicts: 1
    });
    expect(
      destinationCounts({ ...status, queue: null as unknown as SyncQueueRowDto[] }, "strava")
    ).toEqual({ queued: 1, conflicts: 0 });
    expect(disconnectLabel(status)).toBe("Disconnect · 4 rides unsynced");
    expect(disconnectLabel(status, "strava")).toBe("Disconnect · 1 ride unsynced");
    expect(disconnectLabel(status, "garmin")).toBe("Disconnect · 1 ride unsynced");
    expect(disconnectLabel({ ...base, queuedCount: 0 }, "strava")).toBe("Disconnect");
  });

  it("reads one provider's state word and applies a probe outcome to that provider only", async () => {
    const base = await defaultStatus();
    expect(destinationStateOf(base, "intervals")).toBe("queued");
    expect(destinationStateOf(base, "strava")).toBe("synced");
    expect(destinationStateOf(base, "garmin")).toBe("synced");
    expect(destinationStateOf(base, "whoop")).toBe("queued");
    const bare = { ...base, destinations: [], garminImport: null } as unknown as SyncStatusDto;
    expect(destinationStateOf(bare, "strava")).toBe("");
    expect(destinationStateOf(bare, "garmin")).toBe("");
    const rejected = { destination: "strava" as const, outcome: "rejected" as const, error: "" };
    expect(displayedDestinationState(base, "strava", rejected)).toBe("failed");
    expect(displayedDestinationState(base, "garmin", rejected)).toBe("synced");
    expect(displayedDestinationState(base, "strava", null)).toBe("synced");
    expect(
      displayedDestinationState(base, "strava", {
        destination: "strava",
        outcome: "accepted",
        error: ""
      })
    ).toBe("synced");
    expect(
      displayedDestinationState(base, "intervals", {
        destination: "intervals",
        outcome: "failed",
        error: "nope"
      })
    ).toBe("failed");
  });

  it("gives each provider its own dialog copy and Disconnect sheet words", () => {
    const intervals = credentialCopyOf("intervals");
    expect(intervals.title).toBe("API key");
    expect(intervals.saveKey).toBe("Save key");
    expect(intervals.showTurnSyncOff).toBe(true);
    const strava = credentialCopyOf("strava");
    expect(strava.title).toBe("Strava access token");
    expect(strava.saveKey).toBe("Save token");
    expect(strava.replaceKey).toBe("Replace token");
    expect(strava.showTurnSyncOff).toBe(false);
    expect(strava.purpose).toContain("Strava");
    const garmin = credentialCopyOf("garmin");
    expect(garmin.title).toBe("Garmin personal API key");
    expect(garmin.saveKey).toBe("Save key");
    expect(garmin.showTurnSyncOff).toBe(false);
    expect(garmin.rejectedBody).toContain("Garmin Connect");
    expect(credentialCopyOf("whoop").title).toBe("API key");
    expect(disconnectTitle("intervals")).toBe("Disconnect Intervals.icu?");
    expect(disconnectTitle("strava")).toBe("Disconnect Strava?");
    expect(disconnectTitle("garmin")).toBe("Disconnect Garmin Connect?");
    expect(disconnectFootnote("intervals")).toContain("Intervals.icu API key");
    expect(disconnectFootnote("strava")).toContain("Strava access token");
    expect(disconnectFootnote("garmin")).toContain("Garmin Connect personal API key");
    expect(disconnectFootnote("whoop")).toContain("Intervals.icu API key");
  });
});

describe("per-provider connection fallbacks (issue 455)", () => {
  it("asks Strava for its access token when Save token is pressed with an empty field", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { strava: NONE });
    const { screen, calls } = await mountScreen({ overrides: { sync_status: () => status } });

    click(section(screen, "strava").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    click(dialogButton(screen, "Save token"));
    await flush();

    const dialog = screen.querySelector("sb-credential-dialog") as HTMLElement;
    expect(dialog.querySelector(".sb-credential-dialog__refusal")?.textContent).toBe(
      "Enter the access token"
    );
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("keeps the status it holds when the probe answers no status, and reads a missing probe answer as failed", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { strava: NONE });
    const saved = withCredentials(base, { strava: SAVED("9f3c") });
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_credential: () => saved,
        probe_credential: () => ({
          outcome: "accepted",
          httpStatus: null,
          errorText: null,
          status: null
        })
      }
    });

    click(section(screen, "strava").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "strava-token-9f3c");
    click(dialogButton(screen, "Save token"));
    await flush();

    // The probe answer carried no status: the saved status stays on screen.
    expect(screen.probeOutcome).toBe("accepted");
    expect(section(screen, "strava").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
  });

  it("reads a probe answer that is no object as failed and keeps the saved key", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { strava: NONE });
    const saved = withCredentials(base, { strava: SAVED("9f3c") });
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_credential: () => saved,
        probe_credential: () => null
      }
    });

    click(section(screen, "strava").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "strava-token-9f3c");
    click(dialogButton(screen, "Save token"));
    await flush();

    expect(screen.probeOutcome).toBe("failed");
    expect(section(screen, "strava").querySelector(".sb-screen-sync__destination-state")?.textContent).toBe("Failed");
    expect(section(screen, "strava").querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
    // No reason text arrived, so the action-error line stays hidden.
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__action-error")?.hidden).toBe(true);
  });

  it("drops a late probe refusal after unmount", async () => {
    const base = await defaultStatus();
    const status = withCredentials(base, { strava: NONE });
    const saved = withCredentials(base, { strava: SAVED("9f3c") });
    let rejectProbe: (reason: unknown) => void = () => {};
    const pending = new Promise<unknown>((_resolve, reject) => {
      rejectProbe = reject;
    });
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => status,
        set_credential: () => saved,
        probe_credential: () => pending
      }
    });

    click(section(screen, "strava").querySelector(".sb-screen-sync__credential-action"));
    await flush();
    typeKey(screen, "strava-token-9f3c");
    click(dialogButton(screen, "Save token"));
    await flush();
    expect(screen.probing).toBe(true);

    Sync.unmount();
    rejectProbe({ message: "late probe failure", retryable: true });
    await flush();
    expect(document.body.querySelector("sb-screen-sync")).toBeNull();
  });
});
