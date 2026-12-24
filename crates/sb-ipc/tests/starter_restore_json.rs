//! WKT-25 — the `Restore starter workouts` contract: golden JSON for
//! `StarterRestoreDto` and the mapping of the BE-74 use case's answer (the
//! re-added and kept starter template ids behind the two counts). No
//! `std::fs` here (arch rule R5 scans test code too): the golden is read
//! with `include_str!`.

use sb_app::StarterRestoreDto as CoreStarterRestore;
use sb_ipc::{StarterRestoreDto, starter_restore_dto};

const GOLDEN: &str = include_str!("golden/starter_restore_dto.json");

#[test]
fn the_starter_restore_answer_names_the_added_and_kept_template_ids() {
    let core = CoreStarterRestore {
        added: vec![
            "starter-norwegian-4x4".to_owned(),
            "starter-sweet-spot-3x20".to_owned(),
        ],
        kept: vec![
            "starter-over-under-3x12".to_owned(),
            "starter-the-long-ride".to_owned(),
            "starter-vo2max-30-15".to_owned(),
        ],
    };
    let json = serde_json::to_value(starter_restore_dto(&core)).unwrap();
    let golden: serde_json::Value = serde_json::from_str(GOLDEN).expect("golden is valid JSON");
    assert_eq!(json, golden);
    assert_eq!(json["added"].as_array().unwrap().len(), 2);
    assert_eq!(json["kept"].as_array().unwrap().len(), 3);
}

#[test]
fn the_starter_restore_contract_is_constructible_by_hand() {
    let answer = StarterRestoreDto {
        added: Vec::new(),
        kept: vec!["starter-vo2max-30-15".to_owned()],
    };
    let json = serde_json::to_string(&answer).unwrap();
    assert!(json.contains("\"added\":[]"));
    assert!(json.contains("starter-vo2max-30-15"));
}
