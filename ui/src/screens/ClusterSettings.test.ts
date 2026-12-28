// Settings `Cluster` row (Cluster-Sync-MVP, DSN-10 entry, plan §4.3; issue 497):
// the value helper, the pref row in both widths (phone / wide master), the
// routed `openCluster` action, the tolerant read (a failing `cluster_state()`
// keeps the row standing with an empty value, a pending read keeps it hidden),
// the late-answer guard and the route round trip Settings -> cluster -> back.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import clusterStateFixture from "../../tests/fixtures/cluster-state.json";
import clusterStateConnectedFixture from "../../tests/fixtures/cluster-state-connected.json";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type ClusterStateDto, type Transport } from "../ipc";
import { SbAppShell } from "../app";
import * as Settings from "./Settings";
import { SETTINGS_ACTIONS, ScreenSettings, clusterCardValue } from "./Settings";
import type { ScreenContext } from "./screen";

const flush = async (turns = 60): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

const stateOf = (fixture: unknown): ClusterStateDto =>
  structuredClone(fixture) as unknown as ClusterStateDto;

interface Mounted {
  root: HTMLElement;
  screen: ScreenSettings;
  own: Array<Record<string, unknown>>;
}

function mountSettings(wide: boolean): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = {
    route: "settings",
    navigate: vi.fn(),
    wide,
    setHeader: vi.fn()
  };
  Settings.mount(root, ctx);
  const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
  const own: Array<Record<string, unknown>> = [];
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail !== null && typeof detail === "object" && event.target === screen) {
      own.push({ ...detail });
    }
  });
  return { root, screen, own };
}

function clusterRow(screen: ScreenSettings): HTMLElement {
  const row = screen.querySelector<HTMLElement>(".sb-screen-settings__cluster");
  if (row === null) throw new Error("Cluster row missing");
  return row;
}

const rowValueText = (row: HTMLElement): string | null =>
  row.querySelector(".sb-pref-row-phone__value, .sb-pref-row-wide__value")?.textContent ?? null;

afterEach(() => {
  Settings.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("clusterCardValue", () => {
  it("reads No paired devices for an empty trust list", () => {
    expect(clusterCardValue({ paired: [] })).toBe("No paired devices");
    expect(
      clusterCardValue({ paired: undefined as unknown as ClusterStateDto["paired"] })
    ).toBe("No paired devices");
  });

  it("counts the paired rows and the connected ones from the DTO", () => {
    expect(clusterCardValue(stateOf(clusterStateFixture))).toBe("1 paired · 1 connected");
    expect(clusterCardValue(stateOf(clusterStateConnectedFixture))).toBe(
      "2 paired · 1 connected"
    );
  });
});

describe("Settings Cluster row", () => {
  it("renders the row in compact and wide and emits openCluster -> cluster", async () => {
    for (const wide of [false, true]) {
      const transport = createFixtureTransport("cluster");
      setTransport(transport);
      const { screen, own } = mountSettings(wide);
      await flush();

      const row = clusterRow(screen);
      expect(row.hidden).toBe(false);
      expect(row.tagName.toLowerCase()).toBe(wide ? "sb-pref-row-wide" : "sb-pref-row-phone");
      expect(row.getAttribute("label")).toBe("Cluster");
      expect(row.getAttribute("value")).toBe("1 paired · 1 connected");
      expect(row.getAttribute("action")).toBe(SETTINGS_ACTIONS.openCluster);
      expect(row.getAttribute("role")).toBe("button");
      expect(rowValueText(row)).toBe("1 paired · 1 connected");

      row.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
      await flush();
      expect(own).toContainEqual({ name: SETTINGS_ACTIONS.openCluster, route: "cluster" });
      Settings.unmount();
      setTransport(null);
      document.body.replaceChildren();
    }
  });

  it("shows `No paired devices` when nothing is paired", async () => {
    const empty = stateOf(clusterStateFixture);
    empty.paired = [];
    const inner = createFixtureTransport("cluster");
    const transport: Transport = (command, args) =>
      command === "cluster_state"
        ? Promise.resolve(structuredClone(empty))
        : inner(command, args);
    setTransport(transport);
    const { screen } = mountSettings(false);
    await flush();
    const row = clusterRow(screen);
    expect(row.getAttribute("value")).toBe("No paired devices");
    expect(rowValueText(row)).toBe("No paired devices");
  });

  it("stays hidden until its own read answers", async () => {
    let release!: (value: ClusterStateDto) => void;
    const pending = new Promise<ClusterStateDto>((resolve) => {
      release = resolve;
    });
    const inner = createFixtureTransport("cluster");
    const transport: Transport = (command, args) =>
      command === "cluster_state" ? pending : inner(command, args);
    setTransport(transport);
    const { screen } = mountSettings(false);
    await flush();
    expect(clusterRow(screen).hidden).toBe(true);

    release(stateOf(clusterStateFixture));
    await flush();
    expect(clusterRow(screen).hidden).toBe(false);
    expect(clusterRow(screen).getAttribute("value")).toBe("1 paired · 1 connected");
    expect(rowValueText(clusterRow(screen))).toBe("1 paired · 1 connected");
  });

  it("keeps the row and its openCluster action when cluster_state fails", async () => {
    const inner = createFixtureTransport("cluster");
    const transport: Transport = (command, args) =>
      command === "cluster_state"
        ? Promise.reject({ message: "no cluster service", retryable: true })
        : inner(command, args);
    setTransport(transport);
    const { screen, own } = mountSettings(false);
    await flush();

    const row = clusterRow(screen);
    expect(row.hidden).toBe(false);
    expect(row.getAttribute("value")).toBe("");
    expect(row.querySelector<HTMLElement>(".sb-pref-row-phone__value")?.hidden).toBe(true);
    expect(row.getAttribute("action")).toBe(SETTINGS_ACTIONS.openCluster);
    row.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();
    expect(own).toContainEqual({ name: SETTINGS_ACTIONS.openCluster, route: "cluster" });
  });

  it("drops a late cluster_state answer after unmount and ignores a click before the read", async () => {
    let release!: (value: ClusterStateDto) => void;
    const pending = new Promise<ClusterStateDto>((resolve) => {
      release = resolve;
    });
    const inner = createFixtureTransport("cluster");
    const transport: Transport = (command, args) =>
      command === "cluster_state" ? pending : inner(command, args);
    setTransport(transport);
    const { screen, own } = mountSettings(false);
    await flush();
    // The row is hidden while the read is in flight: a press is ignored.
    screen.querySelector(".sb-screen-settings__cluster")?.dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true, detail: { name: SETTINGS_ACTIONS.openCluster } })
    );
    await flush();
    expect(own).toEqual([]);

    Settings.unmount();
    release(stateOf(clusterStateFixture));
    await flush();
    expect(screen.isConnected).toBe(false);
  });

  it("reaches the cluster route from Settings and walks back to Settings", async () => {
    const shell = document.createElement("sb-app-shell") as SbAppShell;
    shell.setAttribute("fixture", "cluster");
    shell.setAttribute("route", "settings");
    document.body.append(shell);
    await flush(80);

    expect(shell.route).toBe("settings");
    const screen = shell.querySelector("sb-screen-settings") as ScreenSettings | null;
    expect(screen).not.toBeNull();
    if (screen === null) throw new Error("settings screen missing");
    const action = clusterRow(screen);
    expect(action.getAttribute("action")).toBe(SETTINGS_ACTIONS.openCluster);
    action.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush(80);

    expect(shell.route).toBe("cluster");
    const cluster = shell.querySelector("sb-screen-cluster");
    expect(cluster).not.toBeNull();
    expect(cluster?.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Cluster");

    cluster?.dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true, detail: { name: "back" } })
    );
    await flush(80);
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-screen-cluster")).toBeNull();
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();
  });
});
