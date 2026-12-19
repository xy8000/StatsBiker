//! BE-35 — the history and ride-detail mappings into the RC-04 / RC-05
//! contracts: the use case's answer becomes exactly the golden JSON the UI
//! already receives, and the ride detail adds the resolved export sample
//! count to the summary mapping without changing any other field.

use sb_app::{HistoryListing, HistoryRide, HistoryWorkout, RideDetail, RideSyncState};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, Millis, RideDevice, RideHeader, RideId,
    RideIntervention, RideRecord, Sample, SourceId, StartModeSource, Watt, WorkoutId,
    summarize_ride,
};
use sb_ipc::{history_dto, ride_detail_dto, summary_dto};

const HISTORY_GOLDEN: &str = include_str!("golden/history_dto.json");

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn listing() -> HistoryListing {
    HistoryListing {
        rides: vec![
            HistoryRide {
                ride_id: RideId::new("ride-7f3a").unwrap(),
                started_at_epoch_ms: 1_797_444_000_000,
                workout_id: Some(WorkoutId::new("starter-sweet-spot-3x20").unwrap()),
                workout_name: Some("Sweet Spot 3 × 20".to_owned()),
                duration_ms: 1_200_000,
                work_kj: Some(235),
                avg_power_w: Some(watts(196)),
                sync_state: RideSyncState::LocalOnly,
                free_ride: false,
                has_plan: true,
                merged_from: Vec::new(),
            },
            HistoryRide {
                ride_id: RideId::new("ride-0b0e").unwrap(),
                started_at_epoch_ms: 1_797_357_600_000,
                workout_id: None,
                workout_name: None,
                duration_ms: 600_000,
                work_kj: None,
                avg_power_w: None,
                sync_state: RideSyncState::LocalOnly,
                free_ride: false,
                has_plan: false,
                merged_from: Vec::new(),
            },
        ],
        workouts: vec![HistoryWorkout {
            workout_id: WorkoutId::new("starter-sweet-spot-3x20").unwrap(),
            workout_name: "Sweet Spot 3 × 20".to_owned(),
        }],
    }
}

#[test]
fn the_history_use_case_answer_maps_to_the_rc04_golden_json() {
    let dto = history_dto(&listing());
    let actual = serde_json::to_value(&dto).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(HISTORY_GOLDEN).expect("golden is valid JSON");
    assert_eq!(actual, expected);
    assert_eq!(dto.matched_count, 2);
    assert_eq!(dto.rides[0].sync_state, "localOnly");
    assert_eq!(dto.rides[1].workout_id, None);
    assert_eq!(dto.rides[1].workout_name, None);
    assert!(dto.rides[0].merged_from.is_empty());
}

/// A stored finalised free ride with one resolved power reading: enough to
/// compute a real summary and its export count through the domain.
fn stored_record() -> RideRecord {
    let ride = RideId::new("ride-detail-1").unwrap();
    let header = RideHeader::at_start(
        ride,
        1_797_444_000_000,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride()
    .with_max_hr(Some(sb_domain::MaxHr::measured(185).unwrap()))
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Power, DeviceRole::HeartRate],
    )]);
    RideRecord {
        header,
        interventions: vec![RideIntervention::new(
            Millis::from_millis(2_000),
            0,
            sb_domain::InterventionKind::EndedBy(EndedBy::Athlete),
        )],
        samples: vec![
            Sample {
                seq: 1,
                at: Millis::from_millis(0),
                source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
                power: Some(watts(200)),
                cadence_rpm: None,
                heart_rate_bpm: Some(150),
                speed_kmh: None,
            },
            Sample {
                seq: 2,
                at: Millis::from_millis(1_000),
                source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
                power: Some(watts(210)),
                cadence_rpm: None,
                heart_rate_bpm: Some(151),
                speed_kmh: None,
            },
        ],
        gaps: Vec::new(),
        connection_log: Vec::new(),
        plan: None,
    }
}

#[test]
fn the_ride_detail_mapper_fills_sample_count_and_keeps_the_summary_mapping() {
    let record = stored_record();
    let summary = summarize_ride(&record, None, true);
    let detail = RideDetail {
        summary: summary.clone(),
        sample_count: 2,
        merged_sources: Default::default(),
    };
    let mapped = ride_detail_dto(&detail);
    assert_eq!(mapped.sample_count, 2, "the resolved export series length");
    assert_eq!(
        mapped,
        sb_ipc::SummaryDto {
            sample_count: 2,
            ..summary_dto(&summary)
        },
        "every other field is the summary mapping unchanged"
    );
    assert_eq!(
        mapped.max_hr_bpm,
        Some(185),
        "the ride's own header max HR reaches SummaryDto"
    );
    assert_eq!(mapped.base_ftp_w, 225);
    assert_eq!(mapped.effective_ftp_w, 225);
    assert_eq!(mapped.workout_name, None, "a free ride has no workout name");
    assert!(mapped.intervals.is_empty());
    assert!(
        mapped.hr_zone_times.is_empty(),
        "BE-40 fills the HR-zone time block; BE-35 leaves it empty"
    );
    let live = summary_dto(&summary);
    assert_eq!(live.sample_count, 0, "the live summary carries no export");
}
