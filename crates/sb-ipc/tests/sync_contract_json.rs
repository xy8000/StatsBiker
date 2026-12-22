//! RC-10 — the sync switch and ride-upload contract (SYNC-16, SYNC-01):
//! golden JSON for `SyncSwitchDto`, `SyncSwitchesDto` and `RideUploadDto`,
//! the fixed four-row switch order, the contract's lower-case words and the
//! negative contract (no state word on the upload row, no credential field,
//! no load/NP/IF/TSS figure).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{RideUploadDto, SyncSwitchDto, SyncSwitchesDto, sync_switches_dto};

const SYNC_SWITCH_GOLDEN: &str = include_str!("golden/sync_switch_dto.json");
const SYNC_SWITCHES_GOLDEN: &str = include_str!("golden/sync_switches_dto.json");
const RIDE_UPLOAD_GOLDEN: &str = include_str!("golden/ride_upload_dto.json");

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

/// All four switches off at first run: the default answer of `sync_switches {}`.
fn all_off() -> SyncSwitchesDto {
    sync_switches_dto("intervals", false, false, false, false)
}

// --- golden JSON per new type -----------------------------------------------

#[test]
fn sync_switch_dto_golden() {
    let row = SyncSwitchDto {
        kind: "rideUpload",
        enabled: false,
    };
    let json = serde_json::to_value(row).unwrap();
    assert_golden(json.clone(), SYNC_SWITCH_GOLDEN);
    assert_eq!(sorted_keys(&json), ["enabled", "kind"]);
}

#[test]
fn sync_switches_dto_golden() {
    let json = serde_json::to_value(all_off()).unwrap();
    assert_golden(json.clone(), SYNC_SWITCHES_GOLDEN);
    assert_eq!(sorted_keys(&json), ["destination", "switches"]);
    assert_eq!(json["destination"], "intervals");
}

#[test]
fn ride_upload_dto_golden() {
    let row = RideUploadDto {
        destination: "intervals",
        external_id: "statsbiker:ride-7f3a".into(),
        remote_id: Some("i12345678".into()),
        uploaded_at_epoch_ms: Some(1_797_445_260_000),
    };
    let json = serde_json::to_value(row).unwrap();
    assert_golden(json.clone(), RIDE_UPLOAD_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["destination", "externalId", "remoteId", "uploadedAtEpochMs"]
    );
}

// --- the four switches are always the four rows in the fixed order ----------

#[test]
fn switches_are_always_the_four_rows_in_the_fixed_order() {
    let dto = all_off();
    assert_eq!(dto.switches.len(), 4);
    let kinds: Vec<&str> = dto.switches.iter().map(|row| row.kind).collect();
    assert_eq!(
        kinds,
        [
            "metadata",
            "plannedWorkouts",
            "templateLibrary",
            "rideUpload"
        ]
    );
    assert!(
        dto.switches.iter().all(|row| !row.enabled),
        "SYNC-16: all four switches are off at first run"
    );

    let json = serde_json::to_value(&dto).unwrap();
    let rows = json["switches"].as_array().unwrap();
    assert_eq!(rows.len(), 4, "always four rows, never a missing switch");
    let kinds: Vec<&str> = rows
        .iter()
        .map(|row| row["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "metadata",
            "plannedWorkouts",
            "templateLibrary",
            "rideUpload"
        ],
        "the fixed order survives serialisation"
    );
}

#[test]
fn each_flag_maps_to_its_own_row_and_leaves_the_others_off() {
    let cases = [
        (true, false, false, false, "metadata"),
        (false, true, false, false, "plannedWorkouts"),
        (false, false, true, false, "templateLibrary"),
        (false, false, false, true, "rideUpload"),
    ];
    for (metadata, planned, templates, ride_upload, expected_on) in cases {
        let dto = sync_switches_dto("intervals", metadata, planned, templates, ride_upload);
        for row in &dto.switches {
            assert_eq!(
                row.enabled,
                row.kind == expected_on,
                "only {expected_on} is on; {} must be off",
                row.kind
            );
        }
    }
}

#[test]
fn switch_kinds_serialise_as_the_contracts_lower_case_literals() {
    for kind in [
        "metadata",
        "plannedWorkouts",
        "templateLibrary",
        "rideUpload",
    ] {
        let row = SyncSwitchDto {
            kind,
            enabled: true,
        };
        let json = serde_json::to_value(row).unwrap();
        assert_eq!(json["kind"], kind);
        assert_eq!(json["enabled"], true);
    }
}

// --- the null options on the upload row -------------------------------------

#[test]
fn an_upload_row_without_a_remote_id_or_time_serialises_null_never_a_number() {
    let row = RideUploadDto {
        destination: "intervals",
        external_id: "statsbiker:ride-7f3a".into(),
        remote_id: None,
        uploaded_at_epoch_ms: None,
    };
    let json = serde_json::to_value(row).unwrap();
    assert_eq!(
        sorted_keys(&json),
        ["destination", "externalId", "remoteId", "uploadedAtEpochMs"]
    );
    assert!(json["remoteId"].is_null());
    assert!(json["uploadedAtEpochMs"].is_null());
    assert_eq!(json["externalId"], "statsbiker:ride-7f3a");
}

// --- the negative contract ---------------------------------------------------

#[test]
fn switch_and_upload_contracts_carry_no_credential_and_no_state_word() {
    let mut values = vec![
        serde_json::to_value(all_off()).unwrap(),
        serde_json::to_value(SyncSwitchDto {
            kind: "rideUpload",
            enabled: true,
        })
        .unwrap(),
        serde_json::to_value(RideUploadDto {
            destination: "intervals",
            external_id: "statsbiker:ride-7f3a".into(),
            remote_id: Some("i12345678".into()),
            uploaded_at_epoch_ms: Some(1_797_445_260_000),
        })
        .unwrap(),
    ];
    let mut keys = Vec::new();
    for value in &mut values {
        collect_keys(value, &mut keys);
    }
    assert!(keys.len() > 10, "the sweep walked every field");

    for key in &keys {
        let lower = key.to_ascii_lowercase();
        for forbidden in ["credential", "secret", "password", "apikey", "token"] {
            assert!(
                !lower.contains(forbidden),
                "RC-10: no credential field exists in this contract: {key}"
            );
        }
        assert!(
            !matches!(
                lower.as_str(),
                "np" | "if"
                    | "tss"
                    | "load"
                    | "normalizedpower"
                    | "normalisedpower"
                    | "intensityfactor"
                    | "variabilityindex"
            ),
            "no load/NP/IF/TSS figure belongs to the switch/upload contract: {key}"
        );
    }
    // The upload row names its facts only: the state word is RC-11's.
    let upload = serde_json::to_value(RideUploadDto {
        destination: "intervals",
        external_id: "statsbiker:ride-7f3a".into(),
        remote_id: None,
        uploaded_at_epoch_ms: None,
    })
    .unwrap();
    assert_eq!(
        sorted_keys(&upload),
        ["destination", "externalId", "remoteId", "uploadedAtEpochMs"],
        "RideUploadDto carries no state word (that is RC-11)"
    );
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
