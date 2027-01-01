//! BE-35 — the history and ride-detail mappings into the RC-04 / RC-05
//! contracts: the use case's answer becomes exactly the golden JSON the UI
//! already receives, and the ride detail adds the resolved export sample
//! count to the summary mapping without changing any other field.

use sb_app::{HistoryListing, HistoryRide, HistoryWorkout, RideDetail, RideSyncState};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, HrZoneTime, Millis, RideDevice, RideHeader, RideId,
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
        hr_zone_times: Vec::new(),
        merged_sources: Default::default(),
        power_curve_max: Vec::new(),
    };
    let mapped = ride_detail_dto(&detail);
    assert_eq!(mapped.sample_count, 2, "the resolved export series length");
    assert_eq!(
        mapped,
        sb_ipc::SummaryDto {
            sample_count: 2,
            ..summary_dto(&summary, &[])
        },
        "every other field is the summary mapping unchanged when no HR-zone rows are stored"
    );
    assert_eq!(
        mapped.max_hr_bpm,
        Some(185),
        "the ride's own header max HR reaches SummaryDto"
    );
    assert_eq!(
        mapped.max_hr_source,
        Some("measured"),
        "the ride's own header max-HR source word reaches SummaryDto (BE-40)"
    );
    assert_eq!(mapped.base_ftp_w, 225);
    assert_eq!(mapped.effective_ftp_w, 225);
    assert_eq!(mapped.workout_name, None, "a free ride has no workout name");
    assert!(mapped.intervals.is_empty());
    assert!(
        mapped.hr_zone_times.is_empty(),
        "no stored ride_hr_zone_times rows => an empty hrZoneTimes list"
    );
    let live = summary_dto(&summary, &[]);
    assert_eq!(live.sample_count, 0, "the live summary carries no export");
    assert!(
        live.hr_zone_times.is_empty(),
        "Q35 = b: the live summary always carries an empty hrZoneTimes"
    );
}

/// Q35 = b / BE-40: the ride detail joins the stored `ride_hr_zone_times`
/// rows with the ride's own max-HR bands, while the live summary never shows
/// an HR-zone time.
#[test]
fn the_ride_detail_mapper_joins_stored_hr_zone_times_with_the_ride_bands() {
    let record = stored_record();
    let summary = summarize_ride(&record, None, true);
    let rows = vec![
        HrZoneTime {
            index: 1,
            duration_ms: 0,
        },
        HrZoneTime {
            index: 2,
            duration_ms: 0,
        },
        HrZoneTime {
            index: 3,
            duration_ms: 0,
        },
        HrZoneTime {
            index: 4,
            duration_ms: 1_000,
        },
        HrZoneTime {
            index: 5,
            duration_ms: 0,
        },
    ];
    let detail = RideDetail {
        summary: summary.clone(),
        sample_count: 2,
        hr_zone_times: rows,
        merged_sources: Default::default(),
        power_curve_max: Vec::new(),
    };
    let mapped = ride_detail_dto(&detail);
    assert_eq!(mapped.hr_zone_times.len(), 5, "five bands at max HR 185");
    let expected = [
        (1u8, 50u8, 60u8, 93u16, 111u16, 0i64, 0u32),
        (2, 60, 70, 111, 130, 0, 0),
        (3, 70, 80, 130, 148, 0, 0),
        (4, 80, 90, 148, 167, 1_000, 1_000),
        (5, 90, 100, 167, 185, 0, 0),
    ];
    for (row, (index, low_percent, high_percent, low_bpm, high_bpm, duration_ms, share_permille)) in
        mapped.hr_zone_times.iter().zip(expected)
    {
        assert_eq!(
            (
                row.index,
                row.low_percent,
                row.high_percent,
                row.low_bpm,
                row.high_bpm,
                row.duration_ms,
                row.share_permille
            ),
            (
                index,
                low_percent,
                high_percent,
                low_bpm,
                high_bpm,
                duration_ms,
                share_permille
            ),
            "band {index} carries its percent and bpm bounds with the stored time and share"
        );
    }
    assert!(
        summary_dto(&summary, &[]).hr_zone_times.is_empty(),
        "the live summary never carries HR-zone time (Q35 = b)"
    );
    // No max HR on the ride: no bands, so an empty list even if rows existed.
    let mut without_hr = detail.clone();
    without_hr.summary.max_hr_bpm = None;
    assert!(ride_detail_dto(&without_hr).hr_zone_times.is_empty());
    // A ride with no stored rows: an empty list.
    let mut without_rows = detail;
    without_rows.hr_zone_times = Vec::new();
    assert!(ride_detail_dto(&without_rows).hr_zone_times.is_empty());
}

/// Q35 = b (issue 548): the ride detail's five HR-zone bands carry their
/// per-mille share of the ride's total HR-zone time (`sharePermille`), so the
/// screen prints the share text and fills its share track without any zone
/// arithmetic (ADR-0006). Five bands stay five rows, their shares add up to
/// exactly 1 000, and a ride whose bands hold no time gets five zero shares
/// (never a division by zero or NaN).
#[test]
fn q35_b_the_ride_detail_hr_zone_bands_carry_shares_that_sum_to_1000() {
    let record = stored_record();
    let summary = summarize_ride(&record, None, true);
    let rows = vec![
        HrZoneTime {
            index: 1,
            duration_ms: 120_000,
        },
        HrZoneTime {
            index: 2,
            duration_ms: 300_000,
        },
        HrZoneTime {
            index: 3,
            duration_ms: 420_000,
        },
        HrZoneTime {
            index: 4,
            duration_ms: 240_000,
        },
        HrZoneTime {
            index: 5,
            duration_ms: 60_000,
        },
    ];
    let detail = RideDetail {
        summary: summary.clone(),
        sample_count: 2,
        hr_zone_times: rows.clone(),
        merged_sources: Default::default(),
        power_curve_max: Vec::new(),
    };
    let mapped = ride_detail_dto(&detail);
    assert_eq!(mapped.hr_zone_times.len(), 5, "five bands stay five rows");
    let shares: Vec<u32> = mapped
        .hr_zone_times
        .iter()
        .map(|band| band.share_permille)
        .collect();
    assert_eq!(
        shares,
        vec![105, 263, 368, 211, 53],
        "02:00 / 05:00 / 07:00 / 04:00 / 01:00 of 19:00 — largest remainder"
    );
    assert_eq!(shares.iter().sum::<u32>(), 1_000);

    // The bands hold no time at all: five rows of zero share, never a
    // division by zero.
    let mut no_time = detail;
    no_time.hr_zone_times = rows
        .iter()
        .map(|row| HrZoneTime {
            index: row.index,
            duration_ms: 0,
        })
        .collect();
    let empty_shares: Vec<u32> = ride_detail_dto(&no_time)
        .hr_zone_times
        .iter()
        .map(|band| band.share_permille)
        .collect();
    assert_eq!(
        empty_shares,
        vec![0, 0, 0, 0, 0],
        "five bands stay five rows with an empty total and a zero share"
    );
}
