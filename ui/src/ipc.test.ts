// IPC transport seam tests (UI-03): the default transport reads the Tauri
// bridge, an injected transport replaces it, both route through the one
// invoke path, and failures leave as ErrorDto (message, retryable).

import { readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  athleteSettings,
  capabilities,
  deleteRide,
  duplicateCandidates,
  estimateMaxHr,
  exportPreview,
  exportRide,
  mergeRides,
  pairTrainer,
  pickExportDestination,
  retentionPreview,
  retentionState,
  rideDetail,
  rideHistory,
  saveMaxHr,
  saveRetentionPolicy,
  setFreeTarget,
  setResistance,
  setTransport,
  toErrorDto,
  type PairedDto
} from "./ipc";

const invokeResult: PairedDto = {
  deviceId: "kickr-1",
  control: true,
  power: true,
  cadence: true,
  elapsedMs: 42
};

const flush = (): Promise<void> => Promise.resolve();

function installBridge(invoke: ReturnType<typeof vi.fn>): void {
  window.__TAURI__ = {
    core: {
      invoke: invoke as unknown as <T>(
        command: string,
        args?: Record<string, unknown>
      ) => Promise<T>
    }
  };
}

afterEach(() => {
  setTransport(null);
  delete window.__TAURI__;
});

describe("ipc transport seam", () => {
  it("routes the default transport through the Tauri bridge", async () => {
    const invoke = vi.fn(async () => invokeResult);
    installBridge(invoke);

    await expect(capabilities()).resolves.toEqual(invokeResult);
    expect(invoke).toHaveBeenCalledWith("capabilities", undefined);

    await expect(pairTrainer(1500)).resolves.toEqual(invokeResult);
    expect(invoke).toHaveBeenCalledWith("pair_trainer", { timeoutMs: 1500 });
  });

  it("routes an injected transport through the same invoke path", async () => {
    const tauriInvoke = vi.fn(async () => invokeResult);
    installBridge(tauriInvoke);

    const injected = vi.fn(async () => invokeResult);
    setTransport(injected);

    await expect(pairTrainer(250)).resolves.toEqual(invokeResult);
    expect(injected).toHaveBeenCalledWith("pair_trainer", { timeoutMs: 250 });
    expect(tauriInvoke).not.toHaveBeenCalled();

    setTransport(null);
    await expect(capabilities()).resolves.toEqual(invokeResult);
    expect(tauriInvoke).toHaveBeenCalledWith("capabilities", undefined);
  });

  it("normalises failures from either transport to ErrorDto", async () => {
    const tauriInvoke = vi.fn(async () => {
      throw { message: "trainer timed out", retryable: true };
    });
    installBridge(tauriInvoke);
    await expect(capabilities()).rejects.toEqual({
      message: "trainer timed out",
      retryable: true
    });

    setTransport(async () => {
      throw new Error("fixture missing");
    });
    await expect(capabilities()).rejects.toEqual({
      message: "fixture missing",
      retryable: false
    });
  });

  it("rejects with a non-retryable ErrorDto when no bridge is present", async () => {
    await expect(capabilities()).rejects.toEqual({
      message: "not running inside the shell",
      retryable: false
    });
  });

  it("keeps toErrorDto total", () => {
    expect(toErrorDto({ message: "x", retryable: true })).toEqual({
      message: "x",
      retryable: true
    });
    expect(toErrorDto({ message: "x" })).toEqual({ message: "x", retryable: false });
    expect(toErrorDto(new Error("boom"))).toEqual({ message: "boom", retryable: false });
    expect(toErrorDto("plain")).toEqual({ message: "plain", retryable: false });
  });
});

describe("v0.2 command wrappers (UI-24)", () => {
  it("wraps every RC-04…RC-07 command with the shell's payload shape", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      return null;
    });

    await rideHistory({ range: "30d", workoutId: null, sort: "newest" });
    await rideDetail("ride-7f3a");
    await exportPreview("ride-7f3a", "fit");
    await pickExportDestination("2026-12-16_1800_sweet-spot-60.fit");
    await exportRide("ride-7f3a", "tcx", "/home/athlete/Downloads/ride.tcx");
    await athleteSettings();
    await saveMaxHr(185);
    await estimateMaxHr(34);
    await duplicateCandidates();
    await mergeRides({ primaryRideId: "ride-7f3a", duplicateRideId: "ride-6c21" });
    await retentionState();
    await retentionPreview("months12");
    await saveRetentionPolicy("months6");
    await deleteRide("ride-7f3a", true);

    expect(calls).toEqual([
      {
        command: "ride_history",
        args: { query: { range: "30d", workoutId: null, sort: "newest" } }
      },
      { command: "ride_detail", args: { rideId: "ride-7f3a" } },
      { command: "export_preview", args: { rideId: "ride-7f3a", format: "fit" } },
      {
        command: "pick_export_destination",
        args: { suggestedFileName: "2026-12-16_1800_sweet-spot-60.fit" }
      },
      {
        command: "export_ride",
        args: {
          rideId: "ride-7f3a",
          format: "tcx",
          destinationPath: "/home/athlete/Downloads/ride.tcx"
        }
      },
      { command: "athlete_settings", args: undefined },
      { command: "save_max_hr", args: { request: { bpm: 185 } } },
      { command: "estimate_max_hr", args: { request: { age: 34 } } },
      { command: "duplicate_candidates", args: undefined },
      {
        command: "merge_rides",
        args: { request: { primaryRideId: "ride-7f3a", duplicateRideId: "ride-6c21" } }
      },
      { command: "retention_state", args: undefined },
      { command: "retention_preview", args: { policy: "months12" } },
      { command: "save_retention_policy", args: { policy: "months6" } },
      { command: "delete_ride", args: { rideId: "ride-7f3a", confirmed: true } }
    ]);
  });
});

describe("free-ride command wrappers (WKT-26)", () => {
  it("sends the manual SIM resistance and the manual ERG target with their payload shapes", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      return null;
    });

    await setResistance(42);
    await setFreeTarget(250);

    expect(calls).toEqual([
      { command: "set_resistance", args: { percent: 42 } },
      { command: "set_free_target", args: { targetW: 250 } }
    ]);
  });
});

describe("ipc.ts owns the Tauri global", () => {
  it("touches window.__TAURI__ at exactly one place in ipc.ts", () => {
    const source = readFileSync(resolve(process.cwd(), "src/ipc.ts"), "utf8");
    const code = source
      .replace(/\/\*[\s\S]*?\*\//g, "")
      .replace(/\/\/[^\n]*/g, "");
    const touches = code.match(/window\.__TAURI__/g) ?? [];
    expect(touches).toHaveLength(1);
  });

  it("keeps app.withGlobalTauri true — the global this transport reads", () => {
    const confPath = resolve(
      process.cwd(),
      "../apps/laptop/src-tauri/tauri.conf.json"
    );
    const conf = JSON.parse(readFileSync(confPath, "utf8")) as {
      app?: { withGlobalTauri?: unknown };
    };
    expect(conf.app?.withGlobalTauri).toBe(true);
  });

  it("no other non-test module under src/ names the Tauri global", () => {
    const srcDir = resolve(process.cwd(), "src");
    const offenders: string[] = [];

    const walk = (dir: string): void => {
      for (const entry of readdirSync(dir, { withFileTypes: true })) {
        const full = join(dir, entry.name);
        if (entry.isDirectory()) {
          walk(full);
        } else if (
          entry.name.endsWith(".ts") &&
          !entry.name.endsWith(".test.ts") &&
          full !== join(srcDir, "ipc.ts")
        ) {
          const text = readFileSync(full, "utf8");
          if (text.includes("__TAURI__") || text.includes("@tauri-apps/api")) {
            offenders.push(full);
          }
        }
      }
    };
    walk(srcDir);
    expect(offenders).toEqual([]);
  });

  it("does not touch the Tauri bridge when a transport is injected", async () => {
    let read = false;
    const bridge = {
      core: {
        invoke: async () => {
          read = true;
          return invokeResult;
        }
      }
    };
    Object.defineProperty(window, "__TAURI__", {
      configurable: true,
      get() {
        read = true;
        return bridge;
      }
    });
    setTransport(async () => invokeResult);
    await pairTrainer(10);
    await flush();
    expect(read).toBe(false);
  });
});
