// IPC transport seam tests (UI-03): the default transport reads the Tauri
// bridge, an injected transport replaces it, both route through the one
// invoke path, and failures leave as ErrorDto (message, retryable).

import { readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  athleteSettings,
  backupPreview,
  backupStore,
  capabilities,
  connectionLogPreview,
  deleteRide,
  devicesState,
  duplicateCandidates,
  estimateMaxHr,
  exportConnectionLog,
  exportPreview,
  exportRide,
  forgetDevice,
  mergeRides,
  pairDevice,
  pickBackupFile,
  pickExportDestination,
  repairRide,
  resolveConflict,
  restoreBackup,
  restorePreview,
  retentionPreview,
  retentionState,
  rideDetail,
  rideHistory,
  saveMaxHr,
  saveRetentionPolicy,
  scanDevices,
  setCredential,
  setDeviceRole,
  setFreeTarget,
  setRepeats,
  setGear,
  setScreenAwake,
  setSourcePriority,
  setSyncSwitch,
  setTransport,
  stopScan,
  syncAudit,
  syncConflict,
  syncNow,
  syncStatus,
  syncSwitches,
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

    await expect(setRepeats(1500)).resolves.toEqual(invokeResult);
    expect(invoke).toHaveBeenCalledWith("set_repeats", { count: 1500 });
  });

  it("routes an injected transport through the same invoke path", async () => {
    const tauriInvoke = vi.fn(async () => invokeResult);
    installBridge(tauriInvoke);

    const injected = vi.fn(async () => invokeResult);
    setTransport(injected);

    await expect(setRepeats(250)).resolves.toEqual(invokeResult);
    expect(injected).toHaveBeenCalledWith("set_repeats", { count: 250 });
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

    await setGear(3);
    await setFreeTarget(250);

    expect(calls).toEqual([
      { command: "set_gear", args: { gear: 3 } },
      { command: "set_free_target", args: { targetW: 250 } }
    ]);
  });
});

describe("v0.3 device surface wrappers (UI-32, RC-08, RC-09)", () => {
  it("sends the fixed command names and payload keys of the device surface", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      return null;
    });

    await scanDevices(12000);
    await stopScan();
    await pairDevice("ble:aa:bb:cc:dd:ee:ff");
    await forgetDevice("ble:11:22:33:44:55:66");
    await devicesState();
    await connectionLogPreview("json");
    await exportConnectionLog(
      "ride-1792596000000",
      "text",
      "/home/athlete/Downloads/2026-12-16_1800_connection-log.txt"
    );
    await setSourcePriority("power", ["ble:11:22:33:44:55:66", "ble:aa:bb:cc:dd:ee:ff"]);
    await setDeviceRole("ble:aa:bb:cc:dd:ee:ff", "control");

    expect(calls).toEqual([
      { command: "scan_devices", args: { timeoutMs: 12000 } },
      { command: "stop_scan", args: undefined },
      { command: "pair_device", args: { deviceId: "ble:aa:bb:cc:dd:ee:ff" } },
      { command: "forget_device", args: { deviceId: "ble:11:22:33:44:55:66" } },
      { command: "devices_state", args: undefined },
      { command: "connection_log_preview", args: { format: "json" } },
      {
        command: "export_connection_log",
        args: {
          rideId: "ride-1792596000000",
          format: "text",
          destinationPath: "/home/athlete/Downloads/2026-12-16_1800_connection-log.txt"
        }
      },
      {
        command: "set_source_priority",
        args: { metric: "power", order: ["ble:11:22:33:44:55:66", "ble:aa:bb:cc:dd:ee:ff"] }
      },
      {
        command: "set_device_role",
        args: { deviceId: "ble:aa:bb:cc:dd:ee:ff", role: "control" }
      }
    ]);
  });

  it("keeps pairTrainer out of the wire surface (D-BLE-4, BE-48)", () => {
    const source = readFileSync(resolve(process.cwd(), "src/ipc.ts"), "utf8");
    // The silent first-trainer pick left the command surface with BE-48: no
    // wrapper and no command name may name it again.
    expect(source).not.toMatch(/pair_trainer|pairTrainer/);
  });
});

describe("v0.4 sync surface wrappers (UI-36, RC-10, RC-11)", () => {
  it("sends the fixed command names and payload keys of the sync surface", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      return null;
    });

    await syncSwitches();
    await setSyncSwitch("rideUpload", true);
    await syncStatus();
    await syncNow();
    await setCredential("dummy-key-1234");
    await syncAudit(null);
    await syncAudit("ride-7f3a");
    await repairRide("ride-7f3a");
    await syncConflict("ride-7f3a");
    await resolveConflict("ride-7f3a", "keepLocal");
    await resolveConflict("ride-7f3a", "keepRemoteMetadata");
    await resolveConflict("ride-7f3a", "detach");

    expect(calls).toEqual([
      { command: "sync_switches", args: undefined },
      { command: "set_sync_switch", args: { kind: "rideUpload", enabled: true } },
      { command: "sync_status", args: undefined },
      { command: "sync_now", args: undefined },
      { command: "set_credential", args: { apiKey: "dummy-key-1234" } },
      // UI-39 asks for the whole log with `null` and for one ride with its id;
      // the payload keeps the `rideId` key in both so the Tauri `Option<String>`
      // parameter reads either shape.
      { command: "sync_audit", args: { rideId: null } },
      { command: "sync_audit", args: { rideId: "ride-7f3a" } },
      { command: "repair_ride", args: { rideId: "ride-7f3a" } },
      { command: "sync_conflict", args: { rideId: "ride-7f3a" } },
      { command: "resolve_conflict", args: { rideId: "ride-7f3a", choice: "keepLocal" } },
      {
        command: "resolve_conflict",
        args: { rideId: "ride-7f3a", choice: "keepRemoteMetadata" }
      },
      { command: "resolve_conflict", args: { rideId: "ride-7f3a", choice: "detach" } }
    ]);
  });

  it("declares the contract types of every sync answer", async () => {
    // The key is input only: `set_credential` answers the status DTO whose
    // credential record is the generated `SyncCredentialDto` (saved/lastFour/
    // state — never the key); the fixture side asserts the answer carries no
    // key (transport.test.ts).
    const source = readFileSync(resolve(process.cwd(), "src/ipc.ts"), "utf8");
    expect(source).toContain('invoke<SyncStatusDto>("set_credential", { apiKey })');
    expect(source).toContain('invoke<SyncSwitchesDto>("sync_switches")');
    expect(source).toContain('invoke<SyncSwitchesDto>("set_sync_switch", { kind, enabled })');
    expect(source).toContain('invoke<SyncStatusDto>("sync_status")');
    expect(source).toContain('invoke<SyncStatusDto>("sync_now")');
    expect(source).toContain('invoke<SyncAuditDto>("sync_audit", { rideId })');
    expect(source).toContain('invoke<SyncStatusDto>("repair_ride", { rideId })');
    expect(source).toContain('invoke<SyncConflictDto>("sync_conflict", { rideId })');
    expect(source).toContain('invoke<SyncStatusDto>("resolve_conflict", { rideId, choice })');
  });
});

describe("backup and restore command wrappers (UI-44, DATA-10)", () => {
  it("sends the fixed command names and payload keys of the backup and restore flow", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      return null;
    });

    await backupPreview();
    await pickBackupFile();
    await backupStore("/home/athlete/Downloads/statsbiker-backup-20261224-223000.json");
    await restorePreview("/home/athlete/Downloads/statsbiker-backup-20261224-223000.json");
    await restoreBackup("/home/athlete/Downloads/statsbiker-backup-20261224-223000.json", true);

    expect(calls).toEqual([
      { command: "backup_preview", args: undefined },
      { command: "pick_backup_file", args: undefined },
      {
        command: "backup_store",
        args: { destinationPath: "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json" }
      },
      {
        command: "restore_preview",
        args: { sourcePath: "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json" }
      },
      {
        command: "restore_backup",
        args: {
          sourcePath: "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json",
          confirmed: true
        }
      }
    ]);
  });

  it("declares the contract types of the backup and restore answers", () => {
    const source = readFileSync(resolve(process.cwd(), "src/ipc.ts"), "utf8");
    expect(source).toContain('invoke<BackupPreviewDto>("backup_preview")');
    expect(source).toContain('invoke<string | null>("pick_backup_file")');
    expect(source).toContain('invoke<BackupResultDto>("backup_store", { destinationPath })');
    expect(source).toContain('invoke<RestorePreviewDto>("restore_preview", { sourcePath })');
    expect(source).toContain('invoke<RestoreResultDto>("restore_backup", { sourcePath, confirmed })');
  });
});

describe("screen-awake wrapper (BE-102, PLT-22)", () => {
  it("sends set_screen_awake with the awake flag in both directions", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      return null;
    });

    await setScreenAwake(true);
    await setScreenAwake(false);

    expect(calls).toEqual([
      { command: "set_screen_awake", args: { awake: true } },
      { command: "set_screen_awake", args: { awake: false } }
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
    await setRepeats(10);
    await flush();
    expect(read).toBe(false);
  });
});
