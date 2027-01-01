//! BE-35 — the ride-detail use case (DATA-03, DATA-04, ANA-10): any finalised
//! ride answers its summary from the stored record with the stored plan, the
//! resolved export series length comes from BE-31's export model, and an
//! unknown or unfinished ride is a non-retryable `RideNotFound`.

use sb_app::{AppError, ride_detail};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource,
    Watt, build_plan, ride_export, starter_templates, summarize_ride,
};
use sb_ports::RideLogPort;
use sb_testkit::InMemoryLog;

const START_MS: u64 = 1_797_444_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16, from: &str) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new(from), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

fn header(ride: &RideId, free_ride: bool) -> RideHeader {
    let mut header = RideHeader::at_start(
        ride.clone(),
        START_MS,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_max_hr(Some(sb_domain::MaxHr::measured(185).unwrap()))
    .with_devices(vec![device()]);
    if free_ride {
        header = header.with_free_ride();
    }
    header
}

/// A finalised planned ride at FTP 225 with max HR 185, three resolved
/// samples from the header's trainer and two rows of a second (unresolved)
/// power meter.
fn seed_planned(log: &mut InMemoryLog, id: &str) -> RideId {
    let ride = RideId::new(id).unwrap();
    let template = starter_templates()
        .into_iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .expect("the starter library holds the Sweet Spot template");
    let plan = build_plan(&template, None).unwrap();
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let header = header(&ride, false).with_plan_checksum(plan.checksum());
    log.open_planned_ride(&header, &snapshot).unwrap();
    // The header lists only the trainer, so the second meter's rows never
    // enter the resolved series (BE-31): five stored rows, three resolved.
    let rows = vec![
        sample(1, 0, 200, "kickr"),
        sample(2, 500, 200, "stages"),
        sample(3, 1_000, 200, "kickr"),
        sample(4, 1_500, 200, "stages"),
        sample(5, 2_000, 200, "kickr"),
    ];
    log.append(&ride, &rows).unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(3_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&ride).unwrap();
    ride
}

#[test]
fn only_a_finalised_ride_has_a_detail() {
    let mut log = InMemoryLog::default();
    let unknown =
        ride_detail(&log, &log, "ride-missing").expect_err("an unknown ride has no detail");
    assert!(matches!(unknown, AppError::RideNotFound(ref id) if id == "ride-missing"));
    assert!(!unknown.is_retryable(), "an unknown ride is not retryable");

    let empty = ride_detail(&log, &log, "  ").expect_err("an empty id is refused");
    assert!(!empty.is_retryable());

    // Opened, ended, but not finalised: no finalisation index row.
    let ride = RideId::new("ride-unfinished").unwrap();
    log.open_planned_ride(
        &header(&ride, false).with_plan_checksum(
            build_plan(&starter_templates()[0], None)
                .unwrap()
                .checksum(),
        ),
        &RidePlanSnapshot::from_plan(&build_plan(&starter_templates()[0], None).unwrap()),
    )
    .unwrap();
    log.append(&ride, &[sample(1, 0, 200, "kickr")]).unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(1_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    let unfinished =
        ride_detail(&log, &log, ride.as_str()).expect_err("an unfinalised ride has no detail");
    assert!(matches!(unfinished, AppError::RideNotFound(_)));
    assert!(!unfinished.is_retryable());

    log.finalise(&ride).unwrap();
    let detail = ride_detail(&log, &log, ride.as_str()).expect("a finalised ride answers");
    assert_eq!(detail.summary.ride_id.as_str(), ride.as_str());
    assert!(detail.summary.finalised);
}

#[test]
fn the_detail_uses_the_stored_plan_and_counts_the_resolved_export_series() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-225");
    let record = log.read_record(&ride).unwrap().unwrap();

    let detail = ride_detail(&log, &log, ride.as_str()).unwrap();
    assert_eq!(
        detail.summary,
        summarize_ride(&record, None, true),
        "the stored record is the only source: no caller plan"
    );
    assert!(!detail.summary.free_ride);
    assert!(
        !detail.summary.intervals.is_empty(),
        "the stored plan gives the interval table"
    );
    assert_eq!(
        detail.summary.workout_name.as_deref(),
        Some("Sweet Spot 3 × 20")
    );
    assert_eq!(detail.summary.base_ftp_w, watts(225));
    assert_eq!(detail.summary.effective_ftp_w, watts(225));
    assert_eq!(detail.summary.max_hr_bpm, Some(185));
    assert_eq!(
        detail.summary.max_hr_source,
        Some(sb_domain::MaxHrSource::Measured),
        "the header's max-HR source word reaches the summary read model (BE-40)"
    );
    assert_eq!(detail.summary.zones.len(), 7);
    assert!(
        detail
            .summary
            .sweet_spot
            .as_ref()
            .is_some_and(|sweet_spot| sweet_spot.seconds > 0),
        "200 W is the Sweet Spot band of a 225 W ride"
    );
    assert_eq!(
        detail.hr_zone_times,
        log.hr_zone_times(&ride).unwrap(),
        "the detail carries the stored ride_hr_zone_times rows (Q35 = b)"
    );
    assert_eq!(detail.hr_zone_times.len(), 5);

    // The export model counts the resolved series rows: three timestamps from
    // the header's trainer, never the five stored rows of both meters.
    let model = ride_export(&record);
    assert_eq!(model.sample_count, 3);
    assert_eq!(record.samples.len(), 5);
    assert_eq!(detail.sample_count, model.sample_count);
}

#[test]
fn a_plan_less_and_a_free_ride_detail_without_intervals_or_workout_name() {
    let mut log = InMemoryLog::default();

    // A pre-v0.2 plan-less ride (Q31 = a): a planned header whose plan row
    // was never stored.
    let legacy = RideId::new("ride-legacy").unwrap();
    let placeholder = sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap();
    let legacy_header = header(&legacy, false).with_plan_checksum(placeholder);
    log.open_ride(&legacy_header).unwrap();
    log.append(
        &legacy,
        &[sample(1, 0, 200, "kickr"), sample(2, 1_000, 200, "kickr")],
    )
    .unwrap();
    log.append_intervention(
        &legacy,
        &RideIntervention::new(
            Millis::from_millis(1_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&legacy).unwrap();

    let detail = ride_detail(&log, &log, legacy.as_str()).unwrap();
    assert!(
        detail.summary.intervals.is_empty(),
        "Q31 = a: no interval table"
    );
    assert_eq!(detail.summary.workout_name, None);
    assert_eq!(detail.summary.base_ftp_w, watts(225));
    assert_eq!(detail.summary.max_hr_bpm, Some(185));
    assert_eq!(detail.summary.zones.len(), 7);
    assert_eq!(detail.sample_count, 2);

    // A free ride: no plan, no zones, no Sweet Spot and no intervals.
    let free = RideId::new("ride-free").unwrap();
    log.open_ride(&header(&free, true)).unwrap();
    log.append(
        &free,
        &[sample(1, 0, 200, "kickr"), sample(2, 1_000, 210, "kickr")],
    )
    .unwrap();
    log.append_intervention(
        &free,
        &RideIntervention::new(
            Millis::from_millis(1_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&free).unwrap();

    let detail = ride_detail(&log, &log, free.as_str()).unwrap();
    assert!(detail.summary.free_ride);
    assert!(detail.summary.intervals.is_empty());
    assert!(detail.summary.zones.is_empty());
    assert_eq!(detail.summary.sweet_spot, None);
    assert_eq!(detail.summary.workout_name, None);
    assert_eq!(detail.sample_count, 2);
}

#[test]
fn a_finalisation_row_without_a_ride_record_is_the_same_non_retryable_not_found() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-orphan");
    log.finalise(&ride).unwrap();

    // The finalisation index row is present but the record it indexes is gone
    // (a tombstoned or damaged store): never half a summary, the same answer
    // as an unknown ride.
    log.headers.clear();
    log.samples.clear();
    log.plans.clear();

    let error = ride_detail(&log, &log, ride.as_str()).expect_err("an orphan index row is refused");
    assert!(matches!(error, AppError::RideNotFound(_)), "{error}");
    assert!(!error.is_retryable(), "the refusal is never retryable");
}

/// DATA-15: the ride-detail use case answers the single-ride power curve from
/// the ride's stored raw power series — the full series, never the decimated
/// graph — with the standard durations in ascending order.
#[test]
fn data_15_the_ride_detail_answers_the_power_curve_from_the_raw_series() {
    let mut log = InMemoryLog::default();
    let ride = RideId::new("ride-power-curve").unwrap();
    let plan = seed_plan();
    log.open_planned_ride(
        &header(&ride, false).with_plan_checksum(plan.checksum()),
        &RidePlanSnapshot::from_plan(&plan),
    )
    .unwrap();
    // One hour at 1 Hz, 200 W, with a 3 s burst of 600 W at 100 s: 3 600
    // stored samples, decimated by the graph to at most GRAPH_MAX_POINTS.
    let rows: Vec<Sample> = (0..3_600)
        .map(|second| {
            let power_w = if (100..103).contains(&second) {
                600
            } else {
                200
            };
            sample(second as u64 + 1, second * 1_000, power_w, "kickr")
        })
        .collect();
    log.append(&ride, &rows).unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(3_600_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&ride).unwrap();

    let detail = ride_detail(&log, &log, ride.as_str()).expect("the stored ride has a detail");
    assert!(
        detail.summary.graph.points.len() <= sb_domain::GRAPH_MAX_POINTS
            && detail.summary.graph.points.len() < rows.len(),
        "the graph is decimated over the 3 600-sample series ({} points), \
         while the curve reads every stored second",
        detail.summary.graph.points.len()
    );
    let curve: Vec<(u32, u16)> = detail
        .summary
        .power_curve
        .iter()
        .map(|point| (point.duration_s, point.best_power_w.value()))
        .collect();
    let durations: Vec<u32> = curve.iter().map(|(duration_s, _)| *duration_s).collect();
    let expected_durations: Vec<u32> = sb_domain::POWER_CURVE_DURATIONS_S
        .iter()
        .copied()
        .filter(|duration_s| *duration_s <= 3_600)
        .collect();
    assert_eq!(
        durations, expected_durations,
        "every ladder duration up to the ride's length (1 h), ascending"
    );
    assert_eq!(
        &curve[..4],
        &[(1, 600), (2, 600), (3, 600), (5, 440)],
        "the 3 s burst is the 1 s, 2 s and 3 s best effort; the 5 s window \
         averages the 3 burst seconds with 2 s of 200 W = 440 W — only the \
         raw 1 Hz series still holds those seconds"
    );
    assert_eq!(
        curve.last(),
        Some(&(3_600, 200)),
        "the hour-long best effort is the ride's own 200 W with the 3 s burst \
         diluted: (3×600 + 3 597×200) / 3 600 = 200 W"
    );
    // DATA-15 (issue 788): with this ride the only counted ride, the
    // all-workouts Max is the ride's own curve.
    let max: Vec<(u32, u16)> = detail
        .power_curve_max
        .iter()
        .map(|point| (point.duration_s, point.best_power_w.value()))
        .collect();
    assert_eq!(
        max, curve,
        "the store holds one counted ride, so the Max curve is that ride's curve"
    );
}

/// DATA-15: a ride that recorded no power has no curve — an empty list,
/// never zero points.
#[test]
fn data_15_the_ride_detail_of_a_ride_without_power_has_no_curve() {
    let mut log = InMemoryLog::default();
    let ride = RideId::new("ride-no-power").unwrap();
    let plan = seed_plan();
    log.open_planned_ride(
        &header(&ride, false).with_plan_checksum(plan.checksum()),
        &RidePlanSnapshot::from_plan(&plan),
    )
    .unwrap();
    let rows: Vec<Sample> = (0..60)
        .map(|second| Sample {
            seq: second + 1,
            at: Millis::from_millis(second as i64 * 1_000),
            source: SourceId::new(DeviceId::new("strap"), Metric::HeartRate),
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: Some(140),
            speed_kmh: None,
        })
        .collect();
    log.append(&ride, &rows).unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(60_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&ride).unwrap();

    let detail = ride_detail(&log, &log, ride.as_str()).expect("the stored ride has a detail");
    assert!(
        detail.summary.power_curve.is_empty(),
        "no power source => no power curve, never a zero point"
    );
    assert_eq!(detail.summary.avg_power_w, None);
    assert!(
        detail.power_curve_max.is_empty(),
        "no counted ride holds power => an empty Max curve, never a zero point"
    );
}

/// The stored plan snapshot of the first starter template, as `seed_planned`
/// opens its ride.
fn seed_plan() -> sb_domain::Plan {
    let template = starter_templates()
        .into_iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .expect("the starter library holds the Sweet Spot template");
    build_plan(&template, None).unwrap()
}
