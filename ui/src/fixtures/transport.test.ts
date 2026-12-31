// Fixture transport tests (UI-06): it answers every wrapper of ipc.ts from the
// JSON fixtures, rejects a command it has no fixture for with an ErrorDto,
// hands out fresh copies, refuses an unknown fixture set — and is never the
// default transport.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  FIXTURE_SETS,
  BACKUP_NEWER_ERROR,
  CAPABILITIES_ERROR,
  CLUSTER_PERMISSION_ERROR,
  NO_DEVICE_MODE_ERROR,
  PAIR_CONNECT_ERROR,
  PAIR_SCAN_ERROR,
  PAIR_SLOW_MS,
  createFixtureTransport,
  fixtureRetentionPolicy,
  fixtureUnfinishedRideId,
  isFixtureSetName,
  nextBlockAnswer,
  resolvedNoticeAnswer,
  withControlMode
} from "./transport";
import { capabilities, homeState, setTransport, startFresh, toErrorDto, type AthleteSettingsDto, type BatchDeleteResultDto, type CapabilitiesDto, type ClusterStateDto, type ConnectionLogExportDto, type ConnectionLogPreviewDto, type DeleteRideResultDto, type DeviceLineDto, type DevicesDto, type DiagnosticsDto, type DuplicateCandidateDto, type ExportPreviewDto, type ExportResultDto, type HistoryDto, type HomeDto, type MergeResultDto, type PreRideDto, type RetentionPreviewDto, type RetentionStateDto, type SaveSettingsAnswerDto, type ScanResultDto, type SessionStateDto, type SetupDto, type SummaryDto, type SyncAuditDto, type SyncConflictDto, type SyncProbeDto, type SyncRidesResultDto, type SyncStatusDto, type SyncSwitchesDto, type WorkoutLibraryDto } from "../ipc";

/** The Tauri command names ipc.ts wraps: every `invoke<Dto>("command"` call. */
function wrappedCommands(): string[] {
  const source = readFileSync(resolve(process.cwd(), "src/ipc.ts"), "utf8");
  const commands: string[] = [];
  for (const match of source.matchAll(/invoke<[^>()]+>\(\s*"([a-z_]+)"/g)) {
    if (match[1]) commands.push(match[1]);
  }
  return commands;
}

afterEach(() => {
  setTransport(null);
});

describe("fixture transport", () => {
  it("names the available fixture sets", () => {
    expect(FIXTURE_SETS).toEqual([
      "default",
      "notice",
      "standing",
      "hr-stale",
      "paused",
      "resuming",
      "short",
      "sim",
      "sim-notice",
      "tones",
      "free",
      "dense",
      "ramp",
      "overtime",
      "no-device",
      "pair-empty",
      "pair-failed",
      "pair-no-ble",
      "pair-scanning",
      "pair-connect-failed",
      "pair-waiting",
      "devices-empty",
      "devices-fault",
      "devices-connecting",
      "devices-stale",
      "devices-roles",
      "contention",
      "error",
      "sync-rejected",
      "synced",
      "sync-sheets",
      "sync-cluster",
      "backup-newer",
      "first-run",
      "setup-rows",
      "imported",
      "cluster",
      "cluster-empty",
      "cluster-pairing",
      "cluster-wrong-code",
      "cluster-connected",
      "cluster-replication",
      "cluster-refused",
      "cluster-scanning",
      "cluster-permission",
      "cluster-mirror",
      "cluster-reconnecting",
      "cluster-record-only",
      "cluster-paired-only",
      "cluster-nonmember",
      "cluster-queued",
      "cluster-resolved",
      "cluster-mirror-ride",
      "cluster-mirror-ride-paused",
      "cluster-mirror-ride-finished",
      "cluster-main-ride",
      "unfinished"
    ]);
    expect(isFixtureSetName("default")).toBe(true);
    expect(isFixtureSetName("notice")).toBe(true);
    expect(isFixtureSetName("standing")).toBe(true);
    expect(isFixtureSetName("hr-stale")).toBe(true);
    expect(isFixtureSetName("paused")).toBe(true);
    expect(isFixtureSetName("resuming")).toBe(true);
    expect(isFixtureSetName("sim")).toBe(true);
    expect(isFixtureSetName("tones")).toBe(true);
    expect(isFixtureSetName("free")).toBe(true);
    expect(isFixtureSetName("dense")).toBe(true);
    expect(isFixtureSetName("ramp")).toBe(true);
    expect(isFixtureSetName("overtime")).toBe(true);
    expect(isFixtureSetName("no-device")).toBe(true);
    expect(isFixtureSetName("pair-empty")).toBe(true);
    expect(isFixtureSetName("pair-failed")).toBe(true);
    expect(isFixtureSetName("pair-no-ble")).toBe(true);
    expect(isFixtureSetName("pair-scanning")).toBe(true);
    expect(isFixtureSetName("pair-connect-failed")).toBe(true);
    expect(isFixtureSetName("pair-waiting")).toBe(true);
    expect(isFixtureSetName("devices-empty")).toBe(true);
    expect(isFixtureSetName("devices-fault")).toBe(true);
    expect(isFixtureSetName("devices-stale")).toBe(true);
    expect(isFixtureSetName("error")).toBe(true);
    expect(isFixtureSetName("synced")).toBe(true);
    expect(isFixtureSetName("backup-newer")).toBe(true);
    expect(isFixtureSetName("imported")).toBe(true);
    expect(isFixtureSetName("nope")).toBe(false);
  });

  it("answers the backup and restore reads and refuses the newer document in `backup-newer` (UI-44)", async () => {
    const plain = createFixtureTransport("default");
    const preview = (await plain("backup_preview")) as { suggestedFileName: string };
    expect(preview.suggestedFileName).toBe("statsbiker-backup-20261224-223000.json");
    expect(await plain("pick_backup_file")).toBe(
      "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json"
    );
    const written = (await plain("backup_store")) as { rideCount: number };
    expect(written.rideCount).toBe(47);
    const facts = (await plain("restore_preview")) as { formatVersion: number; rides: number };
    expect(facts).toEqual({ formatVersion: 2, rides: 47 });
    const report = (await plain("restore_backup")) as { rides: number; templates: number };
    expect(report.rides).toBe(47);
    expect(report.templates).toBe(8);

    // The `backup-newer` set refuses only `restore_preview`; its message names
    // the found and the supported version.
    const newer = createFixtureTransport("backup-newer");
    await expect(newer("restore_preview").catch(toErrorDto)).resolves.toEqual(BACKUP_NEWER_ERROR);
    expect(BACKUP_NEWER_ERROR.message).toContain("format version 3");
    expect(BACKUP_NEWER_ERROR.message).toContain("format version 2");
    expect(BACKUP_NEWER_ERROR.retryable).toBe(false);
    // Every other command still answers the default set.
    expect(await newer("pick_backup_file")).toBe(
      "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json"
    );
  });

  it("rejects cluster_state with the Android permission start failure in the cluster-permission set (issue 493)", async () => {
    const permission = createFixtureTransport("cluster-permission");
    await expect(permission("cluster_state").catch(toErrorDto)).resolves.toEqual(CLUSTER_PERMISSION_ERROR);
    // The set's Setup answer is a re-open with the three permission rows.
    const setup = (await permission("setup_state")) as SetupDto;
    expect(setup.firstRun).toBe(false);
    expect(setup.permissionRows).toHaveLength(3);
  });

  it("answers the two issue 668 cluster sets: paired-only resting head and a paired non-member (design comment §8)", async () => {
    const pairedOnly = (await createFixtureTransport("cluster-paired-only")("cluster_state")) as {
      clusterStatus: string;
      session: unknown;
      paired: Array<{ linkLevel: number }>;
      nearby: unknown[];
    };
    expect(pairedOnly.clusterStatus).toBe("no session");
    expect(pairedOnly.session).toBeNull();
    expect(pairedOnly.paired.map((peer) => peer.linkLevel)).toEqual([3]);
    expect(pairedOnly.nearby).toHaveLength(1);

    const nonmember = (await createFixtureTransport("cluster-nonmember")("cluster_state")) as {
      clusterStatus: string;
      paired: Array<{ deviceId: string; linkLevel: number }>;
      session: { members: Array<{ deviceId: string }> };
    };
    expect(nonmember.clusterStatus).toBe("synced");
    const pairedId = nonmember.paired[0]?.deviceId ?? "";
    expect(pairedId).not.toBe("");
    expect(nonmember.session.members.some((member) => member.deviceId === pairedId)).toBe(false);
  });

  it("answers the ride's cluster states in the CS-14 sets (CLU-10/12/19, NFR-50)", async () => {
    const mirror = (await createFixtureTransport("cluster-mirror")("cluster_state")) as {
      session: { role: string; leases: unknown[]; members: Array<{ role: string }> };
    };
    expect(mirror.session.role).toBe("mirrored");
    expect(mirror.session.leases).toHaveLength(2);
    expect(mirror.session.members.some((member) => member.role === "main")).toBe(true);

    const reconnecting = (await createFixtureTransport("cluster-reconnecting")("cluster_state")) as {
      session: { reconnecting: boolean; leases: Array<{ state: string }> };
    };
    expect(reconnecting.session.reconnecting).toBe(true);
    expect(reconnecting.session.leases.map((lease) => lease.state)).toEqual(["lost"]);

    const recordOnly = (await createFixtureTransport("cluster-record-only")("cluster_state")) as {
      session: { recordOnly: boolean; leases: unknown[]; notice: { kind: string } };
    };
    expect(recordOnly.session.recordOnly).toBe(true);
    expect(recordOnly.session.leases).toEqual([]);
    expect(recordOnly.session.notice.kind).toBe("record_only");

    // `cluster-queued`: the standing core notice with the connected session's
    // `role_change` cluster notice queued behind it.
    const queuedSession = (await createFixtureTransport("cluster-queued")("session_state")) as SessionStateDto;
    expect(queuedSession.live?.notices?.[0]?.standing).toBe(true);
    const queuedCluster = (await createFixtureTransport("cluster-queued")("cluster_state")) as {
      session: { notice: { kind: string } };
    };
    expect(queuedCluster.session.notice.kind).toBe("role_change");

    // `cluster-resolved`: the same ride with its notice cleared, default session.
    const resolved = (await createFixtureTransport("cluster-resolved")("session_state")) as SessionStateDto;
    expect(resolved.live?.notices?.map((notice) => notice.state)).toEqual(["resolved"]);
    expect(resolved.live?.notices?.every((notice) => !notice.standing)).toBe(true);

    // The helper's edges: no live readout, no notice list, and a snapshot
    // whose notices are all cleared (the body copied, the answer marked).
    const withoutLive = resolvedNoticeAnswer({ live: null, elapsedMs: 10 });
    expect(withoutLive.live).toBeNull();
    expect(withoutLive.elapsedMs).toBe(10);
    const withoutNotices = resolvedNoticeAnswer({ live: { notices: null, powerW: 180 } });
    expect(withoutNotices.live?.notices).toEqual([]);
    expect(withoutNotices.live?.powerW).toBe(180);
    const withStanding = resolvedNoticeAnswer({
      live: { notices: [{ id: "n", standing: true, state: "raised" }] }
    });
    expect(withStanding.live?.notices).toEqual([{ id: "n", standing: false, state: "resolved" }]);
  });

  it("rejects capabilities in the error set so the error screen is reachable (ISSUE-261)", async () => {
    const errorSet = createFixtureTransport("error");
    await expect(errorSet("capabilities").catch(toErrorDto)).resolves.toEqual(CAPABILITIES_ERROR);
    // The other commands still answer the default set.
    expect(((await errorSet("devices_state")) as DevicesDto).devices).toHaveLength(3);
  });

  it("answers the setup reads and remembers the first run and the asked permission (UI-47)", async () => {
    // The default set is the Linux laptop (Q47 = a): no permission rows and
    // the first run already done, with the fresh athlete block.
    const plain = createFixtureTransport("default");
    const done = (await plain("setup_state")) as SetupDto;
    expect(done).toEqual({
      firstRun: false,
      permissionRows: [],
      athlete: { ftpW: 200, ftpIsDefault: true, maxHrBpm: null, maxHrSource: null }
    });
    const completing = (await plain("complete_setup", {
      ftpW: 220,
      maxHrBpm: 181,
      maxHrSource: "measured"
    })) as SetupDto;
    expect(completing.firstRun).toBe(false);
    expect(completing.athlete).toEqual({
      ftpW: 220,
      ftpIsDefault: false,
      maxHrBpm: 181,
      maxHrSource: "measured"
    });

    // The first-run set answers `firstRun: true`, remembers completion and the
    // empty list stays empty when a row is asked.
    const run = createFixtureTransport("first-run");
    expect(((await run("setup_state")) as SetupDto).firstRun).toBe(true);
    const askedEmpty = (await run("ask_permission", { row: "location" })) as SetupDto;
    expect(askedEmpty.permissionRows).toEqual([]);
    const after = (await run("complete_setup", {
      ftpW: 205,
      maxHrBpm: null,
      maxHrSource: null
    })) as SetupDto;
    expect(after).toEqual({
      firstRun: false,
      permissionRows: [],
      athlete: { ftpW: 205, ftpIsDefault: false, maxHrBpm: null, maxHrSource: null }
    });
    // A call without numeric values keeps the stored athlete block.
    const again = (await run("complete_setup", {})) as SetupDto;
    expect(again.athlete.ftpW).toBe(205);

    // The rows set answers RC-13's three rows; `ask_permission` grants the
    // asked row and leaves the other rows as they were.
    const rows = createFixtureTransport("setup-rows");
    const first = (await rows("setup_state")) as SetupDto;
    expect(first.firstRun).toBe(true);
    expect(first.permissionRows.map((row) => row.row)).toEqual([
      "bluetoothScan",
      "location",
      "notifications"
    ]);
    expect(first.permissionRows.map((row) => row.state)).toEqual([
      "granted",
      "denied",
      "notAsked"
    ]);
    const asked = (await rows("ask_permission", { row: "location" })) as SetupDto;
    expect(asked.permissionRows.map((row) => row.state)).toEqual([
      "granted",
      "granted",
      "notAsked"
    ]);
    // An unknown / missing row word asks no row: the list stays untouched.
    const untouched = (await rows("ask_permission", undefined)) as SetupDto;
    expect(untouched.permissionRows.map((row) => row.state)).toEqual([
      "granted",
      "granted",
      "notAsked"
    ]);
    // A max-HR pair without its source word falls back to the stored source.
    const stored = (await rows("complete_setup", {
      ftpW: 230,
      maxHrBpm: 182
    })) as SetupDto;
    expect(stored.athlete).toEqual({
      ftpW: 230,
      ftpIsDefault: false,
      maxHrBpm: 182,
      maxHrSource: "estimated"
    });

    // UI-51 (BE-94): `open_permission_settings { row }` opens the row's OS
    // settings screen and answers the rebuilt DTO; the harness mirrors the
    // grant a return from settings makes for the row that was sent there.
    const settings = createFixtureTransport("setup-rows");
    const sent = (await settings("open_permission_settings", { row: "location" })) as SetupDto;
    expect(sent.permissionRows.map((row) => row.state)).toEqual([
      "granted",
      "granted",
      "notAsked"
    ]);
    // The screen re-reads `setup_state` on the answer and sees the grant.
    const reread = (await settings("setup_state")) as SetupDto;
    expect(reread.permissionRows.map((row) => row.state)).toEqual([
      "granted",
      "granted",
      "notAsked"
    ]);
    // An unknown / missing row word grants nothing.
    const untouchedSettings = createFixtureTransport("setup-rows");
    const nothing = (await untouchedSettings("open_permission_settings", undefined)) as SetupDto;
    expect(nothing.permissionRows.map((row) => row.state)).toEqual([
      "granted",
      "denied",
      "notAsked"
    ]);
  });

  it("answers every wrapper in ipc.ts from the JSON fixtures", async () => {
    const commands = wrappedCommands();
    expect(commands).toEqual([
      "capabilities",
      "home_state",
      "session_state",
      "workout_library",
      "restore_starter_workouts",
      "import_workouts_now",
      "choose_workout",
      "set_repeats",
      "pre_ride_check",
      "go",
      "start_free_ride",
      "set_gear",
      "set_free_target",
      "pause",
      "resume",
      "next_block",
      "step_scale",
      "set_control_mode",
      "reopen_notice",
      "notice_action",
      "finish_ride",
      "end_workout",
      "resolve_end_decision",
      "save_settings",
      "ride_summary",
      "resume_unfinished_ride",
      "start_fresh",
      "ride_history",
      "ride_detail",
      "export_preview",
      "pick_export_destination",
      "export_ride",
      "athlete_settings",
      "save_max_hr",
      "estimate_max_hr",
      "save_athlete_name",
      "duplicate_candidates",
      "merge_rides",
      "retention_state",
      "retention_preview",
      "save_retention_policy",
      "delete_ride",
      "delete_expired_rides",
      "delete_rides",
      "sync_rides",
      "scan_devices",
      "stop_scan",
      "pair_device",
      "forget_device",
      "devices_state",
      "device_readings",
      "connection_log_preview",
      "export_connection_log",
      "set_source_priority",
      "set_device_role",
      "sync_switches",
      "set_sync_switch",
      "set_field_mapping",
      "set_athlete_value_direction",
      "accept_athlete_value_proposal",
      "decline_athlete_value_proposal",
      "sync_athlete_values",
      "sync_status",
      "sync_now",
      "sync_earlier_count",
      "enqueue_earlier_rides",
      "set_credential",
      "probe_credential",
      "sync_audit",
      "sync_audit_preview",
      "export_sync_audit",
      "repair_ride",
      "sync_conflict",
      "resolve_conflict",
      "disconnect",
      "backup_preview",
      "pick_backup_file",
      "backup_store",
      "restore_preview",
      "restore_backup",
      "diagnostics",
      "export_diagnostics",
      "error_reports",
      "clear_error_reports",
      "export_error_reports",
      "record_boot_failure",
      "setup_state",
      "ask_permission",
      "complete_setup",
      "open_permission_settings",
      "set_screen_awake",
      "set_fullscreen",
      "leave_app",
      "cluster_state",
      "cluster_scan",
      "cluster_start_pairing",
      "cluster_cancel_pairing",
      "cluster_pair_with_code",
      "cluster_connect",
      "cluster_disconnect",
      "cluster_unpair"
    ]);

    const transport = createFixtureTransport("default");
    for (const command of commands) {
      const value = await transport(command);
      expect(value, command).toBeDefined();
    }
  });

  it("answers set_fullscreen with a stateless ack (the laptop ride toggle, issue 658)", async () => {
    const transport = createFixtureTransport("default");
    await expect(transport("set_fullscreen", { fullscreen: true })).resolves.toBeNull();
    await expect(transport("set_fullscreen", { fullscreen: false })).resolves.toBeNull();
  });

  it("returns the DTO shapes the screens read", async () => {
    const transport = createFixtureTransport("default");

    const caps = (await transport("capabilities")) as CapabilitiesDto;
    expect(caps.platform).toBe("linux");
    expect(typeof caps.ble).toBe("boolean");

    const home = (await transport("home_state")) as HomeDto;
    expect(home.preselectedId).toBe(home.plannedToday[0]?.workoutId);
    expect(home.devices.length).toBeGreaterThan(0);
    expect(home.devices.every((device) => device.ready)).toBe(true);

    const session = (await transport("session_state")) as SessionStateDto;
    expect(session.state).toBe("running");
    expect(session.plan?.workoutId).toBe(session.workoutId);
    expect(session.blockCount).toBeGreaterThan(0);
    // The 04 Workout readout (UI-12): the session fixture carries the live
    // block the screen renders (LIVE-01, LIVE-04, LIVE-06).
    expect(session.live).not.toBeNull();
    expect(session.live?.powerW).toBe(218);
    expect(session.live?.overview.length).toBeGreaterThan(0);
    expect(session.live?.overview.every((block) => block.durationS > 0)).toBe(true);
    // The live graph reads the DTO: the series is non-empty, bounded to the
    // plan span and carries power and heart rate only; every overview block
    // carries its target in watts (LIVE-02, LIVE-10).
    const samples = session.live?.graph.samples ?? [];
    expect(samples.length).toBeGreaterThan(1);
    expect(samples.every((sample) => sample.tMs >= 0 && sample.tMs <= 3_000_000)).toBe(true);
    for (const sample of samples) {
      expect(Object.keys(sample).sort()).toEqual(["heartRateBpm", "planTMs", "powerW", "tMs"]);
      // ISSUE-274: a planned ride's fixture samples carry the plan clock.
      expect(sample.planTMs).toBe(sample.tMs);
    }
    expect(session.live?.overview.map((block) => block.targetW)).toEqual([
      149, 203, 135, 203, 135, 203, 113
    ]);
    expect(session.live?.blockRemainingMs).toBeGreaterThan(0);
    expect(session.live?.workoutRemainingMs).toBeGreaterThan(0);

    // The chooser set (UI-09): the library carries the same pre-selected row
    // the home read names, and the chosen plan's repeat count grows on
    // set_repeats.
    const library = (await transport("workout_library")) as WorkoutLibraryDto;
    expect(library.slots.map((slot) => slot.slotMinutes)).toEqual([30, 60, 90, 120]);
    expect(library.preselectedId).toBe(home.preselectedId);
    const preselected = library.slots
      .flatMap((slot) => slot.workouts)
      .find((row) => row.id === library.preselectedId);
    expect(preselected?.profile.blocks.length).toBe(preselected?.blockCount);

    const chosen = (await transport("choose_workout", { workoutId: home.preselectedId })) as PreRideDto;
    expect(chosen.workoutId).toBe(home.preselectedId);
    expect(chosen.plan.totalDurationS).toBeGreaterThan(0);
    expect(chosen.repeat?.count).toBe(3);
    expect(chosen.profile.blocks).toHaveLength(chosen.plan.blocks.length);
    expect(chosen.profile.repeat?.times).toBe(3);

    const repeated = (await transport("set_repeats", { count: 4 })) as PreRideDto;
    expect(repeated.repeat?.count).toBe(4);
    expect(repeated.plan.totalDurationS).toBeGreaterThan(chosen.plan.totalDurationS);
    expect(repeated.plan.blocks.length).toBeGreaterThan(chosen.plan.blocks.length);
    expect(repeated.profile.blocks).toHaveLength(repeated.plan.blocks.length);
    expect(repeated.profile.repeat).toEqual({ firstIndex: 1, blockCount: 7, times: 4 });

    // The pre-ride set (UI-10): the check reads a complete PreRideDto — the
    // plan summary, FTP and start scale, carried mode, device lines and the
    // §8.6 missing-metric words.
    const preRide = (await transport("pre_ride_check")) as PreRideDto;
    expect(preRide.workoutId).toBe(home.preselectedId);
    expect(preRide.plan.blocks.length).toBeGreaterThan(0);
    expect(preRide.plan.totalWorkKj).toBeGreaterThan(0);
    expect(preRide.controlMode).toBe("erg");
    expect(preRide.devices.every((device) => device.ready)).toBe(true);
    expect(preRide.missingMetrics).toEqual([]);
    expect(preRide.ftpIsDefault).toBe(false);

    // The laptop L02 save answer (UI-19): the changed athlete values come
    // back with the effective FTP the check re-renders. Every new ride starts
    // at 100 % (operator rule 2026-12-20).
    const saved = (await transport("save_settings", { patch: { ftpW: 230 } })) as SaveSettingsAnswerDto;
    expect(saved.settings.ftpW).toBe(230);
    expect(saved.settings.startScalePercent).toBe(100);
    expect(saved.settings.effectiveFtpW).toBe(230);
    expect(saved.settings.ftpIsDefault).toBe(false);
    // The rebuilt power zones follow the stored FTP (issue 461).
    expect(saved.settings.powerZones).toHaveLength(7);
    expect(saved.settings.powerZones[3]?.wattRange).toBe("209–242 W");
    // A selected plan is answered re-priced alongside the settings.
    expect(saved.preRide?.ftpW).toBe(230);
    expect(saved.preRide?.effectiveFtpW).toBe(230);
    expect(saved.preRide?.plan.blocks).toHaveLength(preRide.plan.blocks.length);
    // Issue 714: a later `pre_ride_check` poll sees the saved answer, not the
    // initial fixture FTP.
    const polled = (await transport("pre_ride_check")) as PreRideDto;
    expect(polled.ftpW).toBe(230);

    // The summary set (UI-15): a finalised ride with the six stats, the seven
    // zones in Z1 → Z7 order, the Sweet Spot band, the interval table, the
    // graph, the devices and the not-configured sync row.
    const summary = (await transport("ride_summary")) as SummaryDto;
    expect(summary.rideId).toBe(session.rideId);
    expect(summary.finalised).toBe(true);
    expect(summary.durationMs).toBe(3000000);
    expect(summary.avgPowerW).toBe(171);
    expect(summary.zones.map((zone) => zone.zone)).toEqual([
      "z1",
      "z2",
      "z3",
      "z4",
      "z5",
      "z6",
      "z7"
    ]);
    expect(summary.zones.reduce((sum, zone) => sum + zone.seconds, 0)).toBe(3000);
    expect(summary.zones.reduce((sum, zone) => sum + zone.sharePermille, 0)).toBe(1000);
    expect(summary.sweetSpot?.seconds).toBe(1230);
    expect(summary.intervals).toHaveLength(preRide.plan.blocks.length);
    expect(summary.intervals.map((interval) => interval.targetW)).toEqual([149, 203, 135, 203, 135, 203, 113]);
    expect(summary.graph.points.length).toBeGreaterThan(0);
    expect(summary.devices).toHaveLength(preRide.devices.length);
    expect(summary.sync).toEqual([{ destination: "Intervals.icu", state: "notConfigured" }]);
  });

  it("adds the notice fixture set (UI-14): one open, standing warning notice at elapsedMs", async () => {
    const base = createFixtureTransport("default");
    const notice = createFixtureTransport("notice");

    const plain = (await base("session_state")) as SessionStateDto;
    expect(plain.live?.notices).toEqual([]);

    const withNotice = (await notice("session_state")) as SessionStateDto;
    expect(withNotice.live?.notices).toHaveLength(1);
    const raised = withNotice.live?.notices[0];
    expect(raised?.severity).toBe("warning");
    expect(raised?.actionability).toBe("actionable");
    expect(raised?.actions).toEqual(["pause", "sim"]);
    expect(raised?.standing).toBe(true);
    expect(raised?.state).toBe("raised");
    expect(raised?.raisedAtMs).toBe(withNotice.elapsedMs);
    expect(raised?.clearsAtMs).toBe(withNotice.elapsedMs + 8000);
    // The rest of the set is the same ride.
    expect(withNotice.live?.powerW).toBe(218);
  });

  it("adds the standing fixture set and answers reopen_notice with a fresh occurrence (NTC-01)", async () => {
    const standing = createFixtureTransport("standing");
    const before = (await standing("session_state")) as SessionStateDto;
    const open = before.live?.notices[0];
    expect(open?.standing).toBe(true);
    expect(open?.state).toBe("raised");
    expect(open?.raisedAtMs).toBe(before.elapsedMs - 10_000);
    expect(open?.clearsAtMs).toBe((open?.raisedAtMs ?? 0) + 8000);

    const reopened = (await standing("reopen_notice", { noticeId: open?.id })) as SessionStateDto;
    const fresh = reopened.live?.notices[0];
    expect(fresh?.id).toBe(open?.id);
    expect(fresh?.raisedAtMs).toBe(reopened.elapsedMs);
    expect(fresh?.clearsAtMs).toBe((fresh?.raisedAtMs ?? 0) + 8000);
    expect(fresh?.standing).toBe(true);
    expect(fresh?.state).toBe("raised");
    // RC-02's NoticeDto carries no occurrence counter.
    expect(Object.prototype.hasOwnProperty.call(fresh, "occurrences")).toBe(false);
    // The rest of the set is the same ride.
    expect(reopened.live?.powerW).toBe(before.live?.powerW);

    // The set's own snapshot is untouched (each answer is a fresh copy).
    const again = (await standing("session_state")) as SessionStateDto;
    expect(again.live?.notices[0]?.raisedAtMs).toBe(open?.raisedAtMs);

    // A set without an open notice answers the snapshot unchanged.
    const plain = createFixtureTransport("default");
    const base = (await plain("session_state")) as SessionStateDto;
    expect((await plain("reopen_notice", { noticeId: "none" })) as SessionStateDto).toEqual(base);
  });

  it("adds the DSN-14 paused and resuming fixture sets (UI-13)", async () => {
    const base = createFixtureTransport("default");
    const paused = createFixtureTransport("paused");
    const resuming = createFixtureTransport("resuming");

    const plain = (await base("session_state")) as SessionStateDto;
    expect(plain.paused).toBe(false);
    expect(plain.inLeadIn).toBe(false);
    expect(plain.writtenTargetW).toBe(203);

    const frozen = (await paused("session_state")) as SessionStateDto;
    expect(frozen.paused).toBe(true);
    expect(frozen.inLeadIn).toBe(false);
    expect(frozen.elapsedMs).toBe(2_250_000);
    expect(frozen.writtenTargetW).toBe(41);
    // The rest of the set is the same ride.
    expect(frozen.live?.powerW).toBe(218);

    const leadIn = (await resuming("session_state")) as SessionStateDto;
    expect(leadIn.paused).toBe(false);
    expect(leadIn.inLeadIn).toBe(true);
    expect(leadIn.elapsedMs).toBe(2_250_000);
    expect(leadIn.writtenTargetW).toBe(203);
    expect(leadIn.live?.leadInRemainingMs).toBe(3000);
  });

  it("adds the no-device fixture set (operator report 2026-12-20): ERG → SIM allowed, SIM → ERG refused with DEV-05", async () => {
    const transport = createFixtureTransport("no-device");
    const plain = createFixtureTransport("default");

    // A planned workout in ERG with no trainer connected.
    const start = (await transport("session_state")) as SessionStateDto;
    expect(start.state).toBe("running");
    expect(start.controlMode).toBe("erg");
    expect(start.enforcing).toBe(true);
    expect(start.writtenTargetW).toBe(start.targetW);

    // ERG → SIM writes nothing and is allowed; the poll agrees afterwards.
    const sim = (await transport("set_control_mode", { mode: "sim" })) as SessionStateDto;
    expect(sim.controlMode).toBe("sim");
    expect(sim.enforcing).toBe(false);
    expect(sim.setpoint).toBe("idle");
    expect(sim.writtenTargetW).toBeNull();
    expect(((await transport("session_state")) as SessionStateDto).controlMode).toBe("sim");

    // SIM → ERG has no control channel: the core's DEV-05 refusal.
    await expect(transport("set_control_mode", { mode: "erg" }).catch(toErrorDto)).resolves.toEqual(
      NO_DEVICE_MODE_ERROR
    );
    expect(((await transport("session_state")) as SessionStateDto).controlMode).toBe("sim");

    // The read is still the same ride; the other sets keep their static echo.
    expect(sim.workoutId).toBe(start.workoutId);
    const base = (await plain("session_state")) as SessionStateDto;
    expect(((await plain("set_control_mode", { mode: "sim" })) as SessionStateDto)).toEqual(base);

    // The helper keeps the two-mode snapshot shape.
    expect(withControlMode(base, "sim").controlMode).toBe("sim");
    expect(withControlMode(base, "erg").writtenTargetW).toBe(base.targetW);
  });

  it("mirrors the free ride's SIM ↔ ERG switch, target and resistance in the free fixture set (WKT-26)", async () => {
    const transport = createFixtureTransport("free");

    // Starts in SIM with the manual resistance and the ridden watt trace.
    const start = (await transport("session_state")) as SessionStateDto;
    expect(start.controlMode).toBe("sim");
    expect(start.enforcing).toBe(false);
    expect(start.targetW).toBeNull();
    expect(start.live?.gearLevel).toBe(3);
    expect(start.live?.freeRide).toBe(true);
    expect(start.plan).toBeNull();
    expect(start.live?.graph.samples.length).toBeGreaterThan(1);
    expect(start.live?.graph.samples.every((sample) => sample.powerW !== undefined)).toBe(true);

    // set_gear writes the SIM gear; the poll agrees.
    const resisted = (await transport("set_gear", { gear: 6 })) as SessionStateDto;
    expect(resisted.live?.gearLevel).toBe(6);
    expect(((await transport("session_state")) as SessionStateDto).live?.gearLevel).toBe(6);

    // First SIM → ERG opens at the effective FTP; the resistance is hidden.
    const erg = (await transport("set_control_mode", { mode: "erg" })) as SessionStateDto;
    expect(erg.controlMode).toBe("erg");
    expect(erg.enforcing).toBe(true);
    expect(erg.setpoint).toBe("applied");
    expect(erg.targetW).toBe(225);
    expect(erg.writtenTargetW).toBe(225);
    expect(erg.live?.gearLevel).toBeNull();

    // set_free_target sets the manual target; non-numeric values are ignored
    // and a resistance write while ERG is ignored by the harness.
    const targeted = (await transport("set_free_target", { targetW: 260 })) as SessionStateDto;
    expect(targeted.targetW).toBe(260);
    expect(targeted.writtenTargetW).toBe(260);
    const stillErg = (await transport("set_gear", { gear: 2 })) as SessionStateDto;
    expect(stillErg.live?.gearLevel).toBeNull();
    const badTarget = (await transport("set_free_target", { targetW: "hot" })) as SessionStateDto;
    expect(badTarget.targetW).toBe(260);

    // Back to SIM: the resistance returns, the target stays as the reference.
    const sim = (await transport("set_control_mode", { mode: "sim" })) as SessionStateDto;
    expect(sim.controlMode).toBe("sim");
    expect(sim.enforcing).toBe(false);
    expect(sim.writtenTargetW).toBeNull();
    expect(sim.targetW).toBe(260);
    expect(sim.live?.gearLevel).toBe(6);
    const badResistance = (await transport("set_gear", { gear: Number.NaN })) as SessionStateDto;
    expect(badResistance.live?.gearLevel).toBe(6);

    // SIM → ERG again keeps the manual target (never resets to the FTP).
    const again = (await transport("set_control_mode", { mode: "erg" })) as SessionStateDto;
    expect(again.targetW).toBe(260);
    expect(again.live?.gearLevel).toBeNull();

    // A fresh start resets the ride to its SIM baseline.
    const restarted = (await transport("start_free_ride")) as SessionStateDto;
    expect(restarted.controlMode).toBe("sim");
    expect(restarted.targetW).toBeNull();
    expect(restarted.live?.gearLevel).toBe(3);

    // Commands the free set does not mirror still answer the static snapshot.
    const echoed = (await transport("step_scale", { delta: 1 })) as SessionStateDto;
    expect(echoed.controlMode).toBe("sim");

    // The other sets keep their static echo.
    const plain = createFixtureTransport("default");
    const base = (await plain("session_state")) as SessionStateDto;
    expect((await plain("set_control_mode", { mode: "sim" })) as SessionStateDto).toEqual(base);
  });

  it("adds the tones fixture set (UI-17): one interval's countdown and boundary signals", async () => {
    const base = createFixtureTransport("default");
    const tonesSet = createFixtureTransport("tones");

    const plain = (await base("session_state")) as SessionStateDto;
    expect(plain.live?.signals).toEqual([]);

    const toned = (await tonesSet("session_state")) as SessionStateDto;
    expect(toned.live?.signals).toEqual([
      {
        id: "countdownStart-1",
        kind: "countdownStart",
        blockIndex: 1,
        noticeId: null,
        countdownMs: 4000,
        beepIntervalMs: 1000
      },
      {
        id: "intervalBoundary-2",
        kind: "intervalBoundary",
        blockIndex: 1,
        noticeId: null,
        countdownMs: null,
        beepIntervalMs: null
      }
    ]);
    // The rest of the set is the same ride — the countdown belongs to block 1.
    expect(toned.live?.powerW).toBe(218);
    expect(toned.plan?.blocks[1]?.label).toBe(plain.plan?.blocks[1]?.label);
  });

  it("answers start_free_ride with the free-ride SIM session (the countdown launch)", async () => {
    const transport = createFixtureTransport("default");
    const session = (await transport("start_free_ride")) as SessionStateDto;
    expect(session.state).toBe("running");
    expect(session.live?.freeRide).toBe(true);
    expect(session.plan).toBeNull();
  });

  it("answers the BE-06 ride commands from the set (UI-22): snapshot for the ride, summary for finish", async () => {
    const transport = createFixtureTransport("default");
    const session = (await transport("session_state")) as SessionStateDto;

    for (const command of [
      "go",
      "pause",
      "resume",
      "step_scale",
      "set_control_mode"
    ]) {
      const snapshot = (await transport(command, { mode: "sim" })) as SessionStateDto;
      expect(snapshot, command).toEqual(session);
    }

    // Next advances the snapshot to the next plan block (operator report
    // 2026-12-19): the block cursor, its full duration, its target and the
    // plan position move; the ride clock stays where the skip happened.
    const skipped = (await transport("next_block")) as SessionStateDto;
    expect(skipped.blockIndex).toBe((session.blockIndex ?? 0) + 1);
    expect(skipped.elapsedMs).toBe(session.elapsedMs);
    expect(skipped.targetW).toBe(session.live?.overview[skipped.blockIndex ?? 0]?.targetW);
    expect(skipped.live?.blockRemainingMs).toBe(
      (session.live?.overview[skipped.blockIndex ?? 0]?.durationS ?? 0) * 1000
    );
    expect(skipped.live?.progressPermille).toBeGreaterThan(session.live?.progressPermille ?? 0);
    // The session itself is untouched: the poll still answers the snapshot.
    expect((await transport("session_state")) as SessionStateDto).toEqual(session);

    // The fixture answer stays safe when the core would refuse or the snapshot
    // carries no usable block: unchanged on no live readout / no cursor / the
    // last block, and never a NaN in the DTO when durations are broken.
    const noLive = { ...structuredClone(session), live: null };
    expect(nextBlockAnswer(noLive)).toEqual(noLive);
    expect(nextBlockAnswer({ ...structuredClone(session), blockIndex: null })).toMatchObject({
      blockIndex: null
    });
    expect(nextBlockAnswer({ ...structuredClone(session), blockIndex: -1 })).toMatchObject({
      blockIndex: -1
    });
    const last = structuredClone(session);
    last.blockIndex = (last.live?.overview.length ?? 0) - 1;
    expect(nextBlockAnswer(last)).toEqual(last);

    const brokenNext = structuredClone(session);
    brokenNext.blockIndex = 0;
    const brokenOverview = brokenNext.live?.overview ?? [];
    brokenOverview[1] = {
      ...brokenOverview[1]!,
      durationS: Number.NaN,
      targetW: Number.NaN
    };
    const broken = nextBlockAnswer(brokenNext);
    expect(broken.blockIndex).toBe(1);
    expect(broken.live?.blockRemainingMs).toBe(session.live?.blockRemainingMs);
    expect(broken.targetW).toBe(session.targetW);
    expect(Number.isFinite(broken.live?.progressPermille ?? Number.NaN)).toBe(true);

    const zeroNext = structuredClone(session);
    zeroNext.blockIndex = 0;
    const zeroOverview = zeroNext.live?.overview ?? [];
    zeroOverview[1] = { ...zeroOverview[1]!, durationS: 0 };
    const zero = nextBlockAnswer(zeroNext);
    expect(zero.blockIndex).toBe(1);
    expect(zero.live?.progressPermille).toBeCloseTo(
      (zeroOverview[0]!.durationS / zeroOverview.reduce((sum, entry) => sum + entry.durationS, 0)) * 1000,
      5
    );

    const allZero = structuredClone(session);
    allZero.blockIndex = 0;
    if (allZero.live !== null) {
      for (const entry of allZero.live.overview) entry.durationS = 0;
      allZero.live.progressPermille = 424;
    }
    const unchanged = nextBlockAnswer(allZero);
    expect(unchanged.blockIndex).toBe(1);
    expect(unchanged.live?.progressPermille).toBe(424);

    const paused = createFixtureTransport("paused");
    const pausedSession = (await paused("pause")) as SessionStateDto;
    expect(pausedSession.paused).toBe(true);
    expect(pausedSession.elapsedMs).toBe(2_250_000);

    const summary = (await transport("finish_ride")) as SummaryDto;
    expect(summary.finalised).toBe(true);
    expect(summary.rideId).toBe(session.rideId);
  });

  it("models the short-ride end decision (SYNC-18): end_workout, discard and save answers", async () => {
    const transport = createFixtureTransport("short");
    expect(await transport("end_workout")).toEqual({ outcome: "decisionRequired" });

    const discarded = (await transport("resolve_end_decision", { decision: "discard" })) as {
      outcome: string;
      session: SessionStateDto;
    };
    expect(discarded.outcome).toBe("discarded");
    expect(discarded.session.state).toBe("idle");
    expect(discarded.session.paused).toBe(false);

    const saved = (await transport("resolve_end_decision", { decision: "save" })) as {
      outcome: string;
      summary: SummaryDto;
    };
    expect(saved.outcome).toBe("saved");
    expect(saved.summary.finalised).toBe(true);

    // Every other set answers the finished path and the saving dialog answer.
    const plain = createFixtureTransport("default");
    expect(await plain("end_workout")).toEqual({
      outcome: "finished",
      summary: expect.objectContaining({ finalised: true })
    });
    expect(await plain("resolve_end_decision", { decision: "save" })).toEqual({
      outcome: "saved",
      summary: expect.objectContaining({ finalised: true })
    });
  });

  it("adds the v0.2 read and data-action fixture answers (UI-24, RC-04…RC-07)", async () => {
    const transport = createFixtureTransport("default");

    const history = (await transport("ride_history", {
      query: { range: "30d", workoutId: null, sort: "newest" }
    })) as HistoryDto;
    expect(history.rides.map((ride) => ride.rideId)).toEqual(["ride-7f3a", "ride-0b0e"]);
    expect(history.rides[0]?.workoutName).toBe("Sweet Spot 3 × 20");
    expect(history.rides[1]?.hasPlan).toBe(false);
    expect(history.workouts).toEqual([{ workoutId: "starter-sweet-spot-3x20", workoutName: "Sweet Spot 3 × 20" }]);
    expect(history.matchedCount).toBe(2);

    const detail = (await transport("ride_detail", { rideId: "ride-7f3a" })) as SummaryDto;
    expect(detail.finalised).toBe(true);
    expect(detail.workoutName).toBe("Sweet Spot 3 × 10");
    expect(detail.baseFtpW).toBe(225);
    expect(detail.maxHrBpm).toBe(185);
    expect(detail.maxHrSource).toBe("measured");
    expect(detail.sampleCount).toBe(2997);
    expect(detail.hrZoneTimes).toHaveLength(5);
    expect(detail.hrZoneTimes.map((band) => band.index)).toEqual([1, 2, 3, 4, 5]);
    expect(detail.hrZoneTimes[4]).toEqual({
      index: 5,
      lowPercent: 90,
      highPercent: 100,
      lowBpm: 167,
      highBpm: 185,
      durationMs: 60000,
      sharePermille: 53
    });
    expect(detail.hrZoneTimes.map((band) => band.sharePermille).reduce((sum, share) => sum + share, 0)).toBe(1000);

    const preview = (await transport("export_preview", { rideId: "ride-7f3a", format: "fit" })) as ExportPreviewDto;
    expect(preview.suggestedFileName).toBe("2026-12-16_1800_sweet-spot-60.fit");
    expect(preview.sampleCount).toBe(2997);
    const destination = (await transport("pick_export_destination", {
      suggestedFileName: preview.suggestedFileName
    })) as string;
    expect(destination).toContain("2026-12-16_1800_sweet-spot-60.fit");
    const written = (await transport("export_ride", {
      rideId: "ride-7f3a",
      format: "fit",
      destinationPath: destination
    })) as ExportResultDto;
    expect(written.place).toBe(destination);
    expect(written.byteCount).toBeGreaterThan(0);

    const fresh = (await transport("athlete_settings")) as AthleteSettingsDto;
    expect(fresh.maxHrBpm).toBeNull();
    expect(fresh.maxHrSource).toBeNull();
    expect(fresh.hrZones).toEqual([]);
    expect(fresh.athleteName).toBe("");
    const measured = (await transport("save_max_hr", { request: { bpm: 185 } })) as AthleteSettingsDto;
    expect(measured.maxHrBpm).toBe(185);
    expect(measured.maxHrSource).toBe("measured");
    expect(measured.hrZones).toHaveLength(5);
    expect(measured.athleteName).toBe("");
    const estimated = (await transport("estimate_max_hr", { request: { age: 34 } })) as AthleteSettingsDto;
    expect(estimated.maxHrBpm).toBe(186);
    expect(estimated.maxHrSource).toBe("estimated");
    const named = (await transport("save_athlete_name", {
      request: { name: "  Ada Lovelace  " }
    })) as AthleteSettingsDto;
    expect(named.athleteName).toBe("Ada Lovelace");
    // The harness remembers the stored name: every later athlete-settings
    // answer carries it, and the empty request clears it again.
    const reread = (await transport("athlete_settings")) as AthleteSettingsDto;
    expect(reread.athleteName).toBe("Ada Lovelace");
    const measuredAgain = (await transport("save_max_hr", {
      request: { bpm: 186 }
    })) as AthleteSettingsDto;
    expect(measuredAgain.athleteName).toBe("Ada Lovelace");
    const cleared = (await transport("save_athlete_name")) as AthleteSettingsDto;
    expect(cleared.athleteName).toBe("");
    const rereadCleared = (await transport("athlete_settings")) as AthleteSettingsDto;
    expect(rereadCleared.athleteName).toBe("");

    const candidates = (await transport("duplicate_candidates")) as DuplicateCandidateDto[];
    expect(candidates).toHaveLength(1);
    expect(candidates[0]?.reason).toBe("sameStartAndDevices");
    const merged = (await transport("merge_rides", {
      request: { primaryRideId: "ride-7f3a", duplicateRideId: "ride-6c21" }
    })) as MergeResultDto;
    expect(merged.primaryRideId).toBe("ride-7f3a");

    const retention = (await transport("retention_state")) as RetentionStateDto;
    expect(retention.policy).toBe("keepForever");
    expect(retention.preview.rideCount).toBe(0);
    const policyPreview = (await transport("retention_preview", { policy: "months12" })) as RetentionPreviewDto;
    expect(policyPreview.policy).toBe("months12");
    expect(policyPreview.rideCount).toBe(2);
    const saved = (await transport("save_retention_policy", { policy: "months12" })) as RetentionStateDto;
    expect(saved.policy).toBe("months12");
    expect(saved.preview.rideCount).toBe(2);
    const deleted = (await transport("delete_ride", { rideId: "ride-7f3a", confirmed: true })) as DeleteRideResultDto;
    expect(deleted.rideId).toBe("ride-7f3a");
    expect(deleted.deletedAtEpochMs).toBeGreaterThan(0);
    const expired = (await transport("delete_expired_rides", {
      policy: "months12",
      confirmed: true
    })) as DeleteRideResultDto[];
    expect(expired).toHaveLength(2);
    expect(expired[0]?.rideId).toBe("ride-7f3a");
    expect(expired.every((entry) => entry.deletedAtEpochMs > 0)).toBe(true);
  });

  it("answers the batch history commands from the set's ride_history fixture (issue 419)", async () => {
    const plain = createFixtureTransport("default");
    const removed = (await plain("delete_rides", {
      rideIds: ["ride-7f3a", "nope", 7],
      confirmed: true
    })) as BatchDeleteResultDto;
    expect(removed.deleted.map((entry) => entry.rideId)).toEqual(["ride-7f3a"]);
    expect(removed.deleted[0]?.remote).toEqual([]);
    expect(removed.failed).toEqual([{ rideId: "nope", message: "no such ride" }]);

    const synced = createFixtureTransport("synced");
    const withRemote = (await synced("delete_rides", {
      rideIds: ["ride-synced"],
      confirmed: true,
      remote: ["intervals"]
    })) as BatchDeleteResultDto;
    expect(withRemote.deleted[0]?.remote).toEqual([
      { destination: "intervals", outcome: "deleted", httpStatus: 204 }
    ]);
    const withoutRemote = (await synced("delete_rides", {
      rideIds: ["ride-synced"],
      confirmed: true
    })) as BatchDeleteResultDto;
    expect(withoutRemote.deleted[0]?.remote).toEqual([]);

    const queued = (await synced("sync_rides", {
      rideIds: ["ride-pending", "ride-failed", "ride-local", "ride-synced", "ride-conflict", "unknown"]
    })) as SyncRidesResultDto;
    expect(queued.queued).toBe(3);
    expect(queued.skipped).toEqual([
      { rideId: "ride-synced", reason: "alreadySynced" },
      { rideId: "ride-conflict", reason: "conflict" },
      { rideId: "unknown", reason: "notFound" }
    ]);
    expect(queued.stop).toBeNull();

    // `ride_history` honours the template filter of the query (the plan-less
    // rows drop with a template chosen, issue 419 filter invariant).
    const filtered = (await plain("ride_history", {
      query: { range: "all", workoutId: "starter-sweet-spot-3x20", sort: "newest" }
    })) as HistoryDto;
    expect(filtered.rides.map((entry) => entry.rideId)).toEqual(["ride-7f3a"]);
    expect(filtered.matchedCount).toBe(1);
  });

  it("keeps the retention policy the harness stored and answers the asked policy (UI-31)", async () => {
    const transport = createFixtureTransport("default");
    const saved = (await transport("save_retention_policy", { policy: "months6" })) as RetentionStateDto;
    expect(saved.policy).toBe("months6");
    expect(saved.preview).toEqual({ policy: "months6", rideCount: 2 });
    const state = (await transport("retention_state")) as RetentionStateDto;
    expect(state.policy).toBe("months6");
    expect(state.preview).toEqual({ policy: "months6", rideCount: 2 });
    const keep = (await transport("retention_preview", { policy: "keepForever" })) as RetentionPreviewDto;
    expect(keep).toEqual({ policy: "keepForever", rideCount: 0 });
    // Saving keepForever back resets the stored policy.
    const reset = (await transport("save_retention_policy", { policy: "keepForever" })) as RetentionStateDto;
    expect(reset.policy).toBe("keepForever");
    expect(reset.preview.rideCount).toBe(0);
  });

  it("falls back to keepForever for a retention policy the fixture set does not name (UI-31)", () => {
    expect(fixtureRetentionPolicy("months12")).toBe("months12");
    expect(fixtureRetentionPolicy("months6")).toBe("months6");
    expect(fixtureRetentionPolicy("keepForever")).toBe("keepForever");
    expect(fixtureRetentionPolicy("forever")).toBe("keepForever");
    expect(fixtureRetentionPolicy(undefined)).toBe("keepForever");
  });

  it("adds the v0.3 device surface fixture answers (UI-32, RC-08, RC-09)", async () => {
    const transport = createFixtureTransport("default");

    const scan = (await transport("scan_devices", { timeoutMs: 12000 })) as ScanResultDto;
    expect(scan.devices.map((device) => device.kind)).toEqual([
      "trainer",
      "heartRate",
      "heartRate",
      "cyclingPower",
      "speedCadence"
    ]);
    expect(scan.devices[0]?.id).toBe("ble:aa:bb:cc:dd:ee:ff");
    expect(scan.devices[0]?.controllable).toBe(true);
    expect(scan.devices[1]?.paired).toBe(true);
    expect(scan.devices[1]?.ready).toBe(true);
    // The remembered-but-asleep Garmin strap: paired, not connected yet
    // (ISSUE-236) — the tile offers `Connect`.
    expect(scan.devices[2]?.name).toBe("HRM-Pro Plus:123456");
    expect(scan.devices[2]?.paired).toBe(true);
    expect(scan.devices[2]?.ready).toBe(false);

    const state = (await transport("devices_state")) as DevicesDto;
    expect(state.capabilities.ble).toBe(true);
    expect(state.devices.map((row) => row.kind)).toEqual([
      "trainer",
      "cyclingPower",
      "heartRate"
    ]);
    expect(state.devices[0]?.signal).toBe("good");
    expect(state.devices[0]?.line.role).toBe("control");
    // Sensor facts: none for a trainer, the strap's battery and body location
    // at index 2 (HR-Tracker, ISSUE-236).
    expect(state.devices[0]?.sensor).toBeNull();
    expect(state.devices[2]?.sensor).toEqual({
      batteryPercent: 85,
      bodyLocation: "chest"
    });
    expect(state.priorities.map((row) => row.metric)).toEqual([
      "power",
      "cadence",
      "heartRate",
      "speed"
    ]);
    expect(state.priorities[0]?.deviceIds).toEqual([
      "ble:11:22:33:44:55:66",
      "ble:aa:bb:cc:dd:ee:ff"
    ]);
    expect(state.resolved.map((row) => row.metric)).toEqual([
      "power",
      "cadence",
      "heartRate",
      "speed"
    ]);
    expect(state.resolved[0]?.deviceName).toBe("Assioma Duo");
    // The strap is the resolved heart-rate source; speed has no source.
    expect(state.resolved[2]?.deviceName).toBe("HRM-Pro Plus:123456");
    expect(state.resolved[3]?.deviceId).toBeNull();

    // The pair and forget answers are the rebuilt devices read (the harness
    // cannot advance state); the role change answers the devices' own lines.
    expect((await transport("pair_device", { deviceId: "ble:aa:bb:cc:dd:ee:ff" })) as DevicesDto).toEqual(state);
    expect((await transport("forget_device", { deviceId: "ble:11:22:33:44:55:66" })) as DevicesDto).toEqual(state);
    const lines = (await transport("set_device_role", {
      deviceId: "ble:aa:bb:cc:dd:ee:ff",
      role: "power"
    })) as DeviceLineDto[];
    expect(lines.map((line) => line.name)).toEqual([
      "Wahoo Kickr",
      "Assioma Duo",
      "HRM-Pro Plus:123456"
    ]);

    const preview = (await transport("connection_log_preview", { format: "json" })) as ConnectionLogPreviewDto;
    expect(preview.rideId).toBe("ride-1792596000000");
    expect(preview.entryCount).toBe(14);
    expect(preview.suggestedFileName).toBe("2026-12-16_1800_connection-log.json");
    const written = (await transport("export_connection_log", {
      rideId: preview.rideId,
      format: "json",
      destinationPath: "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
    })) as ConnectionLogExportDto;
    expect(written.format).toBe("json");
    expect(written.fileName).toBe(preview.suggestedFileName);
    expect(written.entryCount).toBe(14);
    expect(written.byteCount).toBeGreaterThan(0);
    expect(written.place).toContain(written.fileName);

    // The priority change answers the set's session snapshot.
    const session = (await transport("session_state")) as SessionStateDto;
    const afterPriority = (await transport("set_source_priority", {
      metric: "power",
      order: ["ble:11:22:33:44:55:66", "ble:aa:bb:cc:dd:ee:ff"]
    })) as SessionStateDto;
    expect(afterPriority).toEqual(session);
  });

  it("adds the Pair device state fixture sets (UI-33, BLE plan order 11)", async () => {
    const empty = createFixtureTransport("pair-empty");
    const emptyScan = (await empty("scan_devices", { timeoutMs: 12000 })) as ScanResultDto;
    expect(emptyScan.devices).toEqual([]);
    // The other answers stay the default set's.
    const emptyCaps = (await empty("capabilities")) as CapabilitiesDto;
    expect(emptyCaps).toEqual({ ble: true, ant: false, platform: "linux" });

    const noBle = createFixtureTransport("pair-no-ble");
    // UI-46: the capabilities-only pair state answers a `diagnostics` read
    // whose capability matrix carries `ble: notOnThisDevice` — the pair
    // surface reads the capability rows of that one read; the bare
    // `capabilities` probe still answers the default set (the shell boot
    // liveness probe states nothing).
    const diagnostics = (await noBle("diagnostics")) as DiagnosticsDto;
    expect(diagnostics.capabilities).toEqual([
      { row: "ble", state: "notOnThisDevice" },
      { row: "ant", state: "available" },
      { row: "backgroundRecording", state: "notOnThisDevice" },
      { row: "notifications", state: "allowed" },
      { row: "localNetwork", state: "allowed" }
    ]);
    expect(((await noBle("capabilities")) as CapabilitiesDto).ble).toBe(true);
    // The scan answer is still the default list (the screen never asks).
    expect(((await noBle("scan_devices")) as ScanResultDto).devices).toHaveLength(5);

    const failed = createFixtureTransport("pair-failed");
    await expect(failed("scan_devices", { timeoutMs: 12000 }).catch(toErrorDto)).resolves.toEqual(
      PAIR_SCAN_ERROR
    );
    // The other commands still answer the default set.
    expect(((await failed("devices_state")) as DevicesDto).devices).toHaveLength(3);

    const scanning = createFixtureTransport("pair-scanning");
    const pending = scanning("scan_devices", { timeoutMs: 12000 });
    const race = await Promise.race([
      pending.then(() => "resolved"),
      Promise.resolve("pending")
    ]);
    expect(race).toBe("pending");
    // `stop_scan` cancels the window: the pending scan answers what it saw so
    // far (an empty list here), like the core's stopped scan (ISSUE-235).
    await expect(scanning("stop_scan")).resolves.toBeNull();
    const stopped = (await pending) as { devices: unknown[] };
    expect(stopped.devices).toEqual([]);
    // A second stop with no scan open is still a plain ack.
    await expect(scanning("stop_scan")).resolves.toBeNull();

    // The failed Connect set (HR-Tracker, ISSUE-236): the default scan list,
    // `pair_device` rejected with the retryable connect error.
    const connectFailed = createFixtureTransport("pair-connect-failed");
    const connectScan = (await connectFailed("scan_devices", { timeoutMs: 12000 })) as ScanResultDto;
    expect(connectScan.devices).toHaveLength(5);
    await expect(connectFailed("pair_device", { deviceId: "ble:44:55:66:77:88:99" }).catch(toErrorDto)).resolves.toEqual(
      PAIR_CONNECT_ERROR
    );
    expect(PAIR_CONNECT_ERROR.retryable).toBe(false);
    expect(PAIR_CONNECT_ERROR.reason).toBe("deviceRejected");
    expect(PAIR_CONNECT_ERROR.copyKey).toBe("screens.pair.reason.deviceRejected");
    expect(PAIR_SCAN_ERROR.reason).toBe("unknown");
    expect(PAIR_SCAN_ERROR.copyKey).toBe("screens.pair.reason.unknown");

    // The delayed pairing set (ISSUE-272): `pair_device` stays pending for
    // PAIR_SLOW_MS and then answers the default devices, so the busy state is
    // reachable in the harness.
    vi.useFakeTimers();
    try {
      const waiting = createFixtureTransport("pair-waiting");
      const pendingPair = waiting("pair_device", { deviceId: "ble:11:22:33:44:55:66" });
      let settled = false;
      void pendingPair.then(() => {
        settled = true;
      });
      await Promise.resolve();
      expect(settled).toBe(false);
      await vi.advanceTimersByTimeAsync(PAIR_SLOW_MS - 1);
      expect(settled).toBe(false);
      await vi.advanceTimersByTimeAsync(1);
      const answer = (await pendingPair) as DevicesDto;
      expect(answer.devices).toHaveLength(3);
    } finally {
      vi.useRealTimers();
    }
  });

  it("adds the Devices screen fixture sets (UI-34, BLE plan order 12)", async () => {
    const empty = createFixtureTransport("devices-empty");
    const emptyState = (await empty("devices_state")) as DevicesDto;
    expect(emptyState.devices).toEqual([]);
    expect(emptyState.priorities.map((row) => row.metric)).toEqual([
      "power",
      "cadence",
      "heartRate",
      "speed"
    ]);
    expect(emptyState.priorities.every((row) => row.deviceIds.length === 0)).toBe(true);
    expect(
      emptyState.resolved.every((row) => row.deviceId === null && row.deviceName === null)
    ).toBe(true);
    // The other commands still answer the default set's fixture.
    expect(((await empty("capabilities")) as CapabilitiesDto).ble).toBe(true);
    expect(((await empty("forget_device", { deviceId: "x" })) as DevicesDto).devices).toHaveLength(3);

    const fault = createFixtureTransport("devices-fault");
    const faultState = (await fault("devices_state")) as DevicesDto;
    expect(faultState.devices).toHaveLength(4);
    const trainer = faultState.devices[0];
    expect(trainer?.line.name).toBe("Wahoo Kickr");
    expect(trainer?.line.control).toBe(false);
    expect(trainer?.line.missingCharacteristics).toEqual(["controlPoint"]);
    expect(trainer?.line.readOnlyReason).toBe("FTMS Control Point missing");
    expect(faultState.devices.map((row) => row.signal)).toEqual([
      "good",
      "fair",
      "unknown",
      "poor"
    ]);
    expect(faultState.devices.map((row) => row.kind)).toEqual([
      "trainer",
      "cyclingPower",
      "heartRate",
      "speedCadence"
    ]);
    expect(faultState.priorities.find((row) => row.metric === "power")?.deviceIds).toEqual([
      "ble:11:22:33:44:55:66",
      "ble:aa:bb:cc:dd:ee:ff"
    ]);
    expect(faultState.resolved.find((row) => row.metric === "power")?.deviceId).toBe(
      "ble:11:22:33:44:55:66"
    );
    expect((await fault("set_device_role", { deviceId: "x", role: "speed" })) as unknown[]).toHaveLength(3);
  });

  it("adds the v0.4 sync fixture answers (UI-36, RC-10, RC-11)", async () => {
    const transport = createFixtureTransport("default");

    const switches = (await transport("sync_switches")) as SyncSwitchesDto;
    expect(switches.destination).toBe("intervals");
    // Always the four rows in the RC-10 fixed order, `Ride upload` on in the
    // default fixture (the one switch row the screen shows, Q49 = a).
    expect(switches.switches.map((row) => row.kind)).toEqual([
      "metadata",
      "plannedWorkouts",
      "templateLibrary",
      "rideUpload"
    ]);
    expect(switches.switches.map((row) => row.enabled)).toEqual([false, false, false, true]);
    const written = (await transport("set_sync_switch", {
      kind: "metadata",
      enabled: true
    })) as SyncSwitchesDto;
    expect(written.switches).toHaveLength(4);

    const status = (await transport("sync_status")) as SyncStatusDto;
    expect(status.destination).toBe("intervals");
    expect(status.state).toBe("queued");
    expect(status.queuedCount).toBe(1);
    expect(status.queue.map((row) => row.state)).toEqual(["queued"]);
    expect(status.queue[0]?.rideId).toBe("ride-7f3a");
    expect(status.queue[0]?.nextAttemptAtEpochMs).toBe(1797445320000);
    // The credential record names the last four characters only — never the
    // key; `set_credential`'s answer is the same status record.
    expect(status.credential).toEqual({ saved: true, lastFour: "7f2a", state: "saved" });
    expect(Object.keys(status.credential).sort()).toEqual(["lastFour", "saved", "state"]);

    const afterNow = (await transport("sync_now")) as SyncStatusDto;
    expect(afterNow.state).toBe("queued");
    const afterCredential = (await transport("set_credential", {
      apiKey: "dummy-key-not-in-any-answer"
    })) as SyncStatusDto;
    // #455: the harness keeps the last four characters of what was typed on
    // the record (never the key itself), the way the core's `set_credential`
    // answers its freshly read status.
    expect(afterCredential.credential.lastFour).toHaveLength(4);
    expect(afterCredential.credential.saved).toBe(true);
    expect(afterCredential.credential.state).toBe("saved");
    expect(JSON.stringify(afterCredential)).not.toContain("apiKey");
    expect(JSON.stringify(afterCredential)).not.toContain("dummy-key");
    const afterRepair = (await transport("repair_ride", { rideId: "ride-7f3a" })) as SyncStatusDto;
    expect(afterRepair.destination).toBe("intervals");
    const afterResolve = (await transport("resolve_conflict", {
      rideId: "ride-7f3a",
      choice: "keepLocal"
    })) as SyncStatusDto;
    expect(afterResolve.queue).toHaveLength(1);
    // `Disconnect` (UI-41, Q42 = a): the credential record is cleared, all four
    // switches are off, the queue row and its count stay.
    const afterDisconnect = (await transport("disconnect")) as SyncStatusDto;
    expect(afterDisconnect.credential).toEqual({ saved: false, lastFour: null, state: "none" });
    expect(afterDisconnect.switches.switches.map((row) => row.enabled)).toEqual([
      false,
      false,
      false,
      false
    ]);
    expect(afterDisconnect.switches.destination).toBe("intervals");
    expect(afterDisconnect.queuedCount).toBe(1);
    expect(afterDisconnect.queue.map((row) => row.rideId)).toEqual(["ride-7f3a"]);
    // The answer is a fresh copy per call: the set's own record stays saved
    // (issue 344: the harness remembers the confirmed Disconnect for the next
    // `sync_status` read only — saving a key again clears that memory).
    expect((((await transport("sync_status")) as SyncStatusDto).credential).state).toBe("none");
    const reconnected = (await transport("set_credential", {
      apiKey: "dummy-key"
    })) as SyncStatusDto;
    expect(reconnected.credential.state).toBe("saved");
    expect((((await transport("sync_status")) as SyncStatusDto).credential).state).toBe("saved");
    // A fresh transport of the same set is untouched by the other instance.
    expect(
      (((await createFixtureTransport("default")("sync_status")) as SyncStatusDto).credential).state
    ).toBe("saved");

    const audit = (await transport("sync_audit", { rideId: null })) as SyncAuditDto;
    expect(audit.totalCount).toBe(2);
    expect(audit.entries.map((entry) => entry.actor)).toEqual(["automatic", "manual"]);
    expect(audit.entries.map((entry) => entry.outcome)).toEqual(["uploaded", "repaired"]);
    expect(audit.entries[0]?.atEpochMs).toBe(1797445260000);
    const rideAudit = (await transport("sync_audit", { rideId: "ride-7f3a" })) as SyncAuditDto;
    expect(rideAudit.entries).toHaveLength(2);

    const conflict = (await transport("sync_conflict", { rideId: "ride-7f3a" })) as SyncConflictDto;
    expect(conflict.rideId).toBe("ride-7f3a");
    expect(conflict.reason).toBe("remoteEdited");
    expect(conflict.fields).toEqual([
      { field: "name", localValue: "Sweet Spot 60", remoteValue: "Sweet Spot" }
    ]);

    // No fixture file carries key material: `test-key-not-real` is the
    // contract golden's dummy input and must never reach a fixture.
    for (const name of [
      "sync-switches",
      "sync-status",
      "sync-status-rejected",
      "sync-audit",
      "sync-conflict"
    ]) {
      const raw = readFileSync(
        resolve(process.cwd(), `tests/fixtures/${name}.json`),
        "utf8"
      );
      expect(raw, name).not.toMatch(/apiKey|api_key|test-key|dummy-key/);
    }
  });

  it("adds the credential-rejected sync fixture set (UI-38, DSN-07)", async () => {
    const transport = createFixtureTransport("sync-rejected");

    const status = (await transport("sync_status")) as SyncStatusDto;
    expect(status.credential).toEqual({ saved: true, lastFour: "7f2a", state: "rejected" });
    expect(status.state).toBe("failed");
    expect(status.queue.map((row) => row.state)).toEqual(["failed"]);
    expect(status.queue[0]?.httpStatus).toBe(401);

    // Replacing the key answers the saved status; no answer carries key material.
    const saved = (await transport("set_credential", {
      destination: "intervals",
      apiKey: "new-key-1234"
    })) as SyncStatusDto;
    expect(saved.credential).toEqual({ saved: true, lastFour: "1234", state: "saved" });
    expect(JSON.stringify(saved)).not.toContain("apiKey");
    expect(JSON.stringify(saved)).not.toContain("new-key-1234");
  });

  it("adds the Disconnect answer to the sync sets (UI-41, Q42 = a)", async () => {
    const sheets = createFixtureTransport("sync-sheets");
    const status = (await sheets("sync_status")) as SyncStatusDto;
    expect(status.queuedCount).toBe(3);
    const after = (await sheets("disconnect")) as SyncStatusDto;
    // The key is gone and the switches are off; the two queue rows and the two
    // counts stay exactly as the set's status carries them.
    expect(after.credential).toEqual({ saved: false, lastFour: null, state: "none" });
    expect(after.switches.switches.every((row) => row.enabled === false)).toBe(true);
    expect(after.queuedCount).toBe(3);
    expect(after.conflictCount).toBe(1);
    expect(after.queue.map((row) => row.rideId)).toEqual(["ride-7f3a", "ride-9c2b"]);

    const rejected = createFixtureTransport("sync-rejected");
    const afterRejected = (await rejected("disconnect")) as SyncStatusDto;
    expect(afterRejected.credential.state).toBe("none");
    expect(afterRejected.queue.map((row) => row.httpStatus)).toEqual([401]);
  });

  it("adds the unfinished fixture set (issue 462 finding 11): the waiting ride id clears after start_fresh", async () => {
    setTransport(createFixtureTransport("unfinished"));
    const home = await homeState();
    expect(home.unfinishedRideId).toBe("ride-2026-12-15-01");
    expect(home.canFreeRide).toBe(false);

    await startFresh();
    const after = await homeState();
    expect(after.unfinishedRideId).toBeNull();
    expect(after.canFreeRide).toBe(true);

    expect(fixtureUnfinishedRideId(null)).toBeNull();
    expect(fixtureUnfinishedRideId({ unfinishedRideId: "" })).toBeNull();
    expect(fixtureUnfinishedRideId({ unfinishedRideId: "r1" })).toBe("r1");

    // The default set never carries one.
    setTransport(createFixtureTransport("default"));
    expect((await homeState()).unfinishedRideId).toBeNull();
  });

  it("rejects a command without a fixture as a non-retryable ErrorDto", async () => {
    const transport = createFixtureTransport("default");
    await expect(transport("no_such_command").catch(toErrorDto)).resolves.toEqual({
      message: "no fixture for command: no_such_command",
      retryable: false
    });
  });

  it("hands out a fresh copy so a screen cannot poison the next poll", async () => {
    const transport = createFixtureTransport("default");
    const first = (await transport("session_state")) as SessionStateDto;
    first.state = "idle";
    const second = (await transport("session_state")) as SessionStateDto;
    expect(second.state).toBe("running");
  });

  it("refuses an unknown fixture set", () => {
    expect(() => createFixtureTransport("nope")).toThrow(/unknown fixture: nope/);
  });

  it("is never the default transport", async () => {
    createFixtureTransport("default");
    await expect(capabilities().catch(toErrorDto)).resolves.toEqual({
      message: "not running inside the shell",
      retryable: false
    });
  });
});

describe("the per-provider sync credentials (issue 455)", () => {
  it("saves one provider's key, probes it and disconnects it without touching the others", async () => {
    const transport = createFixtureTransport("default");
    const before = (await transport("sync_status")) as SyncStatusDto;
    expect(before.destinations.map((row) => row.destination)).toEqual(["intervals", "strava"]);
    expect(before.garminImport?.credential.state).toBe("saved");

    // `set_credential { destination, apiKey }` stores that provider's record
    // only; the last four characters are kept, never the key.
    const stravaSaved = (await transport("set_credential", {
      destination: "strava",
      apiKey: "strava-token-9f3c"
    })) as SyncStatusDto;
    const stravaRow = stravaSaved.destinations.find((row) => row.destination === "strava");
    expect(stravaRow?.credential).toEqual({ saved: true, lastFour: "9f3c", state: "saved" });
    expect(stravaSaved.credential).toEqual(before.credential);
    expect(stravaSaved.garminImport?.credential).toEqual(before.garminImport?.credential);
    expect(JSON.stringify(stravaSaved)).not.toContain("strava-token-9f3c");

    // `probe_credential { destination }` answers the set's outcome against the
    // status the command starts from; the harness remembers the state.
    const probe = (await transport("probe_credential", { destination: "strava" })) as SyncProbeDto;
    expect(probe.outcome).toBe("accepted");
    expect(
      probe.status.destinations.find((row) => row.destination === "strava")?.credential.state
    ).toBe("saved");

    // `disconnect { destination }` removes one provider's credential only.
    const stravaCleared = (await transport("disconnect", {
      destination: "strava"
    })) as SyncStatusDto;
    expect(
      stravaCleared.destinations.find((row) => row.destination === "strava")?.credential
    ).toEqual({ saved: false, lastFour: null, state: "none" });
    expect(stravaCleared.credential.state).toBe("saved");
    const reread = (await transport("sync_status")) as SyncStatusDto;
    expect(reread.destinations[1]?.credential.state).toBe("none");

    // The Garmin Connect record lives on the import record.
    const garminCleared = (await transport("disconnect", {
      destination: "garmin"
    })) as SyncStatusDto;
    expect(garminCleared.garminImport?.credential).toEqual({
      saved: false,
      lastFour: null,
      state: "none"
    });
    expect(garminCleared.credential.state).toBe("saved");
    // Intervals.icu's own disconnect still clears its key and its switches.
    const intervalsCleared = (await transport("disconnect", {
      destination: "intervals"
    })) as SyncStatusDto;
    expect(intervalsCleared.credential).toEqual({ saved: false, lastFour: null, state: "none" });
    expect(intervalsCleared.switches.switches.every((row) => row.enabled === false)).toBe(true);
  });

  it("marks a provider rejected when the set's probe answers a 401", async () => {
    const transport = createFixtureTransport("sync-rejected");
    const probe = (await transport("probe_credential", { destination: "garmin" })) as SyncProbeDto;
    expect(probe.outcome).toBe("rejected");
    expect(probe.httpStatus).toBe(401);
    expect(probe.status.garminImport?.credential).toEqual({
      saved: true,
      lastFour: null,
      state: "rejected"
    });
    // An unknown destination word falls back to Intervals.icu (the harness
    // mirrors the core loosely; the core refuses the word).
    const fallback = (await transport("probe_credential", {
      destination: "whoop"
    })) as SyncProbeDto;
    expect(fallback.outcome).toBe("rejected");
    expect(fallback.status.credential.state).toBe("rejected");
  });

  it("answers a missing destination word and a missing key with the Intervals.icu defaults", async () => {
    const transport = createFixtureTransport("default");
    const saved = (await transport("set_credential")) as SyncStatusDto;
    expect(saved.credential.saved).toBe(true);
    expect(saved.credential.state).toBe("saved");
    const probe = (await transport("probe_credential")) as SyncProbeDto;
    expect(probe.outcome).toBe("accepted");
    expect(probe.status.credential.state).toBe("saved");
  });
});

describe("contention fixture set (issue 553)", () => {
  it("carries two devices with contention `noAnswer` on the Devices, Home and pre-ride reads", async () => {
    const transport = createFixtureTransport("contention");
    const devices = (await transport("devices_state")) as DevicesDto;
    expect(devices.devices.map((row) => row.line.contention)).toEqual(["noAnswer", "noAnswer"]);
    const home = (await transport("home_state")) as HomeDto;
    expect(home.devices.map((line) => line.contention)).toEqual(["noAnswer", "noAnswer"]);
    const preRide = (await transport("pre_ride_check")) as PreRideDto;
    expect(preRide.devices.map((line) => line.contention)).toEqual(["noAnswer", "noAnswer"]);
  });
});

describe("mirrored ride fixture set (issue 695)", () => {
  it("applies a forwarded control to the session ride block and answers the mirrored DTO", async () => {
    const transport = createFixtureTransport("cluster-mirror-ride");
    const initial = (await transport("cluster_state")) as ClusterStateDto;
    expect(initial.session?.ride?.phase).toBe("running");

    const paused = (await transport("pause")) as SessionStateDto;
    expect(paused.paused).toBe(true);
    const afterPause = (await transport("cluster_state")) as ClusterStateDto;
    expect(afterPause.session?.ride?.phase).toBe("paused");

    const resumed = (await transport("resume")) as SessionStateDto;
    expect(resumed.paused).toBe(false);
    const next = (await transport("next_block")) as SessionStateDto;
    expect(next.blockIndex).toBe(6);
    const scaled = (await transport("step_scale", { delta: 1 })) as SessionStateDto;
    expect(scaled.scalePercent).toBe(101);
    const scaledMissing = (await transport("step_scale")) as SessionStateDto;
    expect(scaledMissing.scalePercent).toBe(101);
    const sim = (await transport("set_control_mode", { mode: "sim" })) as SessionStateDto;
    expect(sim.controlMode).toBe("sim");
    const erg = (await transport("set_control_mode")) as SessionStateDto;
    expect(erg.controlMode).toBe("erg");

    const summary = (await transport("finish_ride")) as SummaryDto;
    expect(summary.durationMs).toBeGreaterThan(0);
    const afterFinish = (await transport("cluster_state")) as ClusterStateDto;
    expect(afterFinish.session?.ride?.phase).toBe("finished");
  });

  it("leaves the other fixture sets to the table (no ride block)", async () => {
    const plain = createFixtureTransport("default");
    const session = (await plain("session_state")) as SessionStateDto;
    expect(session.state).toBe("running");
    const cluster = (await plain("cluster_state")) as ClusterStateDto;
    expect(cluster.session?.ride).toBeNull();
    // A command that is not a ride control falls through the mirror handler.
    const mirror = createFixtureTransport("cluster-mirror-ride");
    const capabilities = (await mirror("capabilities")) as CapabilitiesDto;
    expect(capabilities.platform).toBe("linux");
  });
});
