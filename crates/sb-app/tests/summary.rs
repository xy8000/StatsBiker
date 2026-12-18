//! BE-05 — the summary computed from the stored ride (WKT-23, DATA-06,
//! DATA-13, DATA-14, ANA-10, ANA-11).
//!
//! The record the summary reads is the one the `RideLogPort` returns: the
//! header snapshot, the interventions and the raw samples. No derived figure is
//! stored anywhere — a second read of the same record recomputes the same
//! summary and a changed raw sample changes it (DATA-06).

use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, RideLog, Sample, SourceId, StartModeSource, Watt, summarize_ride,
};
use sb_ports::RideLogPort;
use sb_testkit::InMemoryLog;

const START_EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn header() -> RideHeader {
    RideHeader::at_start(
        RideId::new("ride-7f3a").unwrap(),
        START_EPOCH_MS,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![
        RideDevice::new(
            DeviceId::new("ble:kickr"),
            "Wahoo Kickr",
            [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
        ),
        RideDevice::new(
            DeviceId::new("ble:strap"),
            "Polar H10",
            [DeviceRole::HeartRate],
        ),
    ])
}

fn sample(seq: u64, at_ms: i64, power: Option<u16>, heart_rate: Option<u8>) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("ble:kickr"), sb_domain::Metric::Power),
        power: power.map(watts),
        cadence_rpm: Some(90),
        heart_rate_bpm: heart_rate,
        speed_kmh: None,
    }
}

/// Write a three-second ride through the log port (header, samples, the
/// ended-by marker) and return the record as the port reads it back.
fn stored_record(log: &mut InMemoryLog) -> sb_domain::RideRecord {
    let ride = RideId::new("ride-7f3a").unwrap();
    log.open_ride(&header()).unwrap();
    log.append(
        &ride,
        &[
            sample(1, 0, Some(200), Some(140)),
            sample(2, 1_000, Some(200), None),
            sample(3, 2_000, Some(202), Some(142)),
        ],
    )
    .unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(3_000),
            0,
            InterventionKind::EndedBy(EndedBy::WorkoutComplete),
        ),
    )
    .unwrap();
    log.read_record(&ride).unwrap().expect("stored record")
}

#[test]
fn the_summary_is_computed_from_the_record_the_store_returns() {
    let mut log = InMemoryLog::default();
    let record = stored_record(&mut log);
    // The finalisation is the store's separate, idempotent act (DATA-02); it
    // returns the same value twice and adds nothing derived to the record.
    let first = log.finalise(&RideId::new("ride-7f3a").unwrap()).unwrap();
    let second = log.finalise(&RideId::new("ride-7f3a").unwrap()).unwrap();
    assert_eq!(first, second);

    let summary = summarize_ride(&record, None, true);
    assert_eq!(summary.ride_id.as_str(), "ride-7f3a");
    assert_eq!(summary.started_at_epoch_ms, START_EPOCH_MS);
    assert_eq!(summary.duration_ms, 3_000);
    assert_eq!(summary.ended_at_epoch_ms, START_EPOCH_MS + 3_000);
    assert!(summary.finalised);
    assert_eq!(
        summary.avg_power_w,
        Some(watts(201)),
        "(200 + 200 + 202) / 3"
    );
    assert_eq!(summary.max_power_w, Some(watts(202)));
    assert_eq!(summary.avg_heart_rate_bpm, Some(141), "(140 + 142) / 2");
    assert_eq!(summary.avg_cadence_rpm, Some(90));
    assert_eq!(summary.devices.len(), 2);
    assert_eq!(summary.devices[1].name, "Polar H10");

    let zone_seconds: u32 = summary.zones.iter().map(|zone| zone.seconds).sum();
    assert_eq!(zone_seconds, 3, "every second of the ride was zoned");
    assert_eq!(summary.zones[3].zone, sb_domain::Zone::Z4, "200 W of 200 W");
    assert_eq!(summary.graph.points.len(), 3);
}

#[test]
fn a_second_summarise_recomputes_from_the_raw_record_and_stores_nothing() {
    let mut log = InMemoryLog::default();
    let record = stored_record(&mut log);
    let first = summarize_ride(&record, None, true);
    let again = log
        .read_record(&RideId::new("ride-7f3a").unwrap())
        .unwrap()
        .expect("still stored");
    assert_eq!(record, again, "the record carries raw values only");
    assert_eq!(first, summarize_ride(&again, None, true));

    // The in-memory domain log holds the same raw samples; a changed raw
    // sample changes the recomputed summary (DATA-06).
    let mut ride_log = RideLog::open(RideId::new("ride-7f3a").unwrap());
    for sample in &record.samples {
        ride_log.append(sample.clone()).unwrap();
    }
    assert_eq!(ride_log.samples().len(), 3);
    let mut changed = record.clone();
    changed.samples[0].power = Some(watts(100));
    assert_ne!(
        summarize_ride(&changed, None, true).avg_power_w,
        first.avg_power_w
    );
}
