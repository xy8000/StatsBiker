//! RC-04 — the history read contract: golden JSON per new type, the query's
//! camelCase round trip, the null-never-zero rule and the plan-less ride
//! (Q31 = a), the merged-row state (DATA-07) and the ride's own `syncState`
//! word (PLT-05, never the summary's destination `SyncStateDto`).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{HistoryDto, HistoryQueryDto, HistoryRideDto, HistoryWorkoutDto, SyncStateDto};

const HISTORY_QUERY_GOLDEN: &str = include_str!("golden/history_query_dto.json");
const HISTORY_RIDE_GOLDEN: &str = include_str!("golden/history_ride_dto.json");
const HISTORY_WORKOUT_GOLDEN: &str = include_str!("golden/history_workout_dto.json");
const HISTORY_GOLDEN: &str = include_str!("golden/history_dto.json");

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

/// The 30-ride laptop query with a template chip selected (Q33 = a).
fn query() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "30d".into(),
        workout_id: Some("starter-sweet-spot-3x20".into()),
        sort: "newest".into(),
    }
}

fn sweet_spot_3x20() -> HistoryWorkoutDto {
    HistoryWorkoutDto {
        workout_id: "starter-sweet-spot-3x20".into(),
        workout_name: "Sweet Spot 3 × 20".into(),
    }
}

/// A finished planned ride: 20 minutes, 2026-12-16 18:00–18:20 UTC, with a
/// power source, an executed plan and no merged duplicate (the same ride the
/// summary golden describes).
fn planned_ride() -> HistoryRideDto {
    HistoryRideDto {
        ride_id: "ride-7f3a".into(),
        started_at_epoch_ms: 1_797_444_000_000,
        workout_id: Some("starter-sweet-spot-3x20".into()),
        workout_name: Some("Sweet Spot 3 × 20".into()),
        duration_ms: 1_200_000,
        work_kj: Some(235),
        avg_power_w: Some(196),
        sync_state: "localOnly",
        free_ride: false,
        has_plan: true,
        merged_from: Vec::new(),
        remote_targets: Vec::new(),
    }
}

/// A pre-v0.2 plan-less ride (Q31 = a) recorded with no power source: the
/// template and the power statistics are `null`, never `—` or 0 in the DTO.
fn legacy_ride() -> HistoryRideDto {
    HistoryRideDto {
        ride_id: "ride-0b0e".into(),
        started_at_epoch_ms: 1_797_357_600_000,
        workout_id: None,
        workout_name: None,
        duration_ms: 600_000,
        work_kj: None,
        avg_power_w: None,
        sync_state: "localOnly",
        free_ride: false,
        has_plan: false,
        merged_from: Vec::new(),
        remote_targets: Vec::new(),
    }
}

fn history() -> HistoryDto {
    HistoryDto {
        rides: vec![planned_ride(), legacy_ride()],
        workouts: vec![sweet_spot_3x20()],
        matched_count: 2,
    }
}

/// DATA-09, SYNC-13 (issue 419): the history row's `remoteTargets` is a JSON
/// array of destination words in the contract order.
#[test]
fn data09_history_ride_remote_targets_are_destination_words() {
    let mut ride = planned_ride();
    ride.remote_targets = vec!["intervals", "strava"];
    let json = serde_json::to_value(&ride).unwrap();
    assert_eq!(
        json["remoteTargets"],
        serde_json::json!(["intervals", "strava"])
    );
    assert!(
        sorted_keys(&json).contains(&"remoteTargets"),
        "the field is part of the row"
    );
}

// --- golden JSON per type ---------------------------------------------------

#[test]
fn history_query_dto_golden() {
    assert_golden(serde_json::to_value(query()).unwrap(), HISTORY_QUERY_GOLDEN);
}

#[test]
fn history_ride_dto_golden() {
    assert_golden(
        serde_json::to_value(planned_ride()).unwrap(),
        HISTORY_RIDE_GOLDEN,
    );
}

#[test]
fn history_workout_dto_golden() {
    assert_golden(
        serde_json::to_value(sweet_spot_3x20()).unwrap(),
        HISTORY_WORKOUT_GOLDEN,
    );
}

#[test]
fn history_dto_golden() {
    assert_golden(serde_json::to_value(history()).unwrap(), HISTORY_GOLDEN);
}

// --- the query is the shell command's request (camelCase, round trip) --------

#[test]
fn history_query_dto_round_trips_through_camel_case_json() {
    let parsed: HistoryQueryDto =
        serde_json::from_str(HISTORY_QUERY_GOLDEN).expect("the golden is a valid request");
    assert_eq!(parsed, query());

    let json = serde_json::to_value(query()).unwrap();
    assert_eq!(sorted_keys(&json), ["range", "sort", "workoutId"]);
    assert_eq!(json["range"], "30d");
    assert_eq!(json["workoutId"], "starter-sweet-spot-3x20");
    assert_eq!(json["sort"], "newest");

    // Every template, oldest first: the laptop's other chip combination.
    let all_oldest: HistoryQueryDto = serde_json::from_value(serde_json::json!({
        "range": "all",
        "workoutId": null,
        "sort": "oldest"
    }))
    .unwrap();
    assert_eq!(
        all_oldest,
        HistoryQueryDto {
            range: "all".into(),
            workout_id: None,
            sort: "oldest".into(),
        }
    );
    assert!(serde_json::to_value(&all_oldest).unwrap()["workoutId"].is_null());
}

// --- every field of the contract and nothing else ----------------------------

#[test]
fn every_ride_field_is_consumed_by_ui_25_or_ui_26() {
    let json = serde_json::to_value(planned_ride()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "avgPowerW",        // UI-26 AVG W column (`N.A.` when null).
            "durationMs",       // UI-25 row line, UI-26 DURATION column.
            "freeRide",         // UI-25/UI-26: a free ride carries no template.
            "hasPlan",          // UI-25/UI-26: template or `—`.
            "mergedFrom",       // UI-26 merged row names both sources.
            "remoteTargets", // UI-26 batch delete dialog: `Also delete in Intervals.icu (N of M synced)`.
            "rideId",        // UI-25 opens 05 Summary, UI-26 opens L11.
            "startedAtEpochMs", // UI-25 month header/date line, UI-26 DATE column.
            "syncState",     // UI-25 `local only` word, UI-26 SYNC column.
            "workKj",        // UI-25 row line, UI-26 WORK column (`N.A.` when null).
            "workoutId",     // UI-25/UI-26 template chip filter value.
            "workoutName",   // UI-25 template line, UI-26 WORKOUT column (`—` when null).
        ]
    );
}

#[test]
fn every_query_field_is_consumed_by_ui_25_or_ui_26() {
    let json = serde_json::to_value(query()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "range",     // UI-25/UI-26 `30 days | All` segmented control.
            "sort",      // UI-26 `SORT: NEWEST` chip (phone fixed newest).
            "workoutId", // UI-25/UI-26 template chip selection (null = all).
        ]
    );
}

#[test]
fn every_workout_field_is_consumed_by_the_template_chip() {
    let json = serde_json::to_value(sweet_spot_3x20()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "workoutId",   // UI-25/UI-26 chip sends it as HistoryQueryDto.workoutId.
            "workoutName", // UI-25/UI-26 chip prints it.
        ]
    );
}

#[test]
fn history_carries_rides_workouts_and_the_matched_count() {
    let json = serde_json::to_value(history()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "matchedCount", // UI-25/UI-26 empty state and list.
            "rides",        // UI-25 list, UI-26 table.
            "workouts",     // UI-25/UI-26 template chip.
        ]
    );
    let rides = json["rides"].as_array().unwrap();
    assert_eq!(rides.len(), 2);
    assert_eq!(json["matchedCount"].as_u64().unwrap(), rides.len() as u64);
    let workouts = json["workouts"].as_array().unwrap();
    assert_eq!(workouts.len(), 1);
    assert_eq!(workouts[0]["workoutId"], "starter-sweet-spot-3x20");
    assert_eq!(workouts[0]["workoutName"], "Sweet Spot 3 × 20");

    // The empty result (UI-25 `No rides match`): empty lists and a zero count,
    // never absent fields.
    let empty = HistoryDto {
        rides: Vec::new(),
        workouts: vec![sweet_spot_3x20()],
        matched_count: 0,
    };
    let json = serde_json::to_value(empty).unwrap();
    assert_eq!(json["rides"], serde_json::json!([]));
    assert_eq!(json["matchedCount"], 0);
    assert_eq!(json["workouts"].as_array().unwrap().len(), 1);
}

// --- Q31 = a: a plan-less ride is null, never a dash --------------------------

#[test]
fn a_plan_less_ride_is_null_never_a_dash() {
    let json = serde_json::to_value(legacy_ride()).unwrap();
    for field in ["workoutId", "workoutName"] {
        assert!(
            json.get(field).is_some(),
            "{field} stays in the contract for a plan-less ride"
        );
        assert!(
            json[field].is_null(),
            "{field} is null on a pre-v0.2 plan-less ride (Q31 = a)"
        );
    }
    assert_eq!(json["hasPlan"], false);
    assert_eq!(json["freeRide"], false);
    // The `—` replacement is the UI's, never the DTO's (Q31 = a, UI-25/UI-26).
    let text = serde_json::to_string(&legacy_ride()).unwrap();
    assert!(!text.contains('—'), "the DTO carries null, not the dash");
}

#[test]
fn a_ride_without_power_is_null_never_zero() {
    let mut ride = planned_ride();
    ride.work_kj = None;
    ride.avg_power_w = None;
    let json = serde_json::to_value(&ride).unwrap();
    for field in ["workKj", "avgPowerW"] {
        assert!(
            json.get(field).is_some(),
            "{field} is part of the contract even when absent"
        );
        assert!(json[field].is_null(), "{field} is null, not zero (WKT-23)");
    }
    // The rest of the row is untouched by a missing power source.
    assert_eq!(json["hasPlan"], true);
    assert_eq!(json["workoutName"], "Sweet Spot 3 × 20");
}

// --- the ride's own sync state (PLT-05) --------------------------------------

#[test]
fn sync_state_is_the_rides_own_word_not_the_destination_dto() {
    let row = serde_json::to_value(planned_ride()).unwrap();
    assert!(
        row["syncState"].is_string(),
        "syncState is the ride's own state word, not the summary's SyncStateDto object"
    );
    assert_eq!(row["syncState"], "localOnly");
    // The summary's destination row (RC-03) is a `{ destination, state }`
    // object whose only v0.1 state is `notConfigured`; a history row carries
    // neither the destination nor that word (plan §6.15).
    let destination = serde_json::to_value(SyncStateDto {
        destination: "Intervals.icu".into(),
        state: "notConfigured",
        next_attempt_at_epoch_ms: None,
    })
    .unwrap();
    assert!(destination.is_object());
    assert_ne!(row["syncState"], destination);
    let text = serde_json::to_string(&history()).unwrap();
    assert!(
        !text.contains("notConfigured"),
        "the destination's not-configured word never leaks into history"
    );
    assert!(
        !text.contains("destination"),
        "the summary's destination field never leaks into history"
    );
}

// --- DATA-07: the merged-row state -------------------------------------------

#[test]
fn a_merged_row_carries_its_source_ids() {
    assert_eq!(
        serde_json::to_value(planned_ride()).unwrap()["mergedFrom"],
        serde_json::json!([]),
        "an unmerged row carries an empty list, never null"
    );
    let mut merged = planned_ride();
    merged.merged_from = vec!["ride-6c21".into(), "ride-1d02".into()];
    let json = serde_json::to_value(&merged).unwrap();
    assert_eq!(
        json["mergedFrom"],
        serde_json::json!(["ride-6c21", "ride-1d02"]),
        "UI-26's merged row names both sources in order"
    );
    // Merging changes no other field of the row.
    assert_eq!(json["rideId"], "ride-7f3a");
    assert_eq!(json["hasPlan"], true);
}

// --- the words are lower-case string literals, like setpoint ------------------

#[test]
fn the_range_and_sort_words_are_lower_case_literals() {
    for range in ["30d", "all"] {
        for sort in ["newest", "oldest"] {
            let dto = HistoryQueryDto {
                range: range.into(),
                workout_id: None,
                sort: sort.into(),
            };
            let json = serde_json::to_value(&dto).unwrap();
            assert_eq!(json["range"], range);
            assert_eq!(json["sort"], sort);
            for word in [range, sort] {
                assert_eq!(
                    word,
                    word.to_ascii_lowercase(),
                    "the wire words are lower-case like setpoint: {word}"
                );
                assert!(!word.contains('_') && !word.contains('-'), "{word}");
            }
            // The strings are what the wire carries, not tagged objects.
            assert!(json["range"].is_string());
            assert!(json["sort"].is_string());
        }
    }

    // syncState's one v0.2 word is the camelCase PLT-05 literal `localOnly`.
    let row = serde_json::to_value(planned_ride()).unwrap();
    assert_eq!(row["syncState"], "localOnly");
}
