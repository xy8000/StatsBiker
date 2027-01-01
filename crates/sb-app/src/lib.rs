//! StatsBiker use cases.
//!
//! This crate is the only place that knows *both* a port and a piece of the
//! model. It is allowed to be imperative — it is the script of a ride — but it
//! owns no technology: no `tokio`, no `btleplug`, no `serde`, no file path.
//!
//! The first vertical slice of W1 lives in [`RideSession`]:
//!
//! ```text
//! pair()  ──scan/connect/request control──▶ TrainerPort
//! start() ──open the log──────────────────▶ RideLogPort
//! target()──resolve %FTP, write target────▶ TrainerPort  (SetpointMachine state)
//! pump()  ──drain samples, one append─────▶ RideLogPort  (one transaction per tick)
//! pause() ──20 % rule, freeze clock───────▶ TrainerPort + domain Pause
//! ```
//!
//! Nothing above can be done without a device, and nothing here can be done
//! without a fake device — which is the proof that the port is real.
//!
//! The three-tap flow is [`SessionHost`]: the owned host a shell holds across
//! its commands (BE-04), passing a [`SessionPorts`] bundle per call. Every
//! snapshot of a running ride carries the live read model ([`LiveReadout`]);
//! [`WorkoutFlow`] is the borrowed wrapper over the same host.

#![forbid(unsafe_code)]

pub mod backup;
pub mod cluster;
pub mod cluster_inventory;
pub mod cluster_measure;
pub mod cluster_replication;
pub mod cluster_session;
pub mod connection_log_export;
pub mod detail;
pub mod device_forgetting;
pub mod device_pairing;
pub mod devices;
pub mod devices_state;
pub mod diagnostics;
pub mod duplicates;
pub mod error;
pub mod error_reports;
pub mod export;
pub mod flow;
pub mod history;
pub mod import_run;
pub mod library;
pub mod link_state;
pub mod live;
pub mod memory;
pub mod notices;
pub mod notifications;
pub mod pairing;
pub mod planned;
pub mod power_curve_max;
pub mod readings;
pub mod recovery;
pub mod retention;
pub mod schema;
pub mod session;
pub mod settings;
pub mod setup;
pub mod signals;
pub mod sync_audit_export;
pub mod sync_batch;
pub mod sync_conflict;
pub mod sync_credential;
pub mod sync_dedupe;
pub mod sync_delete;
pub mod sync_field_mapping;
pub mod sync_probe;
pub mod sync_remote;
pub mod sync_repair;
pub mod sync_run;
pub mod sync_settings;
pub mod sync_status;
pub mod sync_upload;
pub mod values;
pub mod workout_import;

pub use backup::{
    BackupFacts, BackupWritten, backup_store, restore_into_fresh, restore_report_from,
    restore_report_from_document, restore_target_rides, suggested_backup_file_name,
};
pub use cluster::{
    ClusterPairedPeerView, ClusterPairingView, ClusterPeerView, ClusterStateView, ClusterStateWord,
    ClusterStatus, PAIRING_ROLL_EVERY_MS, PAIRING_VALID_FOR_MS, aggregate_cluster_state,
    build_view, cancel_pairing, cluster_state, connect, disconnect, ensure_identity,
    link_class_word, link_of, pair_with_code, pairing_is_live, peer_cluster_state, platform_word,
    refresh_discovery, scan_discovery, short_id, start_pairing, unpair,
};
pub use cluster_inventory::{
    PERIPHERAL_PROTOCOL, known_devices, owned_proxied_readings, peripheral_kind_word,
    published_peripherals,
};
pub use cluster_replication::{
    ClusterHlcView, ClusterReplicationView, ReplicationState, peer_replication_view,
    replication_state_line,
};
pub use cluster_session::{
    ClusterRideMetricsView, ClusterRideSampleView, ClusterRideView, ClusterSessionKnownView,
    ClusterSessionLeaseView, ClusterSessionMemberView, ClusterSessionNoticeView,
    ClusterSessionPermitView, ClusterSessionQuorumView, ClusterSessionView, cluster_ride_view,
    notice_copy_key, permit_expires_in_ms, permit_view, session_view,
};
pub use connection_log_export::{
    ConnectionLogExportFormat, ConnectionLogPreview, StoredConnectionLog, connection_log_preview,
    connection_log_suggested_file_name, newest_logged_ride, no_connection_log_preview,
    read_connection_log_for_export,
};
pub use detail::{RideDetail, ride_detail};
pub use device_pairing::DiscoveredDevice;
pub use devices::{
    BleContention, DeviceEntry, DeviceRegistry, DeviceTransition, NO_DEVICE_REASON, ResolvedSources,
};
pub use devices_state::{DevicesState, MetricPriorityRow, ResolvedSourceRow};
pub use diagnostics::{
    CAPABILITY_ROW_ANT, CAPABILITY_ROW_BACKGROUND_RECORDING, CAPABILITY_ROW_BLE,
    CAPABILITY_ROW_NOTIFICATIONS, CapabilityRow, DiagnosticsContext, DiagnosticsSyncPorts,
    DiagnosticsView, HostFacts, NOT_CONFIGURED_STATE, ProcessFacts, StartupFacts, StartupStage,
    StorageHealth, capability_rows, diagnostics, report_entries,
};
pub use duplicates::{duplicate_candidates, merge_rides};
pub use error::AppError;
pub use error_reports::{
    BootFailure, BootPhase, ERROR_REPORTS_EXPORT_VERSION, ErrorReport, MAX_ERROR_REPORT_BYTES,
    MAX_ERROR_REPORTS, boot_failure_report, clear_error_reports, error_reports,
    error_reports_export_text, order_reports, record_boot_failure,
};
pub use export::{
    ExportPreview, StoredExport, export_preview, read_for_export, suggested_file_name,
};
pub use flow::{
    FreeRidePreparation, FreeRideWrite, GearPreparation, GearWattUpdate, GoPreparation, GoWrite,
    MAX_READINGS_PER_POLL, ModeOutcome, ModePreparation, ModeWrite, NoticeOutcome,
    NoticePreparation, NoticeWrite, PreRideView, ReconnectJob, ReconnectResult, ResumePreparation,
    SIM_UNSUPPORTED_REASON, SessionHost, SessionPorts, SessionSettings, SessionSnapshot,
    SessionState, StartWrite, TickWork, WorkoutFlow, release_then_gear,
};
pub use history::{
    HISTORY_WINDOW_30_DAYS_MS, HistoryListing, HistoryQuery, history_cutoff_epoch_ms, ride_history,
};
pub use import_run::{
    GarminImportView, ImportRideLog, ImportRunPorts, ImportRunReport, ImportRunStop,
    garmin_import_state, run_import,
};
pub use library::{
    LibraryListing, LibrarySlot, RepeatControl, SLOT_MINUTES, StarterRestoreDto, WorkoutLibrary,
    WorkoutRow, nearest_slot, restore_starters,
};
pub use link_state::{
    LinkReconcileReport, SyncLinkView, link_owner_or_refuse, link_view, reconcile_link_ownership,
};
pub use live::{
    IntervalAvg, LiveReadout, LiveSample, MetricReading, OverviewBlock, STALE_AFTER_MS,
};
pub use memory::{DeviceMemory, reconnect_order, remembered_identity};
pub use notices::{NoticeView, notice_body, notice_title};
pub use notifications::{
    LiveAction, LiveRideView, LiveRole, Metric, MirrorNotificationTracker, NOT_APPLIED_TIMEOUT_MS,
    NOT_APPLIED_WINDOW_MS, format_duration, mirror_view, owner_view, render,
};
pub use pairing::{Paired, pair};
pub use planned::{PlannedRow, planned_from, preselect_workout, record_last_ridden};
pub use power_curve_max::power_curve_max;
pub use readings::{
    DeviceMetricReading, DeviceReadingRow, DeviceReadings, ReadingCache, TargetMode, TargetReading,
    ValueReading, ValueType, device_readings,
};
pub use recovery::{RecoveredRide, recover_unfinished_ride};
pub use retention::{
    delete_expired_rides, delete_ride, delete_ride_with_reason, retention_cutoff_epoch_ms,
    retention_preview,
};
pub use sb_ports::{
    AthleteValueProposal, AthleteValueRecord, BodyLocation, CLUSTER_LOG_LIMIT,
    CLUSTER_LOG_VIEW_LIMIT, Capabilities, ClusterDiscoveryState, ClusterLogEntry, ClusterLogKind,
    ClusterPlatform, ClusterTransportKind, CredentialProbeOutcome, DeletionReason, DeviceKind,
    DuplicateCandidate, DuplicateReason, FieldMapping, FieldMappingField, HistoryRange,
    HistoryRide, HistorySort, HistoryWorkout, HostCapabilities, LocalNetworkAccess, MergedSources,
    MissingCharacteristic, MissingCharacteristics, NoticeSeverity, PairingFailure, PairingOutcome,
    PeerAdvert, PeripheralCapability, PeripheralState, READ_ONLY_TRAINER_REASON, RefusalReason,
    RefusedPeer, RetentionPolicy, RetentionPreview, RideDeletion, RideMerge, RideSyncState,
    SensorFacts, SessionMemberRole, SessionNoticeKind, StarterRestore, SyncDestination,
    SyncSwitchKind, SyncSwitches, SyncSwitchesPort, ThisDevice, TrustedPeer,
};
pub use schema::{
    NO_PRE_MIGRATION_BACKUP_REASON, SchemaBackupView, SchemaMigrationView, SchemaStatusView,
    rollback_schema, schema_status,
};
pub use session::{RideCore, RideSession, TargetTicket, TargetWriteOutcome};
pub use settings::{AthleteSettingsView, Settings, athlete_settings_view};
pub use setup::{
    SetupAthleteView, SetupPermissionRowView, SetupView, ask_permission, complete_setup,
    open_permission_settings, setup_athlete_view, setup_permission_rows, setup_state,
};
pub use signals::{
    BEEP_INTERVAL_MS, COUNTDOWN_MS, RideSignal, SHORT_INTERVAL_MAX_S, SignalKind, SignalTick,
    SignalTracker, observe_plan_block,
};
pub use sync_audit_export::{read_sync_audit_for_export, sync_audit_suggested_file_name};
pub use sync_batch::{SyncRideSkip, SyncRidesOutcome, SyncRidesPorts, remote_targets, sync_rides};
pub use sync_conflict::{ConflictView, ResolvedConflict, resolve, sync_conflict};
pub use sync_credential::{
    CredentialView, credential_reference, credential_state, credential_state_for, mark_rejected,
    mark_rejected_for, set_credential, set_credential_for, sync_disconnect, sync_disconnect_for,
};
pub use sync_dedupe::{Suppressed, suppress_duplicate};
pub use sync_delete::{
    BatchDeleteFailure, BatchDeleteOutcome, RemoteDeletePorts, RemoteDeleteRecord, RideDeleteStore,
    RideWithRemoteDeletion, delete_ride_with_remote, delete_rides,
};
pub use sync_field_mapping::FieldMappingSettings;
pub use sync_probe::{
    CredentialProbePorts, CredentialProbeView, NO_CREDENTIAL_REASON, probe_credential,
    probe_credential_for,
};
pub use sync_remote::{
    RemoteCheckOutcome, RemoteCheckPorts, RemoteCheckReport, RemoteCheckSkip, check_remote,
    check_remote_rides,
};
pub use sync_repair::repair;
pub use sync_run::{
    CREDENTIAL_REFERENCE, EarlierRidesAnswer, RunCredential, RunStop, SyncRunPorts, SyncRunReport,
    attempt_ride_now, earlier_ride_count, enqueue_earlier_rides, enqueue_if_enabled, run_due,
    run_now,
};
pub use sync_settings::SyncSettings;
pub use sync_status::{
    DESTINATION_WORD, SyncAuditEntryView, SyncAuditView, SyncDestinationView, SyncQueueRowView,
    SyncStatusPorts, SyncStatusView, ride_summary_sync_state, ride_summary_sync_state_word,
    sync_audit, sync_status,
};
pub use sync_upload::upload_finalised_ride;
pub use values::{
    ATHLETE_VALUE_DESTINATION, AcceptedAthleteValue, AthleteValueState, ValueDecision,
    ValueSyncOutcome, ValueSyncPorts, ValueSyncReport, accept_athlete_value_proposal,
    athlete_value_state, decide_athlete_value, decline_athlete_value_proposal,
    record_local_ftp_confirmation, set_athlete_value_direction,
    set_athlete_value_direction_by_word, sync_athlete_values,
};
pub use workout_import::{
    DESTINATION as WORKOUT_IMPORT_DESTINATION, WORKOUT_IMPORT_AUDIT_CATEGORY,
    WORKOUT_IMPORT_AUDIT_EVENT, WORKOUT_IMPORT_NEWEST, WORKOUT_IMPORT_OLDEST,
    WORKOUT_IMPORT_OUTCOME_IMPORTED, WorkoutImportPorts, WorkoutImportRun, WorkoutImportStop,
    run_workout_import,
};
