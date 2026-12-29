//! RC-07 — the data actions contract: duplicates (DATA-07), retention and
//! delete (DATA-09): golden JSON per new type, the policy and reason words,
//! the count-only retention preview (§6.6) and the delete answer that never
//! carries an export file (Q29 = a, Q36 = b).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{
    DeleteRideResultDto, DuplicateCandidateDto, MergeResultDto, MergeRidesDto, RemoteDeleteDto,
    RetentionPolicyDto, RetentionPreviewDto, RetentionStateDto,
};

const DUPLICATE_CANDIDATE_GOLDEN: &str = include_str!("golden/duplicate_candidate_dto.json");
const MERGE_RIDES_GOLDEN: &str = include_str!("golden/merge_rides_dto.json");
const MERGE_RESULT_GOLDEN: &str = include_str!("golden/merge_result_dto.json");
const RETENTION_POLICY_GOLDEN: &str = include_str!("golden/retention_policy_dto.json");
const RETENTION_PREVIEW_GOLDEN: &str = include_str!("golden/retention_preview_dto.json");
const RETENTION_STATE_GOLDEN: &str = include_str!("golden/retention_state_dto.json");
const DELETE_RIDE_RESULT_GOLDEN: &str = include_str!("golden/delete_ride_result_dto.json");
const DELETE_RIDE_RESULT_REMOTE_GOLDEN: &str =
    include_str!("golden/delete_ride_result_remote_dto.json");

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

/// The `sameStartAndDevices` candidate of DATA-07: two finalised rides with
/// the same start, the same device set and equal raw sample counts.
fn candidate() -> DuplicateCandidateDto {
    DuplicateCandidateDto {
        primary_ride_id: "ride-7f3a".into(),
        duplicate_ride_id: "ride-6c21".into(),
        reason: "sameStartAndDevices",
        started_at_epoch_ms: 1_797_444_000_000,
        device_ids: vec!["hrm-4c9a".into(), "trainer-1b02".into()],
        primary_sample_count: 2997,
        duplicate_sample_count: 2997,
        content_hash: "9f2c4a1e7b0d5c68a3e1f4b2d9c7a0e6b5d4c3a2f1e0d9c8b7a6f5e4d3c2b1a0".into(),
    }
}

fn merge_request() -> MergeRidesDto {
    MergeRidesDto {
        primary_ride_id: "ride-7f3a".into(),
        duplicate_ride_id: "ride-6c21".into(),
    }
}

fn merge_result() -> MergeResultDto {
    MergeResultDto {
        primary_ride_id: "ride-7f3a".into(),
        duplicate_ride_id: "ride-6c21".into(),
        merged_at_epoch_ms: 1_797_444_600_000,
    }
}

fn preview() -> RetentionPreviewDto {
    RetentionPreviewDto {
        policy: RetentionPolicyDto::Months12,
        ride_count: 12,
    }
}

fn state() -> RetentionStateDto {
    RetentionStateDto {
        policy: RetentionPolicyDto::KeepForever,
        preview: RetentionPreviewDto {
            policy: RetentionPolicyDto::KeepForever,
            ride_count: 0,
        },
    }
}

fn delete_result() -> DeleteRideResultDto {
    DeleteRideResultDto {
        ride_id: "ride-7f3a".into(),
        deleted_at_epoch_ms: 1_797_445_200_000,
        remote: Vec::new(),
    }
}

/// SYNC-13, Q48 = c: the same delete answer with the one remote delete that
/// was performed — destination word, port outcome word and HTTP status.
fn delete_result_with_remote() -> DeleteRideResultDto {
    DeleteRideResultDto {
        ride_id: "ride-7f3a".into(),
        deleted_at_epoch_ms: 1_797_445_200_000,
        remote: vec![RemoteDeleteDto {
            destination: "intervals".into(),
            outcome: "deleted".into(),
            http_status: Some(200),
        }],
    }
}

// --- golden JSON per type ---------------------------------------------------

#[test]
fn duplicate_candidate_dto_golden() {
    assert_golden(
        serde_json::to_value(candidate()).unwrap(),
        DUPLICATE_CANDIDATE_GOLDEN,
    );
}

#[test]
fn merge_rides_dto_golden() {
    assert_golden(
        serde_json::to_value(merge_request()).unwrap(),
        MERGE_RIDES_GOLDEN,
    );
}

#[test]
fn merge_result_dto_golden() {
    assert_golden(
        serde_json::to_value(merge_result()).unwrap(),
        MERGE_RESULT_GOLDEN,
    );
}

#[test]
fn retention_policy_dto_golden() {
    assert_golden(
        serde_json::to_value(RetentionPolicyDto::KeepForever).unwrap(),
        RETENTION_POLICY_GOLDEN,
    );
}

#[test]
fn retention_preview_dto_golden() {
    assert_golden(
        serde_json::to_value(preview()).unwrap(),
        RETENTION_PREVIEW_GOLDEN,
    );
}

#[test]
fn retention_state_dto_golden() {
    assert_golden(
        serde_json::to_value(state()).unwrap(),
        RETENTION_STATE_GOLDEN,
    );
}

#[test]
fn delete_ride_result_dto_golden() {
    assert_golden(
        serde_json::to_value(delete_result()).unwrap(),
        DELETE_RIDE_RESULT_GOLDEN,
    );
}

/// SYNC-13, Q48 = c (issue 417): the golden of a delete answer that carries
/// the remote delete it performed.
#[test]
fn sync13_delete_ride_result_with_remote_dto_golden() {
    assert_golden(
        serde_json::to_value(delete_result_with_remote()).unwrap(),
        DELETE_RIDE_RESULT_REMOTE_GOLDEN,
    );
}

// --- the words are camelCase string literals, like setpoint ----------------

#[test]
fn retention_policy_words_are_the_three_camel_case_literals() {
    let words = [
        (RetentionPolicyDto::KeepForever, "keepForever"),
        (RetentionPolicyDto::Months12, "months12"),
        (RetentionPolicyDto::Months6, "months6"),
    ];
    for (policy, word) in words {
        let json = serde_json::to_value(policy).unwrap();
        assert_eq!(json, serde_json::json!(word));
        assert!(
            json.is_string(),
            "the policy is a bare word, never an object"
        );
        let parsed: RetentionPolicyDto =
            serde_json::from_str(&format!("\"{word}\"")).expect("the word is a valid policy");
        assert_eq!(parsed, policy, "{word} round-trips");
    }
    // No other word is in the contract.
    assert!(serde_json::from_str::<RetentionPolicyDto>("\"months24\"").is_err());
    assert!(serde_json::from_str::<RetentionPolicyDto>("\"months_12\"").is_err());
}

#[test]
fn duplicate_reason_words_are_the_two_camel_case_literals() {
    let json = serde_json::to_value(candidate()).unwrap();
    assert_eq!(json["reason"], "sameStartAndDevices");
    for reason in ["sameStartAndDevices", "sameContentHash"] {
        let mut other = candidate();
        other.reason = reason;
        let value = serde_json::to_value(other).unwrap();
        assert!(value["reason"].is_string(), "{reason} is a bare word");
        assert_eq!(value["reason"], reason);
        assert!(
            !reason.contains('_') && !reason.contains('-'),
            "{reason} is a camelCase literal like setpoint"
        );
    }
    assert!(
        json.get("reason").is_some(),
        "the reason stays in the contract for both detection rules"
    );
}

// --- the merge request is the shell command's request (camelCase, round trip) ---

#[test]
fn merge_rides_dto_round_trips_through_camel_case_json() {
    let parsed: MergeRidesDto =
        serde_json::from_str(MERGE_RIDES_GOLDEN).expect("the golden is a valid request");
    assert_eq!(parsed, merge_request());
    let json = serde_json::to_value(merge_request()).unwrap();
    assert_eq!(sorted_keys(&json), ["duplicateRideId", "primaryRideId"]);
}

// --- every field of the contract and nothing else ---------------------------

#[test]
fn duplicate_candidate_fields_are_the_data_07_evidence() {
    let json = serde_json::to_value(candidate()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "contentHash",          // DATA-07 evidence: equal hash -> sameContentHash.
            "deviceIds",            // DATA-07 evidence: equal device set + start.
            "duplicateRideId",      // the duplicate the merge hides.
            "duplicateSampleCount", // DATA-07 evidence: both sample counts.
            "primaryRideId",        // the primary the merge keeps visible.
            "primarySampleCount",   // DATA-07 evidence: both sample counts, raw rows.
            "reason",               // sameStartAndDevices | sameContentHash.
            "startedAtEpochMs",     // DATA-07 evidence: the shared start.
        ]
    );
    let devices = json["deviceIds"].as_array().expect("a list of ids");
    assert_eq!(devices.len(), 2);
    for device in devices {
        assert!(device.is_string(), "deviceIds carries the id strings");
    }
    // Q36 = b: v0.2 has no duplicate dialog; BE-41's detection tests and the
    // v0.4 DSN-06 dialog are the consumers of this read DTO.
}

#[test]
fn merge_rides_and_result_carry_the_pair_and_the_merge_instant() {
    let request = serde_json::to_value(merge_request()).unwrap();
    assert_eq!(sorted_keys(&request), ["duplicateRideId", "primaryRideId"]);
    let result = serde_json::to_value(merge_result()).unwrap();
    assert_eq!(
        sorted_keys(&result),
        [
            "duplicateRideId", // the hidden duplicate.
            "mergedAtEpochMs", // the stored ride_merges.merged_at_ms.
            "primaryRideId",   // the visible primary.
        ]
    );
    assert_eq!(result["primaryRideId"], request["primaryRideId"]);
    assert_eq!(result["duplicateRideId"], request["duplicateRideId"]);
}

#[test]
fn retention_preview_carries_a_count_only() {
    let json = serde_json::to_value(preview()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "policy",    // UI-31's selected policy row.
            "rideCount", // UI-31's consequence line and delete dialog: count only.
        ]
    );
    assert_eq!(json["rideCount"], 12);
    assert!(
        json["rideCount"].is_u64(),
        "a whole ride count, never a string"
    );
    assert_eq!(json["policy"], "months12");
    // §6.6 / design gap 6: the store has no per-ride byte measure, so no
    // size, byte or disc-space field may appear in the consequence preview.
    let text = serde_json::to_string(&preview()).unwrap();
    for forbidden in ["byte", "Byte", "mb", "MB", "size", "sizeBytes", "diskSpace"] {
        assert!(
            !text.contains(forbidden),
            "retention preview invents a byte measure: {forbidden}"
        );
    }
    // keepForever counts 0 and never deletes anything (NFR-15).
    let keep = state();
    assert_eq!(keep.preview.ride_count, 0);
    assert_eq!(keep.preview.policy, RetentionPolicyDto::KeepForever);
}

#[test]
fn retention_state_carries_the_stored_policy_and_its_preview() {
    let json = serde_json::to_value(state()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "policy",  // UI-31's `Keep raw forever` row selected on a fresh store.
            "preview", // UI-31's consequence line for that policy.
        ]
    );
    assert_eq!(json["policy"], "keepForever");
    assert_eq!(json["preview"]["policy"], "keepForever");
    assert_eq!(json["preview"]["rideCount"], 0);
    assert_eq!(
        sorted_keys(&json["preview"]),
        ["policy", "rideCount"],
        "the nested preview is the same count-only shape"
    );
}

#[test]
fn delete_ride_result_carries_the_tombstone_and_never_an_export_file() {
    let json = serde_json::to_value(delete_result()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "deletedAtEpochMs", // the stored tombstone deleted_at_ms.
            "remote",           // SYNC-13, Q48 = c: the remote deletes performed.
            "rideId",           // UI-25 drops the row, UI-27 closes the detail.
        ]
    );
    assert_eq!(json["rideId"], "ride-7f3a");
    assert_eq!(json["deletedAtEpochMs"], 1_797_445_200_000_i64);

    // Q29 = a: the delete path offers no export, zip or file — the export
    // lives in the ride detail only and the confirmation states the
    // consequence on this device instead (issue 418).
    let text = serde_json::to_string(&delete_result()).unwrap();
    for forbidden in [
        "place", "fileName", "file", "export", "Export", "zip", "zipPath", "format", "bytes",
    ] {
        assert!(
            !text.contains(forbidden),
            "the delete answer must never carry an export file: {forbidden}"
        );
    }
}
