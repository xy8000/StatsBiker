//! StatsBiker ports — the hexagon's edge.
//!
//! A port is a trait plus the domain types it speaks. It is owned by the
//! inside: the use case decides what it needs, the adapter conforms. Three
//! rules hold for every file here, and `scripts/check-architecture.sh` checks
//! the first two mechanically:
//!
//! 1. ports speak **domain types** (`Watt`, `Sample`, `RideId`); an adapter's
//!    wire type never appears in a signature;
//! 2. no `serde`, no async, no I/O — a port that could be implemented by a
//!    Vec is a port that can be tested without a device;
//! 3. every method returns `Result<_, PortError>` or a plain value; a port
//!    never panics on a device condition and never logs.
//!
//! The **unit-of-work boundary** is the `append` call on [`RideLogPort`] and
//! the `save` call on [`SettingsPort`]: one call is one durable transaction
//! (see each trait's own documentation).

#![forbid(unsafe_code)]

pub mod app_exit;
pub mod background;
pub mod backup_files;
pub mod capabilities;
pub mod clock;
pub mod cluster;
pub mod cluster_replication;
pub mod cluster_session;
pub mod document_write;
pub mod duplicates;
pub mod error;
pub mod error_reports;
pub mod failures;
pub mod fullscreen;
pub mod gear_watts;
pub mod history;
pub mod import;
pub mod library;
pub mod notifications;
pub mod planned;
pub mod radio_signals;
pub mod recording;
pub mod remembered;
pub mod report;
pub mod retention;
pub mod ride_log;
pub mod schema;
pub mod screen_awake;
pub mod secret;
pub mod session_store;
pub mod settings;
pub mod setup;
pub mod store_export;
pub mod store_restore;
pub mod sync;
pub mod trainer;
pub mod workout_import;

pub use app_exit::AppExitPort;
pub use background::ClusterKeepAlivePort;
pub use backup_files::{BackupFilesPort, WrittenBackup};
pub use capabilities::{HostCapabilities, HostCapabilitiesPort, LocalNetworkAccess};
pub use clock::ClockPort;
pub use cluster::{
    AdvertIgnoreReason, CLUSTER_IDENTITY_KEY_REF, CLUSTER_LOG_LIMIT, CLUSTER_LOG_VIEW_LIMIT,
    CLUSTER_MAX_FRAME_BYTES, CLUSTER_PREFERRED_PORT, CLUSTER_PROTOCOL_VERSION,
    CLUSTER_SERVICE_TYPE, ClusterCommandSink, ClusterDiscoveryPort, ClusterDiscoveryState,
    ClusterError, ClusterFrameDirection, ClusterFrameTraceEntry, ClusterIdentityPort,
    ClusterLaneNotes, ClusterLinkDiagnostics, ClusterLinkPort, ClusterLogEntry, ClusterLogKind,
    ClusterPeerLink, ClusterPlatform, ClusterServicePort, ClusterSnapshot, ClusterTransportKind,
    ClusterTrustStorePort, DISCOVERY_REFRESH_INTERVAL_MS, DialIntent, IgnoredAdvert,
    LINK_LOST_SILENCE_MS, LinkOutcome, PAIRING_CODE_LEN, PAIRING_CODE_VALID_MS,
    PAIRING_MAX_ATTEMPTS, PAIRING_ROLL_MS, PAIRING_VALID_ROLLS, PairingCode, PairingFailure,
    PairingOutcome, PeerAdvert, PeerLinkMeasurement, RefusalReason, RefusedPeer, ThisDevice,
    TrustedPeer, is_pairing_code, pairing_view, short_id,
};
pub use cluster_replication::{
    ApplyOutcome, ChangeOp, ClusterApplySink, ClusterReplicationStorePort, EntityKind, Hlc,
    KindDigest, LinkRecord, PeerCursor, PeerReplicationState, REP_CHUNK_RAW_BYTES, REP_VERSION,
    RepChange, ReplicatedRecord, ReplicationState, decide_apply, decide_delete,
};
pub use cluster_session::{
    ClusterRideEvent, ClusterRidePosition, ClusterRideRead, ClusterRideSample,
    ClusterSessionKnownDevice, ClusterSessionLease, ClusterSessionMember, ClusterSessionMemberRow,
    ClusterSessionMeta, ClusterSessionNotice, ClusterSessionPermit, ClusterSessionPermitRow,
    ClusterSessionQuorum, ClusterSessionState, ClusterSessionStorePort, KnownDevice, LinkScore,
    NoticeSeverity, PeripheralCapability, PeripheralState, ProxiedReading, PublishedPeripheral,
    SESSION_CHUNK_RAW_BYTES, SESSION_MAX_MESSAGE_BYTES, SESSION_PROTO, SessionCommand,
    SessionCommandAck, SessionMemberRole, SessionNoticeKind, SessionPhase, WindowStats,
    session_contract_words,
};
pub use document_write::DocumentWritePort;
pub use duplicates::{
    DUPLICATE_REASON_SAME_CONTENT_HASH, DUPLICATE_REASON_SAME_START_AND_DEVICES,
    DuplicateCandidate, DuplicateEvidence, DuplicateReason, DuplicatesPort, MergedSources,
    RideMerge, detect_duplicate_candidates,
};
pub use error::PortError;
pub use error_reports::{
    ERROR_KIND_ANDROID, ERROR_KIND_KOTLIN_INIT, ERROR_KIND_LAUNCH, ERROR_KIND_REPORT,
    ERROR_KIND_RUST_PANIC, ERROR_KIND_START_ERROR, ErrorReportFile, ErrorReportPort,
};
pub use failures::{
    ERROR_CLASS_APP, ERROR_CLASS_LANE_STALLED, ERROR_CLASS_LANE_STOPPED, ERROR_CLASS_REPLICATION,
    FAILURE_DETAIL_MAX_CHARS, FAILURE_ENTITY_ID_MAX_CHARS, FAILURE_HLC_MAX_CHARS,
    FAILURE_RING_LIMIT, FailureOperation, FailureRecord, FailureRing, FailureScope, clean_text,
    current_command, enter_command, failure_ring, failure_snapshot, record_failure,
    record_failure_at,
};
pub use fullscreen::FullscreenPort;
pub use gear_watts::TrainerGearWattsPort;
pub use history::{
    HistoryPort, HistoryRange, HistoryRide, HistorySort, HistoryWorkout, RideHistoryQuery,
    RideSyncState,
};
pub use import::{
    ImportActivityOutcome, ImportActivityReport, ImportActivityRequest, ImportAuditEntry,
    ImportAuditLog, ImportAuditOutcome, ImportAuditPort, ImportListOutcome, ImportListReport,
    ImportListRequest, ImportSourcePort, RemoteImportActivity, import_enabled,
};
pub use library::{ImportedTemplatePort, LibraryLoad, LibrarySourcePort, StarterRestore};
pub use notifications::{
    LiveNotificationPort, NotificationAction, NotificationActionSink, NotificationRole,
    RideNotification,
};
pub use planned::{PlannedEntry, PlannedEntryPort};
pub use radio_signals::{OsRadioSignal, RadioSignalSink};
pub use recording::RideRecordingPort;
pub use remembered::{RememberedDevice, RememberedDevicesPort};
pub use report::{DiagnosticsReportEntry, diagnostics_report_entry};
pub use retention::{
    DELETION_REASON_ATHLETE, DELETION_REASON_RETENTION, DeletionReason, RetentionPort,
    RetentionPreview, RetentionPreviewQuery, RideDeletion,
};
pub use ride_log::{
    Committed, DeviceRole, EndedBy, Finalised, FinalisedPowerSeries, InterventionKind,
    RIDE_RECORD_SCHEMA_VERSION, RideDevice, RideGap, RideHeader, RideIntervention, RideLogPort,
    RideRecord, StartModeSource,
};
pub use sb_domain::DeviceFailure;
pub use sb_domain::Plan;
pub use sb_domain::RemoteDeleteOutcome;
pub use sb_domain::SyncCredentialState;
pub use sb_domain::UploadOutcome;
pub use sb_domain::cluster_status::ClusterStatus;
pub use sb_domain::{ConflictResolution, RemoteActivity, SyncConflictField};
pub use schema::{BackupInfo, SchemaMigration, SchemaPort, SchemaStatus};
pub use screen_awake::ScreenAwakePort;
pub use secret::{KeystoreAvailability, REDACTED, Secret, SecretPort, credential_reference};
pub use session_store::SessionStore;
pub use settings::{
    AthleteSettings, AudioCategories, ControlMode, RetentionPolicy, SettingsPatch, SettingsPort,
};
pub use setup::{SetupPermission, SetupPermissionRow, SetupPermissionState};
pub use store_export::{FULL_STORE_FORMAT_VERSION, StoreExportPort};
pub use store_restore::{RestoreReport, StoreRestorePort};
pub use sync::{
    ActivityRequest, AthleteFtpPushOutcome, AthleteFtpPushReport, AthleteFtpPushRequest,
    AthleteValueConflict, AthleteValueDirection, AthleteValueNewer, AthleteValuePort,
    AthleteValueProposal, AthleteValueRead, AthleteValueReadOutcome, AthleteValueRecord,
    AthleteValueRequest, AthleteValueSource, AthleteValueWinner, CredentialProbeOutcome,
    CredentialProbePort, CredentialProbeReport, CredentialProbeRequest, FIELD_SOURCE_PRIVATE,
    FIELD_SOURCE_RIDE, FIELD_SOURCE_RIDE_NOTES, FIELD_SOURCE_RIDE_TITLE, FieldMapping,
    FieldMappingField, LocalAthleteValue, MappedField, RemoteActivityPort, RemoteAthleteValue,
    RemoteDeletePort, RemoteDeleteReport, RideFilePort, RideSyncRecord, SyncActor,
    SyncAthleteValuesPort, SyncAuditEntry, SyncAuditLog, SyncConflictRecord, SyncCredentialRecord,
    SyncCredentialsPort, SyncDestination, SyncFailure, SyncFieldMappingPort, SyncJob,
    SyncQueuePort, SyncRemoteCheckPort, SyncSwitchKind, SyncSwitches, SyncSwitchesPort,
    UploadFields, UploadPort, UploadReport, UploadRequest, compare_athlete_value,
    redact_credentials,
};
pub use trainer::{
    Ack, BodyLocation, Capabilities, DeviceKind, DiscoveredTrainer, MissingCharacteristic,
    MissingCharacteristics, READ_ONLY_TRAINER_REASON, RememberedConnect, RememberedIdentity,
    SampleTick, ScanCancel, ScanHandle, SensorFacts, TrainerPort,
};
pub use workout_import::{
    WorkoutImportReport, WorkoutImportRequest, WorkoutImportSourcePort, WorkoutReadOutcome,
};
