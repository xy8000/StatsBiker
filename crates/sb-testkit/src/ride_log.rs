//! The shared `RideLogPort` contract (BE-03, DATA-01, DATA-02, DATA-12,
//! DATA-13, WKT-12, WKT-17).
//!
//! [`ride_log_port_contract`] is the suite every adapter runs against its real
//! store (the SQLite adapter calls it from `tests/ride_log.rs`); the test at
//! the bottom runs the same suite against [`InMemoryLog`], so the double and
//! the database adapter cannot drift apart without failing a test. Every point
//! builds a fresh log so the checks do not depend on order.

use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis,
    RIDE_RECORD_SCHEMA_VERSION, RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId,
    StartModeSource, Watt, ZONE_MODEL,
};
use sb_ports::{PortError, RideLogPort};

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

fn ride_id() -> RideId {
    RideId::new("ride-0001").expect("a non-empty id")
}

fn sample(seq: u64) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(seq as i64 * 1_000),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(200 + seq as u16)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

fn header() -> RideHeader {
    RideHeader::at_start(
        ride_id(),
        1_766_000_000_000,
        watts(250),
        5,
        ControlMode::Sim,
        StartModeSource::Override,
    )
    .with_devices(vec![
        RideDevice::new(
            DeviceId::new("kickr"),
            "Wahoo Kickr",
            [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
        ),
        RideDevice::new(
            DeviceId::new("strap-a"),
            "Garmin HR strap",
            [DeviceRole::HeartRate],
        ),
    ])
}

fn assert_store_error(result: Result<impl std::fmt::Debug, PortError>, what: &str) {
    let error = result.expect_err(what);
    assert!(
        matches!(error, PortError::Store(_)),
        "{what}: expected a loud store error, got {error:?}"
    );
    assert!(error.is_permanent(), "{what}: store errors are permanent");
}

/// The `RideLogPort` contract (BE-03). `fresh` returns a new, empty log for
/// every point — for the adapter a new temporary database file; for the
/// testkit a new [`InMemoryLog`].
pub fn ride_log_port_contract(mut fresh: impl FnMut() -> Box<dyn RideLogPort>) {
    // 1. An unopened ride has nothing and refuses writes.
    {
        let mut log = fresh();
        let ride = ride_id();
        assert_eq!(
            log.last_committed(&ride)
                .expect("unknown ride is not an error"),
            None,
            "an unopened ride has no committed sequence"
        );
        assert!(
            log.read(&ride)
                .expect("unknown ride reads empty")
                .is_empty(),
            "an unopened ride has no samples"
        );
        assert!(
            log.read_record(&ride)
                .expect("unknown ride reads no record")
                .is_none(),
            "an unopened ride has no header"
        );
        assert_store_error(log.append(&ride, &[sample(1)]), "append before open_ride");
        assert_store_error(
            log.append_intervention(
                &ride,
                &RideIntervention::new(Millis::ZERO, 0, InterventionKind::Pause),
            ),
            "intervention before open_ride",
        );
        assert_store_error(log.finalise(&ride), "finalise before open_ride");
    }

    // 2. Opening writes the header (with devices and roles) and reads it back;
    //    a second open of the same ride is refused.
    {
        let mut log = fresh();
        let ride = ride_id();
        let expected = header();
        assert_eq!(expected.schema_version, RIDE_RECORD_SCHEMA_VERSION);
        assert_eq!(expected.zone_model, ZONE_MODEL);
        assert_eq!(expected.max_hr_bpm, None, "Q19: no max HR in v0.1");
        assert_eq!(expected.step_count, 0);
        assert_eq!(expected.effective_ftp_w.value(), 263, "250 W at 105 %");

        log.open_ride(&expected).expect("header opens the ride");
        let record = log
            .read_record(&ride)
            .expect("opened ride reads")
            .expect("opened ride has a record");
        assert_eq!(record.header, expected, "the header round-trips");
        assert_eq!(
            record.header.devices[0].roles,
            vec![DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
            "role assignment keeps its order"
        );
        assert!(record.interventions.is_empty());
        assert!(record.samples.is_empty());
        assert_eq!(
            log.last_committed(&ride).unwrap(),
            Some(0),
            "an opened ride with no samples is at sequence 0"
        );
        assert_store_error(log.open_ride(&expected), "a second header for one ride");
    }

    // 3. One append is one committed batch; samples keep their values and
    //    sequence; an empty batch changes nothing.
    {
        let mut log = fresh();
        let ride = ride_id();
        log.open_ride(&header()).unwrap();
        let mut second = sample(2);
        second.source = SourceId::new(DeviceId::new("strap-a"), Metric::HeartRate);
        second.power = None;
        second.cadence_rpm = None;
        second.heart_rate_bpm = Some(151);

        let committed = log.append(&ride, &[sample(1), second.clone()]).unwrap();
        assert_eq!(committed.ride, ride);
        assert_eq!(committed.last_seq, 2);
        assert_eq!(log.last_committed(&ride).unwrap(), Some(2));
        assert_eq!(log.read(&ride).unwrap(), vec![sample(1), second.clone()]);

        let empty = log.append(&ride, &[]).unwrap();
        assert_eq!(empty.last_seq, 2, "an empty batch is a no-op");
        assert_eq!(log.read(&ride).unwrap().len(), 2);

        log.append(&ride, &[sample(3)]).unwrap();
        assert_eq!(log.last_committed(&ride).unwrap(), Some(3));
        assert_eq!(log.read(&ride).unwrap(), vec![sample(1), second, sample(3)]);
    }

    // 4. Interventions between batches preserve the sample sequence and
    //    round-trip every kind with its timestamp and block index.
    {
        let mut log = fresh();
        let ride = ride_id();
        log.open_ride(&header()).unwrap();
        log.append(&ride, &[sample(1)]).unwrap();

        let interventions = vec![
            RideIntervention::new(Millis::from_millis(15_000), 0, InterventionKind::Pause),
            RideIntervention::new(
                Millis::from_millis(25_000),
                0,
                InterventionKind::Resume { lead_in_ms: 5_000 },
            ),
            RideIntervention::new(Millis::from_millis(40_000), 1, InterventionKind::NextBlock),
            RideIntervention::new(
                Millis::from_millis(45_000),
                1,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Sim,
                },
            ),
            RideIntervention::new(
                Millis::from_millis(50_000),
                1,
                InterventionKind::ScaleStep {
                    step_count: 2,
                    effective_ftp_w: watts(268),
                },
            ),
            RideIntervention::new(
                Millis::from_millis(600_000),
                3,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        ];
        for intervention in &interventions {
            log.append_intervention(&ride, intervention)
                .expect("intervention appends");
        }
        log.append(&ride, &[sample(2), sample(3)]).unwrap();

        let record = log.read_record(&ride).unwrap().expect("stored record");
        assert_eq!(
            record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
            vec![1, 2, 3],
            "an intervention never advances or gaps the sample sequence"
        );
        assert_eq!(record.interventions, interventions);
    }

    // 5. Finalise is idempotent: the same call twice returns the same value.
    {
        let mut log = fresh();
        let ride = ride_id();
        log.open_ride(&header()).unwrap();
        log.append(&ride, &[sample(1), sample(2)]).unwrap();
        let a = log.finalise(&ride).unwrap();
        let b = log.finalise(&ride).unwrap();
        assert_eq!(a, b, "DATA-02: finalising again returns the same value");
        assert_eq!(a.ride, ride);
        assert_eq!(a.last_seq, 2);
        assert!(!a.content_hash.is_empty(), "DATA-07: a content hash is set");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InMemoryLog;

    #[test]
    fn the_in_memory_log_passes_the_ride_log_port_contract() {
        ride_log_port_contract(|| Box::new(InMemoryLog::default()));
    }
}
