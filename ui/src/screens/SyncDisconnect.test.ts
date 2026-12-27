// <sb-screen-sync> Disconnect sheet wiring tests (UI-41, v0.4 implementation
// plan order 24; SYNC-16, Q42 = a): the screen's `Disconnect · N rides
// unsynced` button opens the Disconnect sheet with the two counts from
// `sync_status`; `Keep connected` (and close / scrim / Escape) sends nothing;
// `Disconnect` calls the core's `disconnect` command exactly once and closes
// the sheet on the answer, rendering the cleared status (credential `none`,
// all four switches off, the queue rows kept); a refusal stays in the open
// sheet; a late answer is dropped after unmount.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { createFixtureTransport, disconnectedStatusAnswer } from "../fixtures/transport";
import {
  setTransport,
  type ErrorDto,
  type SyncStatusDto,
  type Transport
} from "../ipc";
import { DISCONNECT_ACTIONS } from "../lib/disconnectSheet";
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
  return { screen, calls };
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

/** The default fixture's status with a queue of two rides and one conflict. */
async function statusWith(overrides: Partial<SyncStatusDto> = {}): Promise<SyncStatusDto> {
  const base = (await createFixtureTransport("default")("sync_status")) as SyncStatusDto;
  const first = base.queue[0];
  const queue =
    first === undefined ? [] : [first, { ...first, rideId: "ride-9c2b", state: "conflict" }];
  return {
    ...base,
    queuedCount: 2,
    conflictCount: 1,
    queue,
    ...overrides
  };
}

/** Open the sheet from the screen's Disconnect button. */
async function openSheet(screen: ScreenSync): Promise<Element> {
  click(screen.querySelector(".sb-screen-sync__disconnect"));
  await flush();
  const sheet = screen.querySelector("sb-disconnect-sheet");
  if (sheet === null) throw new Error("the Disconnect sheet did not open");
  return sheet;
}

function commandNames(calls: readonly Call[]): string[] {
  return calls.map((call) => call.command);
}

afterEach(() => {
  Sync.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("sync screen — the Disconnect button and sheet", () => {
  it("labels the button with the queued count and opens the sheet with both counts", async () => {
    const status = await statusWith();
    const { screen, calls } = await mountScreen({ overrides: { sync_status: () => status } });

    const button = screen.querySelector(".sb-screen-sync__disconnect");
    expect(button?.textContent).toBe("Disconnect · 2 rides unsynced");
    // The Disconnect lives inside the Intervals.icu section, drawn while that
    // provider holds a credential; the screen carries no global footer (#455).
    const section = screen.querySelector<HTMLElement>(
      "section.sb-screen-sync__provider[data-destination='intervals']"
    );
    expect(section?.contains(button ?? null)).toBe(true);
    expect(screen.querySelector(".sb-screen-sync__footer")).toBeNull();
    expect(screen.querySelector("sb-disconnect-sheet")).toBeNull();
    expect(screen.disconnectOpen).toBe(false);

    const sheet = await openSheet(screen);
    expect(screen.disconnectOpen).toBe(true);
    expect(screen.querySelector("sb-disconnect-sheet")).toBe(sheet);
    const el = sheet as HTMLElement & { queuedCount: number; conflictCount: number };
    expect(el.queuedCount).toBe(2);
    expect(el.conflictCount).toBe(1);
    expect(sheet.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Disconnect Intervals.icu?"
    );
    expect(sheet.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      "2 rides are not uploaded yet. They stay on this device as local only and upload when the queue runs again. Nothing is deleted."
    );
    expect(
      [...sheet.querySelectorAll(".sb-disconnect-sheet__row")].map(
        (row) => row.querySelector(".sb-disconnect-sheet__row-label")?.textContent
      )
    ).toEqual(["Rides still pending", "In conflict", "Retry pending automatically"]);
    expect(
      [...sheet.querySelectorAll(".sb-disconnect-sheet__row-value")].map((v) => v.textContent)
    ).toEqual(["2", "1", "on"]);
    // Opening the sheet makes no command call beyond the mount read.
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("sends nothing on Keep connected, the close control, a scrim tap or Escape", async () => {
    const status = await statusWith();
    const { screen, calls } = await mountScreen({ overrides: { sync_status: () => status } });

    let sheet = await openSheet(screen);
    click(sheet.querySelector("sb-button-primary"));
    await flush();
    expect(screen.querySelector("sb-disconnect-sheet")).toBeNull();
    expect(screen.disconnectOpen).toBe(false);

    sheet = await openSheet(screen);
    click(sheet.querySelector(".sb-dialog-form__close"));
    await flush();
    expect(screen.querySelector("sb-disconnect-sheet")).toBeNull();

    sheet = await openSheet(screen);
    const shell = sheet.querySelector("sb-dialog-shell");
    shell?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();
    expect(screen.querySelector("sb-disconnect-sheet")).toBeNull();

    await openSheet(screen);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    await flush();
    expect(screen.querySelector("sb-disconnect-sheet")).toBeNull();

    // Nothing but the one mount read was ever sent.
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("calls disconnect once on Disconnect and renders the cleared status with the queue kept", async () => {
    const status = await statusWith();
    const cleared = disconnectedStatusAnswer({ ...status, queuedCount: 0, conflictCount: 0 });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, disconnect: () => cleared }
    });

    const sheet = await openSheet(screen);
    click(sheet.querySelector("sb-button-secondary"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "disconnect"]);
    expect(screen.querySelector("sb-disconnect-sheet")).toBeNull();
    expect(screen.disconnectOpen).toBe(false);
    expect(screen.disconnectBusy).toBe(false);
    // Q42 = a: the credential record is cleared, every switch is off, the
    // queue rows the core answered stay on screen, and the button loses its
    // count because `queuedCount` reads zero.
    expect(screen.dto?.credential).toEqual({ saved: false, lastFour: null, state: "none" });
    expect(screen.dto?.switches.switches.map((row) => row.enabled)).toEqual([
      false,
      false,
      false,
      false
    ]);
    expect(screen.querySelectorAll("sb-queue-row[data-ride-id]")).toHaveLength(2);
    expect(screen.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );
    const toggle = screen.querySelector("sb-switch .sb-switch__control");
    expect(toggle?.getAttribute("aria-checked")).toBe("false");
    expect(screen.querySelector(".sb-screen-sync__disconnect")?.textContent).toBe("Disconnect");
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__action-error")?.hidden).toBe(true);
  });

  it("keeps the sheet open with the core's refusal and clears the busy flag", async () => {
    const status = await statusWith();
    const refusal: ErrorDto = { message: "the keystore refused the delete", retryable: false };
    let fail = true;
    const { screen, calls } = await mountScreen({
      overrides: {
        sync_status: () => status,
        disconnect: () => {
          if (fail) throw refusal;
          return status;
        }
      }
    });

    const sheet = await openSheet(screen);
    click(sheet.querySelector("sb-button-secondary"));
    await flush();

    expect(commandNames(calls)).toEqual(["sync_status", "disconnect"]);
    expect(screen.disconnectOpen).toBe(true);
    expect(screen.disconnectBusy).toBe(false);
    const failure = screen.querySelector<HTMLElement>(".sb-disconnect-sheet__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe("the keystore refused the delete");
    // The screen's action-error line is not used for a sheet refusal.
    expect(screen.actionError).toBeNull();
    // Reopened state: a retry that answers closes the sheet.
    fail = false;
    click(screen.querySelector(".sb-disconnect-sheet sb-button-secondary"));
    await flush();
    expect(commandNames(calls)).toEqual(["sync_status", "disconnect", "disconnect"]);
    expect(screen.querySelector("sb-disconnect-sheet")).toBeNull();
  });

  it("sends one disconnect for a double press and ignores close while it runs", async () => {
    const status = await statusWith();
    let release: (value: SyncStatusDto) => void = () => {};
    const pending = new Promise<SyncStatusDto>((resolve) => {
      release = resolve;
    });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, disconnect: () => pending }
    });

    const sheet = await openSheet(screen);
    click(sheet.querySelector("sb-button-secondary"));
    await flush();
    expect(screen.disconnectBusy).toBe(true);
    expect(screen.querySelector<HTMLButtonElement>(".sb-screen-sync__disconnect")?.disabled).toBe(
      true
    );
    // A second confirm press and a Keep connected while busy do nothing.
    click(screen.querySelector(".sb-disconnect-sheet sb-button-secondary"));
    click(screen.querySelector(".sb-disconnect-sheet sb-button-primary"));
    await flush();
    expect(commandNames(calls)).toEqual(["sync_status", "disconnect"]);
    expect(screen.disconnectOpen).toBe(true);

    release(disconnectedStatusAnswer(status));
    await flush();
    expect(screen.disconnectOpen).toBe(false);
    expect(screen.disconnectBusy).toBe(false);
  });

  it("drops a late disconnect answer after unmount", async () => {
    const status = await statusWith();
    let release: (value: SyncStatusDto) => void = () => {};
    const pending = new Promise<SyncStatusDto>((resolve) => {
      release = resolve;
    });
    const { screen, calls } = await mountScreen({
      overrides: { sync_status: () => status, disconnect: () => pending }
    });

    const sheet = await openSheet(screen);
    click(sheet.querySelector("sb-button-secondary"));
    await flush();
    Sync.unmount();
    release(disconnectedStatusAnswer(status));
    await flush();
    expect(document.body.querySelector("sb-screen-sync")).toBeNull();
    expect(commandNames(calls)).toEqual(["sync_status", "disconnect"]);

    // The refusal path is dropped the same way.
    let rejectLate: (reason: unknown) => void = () => {};
    const lateFailure = new Promise<SyncStatusDto>((_resolve, rejectFn) => {
      rejectLate = rejectFn;
    });
    const second = await mountScreen({
      overrides: { sync_status: () => status, disconnect: () => lateFailure }
    });
    const secondSheet = await openSheet(second.screen);
    click(secondSheet.querySelector("sb-button-secondary"));
    await flush();
    Sync.unmount();
    rejectLate({ message: "late refusal", retryable: false });
    await flush();
    expect(document.body.querySelector("sb-screen-sync")).toBeNull();
  });

  it("ignores the screen's own actions before a status is read and when nothing is open", async () => {
    // A fresh, unmounted element has no dto: the open action is a no-op.
    const bare = document.createElement("sb-screen-sync") as ScreenSync;
    document.body.append(bare);
    bare.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SYNC_ACTIONS.disconnect }, bubbles: true })
    );
    bare.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DISCONNECT_ACTIONS.confirm }, bubbles: true })
    );
    bare.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: DISCONNECT_ACTIONS.keepConnected },
        bubbles: true
      })
    );
    await flush();
    expect(bare.disconnectOpen).toBe(false);
    expect(bare.disconnectBusy).toBe(false);

    // With a status read, a stray confirm / keepConnected with the sheet closed
    // sends nothing.
    const status = await statusWith();
    const { screen, calls } = await mountScreen({ overrides: { sync_status: () => status } });
    for (const name of [DISCONNECT_ACTIONS.confirm, DISCONNECT_ACTIONS.keepConnected]) {
      screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name }, bubbles: true }));
    }
    await flush();
    expect(screen.disconnectOpen).toBe(false);
    expect(commandNames(calls)).toEqual(["sync_status"]);
  });

  it("opens the sheet in the wide composition too and keeps the 44 px-capable button", async () => {
    const status = await statusWith({ queuedCount: 1, conflictCount: 0 });
    const { screen } = await mountScreen({ wide: true, overrides: { sync_status: () => status } });

    expect(screen.wide).toBe(true);
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector(".sb-screen-sync__disconnect")?.textContent).toBe(
      "Disconnect · 1 ride unsynced"
    );
    const sheet = await openSheet(screen);
    expect(sheet.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      "1 ride is not uploaded yet. It stays on this device as local only and uploads when the queue runs again. Nothing is deleted."
    );
    expect(screen.disconnectOpen).toBe(true);
  });

  it("hides the provider sections and their Disconnect while loading or in the error state", async () => {
    const refusal: ErrorDto = { message: "sync status failed", retryable: true };
    const { screen } = await mountScreen({
      overrides: {
        sync_status: () => {
          throw refusal;
        }
      }
    });

    expect(screen.errorMessage).toBe("sync status failed");
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__content")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-sync__disconnect")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-sync__disconnect")?.textContent).toBe("");
  });
});
