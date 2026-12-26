//! Freshness gate for ui/src/ipc.generated.ts (Q5 = b).
//!
//! The committed file is read at compile time with `include_str!` and compared
//! with what ts-rs generates from the DTOs. A DTO rename without regenerating
//! fails `cargo test --workspace`; CI also regenerates and checks `git diff`.

const COMMITTED: &str = include_str!("../../../ui/src/ipc.generated.ts");

#[test]
fn ipc_generated_ts_is_current() {
    let expected = sb_ipc::ts::typescript();
    assert_eq!(
        COMMITTED, expected,
        "ui/src/ipc.generated.ts is stale; run \
         `cargo run -p sb-ipc --example export_ts > ui/src/ipc.generated.ts`"
    );
}

#[test]
fn every_dto_is_present() {
    for name in [
        "ExportFormatDto",
        "ExportPreviewDto",
        "ExportResultDto",
        "HrZoneTimeDto",
        "SampleDto",
        "RideStateDto",
        "ErrorDto",
        "CapabilitiesDto",
        "PairedDto",
        "RepeatControlDto",
        "ProfileRepeatDto",
        "ProfileBlockDto",
        "WorkoutProfileDto",
        "WorkoutSummaryDto",
        "LibrarySlotDto",
        "WorkoutLibraryDto",
        "WorkoutImportRunDto",
        "StarterRestoreDto",
        "PlannedEntryDto",
        "DeviceLineDto",
        "HomeDto",
        "TargetValueDto",
        "TargetDto",
        "BlockDto",
        "PlanDto",
        "PreRideDto",
        "SaveSettingsDto",
        "IntervalAvgDto",
        "OverviewBlockDto",
        "LiveSampleDto",
        "LiveGraphDto",
        "NoticeDto",
        "SignalDto",
        "LiveReadoutDto",
        "SessionStateDto",
        "ZoneShareDto",
        "SweetSpotDto",
        "SummaryIntervalDto",
        "GraphPointDto",
        "RideGraphDto",
        "SyncStateDto",
        "SummaryDto",
        "HistoryQueryDto",
        "HistoryRideDto",
        "HistoryWorkoutDto",
        "HistoryDto",
        "HeartRateZoneDto",
        "PowerZoneDto",
        "PowerBandDto",
        "AthleteSettingsDto",
        "SaveMaxHrDto",
        "EstimateMaxHrDto",
        "DuplicateCandidateDto",
        "MergeRidesDto",
        "MergeResultDto",
        "RetentionPolicyDto",
        "RetentionPreviewDto",
        "RetentionStateDto",
        "DeleteRideResultDto",
        "DiscoveredDeviceDto",
        "ScanResultDto",
        "DeviceRowDto",
        "SensorFactsDto",
        "MetricPriorityDto",
        "ResolvedSourceDto",
        "DevicesDto",
        "DeviceMetricReadingDto",
        "DeviceReadingRowDto",
        "ValueReadingDto",
        "DeviceReadingsDto",
        "ConnectionLogPreviewDto",
        "ConnectionLogExportDto",
        "SyncSwitchDto",
        "SyncSwitchesDto",
        "RideUploadDto",
        "AthleteValueRecordDto",
        "AthleteValueProposalDto",
        "AthleteValueConflictDto",
        "AthleteValuesDto",
        "AthleteValueRunDto",
        "GarminImportDto",
        "SyncQueueRowDto",
        "SyncStatusDto",
        "SyncProbeDto",
        "SyncCredentialDto",
        "SyncAuditEntryDto",
        "SyncAuditDto",
        "SyncAuditPreviewDto",
        "SyncAuditExportDto",
        "ConflictFieldDto",
        "SyncConflictDto",
        "SetCredentialDto",
        "ResolveConflictDto",
        "BackupPreviewDto",
        "BackupResultDto",
        "RestorePreviewDto",
        "RestoreResultDto",
        "StorageDto",
        "CapabilityRowDto",
        "DiagnosticsDto",
        "DiagnosticsReportDto",
        "ErrorReportDto",
        "ErrorReportsDto",
        "SetupPermissionRowDto",
        "SetupAthleteDto",
        "SetupDto",
    ] {
        assert!(
            COMMITTED.contains(&format!("export type {name} = ")),
            "{name} is missing from ui/src/ipc.generated.ts"
        );
    }
}
