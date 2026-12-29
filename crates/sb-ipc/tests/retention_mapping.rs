//! BE-42 — the RC-07 retention and delete DTOs' producers (DATA-09, Q29 = a,
//! Q30 = a): `retention_policy_dto`, `retention_preview_dto`,
//! `retention_state_dto` and `delete_ride_result_dto` map the app values to the
//! camelCase wire types — count only, and a delete answer that never carries
//! an export file.

use sb_app::{DeletionReason, RetentionPolicy, RetentionPreview, RideDeletion};
use sb_domain::RideId;
use sb_ipc::{
    RetentionPolicyDto, delete_ride_result_dto, retention_policy_dto, retention_preview_dto,
    retention_state_dto,
};

fn preview(policy: RetentionPolicy, count: usize) -> RetentionPreview {
    RetentionPreview {
        policy,
        eligible: (0..count)
            .map(|index| RideId::new(format!("ride-{index:02}")).unwrap())
            .collect(),
    }
}

#[test]
fn the_three_policy_words_map_to_the_rc07_literals() {
    for (policy, word) in [
        (RetentionPolicy::KeepForever, "keepForever"),
        (RetentionPolicy::Months12, "months12"),
        (RetentionPolicy::Months6, "months6"),
    ] {
        assert_eq!(policy.word(), word);
        let dto = retention_policy_dto(policy);
        assert_eq!(serde_json::to_value(dto).unwrap(), serde_json::json!(word));
    }
}

#[test]
fn the_rc07_policy_word_converts_back_to_the_port_policy() {
    for (policy, dto) in [
        (
            RetentionPolicy::KeepForever,
            RetentionPolicyDto::KeepForever,
        ),
        (RetentionPolicy::Months12, RetentionPolicyDto::Months12),
        (RetentionPolicy::Months6, RetentionPolicyDto::Months6),
    ] {
        assert_eq!(RetentionPolicy::from(dto), policy);
        assert_eq!(retention_policy_dto(RetentionPolicy::from(dto)), dto);
    }
}

#[test]
fn the_preview_maps_to_the_count_only_rc07_shape() {
    let dto = retention_preview_dto(&preview(RetentionPolicy::Months12, 12));
    assert_eq!(dto.policy, retention_policy_dto(RetentionPolicy::Months12));
    assert_eq!(dto.ride_count, 12);
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["policy"], "months12");
    assert_eq!(json["rideCount"], 12);
    let mut keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(keys, vec!["policy", "rideCount"]);

    let keep = retention_preview_dto(&preview(RetentionPolicy::KeepForever, 0));
    assert_eq!(
        keep.policy,
        retention_policy_dto(RetentionPolicy::KeepForever)
    );
    assert_eq!(keep.ride_count, 0);
}

#[test]
fn the_state_carries_the_stored_policy_and_its_preview() {
    let state = retention_state_dto(
        RetentionPolicy::KeepForever,
        &preview(RetentionPolicy::KeepForever, 0),
    );
    let json = serde_json::to_value(&state).unwrap();
    assert_eq!(json["policy"], "keepForever");
    assert_eq!(json["preview"]["policy"], "keepForever");
    assert_eq!(json["preview"]["rideCount"], 0);

    let months6 = retention_state_dto(
        RetentionPolicy::Months6,
        &preview(RetentionPolicy::Months6, 3),
    );
    let json = serde_json::to_value(&months6).unwrap();
    assert_eq!(json["policy"], "months6");
    assert_eq!(json["preview"]["rideCount"], 3);
}

#[test]
fn the_delete_answer_carries_the_tombstone_and_never_an_export_file() {
    let deletion = RideDeletion {
        ride_id: RideId::new("ride-7f3a").unwrap(),
        deleted_at_ms: 1_797_445_200_000,
        reason: DeletionReason::Athlete,
        content_hash: "fnv1a64:0123456789abcdef".to_string(),
    };
    assert_eq!(deletion.reason.word(), "athlete");
    let dto = delete_ride_result_dto(&deletion);
    assert_eq!(dto.ride_id, "ride-7f3a");
    assert_eq!(dto.deleted_at_epoch_ms, 1_797_445_200_000);
    let json = serde_json::to_value(&dto).unwrap();
    let mut keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(keys, vec!["deletedAtEpochMs", "remote", "rideId"]);
    let text = serde_json::to_string(&dto).unwrap();
    for forbidden in ["place", "fileName", "export", "zip", "format", "bytes"] {
        assert!(!text.contains(forbidden), "delete answer leaks {forbidden}");
    }
}

/// SYNC-13, Q48 = c (issue 417): the delete answer with a remote delete maps
/// one record per destination — destination word, port outcome word, HTTP
/// status — and the default answer carries an empty list.
#[test]
fn sync13_the_delete_answer_maps_the_remote_delete_records() {
    use sb_app::{RemoteDeleteRecord, SyncDestination};
    use sb_domain::RemoteDeleteOutcome;
    use sb_ipc::delete_ride_with_remote_result_dto;

    let deletion = RideDeletion {
        ride_id: RideId::new("ride-7f3a").unwrap(),
        deleted_at_ms: 1_797_445_200_000,
        reason: DeletionReason::Athlete,
        content_hash: "fnv1a64:0123456789abcdef".to_string(),
    };
    let records = [
        RemoteDeleteRecord {
            destination: SyncDestination::Intervals,
            outcome: RemoteDeleteOutcome::Deleted,
            http_status: Some(200),
        },
        RemoteDeleteRecord {
            destination: SyncDestination::Intervals,
            outcome: RemoteDeleteOutcome::AlreadyGone,
            http_status: Some(404),
        },
    ];
    let dto = delete_ride_with_remote_result_dto(&deletion, &records);
    assert_eq!(dto.remote.len(), 2);
    assert_eq!(dto.remote[0].destination, "intervals");
    assert_eq!(dto.remote[0].outcome, "deleted");
    assert_eq!(dto.remote[0].http_status, Some(200));
    assert_eq!(dto.remote[1].outcome, "alreadyGone");
    assert_eq!(dto.remote[1].http_status, Some(404));
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(
        json["remote"][0],
        serde_json::json!({"destination": "intervals", "outcome": "deleted", "httpStatus": 200})
    );

    let local = delete_ride_result_dto(&deletion);
    assert!(
        local.remote.is_empty(),
        "the default delete has no remote list entries"
    );
}
