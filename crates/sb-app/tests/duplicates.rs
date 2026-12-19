//! BE-41 — the duplicate detection and merge use cases through the in-memory
//! double (DATA-07, Q36 = b): the merge instant comes from `ClockPort`, both
//! raw logs stay byte-identical, history shows one row naming both sources,
//! the detail of either source names both and the duplicate stays addressable.

use sb_app::{
    AppError, HistoryQuery, duplicate_candidates, merge_rides, ride_detail, ride_history,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{ClockPort, HistoryPort, HistoryRange, HistorySort, RideLogPort};
use sb_testkit::{InMemoryLog, ManualClock};

const START_MS: u64 = 1_800_000_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).unwrap()
}

fn header(ride: &str, started_at_epoch_ms: u64, devices: &[&str]) -> RideHeader {
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(
        devices
            .iter()
            .map(|raw| {
                RideDevice::new(
                    DeviceId::new(*raw),
                    format!("Device {raw}"),
                    [DeviceRole::Control, DeviceRole::Power],
                )
            })
            .collect(),
    )
    .with_free_ride()
}

fn sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn seed(log: &mut InMemoryLog, header: &RideHeader, samples: &[Sample], ended_at_ms: i64) {
    let ride = header.ride_id.clone();
    log.open_ride(header).unwrap();
    if !samples.is_empty() {
        log.append(&ride, samples).unwrap();
    }
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(ended_at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&ride).unwrap();
}

fn seed_pair(log: &mut InMemoryLog) {
    seed(
        log,
        &header("ride-a", START_MS, &["kickr"]),
        &[sample(1, 0, 200)],
        1_000,
    );
    seed(
        log,
        &header("ride-b", START_MS, &["kickr"]),
        &[sample(1, 0, 210), sample(2, 1_000, 220)],
        2_000,
    );
}

#[test]
fn duplicate_candidates_answers_the_detected_pair() {
    let mut log = InMemoryLog::default();
    seed_pair(&mut log);
    let candidates = duplicate_candidates(&log).unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].primary_ride_id.as_str(), "ride-a");
    assert_eq!(candidates[0].duplicate_ride_id.as_str(), "ride-b");
    assert_eq!(candidates[0].reason.word(), "sameStartAndDevices");
    assert_eq!(candidates[0].primary_sample_count, 1);
    assert_eq!(candidates[0].duplicate_sample_count, 2);
}

#[test]
fn merge_rides_takes_the_instant_from_the_clock_and_keeps_both_raw_logs() {
    let mut log = InMemoryLog::default();
    seed_pair(&mut log);
    let clock = ManualClock::new(1_900_000_000_000);
    let primary_record = log.read_record(&ride_id("ride-a")).unwrap().unwrap();
    let duplicate_record = log.read_record(&ride_id("ride-b")).unwrap().unwrap();
    let duplicate_samples = log.read(&ride_id("ride-b")).unwrap();

    let merge = merge_rides(&mut log, &clock, "ride-a", "ride-b").unwrap();
    assert_eq!(merge.ride_id.as_str(), "ride-b");
    assert_eq!(merge.merged_into.as_str(), "ride-a");
    assert_eq!(merge.merged_at_ms, clock.epoch_millis());

    assert_eq!(
        log.read_record(&ride_id("ride-a")).unwrap().unwrap(),
        primary_record,
        "the primary raw log is untouched"
    );
    assert_eq!(
        log.read_record(&ride_id("ride-b")).unwrap().unwrap(),
        duplicate_record,
        "the duplicate raw log is untouched — no delete, copy or resample"
    );
    assert_eq!(log.read(&ride_id("ride-b")).unwrap(), duplicate_samples);
    assert!(
        duplicate_candidates(&log).unwrap().is_empty(),
        "the merged pair is no longer a candidate"
    );

    // History shows one row — the primary — naming both sources.
    let listing = ride_history(
        &log,
        &clock,
        &HistoryQuery {
            range: HistoryRange::All,
            workout_id: None,
            sort: HistorySort::Newest,
        },
    )
    .unwrap();
    assert_eq!(listing.rides.len(), 1);
    assert_eq!(listing.rides[0].ride_id.as_str(), "ride-a");
    assert_eq!(
        listing.rides[0].merged_from,
        vec!["ride-b".to_string()],
        "the merged row names both source ids"
    );
    assert_eq!(listing.matched_count(), 1);
}

#[test]
fn a_detail_of_either_source_names_both_and_the_duplicate_stays_addressable() {
    let mut log = InMemoryLog::default();
    seed_pair(&mut log);
    let clock = ManualClock::new(1_900_000_000_000);
    let duplicate_before = ride_detail(&log, &log, "ride-b").unwrap();

    merge_rides(&mut log, &clock, "ride-a", "ride-b").unwrap();

    let primary = ride_detail(&log, &log, "ride-a").unwrap();
    assert_eq!(
        primary.merged_sources.merged_from,
        vec![ride_id("ride-b")],
        "the primary's detail names the duplicate"
    );
    assert_eq!(primary.merged_sources.merged_into, None);

    let duplicate = ride_detail(&log, &log, "ride-b").unwrap();
    assert_eq!(
        duplicate.merged_sources.merged_into,
        Some(ride_id("ride-a")),
        "the duplicate's detail names the primary"
    );
    assert!(duplicate.merged_sources.merged_from.is_empty());
    assert_eq!(
        duplicate.summary, duplicate_before.summary,
        "the duplicate's detail is still readable and unchanged"
    );
    assert_eq!(
        duplicate.sample_count, duplicate_before.sample_count,
        "the duplicate stays exportable by id with the same resolved series count"
    );
}

#[test]
fn a_second_merge_and_a_self_merge_are_refused_without_writing() {
    let mut log = InMemoryLog::default();
    seed_pair(&mut log);
    let clock = ManualClock::new(1_900_000_000_000);

    let refused = merge_rides(&mut log, &clock, "ride-a", "ride-a").unwrap_err();
    assert!(
        matches!(refused, AppError::MergeRefused { .. }),
        "got {refused:?}"
    );
    assert!(!refused.is_retryable());

    let refused = merge_rides(&mut log, &clock, "ride-a", "ride-missing").unwrap_err();
    assert!(
        matches!(refused, AppError::Port(_)),
        "an unknown duplicate is a store refusal, got {refused:?}"
    );
    assert!(!refused.is_retryable());

    let first = merge_rides(&mut log, &clock, "ride-a", "ride-b").unwrap();
    assert_eq!(first.merged_at_ms, clock.epoch_millis());
    let refused = merge_rides(&mut log, &clock, "ride-a", "ride-b").unwrap_err();
    assert!(matches!(refused, AppError::Port(_)), "got {refused:?}");
    assert!(!refused.is_retryable());
    assert!(refused.to_string().contains("already merged"), "{refused}");
    assert_eq!(
        log.merged_sources(&ride_id("ride-a")).unwrap().merged_from,
        vec![ride_id("ride-b")],
        "the refused second merge wrote nothing"
    );
    assert_eq!(
        log.merged_sources(&ride_id("ride-b")).unwrap().merged_into,
        Some(ride_id("ride-a"))
    );
}
