//! TypeScript generation for the `sb-ipc` DTOs (Q5 = b).
//!
//! One function produces `ui/src/ipc.generated.ts` from the Rust DTOs with
//! ts-rs. It lives here so the generator (`examples/export_ts.rs`), the
//! freshness test (`tests/ts_export.rs`) and the committed file have one
//! source. The file is written by shell redirection:
//!
//!   cargo run -p sb-ipc --example export_ts > ui/src/ipc.generated.ts
//!
//! Numbers are emitted as `number` for `u64`/`i64`: JSON numbers arrive in
//! JavaScript as IEEE doubles, not as `bigint`.

use ts_rs::{Config, TS};

use crate::{
    AthleteSettingsDto, EstimateMaxHrDto, HeartRateZoneDto, PowerBandDto, PowerZoneDto,
    SaveAthleteNameDto, SaveMaxHrDto,
};
use crate::{
    AthleteValueConflictDto, AthleteValueProposalDto, AthleteValueRecordDto, AthleteValueRunDto,
    AthleteValuesDto, BackupPreviewDto, BackupResultDto, ConflictFieldDto, FieldMappingDto,
    FieldMappingFieldDto, GarminImportDto, ResolveConflictDto, RestorePreviewDto, RestoreResultDto,
    SchemaBackupDto, SchemaMigrationDto, SchemaRollbackDto, SchemaStatusDto, SetCredentialDto,
    SyncAuditDto, SyncAuditEntryDto, SyncAuditExportDto, SyncAuditPreviewDto, SyncConflictDto,
    SyncCredentialDto, SyncDestinationRowDto, SyncLinkDto, SyncProbeDto, SyncQueueRowDto,
    SyncStatusDto,
};
use crate::{
    BatchDeleteResultDto, BatchItemFailureDto, DeleteRideResultDto, DuplicateCandidateDto,
    ExportFormatDto, ExportPreviewDto, ExportResultDto, HrZoneTimeDto, MergeResultDto,
    MergeRidesDto, RemoteDeleteDto, RetentionPolicyDto, RetentionPreviewDto, RetentionStateDto,
    SyncItemSkipDto, SyncRidesResultDto,
};
use crate::{
    BlockDto, CapabilitiesDto, DeviceLineDto, EndDecisionAnswerDto, EndDecisionDto, EndWorkoutDto,
    ErrorDto, GraphPointDto, HistoryDto, HistoryQueryDto, HistoryRideDto, HistoryWorkoutDto,
    HomeDto, IntervalAvgDto, LibrarySlotDto, LiveGraphDto, LiveReadoutDto, LiveSampleDto,
    NoticeDto, OverviewBlockDto, PairedDto, PlanDto, PlannedEntryDto, PowerCurvePointDto,
    PreRideDto, ProfileBlockDto, ProfileRepeatDto, RepeatControlDto, RideGraphDto, RideStateDto,
    SampleDto, SaveSettingsAnswerDto, SaveSettingsDto, SessionStateDto, SignalDto,
    StarterRestoreDto, SummaryDto, SummaryIntervalDto, SweetSpotDto, SyncStateDto, TargetDto,
    TargetValueDto, WorkoutImportRunDto, WorkoutLibraryDto, WorkoutProfileDto, WorkoutSummaryDto,
    ZoneShareDto,
};
use crate::{
    BootFailureDto, BootPhaseDto, CapabilityRowDto, ClusterLogDto, ClusterLogEntryDto,
    DiagnosticsDto, DiagnosticsReportDto, ErrorReportDto, ErrorReportsDto, StorageDto,
};
use crate::{
    ClusterHlcDto, ClusterPairedPeerDto, ClusterPairingDto, ClusterPairingOutcomeDto,
    ClusterPeerDto, ClusterRefusedPeerDto, ClusterReplicationDto, ClusterRideDesiredDto,
    ClusterRideDto, ClusterRideMetricsDto, ClusterRideSampleDto, ClusterSessionDto,
    ClusterSessionKnownDto, ClusterSessionLeaseDto, ClusterSessionMemberDto,
    ClusterSessionNoticeDto, ClusterSessionPermitDto, ClusterSessionQuorumDto, ClusterStateDto,
    ClusterThisDeviceDto,
};
use crate::{
    ConnectionLogExportDto, ConnectionLogPreviewDto, RideUploadDto, SyncSwitchDto, SyncSwitchesDto,
};
use crate::{
    DeviceMetricReadingDto, DeviceReadingRowDto, DeviceReadingsDto, DeviceRowDto, DevicesDto,
    DiscoveredDeviceDto, MetricPriorityDto, ResolvedSourceDto, ScanResultDto, SensorFactsDto,
    ValueReadingDto,
};
use crate::{SetupAthleteDto, SetupDto, SetupPermissionRowDto};

/// Header of the generated file. No timestamp: the output is deterministic so
/// regeneration produces no diff.
pub const HEADER: &str = "\
// Generated file - do not edit by hand.
// Source: crates/sb-ipc/src/lib.rs (the DTOs derive ts_rs::TS).
// Regenerate: cargo run -p sb-ipc --example export_ts > ui/src/ipc.generated.ts
// Freshness:  cargo test -p sb-ipc --test ts_export (CI fails on diff)
// Do not add command wrappers here; hand-written wrappers live in ipc.ts.
";

/// Every DTO in `sb-ipc`, in the order the UI contract lists them.
pub fn typescript() -> String {
    let cfg = Config::new().with_large_int("number");
    let decls = [
        SampleDto::decl(&cfg),
        HrZoneTimeDto::decl(&cfg),
        ExportFormatDto::decl(&cfg),
        ExportPreviewDto::decl(&cfg),
        ExportResultDto::decl(&cfg),
        RideStateDto::decl(&cfg),
        ErrorDto::decl(&cfg),
        CapabilitiesDto::decl(&cfg),
        PairedDto::decl(&cfg),
        RepeatControlDto::decl(&cfg),
        ProfileRepeatDto::decl(&cfg),
        ProfileBlockDto::decl(&cfg),
        WorkoutProfileDto::decl(&cfg),
        WorkoutSummaryDto::decl(&cfg),
        LibrarySlotDto::decl(&cfg),
        WorkoutLibraryDto::decl(&cfg),
        WorkoutImportRunDto::decl(&cfg),
        StarterRestoreDto::decl(&cfg),
        PlannedEntryDto::decl(&cfg),
        DeviceLineDto::decl(&cfg),
        HomeDto::decl(&cfg),
        TargetValueDto::decl(&cfg),
        TargetDto::decl(&cfg),
        BlockDto::decl(&cfg),
        PlanDto::decl(&cfg),
        PreRideDto::decl(&cfg),
        SaveSettingsDto::decl(&cfg),
        SaveSettingsAnswerDto::decl(&cfg),
        IntervalAvgDto::decl(&cfg),
        OverviewBlockDto::decl(&cfg),
        LiveSampleDto::decl(&cfg),
        LiveGraphDto::decl(&cfg),
        NoticeDto::decl(&cfg),
        SignalDto::decl(&cfg),
        LiveReadoutDto::decl(&cfg),
        SessionStateDto::decl(&cfg),
        EndWorkoutDto::decl(&cfg),
        EndDecisionDto::decl(&cfg),
        EndDecisionAnswerDto::decl(&cfg),
        ZoneShareDto::decl(&cfg),
        SweetSpotDto::decl(&cfg),
        SummaryIntervalDto::decl(&cfg),
        GraphPointDto::decl(&cfg),
        RideGraphDto::decl(&cfg),
        PowerCurvePointDto::decl(&cfg),
        SyncStateDto::decl(&cfg),
        SummaryDto::decl(&cfg),
        HistoryQueryDto::decl(&cfg),
        HistoryRideDto::decl(&cfg),
        HistoryWorkoutDto::decl(&cfg),
        HistoryDto::decl(&cfg),
        HeartRateZoneDto::decl(&cfg),
        PowerZoneDto::decl(&cfg),
        PowerBandDto::decl(&cfg),
        AthleteSettingsDto::decl(&cfg),
        SaveMaxHrDto::decl(&cfg),
        EstimateMaxHrDto::decl(&cfg),
        SaveAthleteNameDto::decl(&cfg),
        DuplicateCandidateDto::decl(&cfg),
        MergeRidesDto::decl(&cfg),
        MergeResultDto::decl(&cfg),
        RetentionPolicyDto::decl(&cfg),
        RetentionPreviewDto::decl(&cfg),
        RetentionStateDto::decl(&cfg),
        RemoteDeleteDto::decl(&cfg),
        DeleteRideResultDto::decl(&cfg),
        BatchItemFailureDto::decl(&cfg),
        BatchDeleteResultDto::decl(&cfg),
        SyncItemSkipDto::decl(&cfg),
        SyncRidesResultDto::decl(&cfg),
        DiscoveredDeviceDto::decl(&cfg),
        ScanResultDto::decl(&cfg),
        DeviceRowDto::decl(&cfg),
        SensorFactsDto::decl(&cfg),
        MetricPriorityDto::decl(&cfg),
        ResolvedSourceDto::decl(&cfg),
        DevicesDto::decl(&cfg),
        DeviceMetricReadingDto::decl(&cfg),
        DeviceReadingRowDto::decl(&cfg),
        ValueReadingDto::decl(&cfg),
        DeviceReadingsDto::decl(&cfg),
        ConnectionLogPreviewDto::decl(&cfg),
        ConnectionLogExportDto::decl(&cfg),
        SyncSwitchDto::decl(&cfg),
        SyncSwitchesDto::decl(&cfg),
        RideUploadDto::decl(&cfg),
        SyncLinkDto::decl(&cfg),
        SyncDestinationRowDto::decl(&cfg),
        FieldMappingFieldDto::decl(&cfg),
        FieldMappingDto::decl(&cfg),
        AthleteValueRecordDto::decl(&cfg),
        AthleteValueProposalDto::decl(&cfg),
        AthleteValueConflictDto::decl(&cfg),
        AthleteValuesDto::decl(&cfg),
        AthleteValueRunDto::decl(&cfg),
        GarminImportDto::decl(&cfg),
        SyncQueueRowDto::decl(&cfg),
        SyncStatusDto::decl(&cfg),
        SyncProbeDto::decl(&cfg),
        SyncCredentialDto::decl(&cfg),
        SyncAuditEntryDto::decl(&cfg),
        SyncAuditDto::decl(&cfg),
        SyncAuditPreviewDto::decl(&cfg),
        SyncAuditExportDto::decl(&cfg),
        ConflictFieldDto::decl(&cfg),
        SyncConflictDto::decl(&cfg),
        SetCredentialDto::decl(&cfg),
        ResolveConflictDto::decl(&cfg),
        BackupPreviewDto::decl(&cfg),
        BackupResultDto::decl(&cfg),
        RestorePreviewDto::decl(&cfg),
        RestoreResultDto::decl(&cfg),
        SchemaMigrationDto::decl(&cfg),
        SchemaBackupDto::decl(&cfg),
        SchemaStatusDto::decl(&cfg),
        SchemaRollbackDto::decl(&cfg),
        StorageDto::decl(&cfg),
        CapabilityRowDto::decl(&cfg),
        ClusterLogEntryDto::decl(&cfg),
        ClusterLogDto::decl(&cfg),
        DiagnosticsDto::decl(&cfg),
        DiagnosticsReportDto::decl(&cfg),
        ErrorReportDto::decl(&cfg),
        ErrorReportsDto::decl(&cfg),
        BootPhaseDto::decl(&cfg),
        BootFailureDto::decl(&cfg),
        SetupPermissionRowDto::decl(&cfg),
        SetupAthleteDto::decl(&cfg),
        SetupDto::decl(&cfg),
        ClusterThisDeviceDto::decl(&cfg),
        ClusterPeerDto::decl(&cfg),
        ClusterPairedPeerDto::decl(&cfg),
        ClusterHlcDto::decl(&cfg),
        ClusterReplicationDto::decl(&cfg),
        ClusterRefusedPeerDto::decl(&cfg),
        ClusterPairingDto::decl(&cfg),
        ClusterPairingOutcomeDto::decl(&cfg),
        ClusterSessionQuorumDto::decl(&cfg),
        ClusterSessionMemberDto::decl(&cfg),
        ClusterSessionPermitDto::decl(&cfg),
        ClusterSessionLeaseDto::decl(&cfg),
        ClusterSessionKnownDto::decl(&cfg),
        ClusterSessionNoticeDto::decl(&cfg),
        ClusterRideDesiredDto::decl(&cfg),
        ClusterRideMetricsDto::decl(&cfg),
        ClusterRideSampleDto::decl(&cfg),
        ClusterRideDto::decl(&cfg),
        ClusterSessionDto::decl(&cfg),
        ClusterStateDto::decl(&cfg),
    ];
    let mut out = String::from(HEADER);
    out.push('\n');
    for decl in decls {
        out.push_str("export ");
        out.push_str(&decl);
        out.push_str("\n\n");
    }
    let mut out = out.trim_end().to_owned();
    out.push('\n');
    out
}
