// Fixture transport (UI-06) — answers every wrapper of ipc.ts from the JSON
// fixtures in ui/tests/fixtures/, for the `?fixture=…` dev harness, the
// Playwright smoke spec (PW-01) and DOM tests.
//
// It is never the default transport: the app shell installs it only when a
// fixture set is explicitly selected (`<sb-app-shell fixture="default">`,
// which main.ts fills from `?fixture=default`), and setTransport(null)
// restores the Tauri bridge when the shell disconnects.
//
// One fixture set maps a Tauri command name to the DTO its wrapper returns.
// A command the set does not cover rejects with an ErrorDto, so a screen that
// calls a wrapper the fixtures lack fails loudly instead of hanging; and each
// call hands out a fresh copy, so a screen that mutates a DTO cannot poison
// the next poll.

import capabilitiesFixture from "../../tests/fixtures/capabilities.json";
import backupPreviewFixture from "../../tests/fixtures/backup-preview.json";
import backupResultFixture from "../../tests/fixtures/backup-result.json";
import restorePreviewFixture from "../../tests/fixtures/restore-preview.json";
import restoreResultFixture from "../../tests/fixtures/restore-result.json";
import athleteSettingsFixture from "../../tests/fixtures/athlete-settings.json";
import chooseWorkoutFixture from "../../tests/fixtures/choose-workout.json";
import connectionLogPreviewFixture from "../../tests/fixtures/connection-log-preview.json";
import diagnosticsFixture from "../../tests/fixtures/diagnostics.json";
import diagnosticsNoBleFixture from "../../tests/fixtures/diagnostics-no-ble.json";
import diagnosticsReportFixture from "../../tests/fixtures/diagnostics-report.json";
import diagnosticsReportTextFixture from "../../tests/fixtures/diagnostics-report-text.json";
import errorReportsFixture from "../../tests/fixtures/error-reports.json";
import errorReportExportFixture from "../../tests/fixtures/error-report-export.json";
import deleteExpiredRidesFixture from "../../tests/fixtures/delete-expired-rides.json";
import deleteRideFixture from "../../tests/fixtures/delete-ride.json";
import deviceReadingsFixture from "../../tests/fixtures/device-readings.json";
import deviceReadingsEmptyFixture from "../../tests/fixtures/device-readings-empty.json";
import deviceReadingsFaultFixture from "../../tests/fixtures/device-readings-fault.json";
import deviceReadingsStaleFixture from "../../tests/fixtures/device-readings-stale.json";
import devicesStateFixture from "../../tests/fixtures/devices-state.json";
import devicesContentionFixture from "../../tests/fixtures/devices-contention.json";
import devicesConnectingFixture from "../../tests/fixtures/devices-connecting.json";
import devicesEmptyFixture from "../../tests/fixtures/devices-empty.json";
import devicesFaultFixture from "../../tests/fixtures/devices-fault.json";
import devicesRolesFixture from "../../tests/fixtures/devices-roles.json";
import duplicateCandidatesFixture from "../../tests/fixtures/duplicate-candidates.json";
import estimateMaxHrFixture from "../../tests/fixtures/estimate-max-hr.json";
import exportPreviewFixture from "../../tests/fixtures/export-preview.json";
import exportResultFixture from "../../tests/fixtures/export-result.json";
import historyFixture from "../../tests/fixtures/history.json";
import homeStateFixture from "../../tests/fixtures/home-state.json";
import homeStateContentionFixture from "../../tests/fixtures/home-state-contention.json";
import homeStateUnfinishedFixture from "../../tests/fixtures/home-state-unfinished.json";
import mergeRidesFixture from "../../tests/fixtures/merge-rides.json";
import preRideCheckFixture from "../../tests/fixtures/pre-ride-check.json";
import preRideCheckContentionFixture from "../../tests/fixtures/pre-ride-check-contention.json";
import restoreStarterWorkoutsFixture from "../../tests/fixtures/restore-starter-workouts.json";
import retentionPreviewFixture from "../../tests/fixtures/retention-preview.json";
import retentionStateFixture from "../../tests/fixtures/retention-state.json";
import rideDetailFixture from "../../tests/fixtures/ride-detail.json";
import saveMaxHrFixture from "../../tests/fixtures/save-max-hr.json";
import saveRetentionPolicyFixture from "../../tests/fixtures/save-retention-policy.json";
import saveSettingsFixture from "../../tests/fixtures/save-settings.json";
import scanResultFixture from "../../tests/fixtures/scan-result.json";
import scanResultEmptyFixture from "../../tests/fixtures/scan-result-empty.json";
import sessionStateFixture from "../../tests/fixtures/session-state.json";
import sessionStateDenseFixture from "../../tests/fixtures/session-state-dense.json";
import sessionStateFreeFixture from "../../tests/fixtures/session-state-free.json";
import sessionStateHrStaleFixture from "../../tests/fixtures/session-state-hr-stale.json";
import sessionStateNoticeFixture from "../../tests/fixtures/session-state-notice.json";
import sessionStateOvertimeFixture from "../../tests/fixtures/session-state-overtime.json";
import sessionStatePausedFixture from "../../tests/fixtures/session-state-paused.json";
import sessionStateRampFixture from "../../tests/fixtures/session-state-ramp.json";
import sessionStateResumingFixture from "../../tests/fixtures/session-state-resuming.json";
import sessionStateSimFixture from "../../tests/fixtures/session-state-sim.json";
import sessionStateSimNoticeFixture from "../../tests/fixtures/session-state-sim-notice.json";
import sessionStateStandingFixture from "../../tests/fixtures/session-state-standing.json";
import sessionStateTonesFixture from "../../tests/fixtures/session-state-tones.json";
import setRepeatsFixture from "../../tests/fixtures/set-repeats.json";
import setupStateFixture from "../../tests/fixtures/setup-state.json";
import setupStateFirstRunFixture from "../../tests/fixtures/setup-state-first-run.json";
import setupStateRowsFixture from "../../tests/fixtures/setup-state-rows.json";
import summaryFixture from "../../tests/fixtures/summary.json";
import syncAuditFixture from "../../tests/fixtures/sync-audit.json";
import syncAuditFullFixture from "../../tests/fixtures/sync-audit-full.json";
import syncAuditPreviewFixture from "../../tests/fixtures/sync-audit-preview.json";
import syncAuditPreviewFullFixture from "../../tests/fixtures/sync-audit-preview-full.json";
import rideDetailSyncedFixture from "../../tests/fixtures/ride-detail-synced.json";
import summarySyncedFixture from "../../tests/fixtures/summary-synced.json";
import historySyncedFixture from "../../tests/fixtures/history-synced.json";
import syncConflictFixture from "../../tests/fixtures/sync-conflict.json";
import syncProbeFixture from "../../tests/fixtures/sync-probe.json";
import syncProbeRejectedFixture from "../../tests/fixtures/sync-probe-rejected.json";
import syncStatusFixture from "../../tests/fixtures/sync-status.json";
import syncStatusRejectedFixture from "../../tests/fixtures/sync-status-rejected.json";
import syncStatusSheetsFixture from "../../tests/fixtures/sync-status-sheets.json";
import syncStatusClusterFixture from "../../tests/fixtures/sync-status-cluster.json";
import syncSwitchesFixture from "../../tests/fixtures/sync-switches.json";
import clusterStateFixture from "../../tests/fixtures/cluster-state.json";
import clusterStateEmptyFixture from "../../tests/fixtures/cluster-state-empty.json";
import clusterStatePairingFixture from "../../tests/fixtures/cluster-state-pairing.json";
import clusterStateWrongCodeFixture from "../../tests/fixtures/cluster-state-wrong-code.json";
import clusterStateConnectedFixture from "../../tests/fixtures/cluster-state-connected.json";
import clusterStateReplicationFixture from "../../tests/fixtures/cluster-state-replication.json";
import clusterStateRefusedFixture from "../../tests/fixtures/cluster-state-refused.json";
import clusterStateMirrorFixture from "../../tests/fixtures/cluster-state-mirror.json";
import clusterStateReconnectingFixture from "../../tests/fixtures/cluster-state-reconnecting.json";
import clusterStateRecordOnlyFixture from "../../tests/fixtures/cluster-state-record-only.json";
import clusterStatePairedOnlyFixture from "../../tests/fixtures/cluster-state-paired-only.json";
import clusterStateNonmemberFixture from "../../tests/fixtures/cluster-state-nonmember.json";
// Issue 695: the mirrored workout read (`session.ride`) — a running, paused
// and finished ride on LP-XPS 15 beside the Mirrored Pixel 8, and the same
// ride hosted by this member (Main).
import clusterStateMirrorRideFixture from "../../tests/fixtures/cluster-state-mirror-ride.json";
import clusterStateMirrorRidePausedFixture from "../../tests/fixtures/cluster-state-mirror-ride-paused.json";
import clusterStateMirrorRideFinishedFixture from "../../tests/fixtures/cluster-state-mirror-ride-finished.json";
import clusterStateMainRideFixture from "../../tests/fixtures/cluster-state-main-ride.json";
import workoutLibraryFixture from "../../tests/fixtures/workout-library.json";
import workoutLibraryImportedFixture from "../../tests/fixtures/workout-library-imported.json";
import workoutImportRunFixture from "../../tests/fixtures/workout-import-run.json";
import workoutImportRefusalFixture from "../../tests/fixtures/workout-import-refusal.json";
import { errorFromDto } from "../ipc";
import { mirrorSessionDto } from "../screens/workout/mirror";
import type { AthleteSettingsDto, AthleteValuesDto, ClusterStateDto, DeviceLineDto, ErrorDto, FieldMappingDto, GoControlMode, HistoryDto, HistoryQueryDto, HistoryRideDto, HomeDto, LiveReadoutDto, RetentionPolicyDto, SaveSettingsAnswerDto, SessionStateDto, SetupAthleteDto, SetupDto, SetupPermissionRowDto, SyncProbeDto, SyncStatusDto, Transport } from "../ipc";

/**
 * The fixture sets a `?fixture=` value may name. The four `pair-*` sets
 * (UI-33) make the Pair device states reachable through the harness:
 * `pair-empty` answers an empty scan (nothing found), `pair-failed` rejects
 * `scan_devices` (failed), `pair-no-ble` answers a `diagnostics` capability
 * matrix with `ble: notOnThisDevice` (capabilities-only state, never a scan)
 * and `pair-scanning` keeps the scan
 * open until `stop_scan` cancels it (the scanning state with its progress
 * line, ISSUE-235). `pair-connect-failed` (HR-Tracker, ISSUE-236) rejects
 * `pair_device`, so the failed `Connect` of the remembered Garmin strap (with
 * the secure-connection hint) is reachable. `pair-waiting` delays
 * `pair_device` (ISSUE-272), so the busy tile/sheet spinner and the
 * responsive window are reachable through the harness.
 */
/**
 * The idle local session read of a Mirrored member (issue 695): this device
 * runs no ride of its own, its workout screen renders `cluster_state.session
 * .ride` instead — the same idle snapshot the core answers on a device that
 * did not start the cluster ride.
 */
const mirrorIdleSession: SessionStateDto = {
  ...(structuredClone(sessionStateFixture) as unknown as SessionStateDto),
  state: "idle",
  paused: false,
  inLeadIn: false,
  rideId: null,
  workoutId: null,
  name: null,
  description: null,
  plan: null,
  repeat: null,
  targetW: null,
  writtenTargetW: null,
  setpoint: "idle",
  enforcing: false,
  samples: 0,
  live: null
};

export const FIXTURE_SETS = [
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
  // Issue 553: two devices carrying `contention: "noAnswer"` on Devices, Home
  // and the pre-ride check, so the one page-level contention hint is
  // reachable in the browser harness (`?fixture=contention`).
  "contention",
  "error",
  "sync-rejected",
  "synced",
  "sync-sheets",
  // The cluster link state (SYNC-16, CLU-23): this device does not hold the
  // Intervals.icu key — the row reads `Connected through cluster · Pixel 8`.
  "sync-cluster",
  "backup-newer",
  "first-run",
  "setup-rows",
  "imported",
  // Cluster-Sync-MVP (DSN-10/DSN-13 screen states): the default cluster
  // surface, the empty WLAN, a running pairing code, the paired list with one
  // connected and one not-reachable device, and the refused list.
  "cluster",
  "cluster-empty",
  "cluster-pairing",
  // Issue 515: the admitting dialog with a `wrong code` outcome under the code
  // (remaining attempts), reachable at `?route=cluster&fixture=cluster-wrong-code`.
  "cluster-wrong-code",
  "cluster-connected",
  // CLU-23: the replication states that are not on the connected set —
  // `pending` with a count on Pixel 8 and `blocked` with no convergence yet
  // on Tab S6 (`?route=cluster&fixture=cluster-replication`).
  "cluster-replication",
  "cluster-refused",
  // Issue 499: the empty WLAN while the always-on discovery look runs (issue
  // 509), so the `NEARBY` scanning line (shared ring + `Scanning`) is reachable
  // in the browser harness (`?route=cluster&fixture=cluster-scanning`).
  "cluster-scanning",
  // Issue 493 (v0.1.23 finding): a cluster start refused for want of the
  // Android local-network permission, so the Cluster error state's jump to the
  // Setup permission rows is reachable (`?route=cluster&fixture=cluster-permission`).
  "cluster-permission",
  // Cluster-Session CS-14 (CLU-10/12/19, NFR-50/55): the ride's cluster states
  // — a Mirrored member of a pair (`cluster-mirror`), the drop rule with a lost
  // trainer (`cluster-reconnecting`), the record-only inventory
  // (`cluster-record-only`), a cluster notice queued behind a standing core
  // notice (`cluster-queued`) and the resolved notice (`cluster-resolved`).
  "cluster-mirror",
  "cluster-reconnecting",
  "cluster-record-only",
  // Issue 668 (design comment §8): the live Pixel capture (`cluster-paired-only`)
  // and a paired non-member beside a formed session (`cluster-nonmember`).
  "cluster-paired-only",
  "cluster-nonmember",
  "cluster-queued",
  "cluster-resolved",
  // Issue 695 (CLU-08/09/10/13): the mirrored workout read of the session
  // document — a running, paused and finished ride hosted by LP-XPS 15 on the
  // Mirrored Pixel 8, and the same ride hosted by the Main itself.
  "cluster-mirror-ride",
  "cluster-mirror-ride-paused",
  "cluster-mirror-ride-finished",
  "cluster-main-ride",
  // issue 462 finding 11 (DATA-01): a ride a crash left unfinished is waiting —
  // `home_state` carries `unfinishedRideId` and `canFreeRide: false`, and the
  // harness clears the marker once `resume_unfinished_ride` or `start_fresh`
  // ran so the gate screens let the athlete through again.
  "unfinished"
] as const;

export type FixtureSetName = (typeof FIXTURE_SETS)[number];

/** The path the fixture save dialog "returns" (Q32 = c: a chosen path). */
const EXPORT_DESTINATION_FIXTURE =
  "/home/athlete/Downloads/2026-12-16_1800_sweet-spot-60.fit";

/**
 * The path the fixture backup open dialog "returns" (UI-44, DATA-10): the
 * document the restore flow previews and restores in the harness — the same
 * name the `backup_preview` fixture suggests.
 */
const BACKUP_SOURCE_FIXTURE =
  "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json";

/**
 * The `backup-newer` set's rejected `restore_preview` (UI-44, DATA-10): the
 * BE-73 refusal of a document whose `format_version` is newer than this app
 * reads — its message names the found and the supported version, and the
 * store stays untouched. The `?route=settings&fixture=backup-newer` harness
 * and the e2e use it to reach the refusal state in a real browser.
 */
export const BACKUP_NEWER_ERROR: ErrorDto = {
  message:
    "backup format version 3 is not supported by this app (it reads format version 2) — update the app if the file is newer",
  retryable: false
};

/**
 * The role-refusal sentences of the harness (`devices-roles`, issue 554): the
 * core's `sb_domain::RoleRefusal` words and their athlete sentences, mirrored
 * for the fixture transport so a refused `set_device_role` carries the same
 * `reason` / `copyKey` shape the shell answers.
 */
const ROLE_REFUSAL_SENTENCE = {
  controlHeld: "Another device now holds Control. Choose another role.",
  controlKept: "The control trainer keeps Control while it is connected.",
  metricMissing: "This device does not measure that metric.",
  notControllable: "This device cannot take Control — it has no Control Point.",
  unknown: "The role could not be changed."
} as const;

/** One word of the role-refusal vocabulary the harness can answer. */
type RoleRefusalWord = keyof typeof ROLE_REFUSAL_SENTENCE;

/**
 * The `set_device_role` answer (UI-32; BE-16): the device lines of the
 * [`devicesStateFixture`] — the built-in answer shape the Devices surface
 * (UI-34) re-reads with `devices_state` after a role change.
 */
const DEVICE_LINE_FIXTURE: DeviceLineDto[] = devicesStateFixture.devices.map((row) => row.line);

/**
 * The `export_connection_log` answer (UI-32; RC-09): the preview's log is
 * written to the Downloads path the fixture save dialog returns. The fixture
 * cannot advance state — the preview fixture is the one connection log.
 */
const CONNECTION_LOG_EXPORT_FIXTURE = {
  format: connectionLogPreviewFixture.format,
  fileName: connectionLogPreviewFixture.suggestedFileName,
  byteCount: 2214,
  entryCount: connectionLogPreviewFixture.entryCount,
  place: `/home/athlete/Downloads/${connectionLogPreviewFixture.suggestedFileName}`
};

/**
 * The `export_sync_audit` answer (UI-39, SYNC-07): the audit log is written
 * to the Downloads path the fixture save dialog returns. The static fixture
 * cannot advance state — the preview fixture names the one export.
 */
const SYNC_AUDIT_EXPORT_FIXTURE = {
  fileName: syncAuditPreviewFixture.suggestedFileName,
  byteCount: 1487,
  entryCount: syncAuditPreviewFixture.entryCount,
  place: `/home/athlete/Downloads/${syncAuditPreviewFixture.suggestedFileName}`
};

/**
 * The `disconnect` answer (UI-41, Q42 = a, SYNC-16): `Disconnect` deletes the
 * stored key and returns all four switches to off; every queue row, the queue
 * counts and every ride stay (Q42 = a). The fixture transport derives it from
 * the set's own status so the harness shows the cleared credential record
 * (`none`) and the off switches behind the closed sheet.
 */
export function disconnectedStatusAnswer(status: SyncStatusDto): SyncStatusDto {
  const next = structuredClone(status) as SyncStatusDto;
  next.credential = { saved: false, lastFour: null, state: "none" };
  // The cluster link record goes unowned on Disconnect (SYNC-16, plan §10.5:
  // `unowned` is a payload, not a tombstone), so the row keeps no owner name
  // and offers a plain `Save key` again instead of the cluster line.
  const row = next.destinations?.find((entry) => entry.destination === "intervals");
  if (row !== undefined && row.link !== undefined && row.link !== null) {
    row.credential = { saved: false, lastFour: null, state: "none" };
    row.link = {
      ownerDeviceId: null,
      ownerDeviceName: null,
      connectedThroughCluster: false,
      ownedHere: false,
      canConnectHere: true
    };
  }
  next.switches = {
    destination: next.switches.destination,
    switches: next.switches.switches.map((row) => ({ ...row, enabled: false }))
  };
  return next;
}

const DEFAULT_TABLE: Readonly<Record<string, unknown>> = {
  capabilities: capabilitiesFixture,
  home_state: homeStateFixture,
  session_state: sessionStateFixture,
  workout_library: workoutLibraryFixture,
  // The Settings `Restore starter workouts` answer (UI-42, WKT-25, BE-74):
  // `added` / `kept` are starter template ids; the screen shows their lengths.
  restore_starter_workouts: restoreStarterWorkoutsFixture,
  // The library import run (SYNC-17, UI-50): one clean `import_workouts_now`
  // answer — the `imported` set answers with refusals instead.
  import_workouts_now: workoutImportRunFixture,
  // The backup and restore flow (UI-44, DATA-10, BE-73): the core's suggested
  // backup file name, the written backup state, the facts of a chosen document
  // and the restore report, plus the path the fixture open dialog returns. The
  // static answers cannot advance state — DOM tests install their own
  // transport for the failure paths, the e2e only walks the happy path and
  // the `backup-newer` set's refusal.
  backup_preview: backupPreviewFixture,
  pick_backup_file: BACKUP_SOURCE_FIXTURE,
  backup_store: backupResultFixture,
  restore_preview: restorePreviewFixture,
  restore_backup: restoreResultFixture,
  choose_workout: chooseWorkoutFixture,
  set_repeats: setRepeatsFixture,
  pre_ride_check: preRideCheckFixture,
  // The answer of the laptop L02 / Setup / Settings FTP save (UI-19, issue
  // 461): the rebuilt athlete settings read at 230 W and the rebuilt
  // pre-ride check of the selected plan at 230 W.
  save_settings: saveSettingsFixture,
  ride_summary: summaryFixture,
  // The v0.2 read and data-action commands (UI-24, RC-04 … RC-07): the
  // history read, the ride detail, the export preview/write (and the path an
  // OS save dialog would return), the athlete settings with max HR
  // save/estimate, duplicates/merge and retention/delete. The static answers
  // cannot advance state — DOM tests install their own transport for that.
  ride_history: historyFixture,
  ride_detail: rideDetailFixture,
  export_preview: exportPreviewFixture,
  pick_export_destination: EXPORT_DESTINATION_FIXTURE,
  export_ride: exportResultFixture,
  athlete_settings: athleteSettingsFixture,
  save_max_hr: saveMaxHrFixture,
  estimate_max_hr: estimateMaxHrFixture,
  duplicate_candidates: duplicateCandidatesFixture,
  merge_rides: mergeRidesFixture,
  retention_state: retentionStateFixture,
  retention_preview: retentionPreviewFixture,
  save_retention_policy: saveRetentionPolicyFixture,
  delete_ride: deleteRideFixture,
  delete_expired_rides: deleteExpiredRidesFixture,
  // The v0.3 device surface (UI-32; RC-08, RC-09, BE-48 … BE-51): the
  // devices read, the scan list, pair/forget (the static rebuilt DevicesDto
  // — the harness does not advance state), the role change (the device lines
  // of the devices read), the connection-log preview and the export answer.
  devices_state: devicesStateFixture,
  // The live-values read (ISSUE-238): the default Devices answer carries
  // fresh trainer power/cadence, the resolved power meter, a stale heart
  // rate (`18 s`), an absent speed and the written ERG target.
  device_readings: deviceReadingsFixture,
  scan_devices: scanResultFixture,
  // The scan cancel (ISSUE-235): a stateless ack; `pair-scanning` special-
  // cases it below to also answer the pending scan.
  stop_scan: null,
  // The screen-awake flag (BE-102, PLT-22): a stateless ack — the workout
  // screen holds the display awake while mounted and the command answers ().
  set_screen_awake: null,
  // The laptop ride's fullscreen toggle (issue 658): a stateless ack — the
  // dev harness has no desktop window to make fullscreen, so the button's
  // local state is the whole effect here (the core's phone refusal stays in
  // the shell tests).
  set_fullscreen: null,
  // The Android system back on the root route (issue 437): a stateless ack —
  // the fixture harness has no Android activity to finish.
  leave_app: null,
  pair_device: devicesStateFixture,
  forget_device: devicesStateFixture,
  set_device_role: DEVICE_LINE_FIXTURE,
  connection_log_preview: connectionLogPreviewFixture,
  export_connection_log: CONNECTION_LOG_EXPORT_FIXTURE,
  // The v0.4 sync surface (UI-36; RC-10, RC-11, BE-62, BE-64, BE-66): the
  // destination's four switches, the status (one queued row, the credential
  // record `saved`/`lastFour`/`state`, the switches — never a key), the audit
  // log and the conflict record. The nine commands the shell fixes answer
  // from these four fixtures; the static answers cannot advance state — DOM
  // tests install their own transport for that and UI-37 … UI-41 call the
  // wrappers.
  // The setup screen (UI-47; RC-13, BE-79, PLT-21, §8.11, Q47 = a): the
  // first-run flag, the permission rows the platform raises (the default is
  // the Linux laptop's empty list — no row for a permission it cannot
  // request) and the athlete block with its defaults visible. The harness
  // remembers `complete_setup` (first run done) and a `granted`
  // `ask_permission` / `open_permission_settings` row for the session —
  // createFixtureTransport below intercepts the four commands.
  setup_state: setupStateFixture,
  ask_permission: setupStateFixture,
  complete_setup: setupStateFixture,
  // UI-51, BE-94: the denied row's `Open settings` (`open_permission_settings
  // { row }`) answers the rebuilt `SetupDto`; the harness mirrors the grant
  // made in the OS settings screen below.
  open_permission_settings: setupStateFixture,
  // The v0.4 diagnostics read (UI-45; RC-12, BE-78, PLT-10, PLT-12): the
  // one `diagnostics` answer and the report export (the harness answers the
  // format that was asked for below — json or text — so both written states
  // are reachable through `?route=diagnostics&fixture=default`).
  diagnostics: diagnosticsFixture,
  export_diagnostics: diagnosticsReportFixture,
  // PLT-25, DSN-09 Error reports: the two reports the default fixture set
  // holds (a rust panic and the launch breadcrumb); `createFixtureTransport`
  // intercepts `clear_error_reports` below so Delete all empties the list.
  error_reports: errorReportsFixture,
  clear_error_reports: { reports: [] },
  export_error_reports: errorReportExportFixture,
  // PLT-25: the failed-start record answers `null` (`Result<(), ErrorDto>`)
  // and writes nothing in the harness.
  record_boot_failure: null,
  sync_switches: syncSwitchesFixture,
  set_sync_switch: syncSwitchesFixture,
  // UI-48 (SYNC-12): the Strava field mapping — the static answer is the
  // drawn DSN-07 record of the status fixture (`createFixtureTransport`
  // intercepts `set_field_mapping` below, so the harness's count follows the
  // toggle).
  set_field_mapping: syncStatusFixture.fieldMapping,
  // UI-49 (SYNC-15): the athlete-value record the ATHLETE VALUES control and
  // the proposal dialog read (`createFixtureTransport` intercepts the four
  // commands below, so the harness's direction, accept and decline follow).
  set_athlete_value_direction: syncStatusFixture.athleteValues,
  accept_athlete_value_proposal: syncStatusFixture.athleteValues,
  decline_athlete_value_proposal: syncStatusFixture.athleteValues,
  sync_athlete_values: {
    outcome: "unchanged",
    errorText: null,
    values: syncStatusFixture.athleteValues
  },
  sync_status: syncStatusFixture,
  sync_now: syncStatusFixture,
  // Q50 = c (UI-37): the switch-on prompt's count (`0` by default — the
  // default status already has `rideUpload` on) and the answer, which answers
  // the static status snapshot (the harness does not advance state).
  sync_earlier_count: 0,
  enqueue_earlier_rides: syncStatusFixture,
  set_credential: syncStatusFixture,
  // Operator finding V17-3: the connection probe the sync screen makes right
  // after a key is saved — the default fixture accepts the key (HTTP 200); the
  // `sync-rejected` set answers the 401 rejection.
  probe_credential: syncProbeFixture,
  sync_audit: syncAuditFixture,
  sync_audit_preview: syncAuditPreviewFixture,
  export_sync_audit: SYNC_AUDIT_EXPORT_FIXTURE,
  repair_ride: syncStatusFixture,
  sync_conflict: syncConflictFixture,
  resolve_conflict: syncStatusFixture,
  // `Disconnect` (UI-41, Q42 = a): the key is gone and all four switches are
  // off; the queue rows and every ride stay.
  disconnect: disconnectedStatusAnswer(syncStatusFixture),
  // Cluster-Sync-MVP (plan §5.6, CLU-01/02/22): the seven cluster commands —
  // every one answers the full `ClusterStateDto` (no delta). The default read
  // is this device + one nearby + one paired connected + one refused row; the
  // start/cancel/pair/connect/disconnect/unpair handlers in
  // createFixtureTransport below move the session snapshot plausibly.
  cluster_state: clusterStateFixture,
  // issue 499: the first read of the cluster screen re-arms the always-on look
  // at once (issue 509) and answers the same full state as `cluster_state`.
  cluster_scan: clusterStateFixture,
  cluster_start_pairing: clusterStatePairingFixture,
  cluster_cancel_pairing: clusterStateFixture,
  cluster_pair_with_code: clusterStateConnectedFixture,
  cluster_connect: clusterStateConnectedFixture,
  cluster_disconnect: clusterStateFixture,
  cluster_unpair: clusterStateEmptyFixture
};

/**
 * The unfinished ride id a fixture set's `home_state` carries (issue 462 finding
 * 11): anything but a non-empty string counts as "none waiting".
 */
export function fixtureUnfinishedRideId(value: unknown): string | null {
  const id = (value as { unfinishedRideId?: unknown } | null | undefined)?.unfinishedRideId;
  return typeof id === "string" && id !== "" ? id : null;
}

/**
 * One fixture set: the static table plus the BE-06 ride commands (UI-22) so
 * the `?fixture=` dev route and the DOM tests can drive the live action wiring
 * without a core. `go` / `pause` / `resume` / `next_block` / `step_scale` /
 * `set_control_mode` / `notice_action` answer the set's own session snapshot
 * (the fixture cannot advance state — the paused and resuming sets pick their
 * snapshot by `?fixture=`), and `finish_ride` answers the finalised summary
 * fixture.
 */
function fixtureSet(session: unknown): Readonly<Record<string, unknown>> {
  return {
    ...DEFAULT_TABLE,
    session_state: session,
    go: session,
    pause: session,
    resume: session,
    next_block: session,
    step_scale: session,
    set_control_mode: session,
    set_source_priority: session,
    notice_action: session,
    // The free ride (WKT-26, BE-22; operator decision 2026-12-20): the
    // command opens the free-ride session and answers its snapshot; the
    // resistance and ERG target setters answer the same session shape (the
    // harness does not advance state).
    start_free_ride: sessionStateFreeFixture,
    set_gear: sessionStateFreeFixture,
    set_free_target: sessionStateFreeFixture,
    // The crash-recovery commands (DATA-01, BE-27): Resume continues the
    // set's session snapshot, Start fresh answers the finalised summary (the
    // harness does not advance state).
    resume_unfinished_ride: session,
    start_fresh: summaryFixture,
    finish_ride: summaryFixture,
    // SYNC-18: the explicit `End workout` answers the finished path unless a
    // set models a short ride (`short`: `decisionRequired`), and the dialog's
    // answer saves the ride like any other finish.
    end_workout: { outcome: "finished", summary: summaryFixture },
    resolve_end_decision: { outcome: "saved", summary: summaryFixture }
  };
}

const FIXTURES: Record<FixtureSetName, Readonly<Record<string, unknown>>> = {
  default: fixtureSet(sessionStateFixture),
  // The notice set (UI-14, NTC-01..NTC-04): the same ride with one actionable
  // warning notice raised at the fixture's elapsed time and standing — the 04
  // Workout notice dialog open with the full 8 s on its caption and the
  // standing status row in the gauge's free lower band behind it. Used by the
  // notice box-stability measurement (NFR-27) and the PW-01 harness.
  notice: fixtureSet(sessionStateNoticeFixture),
  // The standing state after the 8 s announcement cleared (NTC-01): the same
  // ride and record, raised 10 s earlier and cleared 2 s ago, so the dialog is
  // closed and the standing row in the gauge's band is the way back. The
  // fixture answers `reopen_notice` with a fresh occurrence at `elapsedMs`.
  standing: fixtureSet(sessionStateStandingFixture),
  // The standing-only source notice (NTC-01, #325): the same ride with a
  // silent heart-rate strap — the LIVE-06 label reads STALE 18 s, the value
  // stays dimmed, and one standing-only notice (`clearsAtMs == raisedAtMs`,
  // recoverable, no actions) sits in the status row / rail with no dialog.
  "hr-stale": fixtureSet(sessionStateHrStaleFixture),
  // The DSN-14 paused card (UI-13): the same frozen ride at 37:30 with
  // `paused` set and the 20 % written target (41 W). The PW-01 six-width gate
  // measures the paused overlay from this set (ui/e2e/workout-paused.spec.ts).
  paused: fixtureSet(sessionStatePausedFixture),
  // The DSN-14 resuming card (`inLeadIn`): the frozen figure, the 5 s lead-in
  // at 3 s remaining (3 of 5 segments lit) and the full target restored.
  resuming: fixtureSet(sessionStateResumingFixture),
  // A planned ride switched to SIM (WKT-26, issue 346): the same 50:00 plan with
  // the gear in force (`gearLevel` 2), the target as the reference line
  // (`TARGET · NOT ENFORCED`, `enforcing` false, `setpoint` idle) — the
  // `?route=workout&fixture=sim` dev harness and the screenshots of the gear
  // stepper. The gear setter answers the SIM session.
  // The SIM notice set (NTC-04, NFR-30, issue 413): the planned ride in SIM
  // with one actionable LinkLost notice that carries the Pause slot alone —
  // `actions: ["pause"]` and the body `Choose Pause.` — so the dialog and the
  // rail offer no Sim while the ride is already in SIM. Used by the
  // `?route=workout&fixture=sim-notice` e2e proof.
  "sim-notice": fixtureSet(sessionStateSimNoticeFixture),
  sim: {
    ...fixtureSet(sessionStateSimFixture),
    set_gear: sessionStateSimFixture
  },
  // The short-ride end decision (SYNC-18, issue 588): the DSN-14 paused card
  // of a ride under five minutes whose `end_workout` answers
  // `{ outcome: "decisionRequired" }` — the Discard/Save dialog the layout
  // gate runs from `?route=workout&fixture=short` (ui/e2e/short-ride.spec.ts).
  short: {
    ...fixtureSet(sessionStatePausedFixture),
    end_workout: { outcome: "decisionRequired" }
  },
  // The interval tones fixture (UI-17, WKT-21): the same ride whose snapshot
  // carries one interval's `countdownStart` and its `intervalBoundary`, so the
  // tones e2e proves the poll → tone wiring in a real browser (4 short beeps
  // then the long boundary beep, each signal consumed once).
  tones: fixtureSet(sessionStateTonesFixture),
  // The free ride (WKT-26, BE-22): a session with no plan, SIM with manual
  // resistance — the `?route=workout&fixture=free` dev harness and e2e set.
  free: fixtureSet(sessionStateFreeFixture),
  // The dense plan (operator report 2026-12-20): 14 short blocks over 13:15
  // with long block labels, on the last block (blockIndex 13 of 14) — the
  // laptop overview strip's label fitting and the disabled Next at the last
  // block are measured on this set (ui/e2e/live-fixes.spec.ts).
  dense: fixtureSet(sessionStateDenseFixture),
  // The warm-up ramp state (ISSUE-324): the Over-Under 3 × 12 warm-up, a
  // 55 → 70 % ramp over 10:00 at FTP 225 W (124 → 158 W, mean 141 W), 6:00
  // into the block (momentary target 144 W, z2). The plan's first fill rises
  // from 124 W to 158 W, the current-block line names the endpoints
  // `124 → 158 W · 55–70 % FTP`, and the TARGET labels carry the range — the
  // `?route=workout&fixture=ramp` dev harness and the ISSUE-324 e2e spec.
  ramp: fixtureSet(sessionStateRampFixture),
  // The overtime ride (ISSUE-332): the same 50:00 plan ridden to 51:40 — the
  // last block is over, `elapsedMs` and `live.planElapsedMs` read 3 100 000 ms
  // and the samples run past the plan end. `?route=workout&fixture=overtime`
  // is the dev harness and screenshot set for the graph's grown x axis, the
  // playhead inside it and the plan fill that still stops at 50:00.
  overtime: fixtureSet(sessionStateOvertimeFixture),
  // The no-device set (operator report 2026-12-20, DEV-05): a planned workout
  // with no trainer connected. ERG → SIM writes nothing and is allowed
  // (release_to_sim_without_control), while SIM → ERG is refused with the
  // core's DEV-05 "no device connected" — the direction that used to drop the
  // shell into its error state. The harness remembers the accepted mode, so
  // the poll agrees with the switch answer.
  "no-device": fixtureSet(sessionStateFixture),
  // The Pair device states (UI-33, BLE plan order 11): one fixture set per
  // state the harness must make reachable — the nothing-found scan list, the
  // capabilities-only state (`ble: false`) and the two behaviour sets
  // (`pair-failed` rejects `scan_devices`, `pair-scanning` holds the scan open
  // until `stop_scan`) that createFixtureTransport special-cases below with
  // the default ride snapshot.
  "pair-empty": { ...fixtureSet(sessionStateFixture), scan_devices: scanResultEmptyFixture },
  "pair-failed": fixtureSet(sessionStateFixture),
  // UI-46: the capabilities-only pair state answers a `diagnostics` read whose
  // `capabilities` matrix carries `ble: notOnThisDevice` and `ant: available` —
  // the one capability read the pair surface and the Settings Devices card
  // state from (no `capabilities` probe override any more).
  "pair-no-ble": { ...fixtureSet(sessionStateFixture), diagnostics: diagnosticsNoBleFixture },
  "pair-scanning": fixtureSet(sessionStateFixture),
  // The failed `Connect` of a remembered Garmin strap (HR-Tracker, ISSUE-236):
  // the default scan list, `pair_device` rejected with PAIR_CONNECT_ERROR so
  // the `Connection failed` state and its secure-connection hint render.
  "pair-connect-failed": fixtureSet(sessionStateFixture),
  // The delayed pairing (ISSUE-272): `pair_device` answers the default
  // devices after PAIR_SLOW_MS, so the busy tile, the disabled sheet primary
  // with its spinner and the responsive window are reachable in the harness.
  "pair-waiting": fixtureSet(sessionStateFixture),
  // The L08 Devices states (UI-34, BLE plan order 12): `devices-empty`
  // answers an empty `devices_state` (the EmptyState), `devices-fault` a
  // read-only trainer (Control Point missing), a power meter, a heart-rate
  // strap and a speed-and-cadence sensor with both signal and state variants
  // (the detail panel's `present`/`missing` verdicts and the Disabled ERG
  // state). The `devices_state` answer is the set's own fixture; the other
  // device commands keep their static answers (the harness does not advance
  // state — DOM tests install their own transport for that).
  "devices-empty": {
    ...fixtureSet(sessionStateFixture),
    devices_state: devicesEmptyFixture,
    device_readings: deviceReadingsEmptyFixture
  },
  "devices-fault": {
    ...fixtureSet(sessionStateFixture),
    devices_state: devicesFaultFixture,
    device_readings: deviceReadingsFaultFixture
  },
  // Device report F2 (2026-12-28): the L08 Devices table and the laptop rail
  // foot while the core establishes the remembered links — one `connecting`
  // row, one `reconnecting` row and one `ready` row, each with the state word
  // beside the shared busy ring (`ui/src/lib/deviceStatus.ts`).
  "devices-connecting": {
    ...fixtureSet(sessionStateFixture),
    devices_state: devicesConnectingFixture
  },
  // The honest stale/absent answer (ISSUE-238): the default devices with a
  // readings answer whose values are all stale or never delivered, so the
  // screen shows `—` + `● STALE n s` and no frozen number.
  "devices-stale": {
    ...fixtureSet(sessionStateFixture),
    device_readings: deviceReadingsStaleFixture
  },
  // The role-assignment shapes (issue 554, DEV-04): a control trainer, a second
  // control-capable trainer beside it (`Control` shown disabled, caption
  // naming the holder), a power-and-cadence meter, an HR strap and a
  // cadence-and-speed sensor. createFixtureTransport below remembers
  // `set_device_role` / `forget_device` for this set so forgetting the holder
  // frees the second trainer's `Control` in the re-read.
  "devices-roles": {
    ...fixtureSet(sessionStateFixture),
    devices_state: devicesRolesFixture
  },
  // Issue 553: two devices carrying the contention word `noAnswer` on every
  // surface that lists devices — `devices_state`, `home_state` and
  // `pre_ride_check` — so the single page-level contention hint is reachable
  // (`?route=devices&fixture=contention`, `?route=home&fixture=contention`,
  // `?route=preRide&fixture=contention`).
  contention: {
    ...fixtureSet(sessionStateFixture),
    devices_state: devicesContentionFixture,
    home_state: homeStateContentionFixture,
    pre_ride_check: preRideCheckContentionFixture
  },
  // The error state (ISSUE-261): `capabilities` is rejected with the
  // characteristic-not-found message so `?fixture=error` reaches the shell's
  // error screen (and its Details block) from the browser harness.
  error: fixtureSet(sessionStateFixture),
  // The credential-rejected sync state (UI-38, SYNC-09, `DSN-07 · Credential
  // rejected`): the status reads `credential.state: rejected` with the DTO's
  // `lastFour` `7f2a` (never rendered — V17-2) and a failed 401 queue row.
  // `set_credential` still
  // answers the saved status (the harness cannot advance state, so the
  // replace-key flow in `?route=sync&fixture=sync-rejected` lands on saved).
  "sync-rejected": {
    ...fixtureSet(sessionStateFixture),
    sync_status: syncStatusRejectedFixture,
    sync_now: syncStatusRejectedFixture,
    enqueue_earlier_rides: syncStatusRejectedFixture,
    repair_ride: syncStatusRejectedFixture,
    resolve_conflict: syncStatusRejectedFixture,
    set_credential: syncStatusFixture,
    probe_credential: syncProbeRejectedFixture,
    disconnect: disconnectedStatusAnswer(syncStatusRejectedFixture)
  },
  // The per-ride sync state and audit log set (UI-39, SYNC-07): the History
  // read carries one ride per ride sync word (`synced`, `pending`, `conflict`,
  // `failed`, `localOnly`), the ride detail carries the upload facts (the
  // remote id `8f3c2a1` and the upload time) and the audit log carries the
  // six representative rows (automatic upload, manual repair, 429 failure,
  // same-hash suppression, remote edit conflict, manual keep-local resolve).
  // The static fixtures cannot advance state — DOM tests install their own
  // transport for the paths that change.
  synced: {
    ...fixtureSet(sessionStateFixture),
    ride_history: historySyncedFixture,
    ride_detail: rideDetailSyncedFixture,
    ride_summary: summarySyncedFixture,
    finish_ride: summarySyncedFixture,
    sync_audit: syncAuditFullFixture,
    sync_audit_preview: syncAuditPreviewFullFixture,
    export_sync_audit: {
      fileName: syncAuditPreviewFullFixture.suggestedFileName,
      byteCount: 3120,
      entryCount: syncAuditPreviewFullFixture.entryCount,
      place: `/home/athlete/Downloads/${syncAuditPreviewFullFixture.suggestedFileName}`
    }
  },
  // The conflict and upload-failed sheets (UI-40, SYNC-05/06/08): the status
  // carries a `conflict` queue row (`ride-7f3a`, whose `sync_conflict` answer
  // is the golden remoteEdited record) and a `failed` row (`ride-9c2b`, HTTP
  // 429, 4 attempts, a scheduled next attempt) so both sheets are reachable
  // from `?route=sync&fixture=sync-sheets`. The static answers cannot advance
  // state — the sheets close on the fixture status as it is.
  "sync-sheets": {
    ...fixtureSet(sessionStateFixture),
    sync_status: syncStatusSheetsFixture,
    sync_now: syncStatusSheetsFixture,
    enqueue_earlier_rides: syncStatusSheetsFixture,
    repair_ride: syncStatusSheetsFixture,
    resolve_conflict: syncStatusSheetsFixture,
    disconnect: disconnectedStatusAnswer(syncStatusSheetsFixture)
  },
  // The cluster link state (SYNC-16, CLU-23): this device does not hold the
  // Intervals.icu key — the status carries the paired device's link record
  // (`ownerDeviceName: "Pixel 8"`, `connectedThroughCluster: true`) and no
  // local credential, while the switches, ATHLETE VALUES and the field mapping
  // stay editable (replicated LWW settings). `createFixtureTransport`
  // answers the takeover (`set_credential` → link owned here) and Disconnect
  // (link unowned).
  "sync-cluster": {
    ...fixtureSet(sessionStateFixture),
    sync_status: syncStatusClusterFixture,
    sync_now: syncStatusClusterFixture,
    enqueue_earlier_rides: syncStatusClusterFixture,
    repair_ride: syncStatusClusterFixture,
    resolve_conflict: syncStatusClusterFixture,
    set_credential: syncStatusClusterFixture,
    disconnect: disconnectedStatusAnswer(syncStatusClusterFixture)
  },
  // The newer backup document (UI-44, DATA-10): the same set as `default`, but
  // `restore_preview` is refused with the BE-73 newer-format error (its message
  // names the found and the supported version) so the refusal state is
  // reachable from `?route=settings&fixture=backup-newer`. The store stays
  // untouched: nothing is restored.
  "backup-newer": fixtureSet(sessionStateFixture),
  // The first-run setup step (UI-47, PLT-21, §8.11, Q47 = a): a fresh store
  // answers `firstRun: true` with no permission rows (the Linux laptop), so
  // `?fixture=first-run` boots into `setup` and `Continue` lands on Home.
  "first-run": { ...fixtureSet(sessionStateFixture), setup_state: setupStateFirstRunFixture },
  // The setup step with the three rows of RC-13's golden (`granted` /
  // `denied` / `notAsked`) and a stored athlete block: `?route=setup&fixture=
  // setup-rows` shows the purpose block, the rows with the denied
  // explanation, the `Open settings` and `Retry` actions, and both steppers.
  "setup-rows": { ...fixtureSet(sessionStateFixture), setup_state: setupStateRowsFixture },
  // The imported templates in the library (SYNC-17, UI-50): the `template/
  // library download` switch is on (`importEnabled: true`), two imported rows
  // sit in YOUR WORKOUTS — one with its source, one whose workout the source
  // deleted (`sourceRemoved: true`) — and `import_workouts_now` answers a run
  // with two refused workouts, so `?route=choose&fixture=imported` reaches the
  // source word, the `source removed` state and the count-only refusal dialog.
  imported: {
    ...fixtureSet(sessionStateFixture),
    workout_library: workoutLibraryImportedFixture,
    import_workouts_now: workoutImportRefusalFixture
  },
  // Cluster-Sync-MVP (DSN-10/DSN-13): one set per cluster screen state the
  // harness must make reachable (`?route=cluster&fixture=cluster…`). The
  // default `cluster` set keeps the DEFAULT_TABLE's read; the other four
  // answer their own `cluster_state` fixture and the session snapshot starts
  // from that read.
  cluster: fixtureSet(sessionStateFixture),
  "cluster-empty": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateEmptyFixture
  },
  "cluster-pairing": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStatePairingFixture
  },
  "cluster-wrong-code": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateWrongCodeFixture
  },
  "cluster-connected": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateConnectedFixture
  },
  "cluster-replication": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateReplicationFixture
  },
  "cluster-refused": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateRefusedFixture
  },
  "cluster-scanning": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: { ...clusterStateEmptyFixture, discovery: "scanning" }
  },
  // Issue 493: `cluster_state` rejects with the Android permission start
  // failure (`CLUSTER_PERMISSION_ERROR` below) and `setup_state` answers the
  // three permission rows of RC-13's golden, so the jump lands on real rows.
  "cluster-permission": {
    ...fixtureSet(sessionStateFixture),
    setup_state: { ...setupStateRowsFixture, firstRun: false }
  },
  // Cluster-Session CS-14 (CLU-10/12/19, NFR-50/55): the ride's cluster states
  // on the same default ride snapshot — the Mirrored member of a pair, the
  // drop rule (`reconnecting cluster`) with a lost trainer, the record-only
  // inventory, a cluster notice queued behind the standing core notice of the
  // `standing` ride, and the resolved notice of that ride with the default
  // session. The four NFR-50 states share the `session-state` ride data so the
  // box measurement diffs the cluster surface alone.
  "cluster-mirror": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateMirrorFixture
  },
  "cluster-reconnecting": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateReconnectingFixture
  },
  "cluster-record-only": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateRecordOnlyFixture
  },
  // Issue 668 (design comment §8): the live Pixel capture — paired and
  // connected with no session formed (`clusterStatus: "no session"`): the head
  // rests, no members list attaches, `Not in the cluster` holds this device
  // and the paired laptop with its bars.
  "cluster-paired-only": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStatePairedOnlyFixture
  },
  // Issue 668: a formed session with a paired peer that is NOT in the
  // replicated membership table — it sits in `Not in the cluster` with the
  // PAIRED cell, its three bars and `Unpair`, beside a nearby-only and a
  // refused-only row.
  "cluster-nonmember": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateNonmemberFixture
  },
  "cluster-queued": {
    ...fixtureSet(sessionStateStandingFixture),
    cluster_state: clusterStateConnectedFixture
  },
  "cluster-resolved": {
    ...fixtureSet(resolvedNoticeAnswer(sessionStateStandingFixture)),
    cluster_state: clusterStateFixture
  },
  // Issue 695 (CLU-08/09/10/13): the mirrored workout read. The Mirrored
  // member's local `session_state` answers idle (it runs no ride of its own);
  // the cluster read carries the host's ride block, so the shell switches to
  // the workout route and renders it — running, paused and finished.
  "cluster-mirror-ride": {
    ...fixtureSet(mirrorIdleSession),
    cluster_state: clusterStateMirrorRideFixture
  },
  "cluster-mirror-ride-paused": {
    ...fixtureSet(mirrorIdleSession),
    cluster_state: clusterStateMirrorRidePausedFixture
  },
  "cluster-mirror-ride-finished": {
    ...fixtureSet(mirrorIdleSession),
    cluster_state: clusterStateMirrorRideFinishedFixture
  },
  // The same ride hosted by this member (the Main): its own local ride is
  // running and the cluster read names itself as the host.
  "cluster-main-ride": {
    ...fixtureSet(sessionStateFixture),
    cluster_state: clusterStateMainRideFixture
  },
  // issue 462 finding 11 (DATA-01): a ride a crash left unfinished is waiting — the
  // `home_state` carries the ride id and `canFreeRide: false`; the harness
  // (createFixtureTransport) clears the marker once `resume_unfinished_ride`
  // or `start_fresh` ran, so `?route=home&fixture=unfinished` shows the offer
  // at the top and the gated screens let the athlete through after Start fresh.
  unfinished: {
    ...fixtureSet(sessionStateFixture),
    home_state: homeStateUnfinishedFixture
  }
};

export function isFixtureSetName(value: string): value is FixtureSetName {
  return (FIXTURE_SETS as readonly string[]).includes(value);
}

/**
 * The `next_block` fixture answer (operator report 2026-12-19): the set's
 * session snapshot advanced to the next plan block — blockIndex, the block's
 * full remaining duration, its target and the plan position move, while the
 * ride clock (elapsedMs) stays where it was, exactly like the core's Next.
 * The last block (or a session without an overview) answers unchanged, as the
 * core refuses a Next there.
 */
export function nextBlockAnswer(session: unknown): SessionStateDto {
  const snapshot = structuredClone(session) as SessionStateDto;
  const live = snapshot.live;
  if (live === null) return snapshot;
  const overview = live.overview;
  const current = snapshot.blockIndex;
  if (typeof current !== "number" || current < 0 || current + 1 >= overview.length) return snapshot;
  const next = current + 1;
  snapshot.blockIndex = next;
  const block = overview[next];
  const durationMs = Number(block?.durationS) * 1000;
  if (Number.isFinite(durationMs) && durationMs > 0) live.blockRemainingMs = durationMs;
  const targetW = Number(block?.targetW);
  if (Number.isFinite(targetW)) snapshot.targetW = targetW;
  const durations = overview.map((entry) => {
    const duration = Number(entry?.durationS) * 1000;
    return Number.isFinite(duration) && duration > 0 ? duration : 0;
  });
  const totalMs = durations.reduce((sum, value) => sum + value, 0);
  const completedMs = durations.slice(0, next).reduce((sum, value) => sum + value, 0);
  if (totalMs > 0) live.progressPermille = (completedMs / totalMs) * 1000;
  return snapshot;
}

/** NTC-01: the announcement's cooldown, fixed at raise time. */
const NOTICE_COOLDOWN_MS = 8000;

/**
 * The no-device set's DEV-05 refusal: with no trainer connected there is no
 * control channel, so a switch back to ERG is refused with the core's own
 * error text (the one the shell used to fail the app with).
 */
export const NO_DEVICE_MODE_ERROR: ErrorDto = {
  message: "unsupported: no device connected",
  retryable: false
};

/**
 * The `pair-failed` set's rejected `scan_devices` (UI-33, F3): a failed scan
 * answers the named `unknown` reason word and its copy key; the error dialog
 * prints the vocabulary sentence from the copy table, never the raw `message`
 * this synthetic error carries.
 */
export const PAIR_SCAN_ERROR: ErrorDto = {
  message: "Bluetooth scan failed",
  retryable: true,
  reason: "unknown",
  copyKey: "screens.pair.reason.unknown"
};

/**
 * The `pair-connect-failed` set's rejected `pair_device` (HR-Tracker,
 * ISSUE-236): the `Connect` of a remembered strap the strap itself refused
 * (the HRM 200/600 in the secure connection type). The device rejected the
 * connection — the vocabulary's `deviceRejected` word, not retryable (the
 * contract's table), so the dialog offers `Scan again` plus the strap hint.
 */
export const PAIR_CONNECT_ERROR: ErrorDto = {
  message: "Bluetooth connection refused",
  retryable: false,
  reason: "deviceRejected",
  copyKey: "screens.pair.reason.deviceRejected"
};

/** The `pair-waiting` set's pairing delay (ISSUE-272): long enough to show
 * the spinner, the disabled button and that the window keeps answering. */
export const PAIR_SLOW_MS = 1500;

/**
 * The `error` set's rejected `capabilities` (ISSUE-261): the PortError text
 * of the operator's real failure, so the error screen's Details block shows
 * a realistic technical message from the `?fixture=error` harness.
 */
export const CAPABILITIES_ERROR: ErrorDto = {
  message: "unsupported: characteristic not found",
  retryable: false
};

/**
 * The `cluster-permission` set's rejected `cluster_state` (issue 493): the
 * Android NSD start failure the operator reported in v0.1.23. The Kotlin
 * bridge answered `err:permission:denied:android.permission.ACCESS_LOCAL_NETWORK
 * is not granted`; `sb_adapter_android::cluster::describe_start_failure` words
 * that step as `local network permission required (step permission: …)` and the
 * cluster runtime prefixes `the cluster service could not start: `. Retryable —
 * a grant in the OS settings makes the next read work.
 */
export const CLUSTER_PERMISSION_ERROR: ErrorDto = {
  message:
    "the cluster service could not start: unavailable: Android NSD: local network permission required (step permission: denied: android.permission.ACCESS_LOCAL_NETWORK is not granted)",
  retryable: true
};

/**
 * The session snapshot with its control mode switched (the no-device set):
 * ERG enforces the plan's target, SIM holds nothing — the same shape the core's
 * `set_control_mode` answer carries.
 */
export function withControlMode(session: unknown, mode: GoControlMode): SessionStateDto {
  const snapshot = structuredClone(session) as SessionStateDto;
  snapshot.controlMode = mode;
  snapshot.enforcing = mode === "erg";
  snapshot.setpoint = mode === "erg" ? "applied" : "idle";
  snapshot.writtenTargetW = mode === "erg" ? snapshot.targetW : null;
  return snapshot;
}

/**
 * The resolved-notice snapshot (CS-14, NFR-50): the set's live notices marked
 * resolved and no longer standing, so the reserved rail reads its `resolved`
 * state while the ride (and the cluster strip) stands — the fifth state of the
 * NFR-50 box measurement.
 */
export function resolvedNoticeAnswer(session: unknown): SessionStateDto {
  const snapshot = structuredClone(session) as SessionStateDto;
  const live = snapshot.live ?? null;
  if (live === null) return snapshot;
  const notices = Array.isArray(live.notices) ? live.notices : [];
  live.notices = notices.map((notice) => ({ ...notice, standing: false, state: "resolved" }));
  return snapshot;
}

/**
 * The `reopen_notice` fixture answer: the set's session snapshot with the
 * open notice's `raisedAtMs` moved to the ride's `elapsedMs` and
 * `clearsAtMs = raisedAtMs + 8000`, so the announcement opens again for its
 * own 8 s. With no open notice (the default set) the snapshot comes back
 * unchanged; the fixture never teaches the real refusal contract. The
 * occurrence counter is not a field of `NoticeDto` (RC-02), so the answer
 * carries none.
 */
function reopenNoticeAnswer(session: unknown, args?: Record<string, unknown>): SessionStateDto {
  const snapshot = structuredClone(session) as SessionStateDto;
  const notices = Array.isArray(snapshot.live?.notices) ? snapshot.live.notices : [];
  const requestedId = typeof args?.noticeId === "string" ? args.noticeId : "";
  const open =
    notices.find((notice) => notice.id === requestedId && notice.state !== "resolved") ??
    notices.find((notice) => notice.state !== "resolved");
  if (open !== undefined) {
    open.raisedAtMs = snapshot.elapsedMs;
    open.clearsAtMs = open.raisedAtMs + NOTICE_COOLDOWN_MS;
  }
  return snapshot;
}

/** The retention policy stored in a fixture set's `retention_state` (UI-31):
 * anything but the three RC-07 wire words falls back to `keepForever`. */
export function fixtureRetentionPolicy(value: unknown): RetentionPolicyDto {
  return value === "months12" || value === "months6" ? value : "keepForever";
}

/** One command-family handler of the fixture transport: undefined lets the next family try. */
type FixtureCommandHandler = (
  command: string,
  args: Record<string, unknown> | undefined
) => Promise<unknown> | undefined;

/**
 * Build the transport that answers one fixture set. An unknown set name
 * throws, so the shell can surface it as its error state.
 */
export function createFixtureTransport(name: string): Transport {
  if (!isFixtureSetName(name)) {
    throw new Error(`unknown fixture: ${name}`);
  }
  const table = FIXTURES[name];
  // PLT-25: the harness remembers `clear_error_reports` for the session so the
  // Error reports screen's Delete all empties the list like the core does.
  let errorReportsState = structuredClone(errorReportsFixture) as { reports: unknown[] };
  // The retention session state (UI-31): the harness remembers the policy
  // `save_retention_policy` stored so a route change and return still shows it,
  // and answers `retention_preview` / `save_retention_policy` for the policy
  // that was asked for (the fixture counts only the non-keepForever windows —
  // the harness does not simulate calendar months).
  let retentionPolicy = fixtureRetentionPolicy(
    (table.retention_state as { policy?: unknown } | undefined)?.policy
  );
  const previewFor = (policy: string) => {
    const base = table.retention_preview as { rideCount?: number } | undefined;
    const rideCount = policy === "keepForever" ? 0 : (base?.rideCount ?? 0);
    return { policy, rideCount };
  };
  // The athlete name (operator request 2026-12-20): the harness remembers the
  // name `save_athlete_name` stored (trimmed, like the core) so the settings
  // card, the rail foot after a reload and every athlete-settings answer keep
  // showing it. The validation refusals stay in the core's tests — the
  // harness never refuses a name, it stores what was asked for.
  let athleteName = "";
  // Issue 692: the Settings screen now polls `athlete_settings`, so the
  // harness remembers the last saved settings answer (FTP, max HR, name) the
  // way the core's store does — the poll agrees with every save instead of
  // reverting to the initial fixture.
  let athleteSettings: unknown = table.athlete_settings;
  // Issue 714: the Home / ChooseWorkout / PreRideCheck screens poll their own
  // reads now, so the harness remembers the rebuilt pre-ride check of the last
  // `save_settings` answer the way the core's store does — the poll agrees with
  // the save instead of reverting to the initial fixture FTP.
  let preRideAfterSave: unknown = table.pre_ride_check;
  // The free-ride set (WKT-26, operator decision 2026-12-23): the harness
  // remembers the SIM ↔ ERG switch, the manual watt target and the SIM gear
  // (0..=9) so the `?route=workout&fixture=free` dev route and e2e drive
  // the mode switch and both shared steppers (the poll agrees with every
  // answer, the way the core's snapshot does). The first SIM → ERG switch
  // opens at the ride's effective FTP and the gear is hidden while ERG
  // is in force — the core's rules, mirrored for the harness only.
  const freeBase = name === "free" ? (table.session_state as SessionStateDto) : null;
  // A free ride starts in SIM (WKT-26); the fixture's baseline gear is what
  // `start_free_ride` returns to.
  let freeMode: GoControlMode = "sim";
  let freeTargetW = freeBase?.targetW ?? null;
  const freeBaseGear = freeBase?.live?.gearLevel ?? null;
  let freeGear = freeBaseGear;
  const freeSnapshot = (): SessionStateDto => {
    const snapshot = structuredClone(freeBase) as SessionStateDto;
    snapshot.controlMode = freeMode;
    snapshot.enforcing = freeMode === "erg";
    snapshot.setpoint = freeMode === "erg" ? "applied" : "idle";
    snapshot.targetW = freeTargetW;
    snapshot.writtenTargetW = freeMode === "erg" ? freeTargetW : null;
    // The free fixture always carries a live readout; the spread keeps it.
    // The ERG-02 band mirrors the core (issue 348): `max(10 W, 5 % of the
    // manual target, rounded half-up)` while a manual target exists — in ERG
    // and as the SIM reference the core keeps after the round trip — and
    // `null` before it (the greyed gauge).
    const toleranceW =
      freeTargetW === null ? null : Math.max(10, Math.floor((freeTargetW * 5 + 50) / 100));
    snapshot.live = {
      ...(snapshot.live as LiveReadoutDto),
      gearLevel: freeMode === "sim" ? freeGear : null,
      toleranceW
    };
    return snapshot;
  };
  // The no-device set's control mode: an accepted ERG → SIM switch is
  // remembered so the next poll agrees with the answer; SIM → ERG is refused
  // with DEV-05 (no control channel, nothing to enforce).
  let noDeviceMode: GoControlMode = "erg";
  // The scale (review 280, e2e): the harness remembers the ride's scale so
  // five fast `step_scale` taps end at 95 % in the built bundle (the core's
  // 50…200 % bounds mirrored for the harness only, DOM tests carry the exact
  // assertion).
  let scalePercent = (table.session_state as SessionStateDto).scalePercent;
  const scaleSnapshot = (dto: unknown, delta?: number): SessionStateDto => {
    const snapshot = structuredClone(dto) as SessionStateDto;
    if (delta !== undefined) {
      scalePercent = Math.min(200, Math.max(50, scalePercent + delta));
    }
    snapshot.scalePercent = scalePercent;
    snapshot.canScaleDown = snapshot.paused !== true && scalePercent > 50;
    snapshot.canScaleUp = snapshot.paused !== true && scalePercent < 200;
    return snapshot;
  };
  // The `pair-scanning` set's open scan (ISSUE-235): `stop_scan` answers the
  // pending `scan_devices` with what it saw so far, the way the core's
  // stopped scan answers its partial list.
  let pendingScan: ((value: unknown) => void) | null = null;
  // The confirmed Disconnect (UI-41, issue 344 e2e): the harness remembers the
  // cleared status the `disconnect` answer returns, so the way back to the
  // Settings Sync card reads `Intervals.icu · No key saved` / `Connect…` (the
  // screen re-reads `sync_status` on every mount). Saving a key again drops the
  // memory; the set still answers its saved status.
  let disconnectedStatus: SyncStatusDto | null = null;
  // The Strava field mapping (UI-48, SYNC-12): the harness remembers each
  // opt-out `set_field_mapping` writes, so `?route=sync&fixture=default` and
  // e2e see the sheet's rows, its count line and the `3 of 4` count of the
  // entry row follow the toggle. The core's validation refusals stay in the
  // core's tests — the harness never refuses a field it knows.
  const statusBase = table.sync_status as SyncStatusDto;
  // The per-provider credentials (#455): the harness remembers what
  // `set_credential { destination, apiKey }` stored, what `probe_credential`
  // answered and which provider `disconnect { destination }` removed, so
  // `?route=sync&fixture=default` connects and disconnects one provider at a
  // time. Intervals.icu's record is the status's own `credential`, Strava's
  // its destination row's and Garmin Connect's its import record's. The core's
  // refusals (an unknown destination word, a missing keystore) stay in the
  // core's tests — the harness never refuses what the screen can send.
  let syncStatusState: SyncStatusDto | null = null;
  const applyDestinationCredential = (
    status: SyncStatusDto,
    destination: string,
    credential: { saved: boolean; lastFour: string | null; state: string }
  ): void => {
    const record = { ...credential };
    if (destination === "strava") {
      const row = status.destinations.find((entry) => entry.destination === "strava");
      if (row !== undefined) row.credential = { ...record };
      return;
    }
    if (destination === "garmin") {
      const garmin = status.garminImport ?? null;
      if (garmin !== null) garmin.credential = { ...record };
      return;
    }
    status.credential = { ...record };
    const row = status.destinations.find((entry) => entry.destination === "intervals");
    if (row !== undefined) row.credential = { ...record };
  };
  // The status the next sync command starts from: the harness's own memory,
  // the cleared status a Disconnect answered, or the set's static status.
  const syncBaseStatus = (): SyncStatusDto =>
    structuredClone(syncStatusState ?? disconnectedStatus ?? statusBase) as SyncStatusDto;
  let fieldMapping: FieldMappingDto | null =
    statusBase.fieldMapping === null || statusBase.fieldMapping === undefined
      ? null
      : structuredClone(statusBase.fieldMapping);
  const withFieldMapping = (value: unknown): unknown => {
    if (fieldMapping === null) return value;
    if (value === null || typeof value !== "object" || !("fieldMapping" in value)) return value;
    const snapshot = value as { fieldMapping: FieldMappingDto | null };
    snapshot.fieldMapping = structuredClone(fieldMapping);
    return snapshot;
  };
  // The ATHLETE VALUES record (UI-49, SYNC-15): the harness remembers the
  // direction the control wrote and the proposal the dialog accepted or
  // declined, so `?route=sync&fixture=default` and the e2e see the active
  // option, the athlete record and the proposal entry row follow. The core's
  // refusals (an unknown direction word, an accept without a proposal) stay in
  // the core's tests — the harness never refuses what the screen can send.
  let athleteValues: AthleteValuesDto | null =
    statusBase.athleteValues === null || statusBase.athleteValues === undefined
      ? null
      : structuredClone(statusBase.athleteValues);
  const withAthleteValues = (value: unknown): unknown => {
    if (athleteValues === null) return value;
    if (value === null || typeof value !== "object" || !("athleteValues" in value)) return value;
    const snapshot = value as { athleteValues: AthleteValuesDto | null };
    snapshot.athleteValues = structuredClone(athleteValues);
    return snapshot;
  };
  const withSyncRecords = (value: unknown): unknown => withFieldMapping(withAthleteValues(value));
  // The setup screen's session state (UI-47, PLT-21): the harness remembers
  // the first run as done after `complete_setup` (so the boot redirect is
  // walked through the harness), the row state `ask_permission` reported
  // (a granted row — no OS dialog is simulated) and the athlete values
  // `complete_setup` stored. UI-51 adds `open_permission_settings`: the
  // harness mirrors the grant a return from the OS settings screen makes.
  // The static defaults come from the set's `setup_state` answer.
  const setupBase = table.setup_state as SetupDto;
  let setupFirstRun = setupBase.firstRun === true;
  let setupRows: SetupPermissionRowDto[] = structuredClone(setupBase.permissionRows);
  let setupAthlete: SetupAthleteDto = { ...setupBase.athlete };
  const setupAnswer = (): SetupDto => ({
    firstRun: setupFirstRun,
    permissionRows: structuredClone(setupRows),
    athlete: { ...setupAthlete }
  });
  const withAthleteName = (value: unknown): unknown => {
    const snapshot = structuredClone(value) as Record<string, unknown>;
    snapshot.athleteName = athleteName;
    return snapshot;
  };
  const athleteSettingsAnswer = (): unknown => withAthleteName(athleteSettings);
  // The cluster session snapshot (Cluster-Sync-MVP): the harness remembers
  // what the six mutating cluster commands did to the read, so the pair /
  // connect / disconnect / unpair / start-pairing / cancel-pairing buttons
  // show a plausible state change behind the `?route=cluster` harness.
  let clusterSnapshot = structuredClone(table.cluster_state) as ClusterStateDto;
  const clusterAnswer = (): ClusterStateDto => structuredClone(clusterSnapshot);
  const clusterArgs = (args: Record<string, unknown> | undefined): string =>
    typeof args?.deviceId === "string" ? args.deviceId : "";
  const clusterSetPaired = (deviceId: string, connected: boolean): void => {
    const peer = clusterSnapshot.paired.find((entry) => entry.deviceId === deviceId);
    if (peer !== undefined) {
      peer.connected = connected;
      peer.lastSeenAgeMs = connected ? 200 : null;
    }
    const nearby = clusterSnapshot.nearby.find((entry) => entry.deviceId === deviceId);
    if (nearby !== undefined) nearby.connected = connected;
  };
  // issue 515: the harness answers the pairing result in the contract — the
  // code the pairing fixture shows (`418907`) pairs, every other code is a
  // `wrong code` with the remaining attempts (the tenth cancels the session).
  const FIXTURE_PAIRING_CODE = "418907";
  let fixtureAttemptsLeft = 10;
  const clusterCode = (args: Record<string, unknown> | undefined): string =>
    typeof args?.code === "string" ? args.code : "";
  const clusterPair = (deviceId: string, code: string): void => {
    if (code !== FIXTURE_PAIRING_CODE) {
      fixtureAttemptsLeft -= 1;
      clusterSnapshot.pairingOutcome =
        fixtureAttemptsLeft <= 0
          ? { state: "cancelled", attemptsLeft: null, reason: null }
          : { state: "wrong code", attemptsLeft: fixtureAttemptsLeft, reason: null };
      return;
    }
    fixtureAttemptsLeft = 10;
    clusterSnapshot.pairingOutcome = { state: "paired", attemptsLeft: null, reason: null };
    const nearby = clusterSnapshot.nearby.find((entry) => entry.deviceId === deviceId);
    const name = nearby?.name ?? deviceId;
    const platform = nearby?.platform ?? "phone";
    if (nearby !== undefined) {
      nearby.paired = true;
      nearby.connected = true;
      nearby.linkLevel = 2;
      nearby.refusedReason = null;
    }
    clusterSnapshot.refused = clusterSnapshot.refused.filter((entry) => entry.deviceId !== deviceId);
    if (!clusterSnapshot.paired.some((entry) => entry.deviceId === deviceId)) {
      clusterSnapshot.paired.push({
        deviceId,
        name,
        platform,
        pairedAtMs: 1798342697000,
        keyPinned: true,
        connected: true,
        lastSeenAgeMs: 200,
        linkLevel: 2,
        clusterState: "synced",
        replication: {
          state: "current",
          pendingCount: 0,
          lastConvergedAtMs: 1798342697318,
          lastHlc: { physMs: 1798342697318, logical: 0, deviceShortId: "8f3c" }
        }
      });
    } else {
      clusterSetPaired(deviceId, true);
    }
    clusterSnapshot.clusterState = "synced";
  };
  const clusterUnpair = (deviceId: string): void => {
    clusterSnapshot.paired = clusterSnapshot.paired.filter((entry) => entry.deviceId !== deviceId);
    // CLU-02 (issue 544): forgetting a device also drops its refusal row (and
    // the note beside a pairing) — the peer is gone from the list.
    clusterSnapshot.refused = clusterSnapshot.refused.filter(
      (entry) => entry.deviceId !== deviceId
    );
    const nearby = clusterSnapshot.nearby.find((entry) => entry.deviceId === deviceId);
    if (nearby !== undefined) {
      nearby.paired = false;
      nearby.connected = false;
      nearby.refusedReason = null;
    }
  };
  // The unfinished-ride set (issue 462 finding 11, DATA-01): the harness remembers
  // the waiting ride id, answers `home_state` from it (canFreeRide false while
  // it waits) and clears it once `resume_unfinished_ride` or `start_fresh`
  // ran — so the gate screens' next `home_state` read lets the athlete
  // through, the way the core's recovered state does.
  let unfinishedRideId = fixtureUnfinishedRideId(table.home_state);
  const homeAnswer = (): unknown => {
    const dto = structuredClone(table.home_state) as HomeDto;
    dto.unfinishedRideId = unfinishedRideId;
    // The core sets canFreeRide false while an unfinished ride waits.
    dto.canFreeRide = unfinishedRideId === null;
    return dto;
  };
  const freeStartRideAnswer = (base: SessionStateDto): Promise<unknown> => {
    freeMode = "sim";
    freeTargetW = base.targetW;
    freeGear = freeBaseGear;
    return Promise.resolve(freeSnapshot());
  };
  const freeSetControlModeAnswer = (
    args: Record<string, unknown> | undefined,
    base: SessionStateDto
  ): Promise<unknown> => {
    freeMode = args?.mode === "sim" ? "sim" : "erg";
    if (freeMode === "erg" && freeTargetW === null) freeTargetW = base.effectiveFtpW;
    return Promise.resolve(freeSnapshot());
  };
  const freeSetFreeTargetAnswer = (
    args: Record<string, unknown> | undefined
  ): Promise<unknown> => {
    if (freeMode === "erg" && typeof args?.targetW === "number" && Number.isFinite(args.targetW)) {
      freeTargetW = Math.round(args.targetW);
    }
    return Promise.resolve(freeSnapshot());
  };
  const freeSetGearAnswer = (args: Record<string, unknown> | undefined): Promise<unknown> => {
    if (freeMode === "sim" && typeof args?.gear === "number" && Number.isFinite(args.gear)) {
      freeGear = Math.min(9, Math.max(0, Math.round(args.gear)));
    }
    return Promise.resolve(freeSnapshot());
  };
  const handleClusterCommand: FixtureCommandHandler = (command, args) => {
    if (name === "cluster-permission" && (command === "cluster_state" || command === "cluster_scan")) {
      return Promise.reject(errorFromDto(CLUSTER_PERMISSION_ERROR));
    }
    if (command === "cluster_state" || command === "cluster_scan") return Promise.resolve(clusterAnswer());
    if (command === "cluster_start_pairing") {
      const pairing = (clusterStatePairingFixture as ClusterStateDto).pairing;
      clusterSnapshot.pairing = structuredClone(pairing);
      clusterSnapshot.pairingOutcome = null;
      return Promise.resolve(clusterAnswer());
    }
    if (command === "cluster_cancel_pairing") {
      clusterSnapshot.pairing = null;
      clusterSnapshot.pairingOutcome = { state: "cancelled", attemptsLeft: null, reason: null };
      return Promise.resolve(clusterAnswer());
    }
    if (command === "cluster_pair_with_code") {
      clusterPair(clusterArgs(args), clusterCode(args));
      return Promise.resolve(clusterAnswer());
    }
    if (command === "cluster_connect") {
      clusterSetPaired(clusterArgs(args), true);
      return Promise.resolve(clusterAnswer());
    }
    if (command === "cluster_disconnect") {
      clusterSetPaired(clusterArgs(args), false);
      return Promise.resolve(clusterAnswer());
    }
    if (command === "cluster_unpair") {
      clusterUnpair(clusterArgs(args));
      return Promise.resolve(clusterAnswer());
    }
    return undefined;
  };
  // Issue 695 (CLU-10, D5): a control pressed on a Mirrored member forwards to
  // the host; the harness applies the request to the session ride block and
  // answers the mirrored SessionStateDto, so the next `cluster_state` read
  // carries the acknowledgement (the resolved field changed).
  const handleMirrorRideCommand: FixtureCommandHandler = (command, args) => {
    const session = clusterSnapshot.session;
    const ride = session?.ride ?? null;
    if (session === null || ride === null) return undefined;
    switch (command) {
      case "pause":
        ride.phase = "paused";
        break;
      case "resume":
        ride.phase = "running";
        break;
      case "next_block":
        ride.blockIndex = Math.min((ride.blockIndex ?? 0) + 1, Math.max(0, ride.blockCount - 1));
        break;
      case "step_scale": {
        const delta =
          typeof args?.delta === "number" && Number.isFinite(args.delta) ? args.delta : 0;
        ride.scalePercent = Math.min(200, Math.max(50, ride.scalePercent + delta));
        break;
      }
      case "set_control_mode":
        ride.controlMode = args?.mode === "sim" ? "sim" : "erg";
        break;
      case "finish_ride":
        // The host ends the ride: the next read carries phase `finished` and
        // the mirror watch lands on Home.
        ride.phase = "finished";
        return Promise.resolve(structuredClone(summaryFixture));
      default:
        return undefined;
    }
    return Promise.resolve(mirrorSessionDto(ride, session));
  };
  const handleSetRejectionCommand: FixtureCommandHandler = (command) => {
    if (name === "error" && command === "capabilities") {
      return Promise.reject(errorFromDto(CAPABILITIES_ERROR));
    }
    if (name === "pair-failed" && command === "scan_devices") {
      return Promise.reject(errorFromDto(PAIR_SCAN_ERROR));
    }
    if (name === "pair-connect-failed" && command === "pair_device") {
      return Promise.reject(errorFromDto(PAIR_CONNECT_ERROR));
    }
    if (name === "backup-newer" && command === "restore_preview") {
      // UI-44: the stored refusal of a newer backup document — its message
      // names the found and the supported format version; nothing is written.
      return Promise.reject(errorFromDto(BACKUP_NEWER_ERROR));
    }
    return undefined;
  };
  const handlePairScanTimingCommand: FixtureCommandHandler = (command) => {
    if (name === "pair-waiting" && command === "pair_device") {
      // The delayed pairing (ISSUE-272): the busy tile/sheet state stays
      // visible for PAIR_SLOW_MS before the default devices answer arrives.
      return new Promise<unknown>((resolve) => {
        setTimeout(() => resolve(structuredClone(devicesStateFixture)), PAIR_SLOW_MS);
      });
    }
    if (name === "pair-scanning" && command === "scan_devices") {
      // The scanning state (UI-33): the scan stays open until `stop_scan`
      // cancels it, so the progress line and `Stop scan` stay reachable
      // through the harness.
      return new Promise<unknown>((resolve) => {
        pendingScan = resolve;
      });
    }
    if (name === "pair-scanning" && command === "stop_scan") {
      // Cancelling ends the pending scan with the devices seen so far (an
      // empty list here): the screen renders its nothing-found state.
      const resolve = pendingScan;
      pendingScan = null;
      resolve?.({ devices: [] });
      return Promise.resolve(null);
    }
    return undefined;
  };
  const handleFreeRideCommand: FixtureCommandHandler = (command, args) => {
    if (name !== "free" || freeBase === null) return undefined;
    if (command === "start_free_ride") return freeStartRideAnswer(freeBase);
    if (command === "set_control_mode") return freeSetControlModeAnswer(args, freeBase);
    if (command === "set_free_target") return freeSetFreeTargetAnswer(args);
    if (command === "set_gear") return freeSetGearAnswer(args);
    if (command === "session_state") return Promise.resolve(freeSnapshot());
    return undefined;
  };
  const handleNoDeviceCommand: FixtureCommandHandler = (command, args) => {
    if (name === "no-device" && command === "session_state") {
      return Promise.resolve(withControlMode(table.session_state, noDeviceMode));
    }
    if (name === "no-device" && command === "set_control_mode") {
      const asked: GoControlMode = args?.mode === "sim" ? "sim" : "erg";
      if (asked === "erg") return Promise.reject(errorFromDto(NO_DEVICE_MODE_ERROR));
      noDeviceMode = "sim";
      return Promise.resolve(withControlMode(table.session_state, noDeviceMode));
    }
    return undefined;
  };
  const handleAthleteSettingsCommand: FixtureCommandHandler = (command, args) => {
    if (command === "athlete_settings") return Promise.resolve(athleteSettingsAnswer());
    if (command === "save_max_hr" || command === "estimate_max_hr") {
      athleteSettings = structuredClone(table[command]);
      return Promise.resolve(athleteSettingsAnswer());
    }
    if (command === "save_settings") {
      const answer = structuredClone(table.save_settings) as SaveSettingsAnswerDto;
      answer.settings = withAthleteName(answer.settings) as AthleteSettingsDto;
      athleteSettings = answer.settings;
      if (answer.preRide !== null) preRideAfterSave = structuredClone(answer.preRide);
      return Promise.resolve(answer);
    }
    if (command === "save_athlete_name") {
      const request = (args as { request?: { name?: unknown } } | undefined)?.request;
      athleteName = typeof request?.name === "string" ? request.name.trim() : "";
      athleteSettings = withAthleteName(athleteSettings);
      return Promise.resolve(athleteSettingsAnswer());
    }
    return undefined;
  };
  const handleSessionCommand: FixtureCommandHandler = (command, args) => {
    if (command === "step_scale") {
      const delta =
        typeof args?.delta === "number" && Number.isFinite(args.delta) ? args.delta : 0;
      return Promise.resolve(scaleSnapshot(table.step_scale, delta));
    }
    if (command === "session_state") {
      return Promise.resolve(scaleSnapshot(table.session_state));
    }
    if (command === "reopen_notice") {
      return Promise.resolve(reopenNoticeAnswer(table.session_state, args));
    }
    if (command === "next_block") {
      return Promise.resolve(nextBlockAnswer(table.session_state));
    }
    if (command === "resolve_end_decision" && name === "short") {
      // SYNC-18: the short-ride dialog's answer. `discard` drops the ride and
      // answers the idle snapshot the core answers with (the harness cannot
      // empty a store); `save` finalises the ride and answers the summary.
      if (args?.decision === "discard") {
        return Promise.resolve({
          outcome: "discarded",
          session: {
            ...(structuredClone(table.session_state) as SessionStateDto),
            state: "idle",
            paused: false
          }
        });
      }
      return Promise.resolve({ outcome: "saved", summary: summaryFixture });
    }
    return undefined;
  };
  const handleRetentionCommand: FixtureCommandHandler = (command, args) => {
    if (command === "retention_state") {
      return Promise.resolve({
        policy: retentionPolicy,
        preview: previewFor(retentionPolicy)
      });
    }
    if (command === "retention_preview") {
      const asked = args?.policy;
      const policy = asked === "months12" || asked === "months6" ? asked : "keepForever";
      return Promise.resolve(previewFor(policy));
    }
    if (command === "save_retention_policy") {
      const asked = args?.policy;
      if (asked === "months12" || asked === "months6") retentionPolicy = asked;
      else if (asked === "keepForever") retentionPolicy = "keepForever";
      return Promise.resolve({
        policy: retentionPolicy,
        preview: previewFor(retentionPolicy)
      });
    }
    return undefined;
  };
  const setCredentialAnswer = (args: Record<string, unknown> | undefined): Promise<unknown> => {
    // #455: save the typed key/token for ONE provider (the last four go on
    // the record, never the key) and answer the status the core would read.
    const destination = typeof args?.destination === "string" ? args.destination : "intervals";
    const apiKey = typeof args?.apiKey === "string" ? args.apiKey : "";
    const status = syncBaseStatus();
    applyDestinationCredential(status, destination, {
      saved: true,
      lastFour: apiKey.slice(-4),
      state: "saved"
    });
    // A takeover (`Connect on this device`, SYNC-16, CLU-23): the core writes a
    // link record naming this device, so the harness flips a cluster-read row
    // to owned here — the row's link line and takeover action drop, the key
    // entry and Disconnect are enabled.
    if (destination === "intervals") {
      const row = status.destinations?.find((entry) => entry.destination === "intervals");
      if (row !== undefined && row.link?.connectedThroughCluster === true) {
        row.link = {
          ownerDeviceId: "0f1e2d3c4b5a69788796a5b4c3d2e1f0",
          ownerDeviceName: "This device",
          connectedThroughCluster: false,
          ownedHere: true,
          canConnectHere: false
        };
      }
    }
    disconnectedStatus = null;
    syncStatusState = status;
    return Promise.resolve(withSyncRecords(structuredClone(status)) as SyncStatusDto);
  };
  const probeCredentialAnswer = (args: Record<string, unknown> | undefined): Promise<unknown> => {
    // issue 455: the set's probe outcome (`accepted` by default, `rejected`
    // for the `sync-rejected` set) against the status the command starts
    // from; a rejection marks that provider's credential `rejected` (the
    // harness keeps no last-four on a rejected record).
    const destination = typeof args?.destination === "string" ? args.destination : "intervals";
    const probe = table.probe_credential as SyncProbeDto;
    const outcome = probe.outcome === "rejected" ? "rejected" : "accepted";
    const status = syncBaseStatus();
    if (outcome === "rejected") {
      applyDestinationCredential(status, destination, {
        saved: true,
        lastFour: null,
        state: "rejected"
      });
    }
    syncStatusState = status;
    return Promise.resolve({
      outcome,
      httpStatus: probe.httpStatus,
      errorText: probe.errorText,
      status: structuredClone(status)
    } as SyncProbeDto);
  };
  const disconnectAnswer = (args: Record<string, unknown> | undefined): Promise<unknown> => {
    // #455: disconnect ONE provider — Intervals.icu's answer is the cleared
    // status of Q42 = a (its key gone, its four switches off; the queue and
    // every ride stay); Strava and Garmin Connect only lose their own record.
    const destination = typeof args?.destination === "string" ? args.destination : "intervals";
    const status = syncBaseStatus();
    if (destination === "intervals") {
      syncStatusState = disconnectedStatusAnswer(status);
    } else {
      applyDestinationCredential(status, destination, {
        saved: false,
        lastFour: null,
        state: "none"
      });
      syncStatusState = status;
    }
    return Promise.resolve(withSyncRecords(structuredClone(syncStatusState)) as SyncStatusDto);
  };
  const handleSyncCredentialCommand: FixtureCommandHandler = (command, args) => {
    if (command === "set_credential") return setCredentialAnswer(args);
    if (command === "probe_credential") return probeCredentialAnswer(args);
    if (command === "disconnect") return disconnectAnswer(args);
    return undefined;
  };
  const grantSetupRowAnswer = (args: Record<string, unknown> | undefined): Promise<unknown> => {
    const asked = typeof args?.row === "string" ? args.row : "";
    setupRows = setupRows.map((entry) =>
      entry.row === asked ? { ...entry, state: "granted" } : entry
    );
    return Promise.resolve(setupAnswer());
  };
  const completeSetupAnswer = (args: Record<string, unknown> | undefined): Promise<unknown> => {
    // UI-47: `complete_setup { ftpW, maxHrBpm, maxHrSource }` stores the
    // values it was given, marks the first run done and answers the rebuilt
    // DTO with `firstRun: false` — the core's validation refusals stay in
    // the core's tests.
    const ftpW =
      typeof args?.ftpW === "number" && Number.isFinite(args.ftpW)
        ? Math.round(args.ftpW)
        : setupAthlete.ftpW;
    const maxHrBpm =
      typeof args?.maxHrBpm === "number" && Number.isFinite(args.maxHrBpm)
        ? Math.round(args.maxHrBpm)
        : null;
    let maxHrSource: string | null = null;
    if (maxHrBpm !== null) {
      maxHrSource =
        typeof args?.maxHrSource === "string" ? args.maxHrSource : setupAthlete.maxHrSource;
    }
    setupAthlete = { ftpW, ftpIsDefault: false, maxHrBpm, maxHrSource };
    setupFirstRun = false;
    return Promise.resolve(setupAnswer());
  };
  const handleSetupCommand: FixtureCommandHandler = (command, args) => {
    if (command === "setup_state") {
      return Promise.resolve(setupAnswer());
    }
    if (command === "ask_permission") {
      // UI-47: the harness mirrors a granted OS dialog for the row that was
      // asked for (the other rows stay); the core's refusal of an unknown row
      // word is not simulated.
      return grantSetupRowAnswer(args);
    }
    if (command === "open_permission_settings") {
      // UI-51 (BE-94): `open_permission_settings { row }` opens the row's OS
      // settings screen and answers the rebuilt `SetupDto`; the harness
      // mirrors the grant a return from settings makes for that row (the
      // other rows stay). The refusal on a platform with no such route is
      // not simulated.
      return grantSetupRowAnswer(args);
    }
    if (command === "complete_setup") {
      return completeSetupAnswer(args);
    }
    return undefined;
  };
  const handleDiagnosticsCommand: FixtureCommandHandler = (command, args) => {
    if (command === "export_diagnostics") {
      // UI-45: the report write answers the written state of the format that
      // was asked for (`json` or `text`; the harness does not advance state).
      const fixture = args?.format === "text" ? diagnosticsReportTextFixture : diagnosticsReportFixture;
      return Promise.resolve(structuredClone(fixture));
    }
    if (command === "error_reports") {
      return Promise.resolve(structuredClone(errorReportsState));
    }
    if (command === "clear_error_reports") {
      errorReportsState = { reports: [] };
      return Promise.resolve(structuredClone(errorReportsState));
    }
    if (command === "export_error_reports") {
      return Promise.resolve(structuredClone(errorReportExportFixture));
    }
    return undefined;
  };
  const setFieldMappingAnswer = (
    args: Record<string, unknown> | undefined,
    mapping: FieldMappingDto
  ): Promise<unknown> => {
    // UI-48 (SYNC-12): remember one field's opt-out and answer the rebuilt
    // mapping — the count follows the toggle (`enabledCount` of
    // `fieldCount`), the way the core counts the stored record.
    const field = typeof args?.field === "string" ? args.field : "";
    const enabled = args?.enabled === true;
    const fields = mapping.fields.map((entry) =>
      entry.field === field ? { ...entry, enabled } : { ...entry }
    );
    fieldMapping = {
      ...mapping,
      fields,
      enabledCount: fields.filter((entry) => entry.enabled === true).length
    };
    return Promise.resolve(structuredClone(fieldMapping));
  };
  const setAthleteValueDirectionAnswer = (
    args: Record<string, unknown> | undefined,
    values: AthleteValuesDto
  ): Promise<unknown> => {
    // UI-49 (SYNC-15): remember the direction word the control wrote and
    // answer the read after it — the stored direction and the `metadata`
    // switch the screen moves with it.
    const asked = typeof args?.direction === "string" ? args.direction : "off";
    const word = asked === "download" || asked === "twoWay" ? asked : "off";
    athleteValues = { ...values, direction: word, switchOn: word !== "off" };
    return Promise.resolve(structuredClone(athleteValues));
  };
  const acceptAthleteValueProposalAnswer = (
    values: AthleteValuesDto
  ): Promise<unknown> => {
    // UI-49 (SYNC-15, NFR-45): the confirmed FTP write — the proposed value
    // becomes the stored FTP, the athlete record names `intervals` and the
    // fetch instant, the proposal is cleared.
    const proposal = values.proposal ?? null;
    if (proposal !== null) {
      athleteValues = {
        ...values,
        localFtpW: proposal.valueW,
        record: {
          destination: proposal.destination,
          ftpW: proposal.valueW,
          source: proposal.source,
          atEpochMs: proposal.fetchedAtEpochMs
        },
        proposal: null,
        conflict: null
      };
    }
    return Promise.resolve(structuredClone(athleteValues));
  };
  const declineAthleteValueProposalAnswer = (
    values: AthleteValuesDto
  ): Promise<unknown> => {
    // UI-49 (SYNC-15): the stored FTP stays; the proposal is no longer
    // offered.
    athleteValues = { ...values, proposal: null, conflict: null };
    return Promise.resolve(structuredClone(athleteValues));
  };
  const handleSyncRecordCommand: FixtureCommandHandler = (command, args) => {
    if (command === "sync_status" && syncStatusState !== null) {
      return Promise.resolve(withSyncRecords(structuredClone(syncStatusState)) as SyncStatusDto);
    }
    if (command === "set_field_mapping" && fieldMapping !== null) {
      return setFieldMappingAnswer(args, fieldMapping);
    }
    if (command === "set_athlete_value_direction" && athleteValues !== null) {
      return setAthleteValueDirectionAnswer(args, athleteValues);
    }
    if (command === "accept_athlete_value_proposal" && athleteValues !== null) {
      return acceptAthleteValueProposalAnswer(athleteValues);
    }
    if (command === "decline_athlete_value_proposal" && athleteValues !== null) {
      return declineAthleteValueProposalAnswer(athleteValues);
    }
    if (command === "sync_athlete_values" && athleteValues !== null) {
      return Promise.resolve({
        outcome: "unchanged",
        errorText: null,
        values: structuredClone(athleteValues)
      });
    }
    return undefined;
  };
  const handleUnfinishedRideCommand: FixtureCommandHandler = (command) => {
    // issue 462 finding 11 (DATA-01): the waiting ride id the set carries; Resume
    // and Start fresh clear it so the gate screens' next read lets the athlete
    // through (the core's `resume_unfinished_ride` / `start_fresh` do the same).
    if (command === "home_state" && name === "unfinished") {
      return Promise.resolve(homeAnswer());
    }
    return undefined;
  };
  // The role-assignment set (`devices-roles`, issue 554, DEV-04): the harness
  // remembers `set_device_role` and `forget_device` on its own device list,
  // mirroring the core's one-holder rule (a control holder keeps Control, a
  // device without the Control Point capability is `notControllable`, a
  // second device gets `controlHeld`, a metric needs its capability) so the
  // e2e can forget the holder, promote the second trainer and read the new
  // role back from `devices_state`.
  const roleState = name === "devices-roles"
    ? (structuredClone(devicesRolesFixture) as unknown as {
        devices: Array<{ line: DeviceLineDto }>;
        priorities: Array<{ metric: string; deviceIds: string[] }>;
        resolved: Array<{ metric: string; deviceId: string | null; deviceName: string | null }>;
      })
    : null;
  const roleRefusalAnswer = (word: RoleRefusalWord): ErrorDto => ({
    message: ROLE_REFUSAL_SENTENCE[word],
    retryable: false,
    reason: word,
    copyKey: `screens.devices.roleSheet.refused.${word}`
  });
  const lineSupplies = (line: DeviceLineDto, role: string): boolean => {
    if (role === "power") return line.power;
    if (role === "cadence") return line.cadence;
    if (role === "heartRate") return line.heartRate;
    if (role === "speed") return line.speed;
    return false;
  };
  const handleDevicesRoleCommand: FixtureCommandHandler = (command, args) => {
    if (roleState === null) return undefined;
    if (command === "devices_state") return Promise.resolve(structuredClone(roleState));
    if (command === "forget_device") {
      const deviceId = typeof args?.deviceId === "string" ? args.deviceId : "";
      roleState.devices = roleState.devices.filter((row) => row.line.id !== deviceId);
      for (const entry of roleState.priorities) {
        entry.deviceIds = entry.deviceIds.filter((id) => id !== deviceId);
      }
      for (const entry of roleState.resolved) {
        if (entry.deviceId === deviceId) {
          entry.deviceId = null;
          entry.deviceName = null;
        }
      }
      return Promise.resolve(structuredClone(roleState));
    }
    if (command === "set_device_role") {
      const deviceId = typeof args?.deviceId === "string" ? args.deviceId : "";
      const role = typeof args?.role === "string" ? args.role : "";
      const entry = roleState.devices.find((row) => row.line.id === deviceId);
      if (entry === undefined) return Promise.reject(errorFromDto(roleRefusalAnswer("unknown")));
      if (entry.line.role !== role) {
        if (role === "control") {
          const held = roleState.devices.some(
            (row) => row.line.id !== deviceId && row.line.role === "control"
          );
          if (held) return Promise.reject(errorFromDto(roleRefusalAnswer("controlHeld")));
          if (!entry.line.control) return Promise.reject(errorFromDto(roleRefusalAnswer("notControllable")));
        } else if (entry.line.role === "control") {
          return Promise.reject(errorFromDto(roleRefusalAnswer("controlKept")));
        } else if (!lineSupplies(entry.line, role)) {
          return Promise.reject(errorFromDto(roleRefusalAnswer("metricMissing")));
        }
        entry.line.role = role;
      }
      return Promise.resolve(roleState.devices.map((row) => structuredClone(row.line)));
    }
    return undefined;
  };
  const tableCommandAnswer = (command: string): Promise<unknown> => {
    if (command === "resume_unfinished_ride" || command === "start_fresh") {
      unfinishedRideId = null;
    }
    if (!Object.prototype.hasOwnProperty.call(table, command)) {
      const error: ErrorDto = {
        message: `no fixture for command: ${command}`,
        retryable: false
      };
      return Promise.reject(errorFromDto(error));
    }
    if (command === "pre_ride_check") {
      return Promise.resolve(withSyncRecords(structuredClone(preRideAfterSave)));
    }
    const answer = structuredClone(table[command]);
    return Promise.resolve(withSyncRecords(answer));
  };
  // The batch History actions (DATA-09 batch delete, SYNC-08 §6 batch sync,
  // issue 419): the harness derives the answer from the active set's own
  // `ride_history` fixture so `?route=history&fixture=default` and `synced`
  // walk the batch bar. The static JSON answers cannot advance the history
  // read — the screen drops deleted rows locally; DOM tests install their own
  // transport for partial failures, stop states and payload assertions.
  const handleHistoryBatchCommand: FixtureCommandHandler = (command, args) => {
    // `ride_history` honours the template filter of the query the way the core
    // does (the plan-less rows drop with a template chosen), so the harness
    // and the e2e can prove the filter-applies-first selection invariant.
    if (command === "ride_history") {
      const history = table.ride_history as HistoryDto;
      const query = (args as { query?: HistoryQueryDto } | undefined)?.query;
      const workoutId = query?.workoutId ?? null;
      const rides =
        workoutId === null
          ? history.rides
          : history.rides.filter((ride) => ride.workoutId === workoutId);
      return Promise.resolve({
        ...structuredClone(history),
        rides: structuredClone(rides),
        matchedCount: rides.length
      });
    }
    if (command !== "delete_rides" && command !== "sync_rides") return undefined;
    const rides = (table.ride_history as HistoryDto).rides;
    const requested = Array.isArray(args?.rideIds)
      ? (args.rideIds as unknown[]).filter((id): id is string => typeof id === "string")
      : [];
    if (command === "delete_rides") {
      const remote = Array.isArray(args?.remote) ? (args.remote as unknown[]) : [];
      const deleted = requested
        .map((rideId) => rides.find((entry) => entry.rideId === rideId))
        .filter((entry): entry is HistoryRideDto => entry !== undefined)
        .map((entry) => ({
          rideId: entry.rideId,
          deletedAtEpochMs: entry.startedAtEpochMs,
          remote: entry.remoteTargets.includes("intervals") && remote.includes("intervals")
            ? [{ destination: "intervals", outcome: "deleted", httpStatus: 204 }]
            : []
        }));
      const deletedIds = new Set(deleted.map((entry) => entry.rideId));
      const failed = requested
        .filter((rideId) => !deletedIds.has(rideId))
        .map((rideId) => ({ rideId, message: "no such ride" }));
      return Promise.resolve({ deleted, failed });
    }
    let queued = 0;
    const skipped: Array<{ rideId: string; reason: string }> = [];
    for (const rideId of requested) {
      const entry = rides.find((ride) => ride.rideId === rideId);
      if (entry === undefined) {
        skipped.push({ rideId, reason: "notFound" });
        continue;
      }
      if (entry.syncState === "synced") {
        skipped.push({ rideId, reason: "alreadySynced" });
        continue;
      }
      if (entry.syncState === "conflict") {
        skipped.push({ rideId, reason: "conflict" });
        continue;
      }
      queued += 1;
    }
    return Promise.resolve({ queued, skipped, stop: null });
  };
  const commandHandlers: FixtureCommandHandler[] = [
    handleClusterCommand,
    handleMirrorRideCommand,
    handleSetRejectionCommand,
    handlePairScanTimingCommand,
    handleFreeRideCommand,
    handleNoDeviceCommand,
    handleAthleteSettingsCommand,
    handleSessionCommand,
    handleRetentionCommand,
    handleSyncCredentialCommand,
    handleSetupCommand,
    handleDiagnosticsCommand,
    handleSyncRecordCommand,
    handleUnfinishedRideCommand,
    handleDevicesRoleCommand,
    handleHistoryBatchCommand
  ];
  return (command, args) => {
    for (const handler of commandHandlers) {
      const answer = handler(command, args);
      if (answer !== undefined) return answer;
    }
    return tableCommandAnswer(command);
  };
}

