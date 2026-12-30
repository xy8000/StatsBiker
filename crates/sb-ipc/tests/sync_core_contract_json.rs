//! RC-11 — the sync core contract (SYNC-02, SYNC-05, SYNC-07, SYNC-09): golden
//! JSON for the queue row, the sync status, the credential record, the audit
//! log, the conflict and their inputs; the D-V4-9 state word lists; the
//! negative contract (no key in an answer, no job/progress/cancel type and no
//! field named `disconnect`; `disconnect {}` itself is a command since
//! Q42 = a).
//!
//! No `std::fs` here — arch rule R5 scans test code too, so the golden files
//! are read with `include_str!`.

use sb_ipc::{
    AthleteValueConflictDto, AthleteValueProposalDto, AthleteValueRecordDto, AthleteValueRunDto,
    AthleteValuesDto, ConflictFieldDto, FieldMappingDto, FieldMappingFieldDto, GarminImportDto,
    HistoryRideDto, ResolveConflictDto, SetCredentialDto, SyncAuditDto, SyncAuditEntryDto,
    SyncConflictDto, SyncCredentialDto, SyncDestinationRowDto, SyncLinkDto, SyncQueueRowDto,
    SyncStateDto, SyncStatusDto, sync_link_dto, sync_switches_dto,
};

const SYNC_QUEUE_ROW_GOLDEN: &str = include_str!("golden/sync_queue_row_dto.json");
const SYNC_DESTINATION_ROW_GOLDEN: &str = include_str!("golden/sync_destination_row_dto.json");
const SYNC_LINK_GOLDEN: &str = include_str!("golden/sync_link_dto.json");
const FIELD_MAPPING_FIELD_GOLDEN: &str = include_str!("golden/field_mapping_field_dto.json");
const FIELD_MAPPING_GOLDEN: &str = include_str!("golden/field_mapping_dto.json");
const ATHLETE_VALUE_RECORD_GOLDEN: &str = include_str!("golden/athlete_value_record_dto.json");
const ATHLETE_VALUE_PROPOSAL_GOLDEN: &str = include_str!("golden/athlete_value_proposal_dto.json");
const ATHLETE_VALUE_CONFLICT_GOLDEN: &str = include_str!("golden/athlete_value_conflict_dto.json");
const ATHLETE_VALUES_GOLDEN: &str = include_str!("golden/athlete_values_dto.json");
const ATHLETE_VALUE_RUN_GOLDEN: &str = include_str!("golden/athlete_value_run_dto.json");
const GARMIN_IMPORT_GOLDEN: &str = include_str!("golden/garmin_import_dto.json");
const SYNC_STATUS_GOLDEN: &str = include_str!("golden/sync_status_dto.json");
const SYNC_STATUS_EMPTY_GOLDEN: &str = include_str!("golden/sync_status_empty_dto.json");
const SYNC_CREDENTIAL_GOLDEN: &str = include_str!("golden/sync_credential_dto.json");
const SYNC_CREDENTIAL_NONE_GOLDEN: &str = include_str!("golden/sync_credential_none_dto.json");
const SYNC_CREDENTIAL_REJECTED_GOLDEN: &str =
    include_str!("golden/sync_credential_rejected_dto.json");
const SYNC_AUDIT_ENTRY_GOLDEN: &str = include_str!("golden/sync_audit_entry_dto.json");
const SYNC_AUDIT_GOLDEN: &str = include_str!("golden/sync_audit_dto.json");
const CONFLICT_FIELD_GOLDEN: &str = include_str!("golden/conflict_field_dto.json");
const SYNC_CONFLICT_GOLDEN: &str = include_str!("golden/sync_conflict_dto.json");
const SYNC_CONFLICT_REMOTE_MISSING_GOLDEN: &str =
    include_str!("golden/sync_conflict_remote_missing_dto.json");
const SET_CREDENTIAL_GOLDEN: &str = include_str!("golden/set_credential_dto.json");
const RESOLVE_CONFLICT_GOLDEN: &str = include_str!("golden/resolve_conflict_dto.json");

/// D-V4-9: the six destination-level words (the summary's `SyncStateDto.state`
/// and the status's `state`).
const DESTINATION_STATE_WORDS: [&str; 6] = [
    "notConfigured",
    "queued",
    "uploading",
    "synced",
    "conflict",
    "failed",
];

/// D-V4-9: the five queue-row words — the destination words a queue row can
/// carry (`notConfigured` never names a row; a row is work for a configured
/// destination).
const QUEUE_ROW_STATE_WORDS: [&str; 5] = ["queued", "uploading", "synced", "conflict", "failed"];

/// D-V4-9 / PLT-05: the five ride-level words (`HistoryRideDto.syncState`).
const RIDE_STATE_WORDS: [&str; 5] = ["localOnly", "pending", "synced", "conflict", "failed"];

/// The eight commands RC-11 fixes; `disconnect {}` answers `SyncStatusDto`
/// (Q42 = a, SYNC-16: the key goes, the four switches return to off, the
/// queue and every ride stay).
const COMMANDS: [&str; 8] = [
    "sync_status",
    "sync_audit",
    "set_credential",
    "sync_now",
    "repair_ride",
    "sync_conflict",
    "resolve_conflict",
    "disconnect",
];

const DUMMY_KEY: &str = "test-key-not-real";

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

fn sorted_keys(value: &serde_json::Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(|key| key.as_str())
        .collect();
    keys.sort_unstable();
    keys
}

fn collect_keys<'a>(value: &'a serde_json::Value, keys: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, inner) in map {
                keys.push(key.as_str());
                collect_keys(inner, keys);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_keys(item, keys);
            }
        }
        _ => {}
    }
}

fn queue_row() -> SyncQueueRowDto {
    SyncQueueRowDto {
        ride_id: "ride-7f3a".into(),
        started_at_epoch_ms: 1_797_444_000_000,
        workout_name: Some("Sweet Spot 60".into()),
        destination: "intervals",
        state: "queued",
        attempts: 2,
        next_attempt_at_epoch_ms: Some(1_797_445_320_000),
        http_status: Some(429),
        error_text: Some("429 Too Many Requests".into()),
    }
}

fn credential_saved() -> SyncCredentialDto {
    SyncCredentialDto {
        saved: true,
        last_four: Some("7f2a".into()),
        state: "saved",
    }
}

fn credential_none() -> SyncCredentialDto {
    SyncCredentialDto {
        saved: false,
        last_four: None,
        state: "none",
    }
}

fn audit_entry() -> SyncAuditEntryDto {
    SyncAuditEntryDto {
        at_epoch_ms: 1_797_445_260_000,
        destination: "intervals",
        category: "rideUpload".into(),
        event: "upload".into(),
        outcome: "uploaded".into(),
        http_status: Some(201),
        error_text: None,
        actor: "automatic",
    }
}

fn conflict_field() -> ConflictFieldDto {
    ConflictFieldDto {
        field: "name".into(),
        local_value: "Sweet Spot 60".into(),
        remote_value: "Sweet Spot".into(),
    }
}

fn status_with_queue() -> SyncStatusDto {
    SyncStatusDto {
        destination: "intervals",
        state: "queued",
        last_synced_at_epoch_ms: Some(1_797_445_260_000),
        queued_count: 1,
        conflict_count: 0,
        next_attempt_at_epoch_ms: Some(1_797_445_320_000),
        credential: credential_saved(),
        switches: sync_switches_dto("intervals", false, false, false, true),
        queue: vec![queue_row()],
        destinations: vec![destination_row_intervals(), destination_row_strava()],
        field_mapping: Some(field_mapping_strava()),
        athlete_values: Some(athlete_values()),
        garmin_import: Some(garmin_import()),
    }
}

fn status_empty() -> SyncStatusDto {
    SyncStatusDto {
        destination: "intervals",
        state: "notConfigured",
        last_synced_at_epoch_ms: None,
        queued_count: 0,
        conflict_count: 0,
        next_attempt_at_epoch_ms: None,
        credential: credential_none(),
        switches: sync_switches_dto("intervals", false, false, false, false),
        queue: Vec::new(),
        destinations: vec![
            SyncDestinationRowDto {
                destination: "intervals",
                state: "notConfigured",
                last_synced_at_epoch_ms: None,
                queued_count: 0,
                remote_id: None,
                ride_id: None,
                credential: credential_none(),
                link: link_unowned(),
            },
            SyncDestinationRowDto {
                destination: "strava",
                state: "notConfigured",
                last_synced_at_epoch_ms: None,
                queued_count: 0,
                remote_id: None,
                ride_id: None,
                credential: credential_none(),
                link: link_unowned(),
            },
        ],
        field_mapping: Some(field_mapping_strava()),
        athlete_values: Some(athlete_values_fresh()),
        garmin_import: Some(garmin_import_fresh()),
    }
}

/// The link state of a fresh store (CLU-20, plan §10.3): no link record at
/// all — no owner named, nothing connected through the cluster, this device
/// may connect.
fn link_unowned() -> SyncLinkDto {
    SyncLinkDto {
        owner_device_id: None,
        owner_device_name: None,
        connected_through_cluster: false,
        owned_here: false,
        can_connect_here: true,
    }
}

/// The link state of the Intervals.icu row: this device owns the link and
/// holds the key, so no `Connect on this device` is offered.
fn link_owned_here() -> SyncLinkDto {
    SyncLinkDto {
        owner_device_id: Some("9c1f0b2c3d4e5f60718293a4b5c6d8f3".into()),
        owner_device_name: Some("Laptop".into()),
        connected_through_cluster: false,
        owned_here: true,
        can_connect_here: false,
    }
}

/// The link state of the Strava row: a paired peer holds the key —
/// `Connected through cluster · Pixel 8` with `Connect on this device`
/// underneath (plan §10.1 decision 6).
fn link_paired_peer() -> SyncLinkDto {
    SyncLinkDto {
        owner_device_id: Some("a1b2c3d4e5f60718293a4b5c6d8f3e9".into()),
        owner_device_name: Some("Pixel 8".into()),
        connected_through_cluster: true,
        owned_here: false,
        can_connect_here: true,
    }
}

/// The Intervals.icu row of the golden destination list: one ride waiting, the
/// upload instant of its own last successful upload, no upload identity yet.
fn destination_row_intervals() -> SyncDestinationRowDto {
    SyncDestinationRowDto {
        destination: "intervals",
        state: "queued",
        last_synced_at_epoch_ms: Some(1_797_445_260_000),
        queued_count: 1,
        remote_id: None,
        ride_id: None,
        credential: credential_saved(),
        link: link_owned_here(),
    }
}

/// The Strava row of the golden destination list (DSN-07 2026-12-12:
/// `Strava`, `Connected`, `upload 2847193642 · ride 8f3c2a1b`): synced, the
/// upload id BE-80 recorded as the remote id and the ride it belongs to.
fn destination_row_strava() -> SyncDestinationRowDto {
    SyncDestinationRowDto {
        destination: "strava",
        state: "synced",
        last_synced_at_epoch_ms: Some(1_797_444_900_000),
        queued_count: 0,
        remote_id: Some("2847193642".into()),
        ride_id: Some("8f3c2a1b".into()),
        credential: credential_saved(),
        link: link_paired_peer(),
    }
}

/// The drawn DSN-07 defaults of the Strava field mapping: Name `Ride title`
/// on, Description `Ride notes` off, Privacy `Private` on, Sport type `Ride`
/// on — three of four.
fn field_mapping_strava() -> FieldMappingDto {
    FieldMappingDto {
        destination: "strava",
        fields: vec![
            FieldMappingFieldDto {
                field: "name",
                source: "Ride title".into(),
                enabled: true,
            },
            FieldMappingFieldDto {
                field: "description",
                source: "Ride notes".into(),
                enabled: false,
            },
            FieldMappingFieldDto {
                field: "privacy",
                source: "Private".into(),
                enabled: true,
            },
            FieldMappingFieldDto {
                field: "sportType",
                source: "Ride".into(),
                enabled: true,
            },
        ],
        enabled_count: 3,
        field_count: 4,
    }
}

fn history_row(sync_state: &'static str) -> HistoryRideDto {
    HistoryRideDto {
        ride_id: "ride-7f3a".into(),
        started_at_epoch_ms: 1_797_444_000_000,
        workout_id: Some("starter-sweet-spot-3x20".into()),
        workout_name: Some("Sweet Spot 3 × 20".into()),
        duration_ms: 1_200_000,
        work_kj: Some(235),
        avg_power_w: Some(196),
        sync_state,
        free_ride: false,
        has_plan: true,
        merged_from: Vec::new(),
        remote_targets: Vec::new(),
    }
}

/// The athlete record of the golden (UI-49, SYNC-15): a locally confirmed
/// 250 W FTP.
fn athlete_value_record() -> AthleteValueRecordDto {
    AthleteValueRecordDto {
        destination: "intervals",
        ftp_w: 250,
        source: "local",
        at_epoch_ms: 1_797_444_000_000,
    }
}

/// The proposal on the table of the golden: Intervals.icu holds 270 W, fetched
/// at the run's instant and updated at its own `updated` instant.
fn athlete_value_proposal() -> AthleteValueProposalDto {
    AthleteValueProposalDto {
        destination: "intervals",
        value_w: 270,
        source: "intervals",
        fetched_at_epoch_ms: 1_797_445_300_000,
        current_local_w: 250,
        remote_updated_at_epoch_ms: Some(1_797_444_900_000),
    }
}

/// The conflict statement of the golden: 250 W local vs 270 W remote, the
/// remote value newer, the local value the winner until it is accepted.
fn athlete_value_conflict() -> AthleteValueConflictDto {
    AthleteValueConflictDto {
        local_ftp_w: 250,
        local_source: "local",
        local_at_epoch_ms: Some(1_797_444_000_000),
        remote_ftp_w: 270,
        remote_at_epoch_ms: Some(1_797_444_900_000),
        newer: "remote",
        winner: "local",
    }
}

/// The athlete-value read of the golden: direction `download`, the proposal
/// on the table with its conflict statement.
fn athlete_values() -> AthleteValuesDto {
    AthleteValuesDto {
        destination: "intervals",
        direction: "download",
        switch_on: true,
        local_ftp_w: 250,
        record: Some(athlete_value_record()),
        proposal: Some(athlete_value_proposal()),
        conflict: Some(athlete_value_conflict()),
    }
}

/// The fresh-store athlete-value read: direction `off`, the 200 W default, no
/// record and nothing on the table.
fn athlete_values_fresh() -> AthleteValuesDto {
    AthleteValuesDto {
        destination: "intervals",
        direction: "off",
        switch_on: false,
        local_ftp_w: 200,
        record: None,
        proposal: None,
        conflict: None,
    }
}

/// The Garmin Connect record of the golden: configured, a completed import run
/// with two rides imported and one duplicate.
fn garmin_import() -> GarminImportDto {
    GarminImportDto {
        destination: "garmin",
        state: "synced",
        last_run_at_epoch_ms: Some(1_797_445_400_000),
        imported_count: 2,
        duplicate_count: 1,
        unparsable_count: 0,
        failed_count: 0,
        credential: credential_saved(),
    }
}

/// The fresh-store Garmin record: `notConfigured`, no run, all counts zero.
fn garmin_import_fresh() -> GarminImportDto {
    GarminImportDto {
        destination: "garmin",
        state: "notConfigured",
        last_run_at_epoch_ms: None,
        imported_count: 0,
        duplicate_count: 0,
        unparsable_count: 0,
        failed_count: 0,
        credential: credential_none(),
    }
}

// --- golden JSON per new type -------------------------------------------------

#[test]
fn sync_queue_row_dto_golden() {
    let json = serde_json::to_value(queue_row()).unwrap();
    assert_golden(json.clone(), SYNC_QUEUE_ROW_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "attempts",
            "destination",
            "errorText",
            "httpStatus",
            "nextAttemptAtEpochMs",
            "rideId",
            "startedAtEpochMs",
            "state",
            "workoutName",
        ]
    );
}

#[test]
fn sync_status_dto_golden() {
    let json = serde_json::to_value(status_with_queue()).unwrap();
    assert_golden(json.clone(), SYNC_STATUS_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "athleteValues",
            "conflictCount",
            "credential",
            "destination",
            "destinations",
            "fieldMapping",
            "garminImport",
            "lastSyncedAtEpochMs",
            "nextAttemptAtEpochMs",
            "queue",
            "queuedCount",
            "state",
            "switches",
        ]
    );
}

#[test]
fn sync_destination_row_dto_golden() {
    // The Strava tile of `DESTINATIONS` (DSN-07 2026-12-12): synced, the
    // upload id as the remote id and the ride it belongs to, the link held by
    // a paired peer (`Connected through cluster · Pixel 8`, CLU-21).
    let json = serde_json::to_value(destination_row_strava()).unwrap();
    assert_golden(json.clone(), SYNC_DESTINATION_ROW_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "credential",
            "destination",
            "lastSyncedAtEpochMs",
            "link",
            "queuedCount",
            "remoteId",
            "rideId",
            "state",
        ]
    );
    assert_eq!(json["destination"], "strava");
    assert_eq!(json["state"], "synced");
    assert_eq!(json["remoteId"], "2847193642");
    assert_eq!(json["rideId"], "8f3c2a1b");
    assert_eq!(json["credential"]["state"], "saved");
    assert_eq!(json["credential"]["lastFour"], "7f2a");
    assert_eq!(json["link"]["ownerDeviceName"], "Pixel 8");
    assert_eq!(json["link"]["connectedThroughCluster"], true);
    assert_eq!(json["link"]["ownedHere"], false);
    assert_eq!(json["link"]["canConnectHere"], true);
    let empty = serde_json::to_value(SyncDestinationRowDto {
        destination: "intervals",
        state: "notConfigured",
        last_synced_at_epoch_ms: None,
        queued_count: 0,
        remote_id: None,
        ride_id: None,
        credential: credential_none(),
        link: link_unowned(),
    })
    .unwrap();
    assert!(empty["remoteId"].is_null());
    assert!(empty["rideId"].is_null());
    assert!(empty["lastSyncedAtEpochMs"].is_null());
    assert_eq!(empty["credential"]["state"], "none");
    assert_eq!(empty["credential"]["saved"], false);
    assert!(empty["credential"]["lastFour"].is_null());
    // No link record: the link object is always present, naming no owner.
    assert!(empty["link"]["ownerDeviceId"].is_null());
    assert!(empty["link"]["ownerDeviceName"].is_null());
    assert_eq!(empty["link"]["connectedThroughCluster"], false);
    assert_eq!(empty["link"]["ownedHere"], false);
    assert_eq!(empty["link"]["canConnectHere"], true);
}

#[test]
fn sync_link_dto_golden() {
    // The link of a destination held by a paired peer (CLU-20, CLU-21, plan
    // §10.3): the owner device named, `Connected through cluster`, and
    // `Connect on this device` offered.
    let json = serde_json::to_value(link_paired_peer()).unwrap();
    assert_golden(json.clone(), SYNC_LINK_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "canConnectHere",
            "connectedThroughCluster",
            "ownedHere",
            "ownerDeviceId",
            "ownerDeviceName",
        ]
    );
    assert_eq!(json["ownerDeviceId"], "a1b2c3d4e5f60718293a4b5c6d8f3e9");
    assert_eq!(json["ownerDeviceName"], "Pixel 8");
    assert_eq!(json["connectedThroughCluster"], true);
    assert_eq!(json["ownedHere"], false);
    assert_eq!(json["canConnectHere"], true);
    // The view mapping of the core answers the same five fields.
    let owned = sync_link_dto(&sb_app::SyncLinkView {
        owner_device_id: Some("9c1f0b2c3d4e5f60718293a4b5c6d8f3".into()),
        owner_device_name: Some("Laptop".into()),
        connected_through_cluster: false,
        owned_here: true,
        can_connect_here: false,
    });
    assert_eq!(owned, link_owned_here());
    let unowned = sync_link_dto(&sb_app::SyncLinkView::unowned());
    assert_eq!(unowned, link_unowned());
    // The negative contract: no key, no secret and no connect wording in the
    // DTO — the copy lives in `ui/src/copy/strings.ts`.
    let text = serde_json::to_string(&json).unwrap();
    assert!(!text.contains("key"));
    assert!(!text.contains("Key"));
}

#[test]
fn field_mapping_field_dto_golden() {
    let json = serde_json::to_value(field_mapping_strava().fields[1].clone()).unwrap();
    assert_golden(json.clone(), FIELD_MAPPING_FIELD_GOLDEN);
    assert_eq!(sorted_keys(&json), ["enabled", "field", "source"]);
    assert_eq!(json["field"], "description");
    assert_eq!(json["source"], "Ride notes");
    assert_eq!(json["enabled"], false);
}

#[test]
fn field_mapping_dto_golden() {
    let json = serde_json::to_value(field_mapping_strava()).unwrap();
    assert_golden(json.clone(), FIELD_MAPPING_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["destination", "enabledCount", "fieldCount", "fields"]
    );
    assert_eq!(json["destination"], "strava");
    assert_eq!(json["enabledCount"], 3);
    assert_eq!(json["fieldCount"], 4);
    let fields = json["fields"].as_array().expect("the four fields");
    assert_eq!(fields.len(), 4);
    let words: Vec<&str> = fields
        .iter()
        .map(|field| field["field"].as_str().expect("a field word"))
        .collect();
    assert_eq!(words, ["name", "description", "privacy", "sportType"]);
    // The drawn DSN-07 defaults: Description is the one field opted out.
    let off: Vec<&str> = fields
        .iter()
        .filter(|field| field["enabled"] == serde_json::json!(false))
        .map(|field| field["field"].as_str().expect("a field word"))
        .collect();
    assert_eq!(off, ["description"]);
}

#[test]
fn athlete_value_record_dto_golden() {
    let json = serde_json::to_value(athlete_value_record()).unwrap();
    assert_golden(json.clone(), ATHLETE_VALUE_RECORD_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["atEpochMs", "destination", "ftpW", "source"]
    );
    assert_eq!(json["source"], "local");
    assert_eq!(json["ftpW"], 250);
}

#[test]
fn athlete_value_proposal_dto_golden() {
    let json = serde_json::to_value(athlete_value_proposal()).unwrap();
    assert_golden(json.clone(), ATHLETE_VALUE_PROPOSAL_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "currentLocalW",
            "destination",
            "fetchedAtEpochMs",
            "remoteUpdatedAtEpochMs",
            "source",
            "valueW",
        ]
    );
    assert_eq!(json["valueW"], 270);
    assert_eq!(json["source"], "intervals");
    let no_updated = serde_json::to_value(AthleteValueProposalDto {
        remote_updated_at_epoch_ms: None,
        ..athlete_value_proposal()
    })
    .unwrap();
    assert!(no_updated["remoteUpdatedAtEpochMs"].is_null());
}

#[test]
fn athlete_value_conflict_dto_golden() {
    let json = serde_json::to_value(athlete_value_conflict()).unwrap();
    assert_golden(json.clone(), ATHLETE_VALUE_CONFLICT_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "localAtEpochMs",
            "localFtpW",
            "localSource",
            "newer",
            "remoteAtEpochMs",
            "remoteFtpW",
            "winner",
        ]
    );
    assert_eq!(json["newer"], "remote");
    assert_eq!(
        json["winner"], "local",
        "NFR-45: the stored value stays until the athlete accepts"
    );
}

#[test]
fn athlete_values_dto_golden() {
    let json = serde_json::to_value(athlete_values()).unwrap();
    assert_golden(json.clone(), ATHLETE_VALUES_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "conflict",
            "destination",
            "direction",
            "localFtpW",
            "proposal",
            "record",
            "switchOn",
        ]
    );
    assert_eq!(json["direction"], "download");
    assert_eq!(json["switchOn"], true);
    // The fresh store: direction off, the 200 W default, nothing on the table.
    let fresh = serde_json::to_value(athlete_values_fresh()).unwrap();
    assert_eq!(fresh["direction"], "off");
    assert_eq!(fresh["localFtpW"], 200);
    assert!(fresh["record"].is_null());
    assert!(fresh["proposal"].is_null());
    assert!(fresh["conflict"].is_null());
    // The three direction words are the contract's lower-case literals.
    for word in ["off", "download", "twoWay"] {
        let mut state = athlete_values();
        state.direction = word;
        assert_eq!(serde_json::to_value(state).unwrap()["direction"], word);
    }
}

#[test]
fn athlete_value_run_dto_golden() {
    let dto = AthleteValueRunDto {
        outcome: "proposed",
        error_text: None,
        values: athlete_values(),
    };
    let json = serde_json::to_value(dto).unwrap();
    assert_golden(json.clone(), ATHLETE_VALUE_RUN_GOLDEN);
    assert_eq!(sorted_keys(&json), ["errorText", "outcome", "values"]);
    assert_eq!(json["outcome"], "proposed");
    assert!(json["errorText"].is_null());
    assert_eq!(json["values"]["direction"], "download");
}

#[test]
fn garmin_import_dto_golden() {
    let json = serde_json::to_value(garmin_import()).unwrap();
    assert_golden(json.clone(), GARMIN_IMPORT_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "credential",
            "destination",
            "duplicateCount",
            "failedCount",
            "importedCount",
            "lastRunAtEpochMs",
            "state",
            "unparsableCount",
        ]
    );
    assert_eq!(json["destination"], "garmin");
    assert_eq!(json["state"], "synced");
    assert_eq!(json["importedCount"], 2);
    assert_eq!(json["credential"]["state"], "saved");
    assert_eq!(json["credential"]["lastFour"], "7f2a");
    // The fresh store: not configured, no run, all counts zero.
    let fresh = serde_json::to_value(garmin_import_fresh()).unwrap();
    assert_eq!(fresh["state"], "notConfigured");
    assert!(fresh["lastRunAtEpochMs"].is_null());
    assert_eq!(fresh["credential"]["state"], "none");
    assert_eq!(fresh["credential"]["saved"], false);
    for key in [
        "importedCount",
        "duplicateCount",
        "unparsableCount",
        "failedCount",
    ] {
        assert_eq!(fresh[key], 0, "{key}");
    }
    // The state words are D-V4-9 destination words.
    for word in ["notConfigured", "synced", "failed"] {
        assert!(
            DESTINATION_STATE_WORDS.contains(&word),
            "the Garmin state word is a D-V4-9 destination word: {word}"
        );
    }
}

#[test]
fn sync_status_empty_dto_golden() {
    let json = serde_json::to_value(status_empty()).unwrap();
    assert_golden(json.clone(), SYNC_STATUS_EMPTY_GOLDEN);
    assert_eq!(json["queue"], serde_json::json!([]));
    assert_eq!(json["credential"]["state"], "none");
    assert_eq!(json["credential"]["saved"], false);
    assert!(json["credential"]["lastFour"].is_null());
    assert_eq!(json["queuedCount"], 0);
    assert_eq!(json["conflictCount"], 0);
    assert!(json["lastSyncedAtEpochMs"].is_null());
    assert!(json["nextAttemptAtEpochMs"].is_null());
    // Both destinations of the list are present on a fresh store and read
    // their own `notConfigured` word.
    let rows = json["destinations"]
        .as_array()
        .expect("the destination list");
    let words: Vec<&str> = rows
        .iter()
        .map(|row| row["destination"].as_str().expect("a destination word"))
        .collect();
    assert_eq!(words, ["intervals", "strava"]);
    for row in rows {
        assert_eq!(row["state"], "notConfigured");
        assert_eq!(row["queuedCount"], 0);
        assert!(row["remoteId"].is_null());
        assert!(row["rideId"].is_null());
    }
}

#[test]
fn sync_credential_dto_golden() {
    let json = serde_json::to_value(credential_saved()).unwrap();
    assert_golden(json.clone(), SYNC_CREDENTIAL_GOLDEN);
    assert_eq!(sorted_keys(&json), ["lastFour", "saved", "state"]);
}

#[test]
fn sync_credential_none_dto_golden() {
    let json = serde_json::to_value(credential_none()).unwrap();
    assert_golden(json.clone(), SYNC_CREDENTIAL_NONE_GOLDEN);
    assert_eq!(json["state"], "none");
    assert_eq!(json["saved"], false);
    assert!(json["lastFour"].is_null());
}

#[test]
fn sync_credential_rejected_dto_golden() {
    let rejected = SyncCredentialDto {
        saved: true,
        last_four: Some("7f2a".into()),
        state: "rejected",
    };
    let json = serde_json::to_value(rejected).unwrap();
    assert_golden(json.clone(), SYNC_CREDENTIAL_REJECTED_GOLDEN);
    assert_eq!(json["state"], "rejected");
    assert_eq!(json["saved"], true);
    assert_eq!(json["lastFour"], "7f2a");
}

#[test]
fn sync_audit_entry_dto_golden() {
    let json = serde_json::to_value(audit_entry()).unwrap();
    assert_golden(json.clone(), SYNC_AUDIT_ENTRY_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "actor",
            "atEpochMs",
            "category",
            "destination",
            "errorText",
            "event",
            "httpStatus",
            "outcome",
        ]
    );
}

#[test]
fn sync_audit_dto_golden() {
    let manual = SyncAuditEntryDto {
        at_epoch_ms: 1_797_445_390_000,
        destination: "intervals",
        category: "rideUpload".into(),
        event: "repair".into(),
        outcome: "repaired".into(),
        http_status: Some(200),
        error_text: None,
        actor: "manual",
    };
    let dto = SyncAuditDto {
        entries: vec![audit_entry(), manual],
        total_count: 2,
    };
    let json = serde_json::to_value(&dto).unwrap();
    assert_golden(json.clone(), SYNC_AUDIT_GOLDEN);
    assert_eq!(sorted_keys(&json), ["entries", "totalCount"]);
    let rows = json["entries"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["actor"], "automatic");
    assert_eq!(rows[1]["actor"], "manual");
}

#[test]
fn conflict_field_dto_golden() {
    let json = serde_json::to_value(conflict_field()).unwrap();
    assert_golden(json.clone(), CONFLICT_FIELD_GOLDEN);
    assert_eq!(sorted_keys(&json), ["field", "localValue", "remoteValue"]);
}

#[test]
fn sync_conflict_dto_golden() {
    let dto = SyncConflictDto {
        ride_id: "ride-7f3a".into(),
        destination: "intervals",
        reason: "remoteEdited",
        fields: vec![conflict_field()],
        detected_at_epoch_ms: 1_797_445_300_000,
    };
    let json = serde_json::to_value(dto).unwrap();
    assert_golden(json.clone(), SYNC_CONFLICT_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "destination",
            "detectedAtEpochMs",
            "fields",
            "reason",
            "rideId",
        ]
    );
}

#[test]
fn sync_conflict_remote_missing_dto_golden() {
    let dto = SyncConflictDto {
        ride_id: "ride-7f3a".into(),
        destination: "intervals",
        reason: "remoteMissing",
        fields: Vec::new(),
        detected_at_epoch_ms: 1_797_445_300_000,
    };
    let json = serde_json::to_value(&dto).unwrap();
    assert_golden(json.clone(), SYNC_CONFLICT_REMOTE_MISSING_GOLDEN);
    assert_eq!(json["reason"], "remoteMissing");
    assert_eq!(json["fields"], serde_json::json!([]));
}

#[test]
fn set_credential_dto_golden_and_parse() {
    let dto = SetCredentialDto {
        destination: "intervals".into(),
        api_key: DUMMY_KEY.into(),
    };
    let json = serde_json::to_value(&dto).unwrap();
    assert_golden(json.clone(), SET_CREDENTIAL_GOLDEN);
    assert_eq!(sorted_keys(&json), ["apiKey", "destination"]);

    let parsed: SetCredentialDto =
        serde_json::from_str(SET_CREDENTIAL_GOLDEN).expect("the input parses");
    assert_eq!(parsed, dto);
    assert_eq!(parsed.destination, "intervals");
    assert_eq!(parsed.api_key, DUMMY_KEY);
}

#[test]
fn resolve_conflict_dto_golden_and_parse() {
    let dto = ResolveConflictDto {
        ride_id: "ride-7f3a".into(),
        choice: "keepLocal".into(),
    };
    let json = serde_json::to_value(&dto).unwrap();
    assert_golden(json.clone(), RESOLVE_CONFLICT_GOLDEN);
    assert_eq!(sorted_keys(&json), ["choice", "rideId"]);

    let parsed: ResolveConflictDto =
        serde_json::from_str(RESOLVE_CONFLICT_GOLDEN).expect("the input parses");
    assert_eq!(parsed, dto);
}

#[test]
fn resolve_conflict_accepts_the_three_choice_words() {
    for choice in ["keepLocal", "keepRemoteMetadata", "detach"] {
        let dto = ResolveConflictDto {
            ride_id: "ride-7f3a".into(),
            choice: choice.into(),
        };
        assert_eq!(serde_json::to_value(&dto).unwrap()["choice"], choice);
    }
}

// --- the D-V4-9 state word lists ---------------------------------------------

#[test]
fn destination_state_words_match_d_v4_9_exactly() {
    assert_eq!(
        DESTINATION_STATE_WORDS,
        [
            "notConfigured",
            "queued",
            "uploading",
            "synced",
            "conflict",
            "failed"
        ]
    );
    for word in DESTINATION_STATE_WORDS {
        assert!(
            word.chars().next().is_some_and(|c| c.is_ascii_lowercase()),
            "D-V4-9: a state word starts lower-case like `setpoint`: {word}"
        );
        let summary_row = SyncStateDto {
            destination: "Intervals.icu".into(),
            state: word,
            next_attempt_at_epoch_ms: None,
        };
        assert_eq!(serde_json::to_value(summary_row).unwrap()["state"], word);

        let mut status = status_empty();
        status.state = word;
        assert_eq!(serde_json::to_value(status).unwrap()["state"], word);
    }
}

#[test]
fn queue_row_states_are_the_five_destination_words_a_row_can_carry() {
    assert_eq!(
        QUEUE_ROW_STATE_WORDS,
        ["queued", "uploading", "synced", "conflict", "failed"]
    );
    for word in QUEUE_ROW_STATE_WORDS {
        assert!(
            DESTINATION_STATE_WORDS.contains(&word),
            "a queue row state is a D-V4-9 destination word: {word}"
        );
        assert_ne!(word, "notConfigured", "no queue row is notConfigured");
        let mut row = queue_row();
        row.state = word;
        assert_eq!(serde_json::to_value(row).unwrap()["state"], word);
    }
}

#[test]
fn ride_sync_words_match_d_v4_9_exactly() {
    assert_eq!(
        RIDE_STATE_WORDS,
        ["localOnly", "pending", "synced", "conflict", "failed"]
    );
    for word in RIDE_STATE_WORDS {
        assert!(
            word.chars().next().is_some_and(|c| c.is_ascii_lowercase()),
            "D-V4-9: a state word starts lower-case: {word}"
        );
        let json = serde_json::to_value(history_row(word)).unwrap();
        assert_eq!(json["syncState"], word);
        assert!(
            json["syncState"].is_string(),
            "the history row carries the ride's own word, never the destination object"
        );
    }
}

#[test]
fn the_ride_and_destination_word_lists_stay_distinct() {
    // PLT-05 vs SYNC-07: the shared words mean different levels, and `pending`
    // / `localOnly` never leak into a destination state.
    for ride_word in ["localOnly", "pending"] {
        assert!(
            !DESTINATION_STATE_WORDS.contains(&ride_word),
            "{ride_word} is a ride-level word only"
        );
    }
    for destination_word in ["notConfigured", "queued", "uploading"] {
        assert!(
            !RIDE_STATE_WORDS.contains(&destination_word),
            "{destination_word} is a destination-level word only"
        );
    }
}

// --- the credential contract: never the key in an answer ---------------------

#[test]
fn set_credential_debug_prints_the_redacted_form_only() {
    let dto = SetCredentialDto {
        destination: "intervals".into(),
        api_key: DUMMY_KEY.into(),
    };
    let debug = format!("{dto:?}");
    assert!(
        !debug.contains(DUMMY_KEY),
        "D-V4-12: a key never appears in a Debug string"
    );
    assert!(
        debug.contains("••••"),
        "the key is redacted, not hidden by accident"
    );
    assert!(
        debug.contains("intervals"),
        "the destination is not a secret"
    );
}

#[test]
fn no_output_dto_carries_a_key_or_a_credential_field_holding_one() {
    let mut values = vec![
        serde_json::to_value(queue_row()).unwrap(),
        serde_json::to_value(status_with_queue()).unwrap(),
        serde_json::to_value(status_empty()).unwrap(),
        serde_json::to_value(credential_saved()).unwrap(),
        serde_json::to_value(credential_none()).unwrap(),
        serde_json::to_value(audit_entry()).unwrap(),
        serde_json::to_value(SyncAuditDto {
            entries: vec![audit_entry()],
            total_count: 1,
        })
        .unwrap(),
        serde_json::to_value(conflict_field()).unwrap(),
        serde_json::to_value(SyncConflictDto {
            ride_id: "ride-7f3a".into(),
            destination: "intervals",
            reason: "remoteEdited",
            fields: vec![conflict_field()],
            detected_at_epoch_ms: 1_797_445_300_000,
        })
        .unwrap(),
    ];
    let mut keys = Vec::new();
    for value in &mut values {
        collect_keys(value, &mut keys);
    }
    assert!(
        keys.len() > 20,
        "the sweep walked every field of every answer"
    );

    for key in &keys {
        let lower = key.to_ascii_lowercase();
        for forbidden in ["apikey", "secret", "password", "token"] {
            assert!(
                !lower.contains(forbidden),
                "RC-11/D-V4-12: no output DTO field carries a credential value: {key}"
            );
        }
    }
    for value in &values {
        let text = serde_json::to_string(value).unwrap();
        assert!(!text.contains(DUMMY_KEY), "no answer echoes a key: {text}");
    }

    // The credential record names its three facts only.
    let credential = serde_json::to_value(status_with_queue().credential).unwrap();
    assert_eq!(sorted_keys(&credential), ["lastFour", "saved", "state"]);
    assert_eq!(credential["lastFour"].as_str().unwrap().len(), 4);
}

#[test]
fn sync_status_answers_never_carry_the_set_credential_key() {
    // The input carries the key; the answer is SyncStatusDto with the record
    // only. Serialise the answer after a credential record was stored and
    // assert the input's key value appears nowhere.
    let input: SetCredentialDto =
        serde_json::from_str(SET_CREDENTIAL_GOLDEN).expect("input parses");
    let answer = serde_json::to_string(&status_with_queue()).unwrap();
    assert!(!answer.contains(&input.api_key));
    assert!(!format!("{input:?}").contains(&input.api_key));
}

// --- the negative contract ----------------------------------------------------

#[test]
fn no_job_progress_or_cancel_type_or_field_exists() {
    let type_names = [
        "SyncQueueRowDto",
        "SyncStatusDto",
        "SyncCredentialDto",
        "SyncAuditEntryDto",
        "SyncAuditDto",
        "ConflictFieldDto",
        "SyncConflictDto",
        "SetCredentialDto",
        "ResolveConflictDto",
        "SyncStateDto",
        "HistoryRideDto",
    ];
    for name in type_names {
        let lower = name.to_ascii_lowercase();
        for forbidden in ["job", "progress", "cancel", "disconnect"] {
            assert!(
                !lower.contains(forbidden),
                "RC-11: no {forbidden} type belongs to the sync contract: {name}"
            );
        }
    }

    let mut values = vec![
        serde_json::to_value(queue_row()).unwrap(),
        serde_json::to_value(status_with_queue()).unwrap(),
        serde_json::to_value(status_empty()).unwrap(),
        serde_json::to_value(credential_saved()).unwrap(),
        serde_json::to_value(audit_entry()).unwrap(),
        serde_json::to_value(conflict_field()).unwrap(),
        serde_json::to_value(SyncConflictDto {
            ride_id: "ride-7f3a".into(),
            destination: "intervals",
            reason: "remoteEdited",
            fields: vec![conflict_field()],
            detected_at_epoch_ms: 1_797_445_300_000,
        })
        .unwrap(),
        serde_json::to_value(SetCredentialDto {
            destination: "intervals".into(),
            api_key: DUMMY_KEY.into(),
        })
        .unwrap(),
        serde_json::to_value(ResolveConflictDto {
            ride_id: "ride-7f3a".into(),
            choice: "keepLocal".into(),
        })
        .unwrap(),
    ];
    let mut keys = Vec::new();
    for value in &mut values {
        collect_keys(value, &mut keys);
    }
    assert!(keys.len() > 20, "the sweep walked every field");
    for key in &keys {
        let lower = key.to_ascii_lowercase();
        for forbidden in [
            "percent",
            "progress",
            "job",
            "cancel",
            "disconnect",
            "secret",
            "password",
            "token",
        ] {
            assert!(
                !lower.contains(forbidden),
                "RC-11: the contract carries no {forbidden} field: {key}"
            );
        }
    }
}

#[test]
fn the_commands_fixed_by_rc_11_include_disconnect_after_q42() {
    assert_eq!(
        COMMANDS,
        [
            "sync_status",
            "sync_audit",
            "set_credential",
            "sync_now",
            "repair_ride",
            "sync_conflict",
            "resolve_conflict",
            "disconnect",
        ]
    );
    for command in COMMANDS {
        assert!(
            command.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "a command name stays a lower-case identifier: {command}"
        );
    }
    assert!(
        COMMANDS.contains(&"disconnect"),
        "Q42 = a: `disconnect {{}}` is part of the sync contract and answers SyncStatusDto"
    );
}
