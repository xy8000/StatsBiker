//! BE-41 — the RC-07 data-action DTOs' producers (DATA-07, Q36 = b):
//! `duplicate_candidate_dto`, `duplicate_candidates_dto` and
//! `merge_result_dto` map the app values to the camelCase wire types with the
//! documented reason words and epoch-millisecond fields.

use sb_app::{DuplicateCandidate, DuplicateReason, RideMerge};
use sb_domain::RideId;
use sb_ipc::{duplicate_candidate_dto, duplicate_candidates_dto, merge_result_dto};

fn candidate() -> DuplicateCandidate {
    DuplicateCandidate {
        primary_ride_id: RideId::new("ride-2431").unwrap(),
        duplicate_ride_id: RideId::new("ride-2432").unwrap(),
        reason: DuplicateReason::SameStartAndDevices,
        started_at_epoch_ms: 1_800_000_000_000,
        device_ids: vec!["hr-strap".to_string(), "kickr".to_string()],
        primary_sample_count: 12,
        duplicate_sample_count: 9,
        content_hash: "fnv1a64:0123456789abcdef".to_string(),
    }
}

#[test]
fn a_candidate_maps_to_the_rc07_wire_type_and_camel_case_json() {
    let dto = duplicate_candidate_dto(&candidate());
    assert_eq!(dto.primary_ride_id, "ride-2431");
    assert_eq!(dto.duplicate_ride_id, "ride-2432");
    assert_eq!(dto.reason, "sameStartAndDevices");
    assert_eq!(dto.started_at_epoch_ms, 1_800_000_000_000);
    assert_eq!(dto.device_ids, vec!["hr-strap", "kickr"]);
    assert_eq!(dto.primary_sample_count, 12);
    assert_eq!(dto.duplicate_sample_count, 9);
    assert_eq!(dto.content_hash, "fnv1a64:0123456789abcdef");

    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["primaryRideId"], "ride-2431");
    assert_eq!(json["duplicateRideId"], "ride-2432");
    assert_eq!(json["reason"], "sameStartAndDevices");
    assert_eq!(json["startedAtEpochMs"], 1_800_000_000_000i64);
    assert_eq!(json["primarySampleCount"], 12);
    assert_eq!(json["duplicateSampleCount"], 9);
    assert_eq!(json["contentHash"], "fnv1a64:0123456789abcdef");
}

#[test]
fn the_same_content_hash_reason_maps_to_its_word() {
    let mut same_hash = candidate();
    same_hash.reason = DuplicateReason::SameContentHash;
    let dto = duplicate_candidate_dto(&same_hash);
    assert_eq!(dto.reason, "sameContentHash");
    assert_eq!(
        serde_json::to_value(&dto).unwrap()["reason"],
        "sameContentHash"
    );
}

#[test]
fn the_candidate_list_maps_each_entry() {
    let mapped = duplicate_candidates_dto(&[candidate(), candidate()]);
    assert_eq!(mapped.len(), 2);
    assert_eq!(mapped[0], duplicate_candidate_dto(&candidate()));
    assert_eq!(mapped[1], mapped[0]);
}

#[test]
fn a_merge_row_maps_to_the_rc07_result() {
    let merge = RideMerge {
        ride_id: RideId::new("ride-2432").unwrap(),
        merged_into: RideId::new("ride-2431").unwrap(),
        merged_at_ms: 1_900_000_000_000,
    };
    let dto = merge_result_dto(&merge);
    assert_eq!(dto.primary_ride_id, "ride-2431");
    assert_eq!(dto.duplicate_ride_id, "ride-2432");
    assert_eq!(dto.merged_at_epoch_ms, 1_900_000_000_000);
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["primaryRideId"], "ride-2431");
    assert_eq!(json["duplicateRideId"], "ride-2432");
    assert_eq!(json["mergedAtEpochMs"], 1_900_000_000_000i64);
}
