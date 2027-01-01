// The shared device status model (device report F2, 2026-12-28): ONE mapping
// for the DEV-04 role / DEV-05 state words and ONE "connecting" presentation
// (state word + the shared busy ring `.sb-spinner`, style-guide §20 rules 3
// and 8) — the piece every device surface (Devices table, pre-ride check,
// Home list, Pair rows, laptop rail foot) consumes.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import type { DeviceLineDto } from "../ipc";
import {
  applyDeviceStatus,
  createDeviceStatus,
  deviceRoleLabel,
  deviceStateBusy,
  deviceStateLabel,
  deviceTone
} from "./deviceStatus";

function device(overrides: Partial<DeviceLineDto> = {}): DeviceLineDto {
  return {
    id: "ble:device",
    name: "Test device",
    role: "power",
    state: "ready",
    control: false,
    simulation: false,
    resistance: false,
    power: true,
    cadence: false,
    heartRate: false,
    speed: false,
    missingCharacteristics: [],
    readOnlyReason: null,
    contention: null,
    connectionLimit: null,
    ready: true,
    ...overrides
  };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("shared device status mapping", () => {
  it("maps every DEV-04 role and DEV-05 state word through the one catalogue table", () => {
    expect(deviceRoleLabel("control")).toBe(t("screens.preRideCheck.deviceRole.control"));
    expect(deviceRoleLabel("power")).toBe(t("screens.preRideCheck.deviceRole.power"));
    expect(deviceRoleLabel("cadence")).toBe(t("screens.preRideCheck.deviceRole.cadence"));
    expect(deviceRoleLabel("heartRate")).toBe(t("screens.preRideCheck.deviceRole.heartRate"));
    expect(deviceRoleLabel("speed")).toBe(t("screens.preRideCheck.deviceRole.speed"));

    expect(deviceStateLabel("idle")).toBe("Idle");
    expect(deviceStateLabel("scanning")).toBe("Scanning");
    expect(deviceStateLabel("connecting")).toBe("Connecting");
    expect(deviceStateLabel("ready")).toBe("Ready");
    expect(deviceStateLabel("degraded")).toBe("Degraded");
    expect(deviceStateLabel("reconnecting")).toBe("Reconnecting");
    expect(deviceStateLabel("lost")).toBe("Not connected");
    expect(deviceStateLabel("closed")).toBe("Closed");
  });

  it("prints an unknown role or state word as-is", () => {
    expect(deviceRoleLabel("somethingNew")).toBe("somethingNew");
    expect(deviceStateLabel("somethingNew")).toBe("somethingNew");
  });

  it("gives a ready line success, closed danger and every other state warning", () => {
    expect(deviceTone(device({ state: "ready", ready: true }))).toBe("success");
    expect(deviceTone(device({ state: "closed", ready: false }))).toBe("danger");
    expect(deviceTone(device({ state: "lost", ready: false }))).toBe("warning");
    expect(deviceTone(device({ state: "degraded", ready: false }))).toBe("warning");
    expect(deviceTone(device({ state: "connecting", ready: false }))).toBe("warning");
    expect(deviceTone(device({ state: "reconnecting", ready: false }))).toBe("warning");
  });

  it("marks connecting and reconnecting as the busy states", () => {
    expect(deviceStateBusy("connecting")).toBe(true);
    expect(deviceStateBusy("reconnecting")).toBe(true);
    for (const state of ["idle", "scanning", "ready", "degraded", "lost", "closed", "other", ""]) {
      expect(deviceStateBusy(state), state).toBe(false);
    }
  });
});

describe("shared connecting presentation", () => {
  it("draws the state word beside the shared busy ring while connecting", () => {
    const status = createDeviceStatus({ state: "connecting" });
    document.body.append(status);

    expect(status.className).toBe("sb-device-status");
    expect(status.getAttribute("data-state")).toBe("connecting");
    expect(status.getAttribute("data-busy")).toBe("true");
    const ring = status.querySelector<HTMLElement>(".sb-spinner");
    expect(ring?.className).toBe("sb-spinner sb-device-status__ring");
    // The ring is decorative; the word beside it carries the state (§11 rule 4).
    expect(ring?.getAttribute("aria-hidden")).toBe("true");
    const word = status.querySelector<HTMLElement>(".sb-device-status__word");
    expect(word?.textContent).toBe("Connecting");
    expect(status.textContent).toBe("Connecting");
    expect(status.firstElementChild).toBe(ring);
  });

  it("draws the ring for reconnecting too and no ring for a resting state", () => {
    const reconnecting = createDeviceStatus({ state: "reconnecting" });
    expect(reconnecting.getAttribute("data-busy")).toBe("true");
    expect(reconnecting.querySelector(".sb-spinner")).not.toBeNull();
    expect(reconnecting.textContent).toBe("Reconnecting");

    for (const state of ["ready", "degraded", "lost", "closed", "idle", "scanning"]) {
      const status = createDeviceStatus({ state });
      expect(status.querySelector(".sb-spinner"), state).toBeNull();
      expect(status.hasAttribute("data-busy"), state).toBe(false);
      expect(status.textContent, state).toBe(deviceStateLabel(state));
    }
  });

  it("takes an explicit word, word class and busy flag for the surfaces that own their type step", () => {
    // DeviceRow / ListTile hand over their own word and busy flag.
    const explicit = createDeviceStatus({
      word: "Connecting",
      busy: true,
      wordClass: "sb-surface__word"
    });
    expect(explicit.hasAttribute("data-state")).toBe(false);
    expect(explicit.getAttribute("data-busy")).toBe("true");
    expect(explicit.querySelector(".sb-spinner")).not.toBeNull();
    expect(explicit.querySelector(".sb-surface__word")?.textContent).toBe("Connecting");

    const resting = createDeviceStatus({ word: "Synced", busy: false });
    expect(resting.querySelector(".sb-spinner")).toBeNull();
    expect(resting.querySelector(".sb-device-status__word")?.textContent).toBe("Synced");

    // Rail rows pass the whole line as the word and their DEV-05 key as state.
    const rail = createDeviceStatus({
      state: "connecting",
      word: "Trainer · Wahoo Kickr · Connecting",
      wordClass: "sb-nav-rail__device-label"
    });
    expect(rail.querySelector(".sb-spinner")).not.toBeNull();
    expect(rail.querySelector(".sb-nav-rail__device-label")?.textContent).toBe(
      "Trainer · Wahoo Kickr · Connecting"
    );
  });
});

describe("applyDeviceStatus in place (issue 731)", () => {
  it("keeps the ring node while busy stays true, removes it when busy turns false and hides on an empty word", () => {
    const host = createDeviceStatus({ state: "connecting" });
    document.body.append(host);
    const ring = host.querySelector(".sb-spinner");
    expect(ring).not.toBeNull();

    // Re-applying while busy keeps the exact ring node and updates the word.
    applyDeviceStatus(host, { word: "Reconnecting", busy: true, state: "reconnecting" });
    expect(host.querySelector(".sb-spinner")).toBe(ring);
    expect(host.querySelector(".sb-device-status__word")?.textContent).toBe("Reconnecting");
    expect(host.getAttribute("data-state")).toBe("reconnecting");

    // busy -> false removes the ring and the busy/state attributes.
    applyDeviceStatus(host, { word: "Ready", busy: false });
    expect(host.querySelector(".sb-spinner")).toBeNull();
    expect(host.hasAttribute("data-busy")).toBe(false);
    expect(host.hasAttribute("data-state")).toBe(false);

    // busy false -> true creates a fresh ring before the word.
    applyDeviceStatus(host, { word: "Connecting", busy: true });
    const created = host.querySelector(".sb-spinner");
    expect(created).not.toBeNull();
    expect(host.firstElementChild).toBe(created);

    // An empty word hides the word span and removes the ring.
    applyDeviceStatus(host, { word: "", busy: true });
    expect(host.querySelector(".sb-spinner")).toBeNull();
    const word = host.querySelector<HTMLElement>(".sb-device-status__word");
    expect(word?.hidden).toBe(true);
    expect(word?.textContent).toBe("");

    // A word-class override updates the same word span node.
    applyDeviceStatus(host, { word: "Go", wordClass: "sb-x__word" });
    const labelled = host.querySelector<HTMLElement>(".sb-device-status__word");
    expect(labelled).toBe(word);
    expect(labelled?.className).toBe("sb-device-status__word sb-x__word");
  });
});
