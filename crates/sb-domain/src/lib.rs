//! StatsBiker domain.
//!
//! Pure model and pure policy: values, invariants and state machines that
//! decide what a ride *is*. Nothing here performs I/O, spawns work, reads the
//! clock or pays for a serialiser. See `docs/architecture/README.md` §2 and
//! ADR-0002.
//!
//! Placement rules for this crate (enforced by `scripts/check-architecture.sh`):
//!
//! * no `serde` — wire and storage types are adapter-local (ADR-0004);
//! * no async runtime and no `async fn` — ports are synchronous (ADR-0005);
//! * no `std::fs`, `std::net`, `std::env`, `std::process`, no clock reads;
//! * no dependency except `thiserror` (allowlist in the crate manifest).

#![forbid(unsafe_code)]

pub mod athlete_name;
pub mod athlete_value;
pub mod cluster_link;
pub mod cluster_session;
pub mod cluster_status;
pub mod connection_limit;
pub mod connection_log;
pub mod content_hash;
pub mod date;
pub mod device;
pub mod device_failure;
pub mod error;
pub mod execution;
pub mod export;
pub mod fault;
pub mod free_target;
pub mod gap;
pub mod gear;
pub mod hr_zone;
pub mod import;
pub mod mode;
pub mod mode_switch;
pub mod notice;
pub mod pause;
pub mod plan;
pub mod plan_snapshot;
pub mod power_curve;
pub mod reconnect;
pub mod record;
pub mod ride;
pub mod role_refusal;
pub mod scale;
pub mod setpoint;
pub mod settings;
pub mod short_ride;
pub mod sim;
pub mod starter;
pub mod summary;
pub mod sync;
pub mod workout;
pub mod workout_import;
pub mod zone;

pub use athlete_name::{ATHLETE_NAME_MAX_CHARS, normalize_athlete_name};
pub use athlete_value::{
    AthleteValueConflict, AthleteValueDirection, AthleteValueNewer, AthleteValueSource,
    AthleteValueWinner, LocalAthleteValue, RemoteAthleteValue, compare_athlete_value, newer_of,
};
pub use cluster_session::{
    ACTION_ACK_TIMEOUT_MS, ApplyOutcome, AuthorityBasis, CAPABILITY_CONTROL, CAPABILITY_READ,
    CLAIM_REPUBLISH_MS, ChallengerFacts, ClaimOutcome, ClusterDeviceId, DEMOTE_MS,
    DISPLAY_ONLY_WORD, ELECTION_COOLDOWN_MS, ElectionCandidate, ElectionDecision,
    ElectionObservation, ElectionTrigger, EventLedger, GrantAuthority, GrantOutcome, GrantRefusal,
    HYSTERESIS_TICKS, INVENTORY_REFRESH_MS, IncumbentFacts, LinkAttempt, LinkMeter, MemberKind,
    NO_ELIGIBLE_MAIN, PERMIT_TTL_MS, PROXY_STALE_MS, Permit, PermitTable, Presence,
    REACH_ELIGIBLE_MIN, REACH_GOOD_LOSS_PERMILLE_MAX, REACH_GOOD_RTT_P95_MAX_MS,
    REACH_USABLE_RTT_P95_MAX_MS, REACH_WIRED_MIN_MBPS, REACH_WIRED_RTT_P95_MAX_MS,
    RECONNECT_WINDOW_MS, Reach, ReachMeasurements, ReachMeter, ReachProbe, RenewOutcome,
    SCORE_FULL_LOSS_PERMILLE_MAX, SCORE_FULL_RSSI_MIN_DBM, SCORE_FULL_RTT_P95_MAX_MS,
    SCORE_RECOMPUTE_MS, SCORE_USABLE_LOSS_PERMILLE_MAX, SCORE_USABLE_RECONNECTS_MAX,
    SCORE_USABLE_RSSI_MIN_DBM, SCORE_USABLE_RTT_P95_MAX_MS, SCORE_WINDOW_MS,
    SESSION_CHUNK_RAW_BYTES, SESSION_HEARTBEAT_MS, SESSION_LOST_AFTER_BEATS,
    SESSION_MAX_MESSAGE_BYTES, SESSION_PROTO, SNAPSHOT_METRICS_MS, STOP_WRITES_MS, SessionAction,
    SessionEvent, SessionRole, SubmitOutcome, TRAINER_KIND, UNSEAT_MARGIN, UnseatTracker, Weight,
    WriteVerdict, challenger_beats_incumbent, clean_leave_accepted, competing_claim,
    cooldown_remaining_ms, decide_election, link_score, may_hold_permit, members_after_clean_leave,
    owner_loss_fallback, p95_ms, preferred_candidate, presence_from_heartbeat, quorum_held,
    rank_candidates, reach, record_only, weight_of,
};
pub use cluster_status::{
    ClusterStateWord, ClusterStatus, ClusterStatusLatch, SessionHead, aggregate_cluster_state,
    cluster_status_head, peer_cluster_state,
};
pub use connection_limit::ConnectionLimit;
pub use connection_log::{CONNECTION_LOG_FORMAT_VERSION, ConnectionLogEntry, ConnectionLogEvent};
pub use content_hash::content_hash;
pub use date::{CalendarDate, months_before_epoch_ms};
pub use device::{
    DeviceId, DeviceState, Metric, SIGNAL_FAIR_MIN_DBM, SIGNAL_GOOD_MIN_DBM, SignalWord, SourceId,
    SourcePriority, resolve_source, signal_word,
};
pub use device_failure::DeviceFailure;
pub use error::DomainError;
pub use execution::{
    BOUNDARY_WRITE_BOUND_MS, BlockCursor, CadenceWindow, ErgPolicy, RampPolicy, ResumedExecution,
    SMOOTHING_WINDOWS_S, SmoothingPolicy, advance_block, block_elapsed_ms, momentary_target,
    resume_execution,
};
pub use export::{
    ExportFormat, ExportLap, ExportModel, ExportPoint, ExportRow, ExportSnapshot, ExportStamp,
    SourceChange, ride_export,
};
pub use fault::{
    AUTO_ACK_DEADLINE_MS, FaultContext, FaultDetection, FaultEvent, FaultMonitor, FaultResolution,
    FaultUpdate, HYSTERESIS_MS, IN_BAND_CONFIRM_MS, MIN_CADENCE_INSIDE_PERCENT,
    NO_RESPONSE_AFTER_MS, NO_RESPONSE_MAX_SHIFT_W, NO_RESPONSE_MIN_CHANGE_W, PowerSample,
    ResolutionBy, SETTLING_MS, WINDOW_MS, inside_band, outside_band,
};
pub use free_target::{FREE_TARGET_MAX_W, FREE_TARGET_MIN_W, FREE_TARGET_STEP_W, FreeTarget};
pub use gap::{
    EXPECTED_SAMPLE_PERIOD_MS, GAP_AFTER_MS, GapCause, GapTracker, RideGap, restart_gaps,
};
pub use gear::{
    GEAR_COUNT, GEAR_DEFAULT, GEAR_MAX, GEAR_MIN, GEAR_SWITCH_FALLBACK, GEAR_WATT_SETTLE_MS,
    GearLevel, GearWattModel, gear_level,
};
pub use hr_zone::{
    HR_ZONE_BAND_COUNT, HR_ZONE_PERCENT_EDGES, HrSample, HrZoneBand, HrZoneTime,
    MAX_HR_ESTIMATE_MAX_AGE, MAX_HR_ESTIMATE_MIN_AGE, MAX_HR_MAX_BPM, MAX_HR_MIN_BPM,
    MAX_HR_TYPICAL_DEVIATION, MaxHr, MaxHrSource, estimate_max_hr, hr_zone_shares_permille,
    hr_zone_times, hr_zones, ride_hr_zone_times,
};
pub use import::{
    IMPORT_ACTIVITY_ID_MAX_CHARS, IMPORT_DUPLICATE_SAME_ID,
    IMPORT_DUPLICATE_SAME_START_AND_DEVICES, IMPORT_EVENT_ACTIVITY, IMPORT_OUTCOME_DUPLICATE,
    IMPORT_OUTCOME_FAILED, IMPORT_OUTCOME_IMPORTED, IMPORT_OUTCOME_UNPARSABLE, ImportFormat,
    ImportProvenance, ImportSource, ImportedActivity, import_ride_id, imported_ride_record,
};
pub use mode::ControlMode;
pub use mode_switch::{
    LadderStep, ModeSwitch, ModeSwitchDecision, ModeSwitchEffect, SIM_UNSUPPORTED_REASON,
    SwitchLink, SwitchRefusal, SwitchTarget,
};
pub use notice::{
    NOTICE_COOLDOWN_MS, NOTICE_PRIMARY_ACTION, NOTICE_SECONDARY_ACTION, Notice,
    NoticeAcknowledgedBy, NoticeAction, NoticeActionSlots, NoticeActionability, NoticeAnnouncement,
    NoticeBook, NoticeCause, NoticeLogEntry, NoticeLogEvent, NoticePhase, NoticeSeverity,
    NoticeSource, NoticeSpec, NoticeState, notice_action_slots, notice_phase,
};
pub use pause::{PAUSE_STEP_DOWN_PERCENT, Pause, PauseEvent, RESUME_LEAD_IN, Resume, stepped_down};
pub use plan::{
    Block, CADENCE_MAX_RPM, CADENCE_MIN_RPM, MAX_REPEATS, MIN_REPEATS, Plan, PlanChecksum,
    RepeatGroup, Segment, SegmentKind, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate,
    build_plan, resolve_block,
};
pub use plan_snapshot::{PlanSnapshotBlock, RidePlanSnapshot};
pub use power_curve::{
    POWER_CURVE_DURATIONS_S, POWER_CURVE_GAP_HORIZON_MS, PowerCurvePoint, max_power_curve,
    power_curve,
};
pub use reconnect::{
    RECONNECT_BACKOFF_CAP_MS, RECONNECT_INITIAL_BACKOFF_MS, ReconnectAttempt, ReconnectLadder,
    ReconnectOutcome, reconnect_delay_ms,
};
pub use record::{
    DeviceRole, EndedBy, InterventionKind, RIDE_RECORD_SCHEMA_VERSION, RideDevice, RideHeader,
    RideIntervention, RideRecord, StartModeSource,
};
pub use ride::{Committed, Millis, RideId, RideLog, Sample};
pub use role_refusal::RoleRefusal;
pub use scale::{
    FtpScale, ResolvedTarget, SCALE_DEFAULT_N, SCALE_MAX_N, SCALE_MIN_N, SCALE_STEP_MAX_D,
    SCALE_STEP_MIN_D, ScaleStep, clamp_scale_n,
};
pub use setpoint::{
    AttemptOutcome, ERG_TOLERANCE_FLOOR_W, ERG_TOLERANCE_PERCENT, Fault, FaultClass,
    SetpointAttempt, SetpointMachine, SetpointState, erg_tolerance,
};
pub use settings::{
    AthleteSettings, AthleteSettingsView, AudioCategories, RetentionPolicy, RunningSettings,
    SettingsPatch, apply_settings_patch, athlete_settings_view, normalize_settings_patch,
};
pub use short_ride::{EndRequirement, SHORT_RIDE_LIMIT_MS, end_requirement, wall_clock_ms};
pub use sim::{GearLearn, SimGear, sim_entry_target};
pub use starter::starter_templates;
pub use summary::{
    GRAPH_MAX_POINTS, GraphPoint, IntervalSummary, RideGraph, RideSummary, SweetSpotSummary,
    ZoneSummary, summarize_ride,
};
pub use sync::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_AUTH, AUDIT_EVENT_CONFLICT, AUDIT_EVENT_DELETE,
    AUDIT_EVENT_QUEUE, AUDIT_EVENT_REPAIR, AUDIT_EVENT_RESOLVE, AUDIT_EVENT_SAME_CONTENT_HASH,
    AUDIT_EVENT_UPLOAD, AUDIT_OUTCOME_ALREADY_SYNCED, AUDIT_OUTCOME_AUTH_REJECTED,
    AUDIT_OUTCOME_FAILED, AUDIT_OUTCOME_QUEUED, AUDIT_OUTCOME_RATE_LIMITED,
    AUDIT_OUTCOME_REMOTE_DELETE_FAILED, AUDIT_OUTCOME_REMOTE_DELETED, AUDIT_OUTCOME_SUPPRESSED,
    AUDIT_OUTCOME_UPLOADED, BatchSyncStep, CONFLICT_FIELD_DURATION, CONFLICT_FIELD_NAME,
    CONFLICT_FIELD_START, ConflictResolution, EXTERNAL_ID_PREFIX, REMOTE_CHECK_INTERVAL_MS,
    RETRY_LADDER, RemoteActivity, RemoteCheck, RemoteDeleteOutcome, RideSyncWord, SyncBatchSkip,
    SyncBatchStop, SyncConflictField, SyncConflictReason, SyncCredentialState, SyncState,
    UploadOutcome, WrittenActivity, batch_sync_gate, batch_sync_step, compare_remote_activity,
    external_id, format_duration_hms, format_utc_stamp, holds_remote_copy, next_wait,
    projected_ride_sync_word, remote_check_due, retry_after, ride_sync_word, state_for_outcome,
    stops_queue,
};
pub use workout::{FTP_DEFAULT_W, FTP_MAX_W, FTP_MIN_W, Target, Watt, validate_ftp};
pub use workout_import::{
    FIRST_IMPORT_REVISION, ImportedCadence, ImportedDuration, ImportedSegment, ImportedStep,
    ImportedTarget, ImportedTemplate, ImportedWorkout, LibraryTemplate, TemplateDecision,
    TemplateProvenance, WORKOUT_IMPORT_ID_MAX_CHARS, WorkoutImportOutcome, WorkoutImportSource,
    convert_imported_workout, imported_template_id, reconcile_workout_import, template_fingerprint,
};
pub use zone::{
    PowerBandRange, PowerZoneRange, SWEET_SPOT_COLOUR_TOKEN, SWEET_SPOT_LABEL,
    SWEET_SPOT_LOWER_PERCENT, SWEET_SPOT_NAME, SWEET_SPOT_UPPER_PERCENT,
    ZONE_LOWER_BOUNDS_PERMILLE, ZONE_MODEL, Zone, in_sweet_spot, in_sweet_spot_permille,
    power_zone_ranges, sweet_spot_range, zone_of, zone_of_permille,
};

#[cfg(test)]
mod tests {
    /// The domain is clock-free and I/O-free; the only thing a pure test needs
    /// to prove is that it links without a runtime.
    #[test]
    fn crate_is_usable_without_a_runtime() {
        assert_eq!(crate::Watt::new(200).unwrap().value(), 200);
    }
}
