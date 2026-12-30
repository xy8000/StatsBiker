// <sb-screen-sync> cluster link-state DOM tests (SYNC-16, CLU-23; operator
// decisions 2026-12-29): the Intervals.icu destination row reads the link state
// from the DTO —
//   - this device owns the link: as before (key entry and Disconnect enabled,
//     no cluster line, no takeover action);
//   - a paired device owns it: `Connected through cluster · <Device name>`,
//     key entry and Disconnect disabled with the inline hint, and
//     `Connect on this device` underneath;
//   - the takeover asks for the key on this device, states that it drops the
//     connection on `<Device name>` (pending while `set_credential` runs) and
//     lands on a connected-on-this-device row;
//   - the four SYNC-16 switches, the SYNC-15 direction and the field mapping
//     stay editable on a non-owner device (replicated LWW settings, no lock).
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type SyncStatusDto,
  type Transport
} from "../ipc";
import { clusterTakeoverPurpose, CREDENTIAL_ACTIONS } from "../lib/credentialDialog";
import { ScreenSync, SYNC_ACTIONS } from "./Sync";
import * as Sync from "./Sync";
import {
  intervalsLinkOf,
  linkHintText,
  linkLineText,
  linkOwnerName,
  linkTakeoverOffered,
  linkedThroughCluster
} from "./Sync";
import type { ScreenContext } from "./screen";

const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

type Override = (args?: Record<string, unknown>) => unknown;

interface Mounted {
  readonly screen: ScreenSync;
  readonly calls: Call[];
}

async function mountScreen(overrides: Record<string, Override> = {}): Promise<Mounted> {
  const inner = createFixtureTransport("sync-cluster");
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
    route: "sync",
    navigate: vi.fn() as ScreenContext["navigate"],
    wide: false
  };
  Sync.mount(root, ctx);
  await flush();
  const screen = root.querySelector("sb-screen-sync") as ScreenSync;
  return { screen, calls };
}

async function clusterStatus(): Promise<SyncStatusDto> {
  return (await createFixtureTransport("sync-cluster")("sync_status")) as SyncStatusDto;
}

async function ownerStatus(): Promise<SyncStatusDto> {
  return (await createFixtureTransport("default")("sync_status")) as SyncStatusDto;
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function intervalsSection(screen: ScreenSync): HTMLElement {
  const section = screen.querySelector<HTMLElement>(
    "section.sb-screen-sync__provider[data-destination='intervals']"
  );
  if (section === null) throw new Error("intervals section missing");
  return section;
}

function linkLine(screen: ScreenSync): HTMLElement {
  const line = intervalsSection(screen).querySelector<HTMLElement>(".sb-screen-sync__link");
  if (line === null) throw new Error("link line missing");
  return line;
}

function linkHint(screen: ScreenSync): HTMLElement {
  const hint = intervalsSection(screen).querySelector<HTMLElement>(".sb-screen-sync__link-hint");
  if (hint === null) throw new Error("link hint missing");
  return hint;
}

function connectHere(screen: ScreenSync): HTMLButtonElement {
  const button = intervalsSection(screen).querySelector<HTMLButtonElement>(
    ".sb-screen-sync__connect-here"
  );
  if (button === null) throw new Error("takeover button missing");
  return button;
}

function credentialDialog(screen: ScreenSync): Element {
  const dialog = screen.querySelector("sb-credential-dialog");
  if (dialog === null) throw new Error("credential dialog not attached");
  return dialog;
}

function typeKey(screen: ScreenSync, value: string): void {
  const input = credentialDialog(screen).querySelector<HTMLInputElement>(
    ".sb-credential-dialog__field"
  );
  if (input === null) throw new Error("credential field missing");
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

interface Deferred<T> {
  readonly promise: Promise<T>;
  resolve: (value: T) => void;
}

function deferred<T>(): Deferred<T> {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

afterEach(() => {
  Sync.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("cluster link helpers", () => {
  it("reads the Intervals.icu link record and degrades to an unlinked row", async () => {
    const status = await clusterStatus();
    const link = intervalsLinkOf(status);
    expect(link?.ownerDeviceName).toBe("Pixel 8");
    expect(linkedThroughCluster(link)).toBe(true);
    expect(linkTakeoverOffered(link)).toBe(true);

    expect(intervalsLinkOf({ ...status, destinations: [] })).toBeNull();
    expect(linkOwnerName(null)).toBe("");
    expect(
      linkOwnerName({
        ownerDeviceId: null,
        ownerDeviceName: null,
        connectedThroughCluster: false,
        ownedHere: false,
        canConnectHere: true
      })
    ).toBe("");
    expect(linkedThroughCluster(null)).toBe(false);
    // A flag without an owner device name names nobody: no cluster line.
    expect(
      linkedThroughCluster({
        ownerDeviceId: "peer",
        ownerDeviceName: "",
        connectedThroughCluster: true,
        ownedHere: false,
        canConnectHere: true
      })
    ).toBe(false);
    // A cluster line can be offered without the takeover (owned flag mismatch).
    expect(
      linkTakeoverOffered({
        ownerDeviceId: "peer",
        ownerDeviceName: "Pixel 8",
        connectedThroughCluster: true,
        ownedHere: false,
        canConnectHere: false
      })
    ).toBe(false);
  });

  it("builds the link line, the hint and the takeover purpose with the device name", async () => {
    const owner = intervalsLinkOf(await ownerStatus());
    expect(linkLineText(owner)).toBe("");
    expect(linkHintText(owner)).toBe("");
    expect(linkLineText(null)).toBe("");

    const link = intervalsLinkOf(await clusterStatus());
    expect(linkLineText(link)).toBe("Connected through cluster · Pixel 8");
    expect(linkHintText(link)).toBe(
      "The Intervals.icu key stays on Pixel 8. Key entry and disconnect are disabled here until you connect on this device."
    );
    expect(clusterTakeoverPurpose("Pixel 8")).toBe(
      "Enter the Intervals.icu API key to take the link over. This drops the connection on Pixel 8."
    );
    expect(clusterTakeoverPurpose("  ")).toBe(
      "Enter the Intervals.icu API key to take the link over. This drops the connection on the other device."
    );
  });
});

describe("sync screen — the cluster link state of the Intervals.icu row", () => {
  it("keeps today's owner row: no cluster line, key entry and Disconnect live", async () => {
    const status = await ownerStatus();
    const { screen } = await mountScreen({ sync_status: () => status });
    const section = intervalsSection(screen);

    expect(linkLine(screen).hidden).toBe(true);
    expect(linkLine(screen).textContent).toBe("");
    expect(linkHint(screen).hidden).toBe(true);
    expect(connectHere(screen).hidden).toBe(true);
    expect(connectHere(screen).textContent).toBe("");

    const action = section.querySelector<HTMLButtonElement>(".sb-screen-sync__credential-action");
    expect(action?.disabled).toBe(false);
    expect(action?.textContent).toBe("Replace key");
    const disconnect = section.querySelector<HTMLButtonElement>(".sb-screen-sync__disconnect");
    expect(disconnect?.hidden).toBe(false);
    expect(disconnect?.disabled).toBe(false);
  });

  it("reads a peer-owned link read-only: `Connected through cluster · Pixel 8`, controls disabled, hint shown", async () => {
    const { screen } = await mountScreen();
    const section = intervalsSection(screen);

    expect(linkLine(screen).hidden).toBe(false);
    expect(linkLine(screen).textContent).toBe("Connected through cluster · Pixel 8");
    expect(linkHint(screen).hidden).toBe(false);
    expect(linkHint(screen).textContent).toContain("Pixel 8");
    expect(linkHint(screen).textContent).toContain("Key entry and disconnect are disabled here");

    const action = section.querySelector<HTMLButtonElement>(".sb-screen-sync__credential-action");
    expect(action?.disabled).toBe(true);
    expect(action?.textContent).toBe("Save key");
    // No local credential: the credential value reads `No key saved`.
    expect(section.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe(
      "No key saved"
    );

    const takeOver = connectHere(screen);
    expect(takeOver.hidden).toBe(false);
    expect(takeOver.disabled).toBe(false);
    expect(takeOver.textContent).toBe("Connect on this device");
    expect(takeOver.dataset.linkState).toBe("idle");

    // Strava's and Garmin Connect's rows stay untouched.
    const strava = screen.querySelector<HTMLElement>(
      "section.sb-screen-sync__provider[data-destination='strava']"
    );
    expect(strava?.querySelector<HTMLElement>(".sb-screen-sync__link")?.hidden).toBe(true);
    expect(
      strava?.querySelector<HTMLButtonElement>(".sb-screen-sync__credential-action")?.disabled
    ).toBe(false);
  });

  it("disables a stored row's Disconnect while the link is owned by a peer", async () => {
    const base = await clusterStatus();
    const row = base.destinations.find((entry) => entry.destination === "intervals");
    if (row === undefined) throw new Error("intervals row missing");
    // A row that still carries a credential record on a non-owner device: both
    // link controls stay disabled until the displaced device drops its key.
    row.credential = { saved: true, lastFour: "7f2a", state: "saved" };
    const { screen } = await mountScreen({ sync_status: () => base });
    const section = intervalsSection(screen);
    expect(section.querySelector<HTMLButtonElement>(".sb-screen-sync__disconnect")?.disabled).toBe(
      true
    );
    expect(
      section.querySelector<HTMLButtonElement>(".sb-screen-sync__credential-action")?.disabled
    ).toBe(true);
  });

  it("hides the cluster line and offers no takeover when the link is unowned", async () => {
    const base = await clusterStatus();
    const row = base.destinations.find((entry) => entry.destination === "intervals");
    if (row === undefined) throw new Error("intervals row missing");
    row.link = {
      ownerDeviceId: null,
      ownerDeviceName: null,
      connectedThroughCluster: false,
      ownedHere: false,
      canConnectHere: true
    };
    const { screen } = await mountScreen({ sync_status: () => base });
    expect(linkLine(screen).hidden).toBe(true);
    expect(linkHint(screen).hidden).toBe(true);
    expect(connectHere(screen).hidden).toBe(true);
    expect(
      intervalsSection(screen).querySelector<HTMLButtonElement>(
        ".sb-screen-sync__credential-action"
      )?.disabled
    ).toBe(false);
  });

  it("ignores the takeover action when the row does not offer it", async () => {
    const status = await ownerStatus();
    const { screen } = await mountScreen({ sync_status: () => status });
    click(connectHere(screen));
    await flush();
    expect(screen.credentialOpen).toBe(false);
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
  });
});

describe("sync screen — `Connect on this device` takeover", () => {
  it("asks for the key, states that it drops the connection on Pixel 8, and takes over", async () => {
    const { screen, calls } = await mountScreen();

    click(connectHere(screen));
    await flush();

    expect(screen.credentialOpen).toBe(true);
    expect(screen.credentialEntry).toBe(true);
    const dialog = credentialDialog(screen);
    // The dialog speaks the takeover copy: title is the action, the purpose
    // names the device it drops, and `No key saved` is not drawn.
    expect(dialog.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Connect on this device"
    );
    expect(dialog.querySelector(".sb-credential-dialog__purpose")?.textContent).toBe(
      "Enter the Intervals.icu API key to take the link over. This drops the connection on Pixel 8."
    );
    // The dialog carries the takeover props (the purpose line's device name).
    const takeoverDialog = dialog as unknown as {
      takeover: boolean;
      ownerName: string;
    };
    expect(takeoverDialog.takeover).toBe(true);
    expect(takeoverDialog.ownerName).toBe("Pixel 8");
    expect(dialog.querySelector<HTMLElement>(".sb-credential-dialog__empty")?.hidden).toBe(true);
    expect(dialog.querySelector<HTMLElement>(".sb-credential-dialog__field")?.hidden).toBe(false);
    expect(dialogButton(screen, "Save key")).toBeTruthy();

    typeKey(screen, "intervals-key-1234");
    click(dialogButton(screen, "Save key"));
    await flush();

    const setCall = calls.find((call) => call.command === "set_credential");
    expect(setCall?.args).toEqual({ destination: "intervals", apiKey: "intervals-key-1234" });
    // The screen probes the saved key on this device, then reads the status.
    expect(calls.some((call) => call.command === "probe_credential")).toBe(true);
    expect(screen.credentialOpen).toBe(false);

    // Connected on this device now: the cluster line is gone, the takeover
    // action is gone, key entry and Disconnect are live.
    expect(linkLine(screen).hidden).toBe(true);
    expect(linkHint(screen).hidden).toBe(true);
    expect(connectHere(screen).hidden).toBe(true);
    const section = intervalsSection(screen);
    expect(section.querySelector(".sb-screen-sync__credential-value")?.textContent).toBe("••••");
    expect(section.querySelector(".sb-screen-sync__credential-action")?.textContent).toBe(
      "Replace key"
    );
    expect(
      section.querySelector<HTMLButtonElement>(".sb-screen-sync__credential-action")?.disabled
    ).toBe(false);
    expect(section.querySelector<HTMLButtonElement>(".sb-screen-sync__disconnect")?.disabled).toBe(
      false
    );
  });

  it("shows the takeover pending while `set_credential` runs and guards a second press", async () => {
    const pending = deferred<SyncStatusDto>();
    const status = await clusterStatus();
    const { screen, calls } = await mountScreen({
      sync_status: () => status,
      set_credential: () => pending.promise
    });

    click(connectHere(screen));
    await flush();
    typeKey(screen, "intervals-key-9999");
    click(dialogButton(screen, "Save key"));
    await flush();

    // One `set_credential` only; the takeover action spells its pending state.
    expect(calls.filter((call) => call.command === "set_credential")).toHaveLength(1);
    expect(connectHere(screen).disabled).toBe(true);
    expect(connectHere(screen).textContent).toBe("Connecting…");
    expect(connectHere(screen).dataset.linkState).toBe("pending");
    expect(credentialDialog(screen).hasAttribute("saving")).toBe(true);

    pending.resolve(status);
    await flush();
    // The fixture status still names Pixel 8, so the row stays read-only.
    expect(connectHere(screen).disabled).toBe(false);
    expect(connectHere(screen).textContent).toBe("Connect on this device");
    expect(connectHere(screen).dataset.linkState).toBe("idle");
  });

  it("keeps the takeover entry open with the refusal when the key save fails", async () => {
    const { screen } = await mountScreen({
      set_credential: () => {
        throw { message: "secret store unavailable", retryable: false };
      }
    });
    click(connectHere(screen));
    await flush();
    typeKey(screen, "intervals-key-0000");
    click(dialogButton(screen, "Save key"));
    await flush();

    expect(screen.credentialOpen).toBe(true);
    expect(credentialDialog(screen).querySelector(".sb-credential-dialog__refusal")?.textContent).toContain(
      "no system keystore"
    );
    // The takeover stays offered and live again after the refusal.
    expect(connectHere(screen).disabled).toBe(false);
    expect(connectHere(screen).textContent).toBe("Connect on this device");
  });

  it("closes the takeover entry on `credentialClose` and forgets the takeover copy", async () => {
    const { screen } = await mountScreen();
    click(connectHere(screen));
    await flush();
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CREDENTIAL_ACTIONS.close },
        bubbles: true
      })
    );
    await flush();
    expect(screen.credentialOpen).toBe(false);
    expect(screen.querySelector("sb-credential-dialog")).toBeNull();
    // A plain credential open afterwards speaks the ordinary purpose line (the
    // takeover copy is forgotten with the closed entry).
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: SYNC_ACTIONS.credential, destination: "intervals" },
        bubbles: true
      })
    );
    await flush();
    expect(screen.credentialOpen).toBe(true);
    expect(credentialDialog(screen).hasAttribute("takeover")).toBe(false);
    expect(credentialDialog(screen).querySelector(".sb-credential-dialog__purpose")?.textContent).toBe(
      t("screens.sync.credential.purpose")
    );
  });
});

describe("sync screen — the replicated sync configuration stays editable on a non-owner", () => {
  it("keeps the Ride upload switch, ATHLETE VALUES and Field mapping live and writable", async () => {
    const { screen, calls } = await mountScreen();
    const section = intervalsSection(screen);

    // The SYNC-16 switch (UI-37 renders the one `rideUpload` row) is checked
    // from the converged status and answers a press.
    const toggle = section.querySelector("sb-toggle-row");
    expect(toggle?.hasAttribute("checked")).toBe(true);
    const sw = section.querySelector("sb-switch");
    expect(sw).not.toBeNull();

    // The SYNC-15 direction control is drawn from the converged record.
    const athlete = section.querySelector("sb-segmented-control-three");
    expect(athlete?.getAttribute("selected")).toBe("1");

    // The field mapping entry (Strava) stays reachable.
    const mapping = screen.querySelector<HTMLButtonElement>(".sb-screen-sync__field-mapping");
    expect(mapping?.hidden).toBe(false);
    expect(mapping?.disabled).toBe(false);

    // Writing a switch goes to the core from this device too.
    click(sw);
    await flush();
    expect(calls.some((call) => call.command === "set_sync_switch")).toBe(true);
  });

  it("emits the takeover action on the screen host from `Connect on this device`", async () => {
    const { screen } = await mountScreen();
    const seen: unknown[] = [];
    const listener = (event: Event): void => {
      seen.push((event as CustomEvent<unknown>).detail);
    };
    screen.addEventListener("sb-action", listener);
    click(connectHere(screen));
    await flush();
    screen.removeEventListener("sb-action", listener);
    expect(seen).toContainEqual({ name: SYNC_ACTIONS.connectHere, destination: "intervals" });
  });
});
