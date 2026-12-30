// Settings screen actions, dialog types and the backup-flow element
// constants — split out of `screens/Settings.ts` (pure move: the action
// names, the doc comments and their order are unchanged).

/** The sb-action names the settings screen handles (and the shell may observe). */
export const SETTINGS_ACTIONS = {
  editAthleteName: "editAthleteName",
  editFtp: "editFtp",
  editMaxHr: "editMaxHr",
  editRetention: "editRetention",
  athleteNameSave: "athleteNameSave",
  athleteNameCancel: "athleteNameCancel",
  // Re-emitted to the shell after a successful save so the wide navigation
  // rail can show (or drop) the athlete line without re-reading the store.
  athleteNameChanged: "athleteNameChanged",
  ftpSave: "ftpSave",
  ftpCancel: "ftpCancel",
  // The shared FtpStepper's step actions (the Settings FTP dialog's draft).
  ftpDecrease: "ftpDecrease",
  ftpIncrease: "ftpIncrease",
  maxHrMode: "maxHrMode",
  maxHrEstimate: "maxHrEstimate",
  maxHrSave: "maxHrSave",
  maxHrCancel: "maxHrCancel",
  retentionApply: "retentionApply",
  retentionCancel: "retentionCancel",
  deleteOld: "deleteOld",
  deleteConfirm: "deleteOldConfirm",
  deleteCancel: "deleteOldCancel",
  retry: "retry",
  // UI-35: the Devices row (routed to `pair` compact / `devices` wide). The
  // per-ride connection log is reached under Diagnostics only (#411).
  openDevices: "openDevices",
  // UI-45: the Diagnostics card's action — the one entry into the
  // diagnostics screen (`diagnostics` route, DSN-09 acceptance).
  openDiagnostics: "openDiagnostics",
  // UI-47: the Setup card's action — the one entry into the setup screen
  // (`setup` route, §8.11 "reachable again from settings").
  openSetup: "openSetup",
  // issue 344: the Sync card — the one entry into the Sync screen (`sync` route).
  openSync: "openSync",
  // Cluster-Sync-MVP: the Cluster card — the one entry into the cluster screen
  // (`cluster` route) in both widths (DSN-10 entry, plan §4.3).
  openCluster: "openCluster",
  // The `Backup & restore` pref row opens its dialog (issue 677).
  openBackup: "openBackup",
  // UI-42 (DSN-08, DATA-10, WKT-25): the dialog's two flow entries (UI-44),
  // the `Restore starter workouts` action (BE-74) and the dialog close.
  backupNow: "backupNow",
  restoreBackup: "restoreBackup",
  restoreStarters: "restoreStarters",
  backupClose: "backupClose"
} as const;

/**
 * The backup/restore flow element (UI-44, the export flow's pattern): the
 * Settings screen appends `<sb-backup-flow mode="backup|restore">` when
 * `Back up now` / `Restore…` is pressed and drops it when the flow emits
 * `sb-action { name: "backupFlowClose" }` (the flow may also remove itself).
 * UI-44 defines the element; this screen supplies only the mode and the slot.
 */
export const BACKUP_FLOW_TAG = "sb-backup-flow";
export const BACKUP_FLOW_CLOSE_ACTION = "backupFlowClose";
export type BackupFlowMode = "backup" | "restore";

/** The five dialogs the Settings screen can open. */
export type SettingsDialog = "athleteName" | "ftp" | "maxHr" | "retention" | "backup";

/** The two modes of the Max-HR dialog (SegmentedControl segments). */
export type MaxHrMode = "measured" | "estimate";
