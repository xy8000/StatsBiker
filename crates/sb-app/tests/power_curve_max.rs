//! DATA-15 (issue 788): the all-workouts Max power-curve use case — the
//! pointwise maximum over the counted rides of the store, recomputed on read
//! from the one narrow `finalised_power_series` port read.

use std::cell::RefCell;

use sb_app::{power_curve_max, ride_detail};
use sb_domain::{
    ConnectionLogEntry, ControlMode, DeviceId, EndedBy, HrZoneTime, InterventionKind, Metric,
    Millis, RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{
    Committed, Finalised, FinalisedPowerSeries, PortError, RideGap, RideLogPort, RideRecord,
};
use sb_ports::{RideHeader as Header, RideIntervention as Intervention};
use sb_testkit::InMemoryLog;

const START_MS: u64 = 1_797_444_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn header(ride: &RideId) -> RideHeader {
    RideHeader::at_start(
        ride.clone(),
        START_MS,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride()
}

fn power_samples(powers: &[u16]) -> Vec<Sample> {
    powers
        .iter()
        .enumerate()
        .map(|(second, &power_w)| Sample {
            seq: second as u64 + 1,
            at: Millis::from_millis(second as i64 * 1_000),
            source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
            power: Some(watts(power_w)),
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: None,
        })
        .collect()
}

fn heart_rate_samples(count: usize) -> Vec<Sample> {
    (0..count)
        .map(|second| Sample {
            seq: second as u64 + 1,
            at: Millis::from_millis(second as i64 * 1_000),
            source: SourceId::new(DeviceId::new("strap"), Metric::HeartRate),
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: Some(140),
            speed_kmh: None,
        })
        .collect()
}

/// Open a free ride, append `samples`, end it at `duration_ms`, and — when
/// `finalise` is true — finalise it. Returns the ride id.
fn seed_ride(
    log: &mut InMemoryLog,
    id: &str,
    samples: Vec<Sample>,
    duration_ms: i64,
    finalise: bool,
) -> RideId {
    let ride = RideId::new(id).unwrap();
    log.open_ride(&header(&ride)).unwrap();
    log.append(&ride, &samples).unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(duration_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    if finalise {
        log.finalise(&ride).unwrap();
    }
    ride
}

fn pairs(points: &[sb_domain::PowerCurvePoint]) -> Vec<(u32, u16)> {
    points
        .iter()
        .map(|point| (point.duration_s, point.best_power_w.value()))
        .collect()
}

/// DATA-15: no counted ride holds power => the Max curve is empty.
#[test]
fn data_15_the_max_is_empty_when_no_counted_ride_holds_power() {
    let mut log = InMemoryLog::default();
    assert!(power_curve_max(&log).unwrap().is_empty());

    // A finalised ride without power and an unfinished ride with power are
    // both ignored.
    seed_ride(
        &mut log,
        "ride-hr-only",
        heart_rate_samples(60),
        60_000,
        true,
    );
    seed_ride(
        &mut log,
        "ride-unfinished",
        power_samples(&[900; 60]),
        60_000,
        false,
    );
    assert!(
        power_curve_max(&log).unwrap().is_empty(),
        "no counted ride holds power => empty Max, never a zero point"
    );
}

/// DATA-15: two finalised rides with power — the Max is the pointwise
/// maximum, the longer ride owns the tail, and the unfinished and
/// no-power rides contribute nothing.
#[test]
fn data_15_the_max_is_the_pointwise_maximum_over_the_counted_rides() {
    let mut log = InMemoryLog::default();
    // 60 s at 500 W: the strongest sprint, ends at 60 s.
    seed_ride(
        &mut log,
        "ride-short",
        power_samples(&[500; 60]),
        60_000,
        true,
    );
    // 300 s at 350 W: no sprint, but owns 90 s … 300 s.
    let long = seed_ride(
        &mut log,
        "ride-long",
        power_samples(&[350; 300]),
        300_000,
        true,
    );
    // An unfinished sprint and a finalised no-power ride: both ignored.
    seed_ride(
        &mut log,
        "ride-unfinished",
        power_samples(&[900; 60]),
        60_000,
        false,
    );
    seed_ride(
        &mut log,
        "ride-hr-only",
        heart_rate_samples(60),
        60_000,
        true,
    );

    let max = power_curve_max(&log).unwrap();
    assert_eq!(
        pairs(&max),
        vec![
            (1, 500),
            (2, 500),
            (3, 500),
            (5, 500),
            (10, 500),
            (15, 500),
            (20, 500),
            (30, 500),
            (45, 500),
            (60, 500),
            // Only the long ride reaches these; the short ride's 500 W
            // curve ends at 60 s.
            (90, 350),
            (120, 350),
            (180, 350),
            (300, 350),
        ],
        "pointwise maximum per duration, shorter ride contributing nothing \
         past its length, unfinished and no-power rides ignored"
    );
    assert!(
        max.windows(2)
            .all(|pair| pair[1].best_power_w <= pair[0].best_power_w),
        "the Max curve is non-increasing by construction"
    );

    // The ride detail carries the same Max for the longer ride.
    let detail = ride_detail(&log, &log, long.as_str()).unwrap();
    assert_eq!(
        pairs(&detail.power_curve_max),
        pairs(&max),
        "ride_detail answers the all-workouts Max alongside the ride's own curve"
    );
    assert_eq!(
        detail.summary.power_curve.last(),
        Some(&sb_domain::PowerCurvePoint {
            duration_s: 300,
            best_power_w: watts(350),
        }),
        "the ride's own curve stays per-ride"
    );

    // A single counted ride's Max is its own curve.
    let mut single = InMemoryLog::default();
    seed_ride(
        &mut single,
        "ride-one",
        power_samples(&[420; 60]),
        60_000,
        true,
    );
    let detail = ride_detail(&single, &single, "ride-one").unwrap();
    assert_eq!(
        pairs(&detail.power_curve_max),
        pairs(&detail.summary.power_curve),
        "one counted ride: the Max equals the ride's own curve"
    );
}

/// A port double that answers only `finalised_power_series` and records any
/// other call: the Max use case must make exactly that one read.
#[derive(Default)]
struct MaxOnlyLog {
    series: Vec<FinalisedPowerSeries>,
    calls: RefCell<Vec<&'static str>>,
}

fn must_not_call(name: &'static str) -> ! {
    panic!("the Max use case must not call {name}");
}

impl RideLogPort for MaxOnlyLog {
    fn open_ride(&mut self, _header: &Header) -> Result<(), PortError> {
        must_not_call("open_ride")
    }
    fn open_planned_ride(
        &mut self,
        _header: &Header,
        _plan: &sb_domain::RidePlanSnapshot,
    ) -> Result<(), PortError> {
        must_not_call("open_planned_ride")
    }
    fn append(&mut self, _ride: &RideId, _batch: &[Sample]) -> Result<Committed, PortError> {
        must_not_call("append")
    }
    fn append_intervention(
        &mut self,
        _ride: &RideId,
        _intervention: &Intervention,
    ) -> Result<(), PortError> {
        must_not_call("append_intervention")
    }
    fn append_gap(&mut self, _ride: &RideId, _gap: &RideGap) -> Result<(), PortError> {
        must_not_call("append_gap")
    }
    fn append_connection_entry(
        &mut self,
        _ride: &RideId,
        _entry: &ConnectionLogEntry,
    ) -> Result<(), PortError> {
        must_not_call("append_connection_entry")
    }
    fn last_committed(&self, _ride: &RideId) -> Result<Option<u64>, PortError> {
        must_not_call("last_committed")
    }
    fn unfinished_ride(&self) -> Result<Option<RideId>, PortError> {
        must_not_call("unfinished_ride")
    }
    fn read(&self, _ride: &RideId) -> Result<Vec<Sample>, PortError> {
        must_not_call("read")
    }
    fn read_record(&self, _ride: &RideId) -> Result<Option<RideRecord>, PortError> {
        must_not_call("read_record")
    }
    fn finalisation(&self, _ride: &RideId) -> Result<Option<Finalised>, PortError> {
        must_not_call("finalisation")
    }
    fn finalised_power_series(&self) -> Result<Vec<FinalisedPowerSeries>, PortError> {
        self.calls.borrow_mut().push("finalised_power_series");
        Ok(self.series.clone())
    }
    fn finalise(&mut self, _ride: &RideId) -> Result<Finalised, PortError> {
        must_not_call("finalise")
    }
    fn hr_zone_times(&self, _ride: &RideId) -> Result<Vec<HrZoneTime>, PortError> {
        must_not_call("hr_zone_times")
    }
    fn discard_ride(&mut self, _ride: &RideId) -> Result<(), PortError> {
        must_not_call("discard_ride")
    }
}

/// DATA-15: the use case reads the store through `finalised_power_series`
/// only — no `read_record`, no `finalisation`, no per-ride read.
#[test]
fn data_15_the_max_use_case_makes_only_the_narrow_power_series_read() {
    let log = MaxOnlyLog {
        series: vec![FinalisedPowerSeries {
            ride: RideId::new("ride-one").unwrap(),
            duration_ms: 60_000,
            samples: power_samples(&[400; 60]),
        }],
        ..Default::default()
    };
    let max = power_curve_max(&log).unwrap();
    assert_eq!(max.len(), 10, "every ladder duration up to 60 s");
    assert_eq!(max[0].best_power_w, watts(400));
    assert_eq!(
        *log.calls.borrow(),
        vec!["finalised_power_series"],
        "exactly one port call: the narrowed power-series read"
    );
}
