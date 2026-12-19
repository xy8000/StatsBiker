//! BE-38 — the export use case (DATA-05, Q32 = c): the finalisation gate, the
//! preview numbers from the BE-31 export model and the suggested file name
//! rule `YYYY-MM-DD_HHMM_<workout-slug>.<fit|tcx|csv>` (`free-ride` for a
//! free ride, `ride-<id>` for a plan-less legacy ride) computed in the core.

use sb_app::{AppError, export_preview, read_for_export, suggested_file_name};
use sb_domain::{
    CalendarDate, ControlMode, DeviceId, DeviceRole, EndedBy, ExportFormat, ExportStamp,
    InterventionKind, Metric, Millis, RideDevice, RideHeader, RideId, RideIntervention,
    RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt, build_plan, starter_templates,
};
use sb_ports::RideLogPort;
use sb_testkit::InMemoryLog;

const START_MS: u64 = 1_797_444_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

/// 2026-12-16 18:00 local — the golden's date-and-time prefix.
fn stamp() -> ExportStamp {
    ExportStamp::new(CalendarDate::new(2026, 12, 16).unwrap(), 18, 0).unwrap()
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

fn end_and_finalise(log: &mut InMemoryLog, ride: &RideId, at_ms: i64) {
    log.append_intervention(
        ride,
        &RideIntervention::new(
            Millis::from_millis(at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(ride).unwrap();
}

/// A finalised planned ride at FTP 225 with max HR 185: three resolved
/// samples from the header's trainer and two rows of a second, unresolved
/// power meter (five stored rows, three resolved export rows).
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
    let rows = vec![
        sample(1, 0, 200, "kickr"),
        sample(2, 500, 200, "stages"),
        sample(3, 1_000, 200, "kickr"),
        sample(4, 1_500, 200, "stages"),
        sample(5, 2_000, 200, "kickr"),
    ];
    log.append(&ride, &rows).unwrap();
    end_and_finalise(log, &ride, 3_000);
    ride
}

/// A finalised free ride: header `free_ride = true`, no plan.
fn seed_free(log: &mut InMemoryLog, id: &str) -> RideId {
    let ride = RideId::new(id).unwrap();
    log.open_ride(&header(&ride, true)).unwrap();
    log.append(
        &ride,
        &[sample(1, 0, 200, "kickr"), sample(2, 1_000, 205, "kickr")],
    )
    .unwrap();
    end_and_finalise(log, &ride, 2_000);
    ride
}

/// A finalised plan-less legacy ride (Q31 = a): a planned header whose plan
/// row was never stored.
fn seed_plan_less(log: &mut InMemoryLog, id: &str) -> RideId {
    let ride = RideId::new(id).unwrap();
    let placeholder = sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap();
    log.open_ride(&header(&ride, false).with_plan_checksum(placeholder))
        .unwrap();
    log.append(
        &ride,
        &[sample(1, 0, 180, "kickr"), sample(2, 1_000, 182, "kickr")],
    )
    .unwrap();
    end_and_finalise(log, &ride, 1_000);
    ride
}

#[test]
fn only_a_finalised_ride_is_read_for_export() {
    let mut log = InMemoryLog::default();

    let unknown =
        read_for_export(&log, "ride-missing").expect_err("an unknown ride cannot be exported");
    assert!(matches!(unknown, AppError::RideNotFound(ref id) if id == "ride-missing"));
    assert!(!unknown.is_retryable(), "an unknown ride is not retryable");

    let empty = read_for_export(&log, "  ").expect_err("an empty id is refused");
    assert!(!empty.is_retryable());

    // Opened, ended, but no finalisation row: not exportable.
    let ride = RideId::new("ride-unfinished").unwrap();
    let template = &starter_templates()[0];
    let plan = build_plan(template, None).unwrap();
    log.open_planned_ride(
        &header(&ride, false).with_plan_checksum(plan.checksum()),
        &RidePlanSnapshot::from_plan(&plan),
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
        read_for_export(&log, ride.as_str()).expect_err("an unfinalised ride cannot be exported");
    assert!(matches!(unfinished, AppError::RideNotFound(_)));
    assert!(!unfinished.is_retryable());

    log.finalise(&ride).unwrap();
    let stored = read_for_export(&log, ride.as_str()).expect("a finalised ride is exportable");
    assert_eq!(stored.model.ride_id.as_str(), ride.as_str());
    assert!(!stored.free_ride);
    assert_eq!(stored.model.sample_count, 1);
}

#[test]
fn the_preview_numbers_come_from_the_one_export_model() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-225");
    let stored = read_for_export(&log, ride.as_str()).unwrap();

    let preview = export_preview(&stored, ExportFormat::Fit, stamp());
    assert_eq!(preview.format, ExportFormat::Fit);
    assert_eq!(preview.duration_ms, stored.model.duration_ms);
    assert_eq!(
        preview.sample_count, 3,
        "three resolved rows, never the five stored rows"
    );
    assert_eq!(preview.sample_count, stored.model.sample_count);
    assert_eq!(preview.interval_count, stored.model.lap_count());
    assert!(
        preview.interval_count > 0,
        "the stored plan gives laps to the planned ride"
    );
    assert_eq!(preview.ftp_w, 225, "the ride's own effective FTP");
    assert_eq!(preview.max_hr_bpm, Some(185));
    assert_eq!(
        preview.suggested_file_name,
        "2026-12-16_1800_sweet-spot-3-20.fit"
    );

    // The same ride in the other two formats: same numbers, the format's one
    // extension. The suggested name differs per format.
    for (format, extension) in [
        (ExportFormat::Tcx, "tcx"),
        (ExportFormat::Csv, "csv"),
        (ExportFormat::Fit, "fit"),
    ] {
        let other = export_preview(&stored, format, stamp());
        assert_eq!(other.format, format);
        assert_eq!(other.duration_ms, preview.duration_ms);
        assert_eq!(other.sample_count, preview.sample_count);
        assert_eq!(other.interval_count, preview.interval_count);
        assert_eq!(other.ftp_w, preview.ftp_w);
        assert_eq!(other.max_hr_bpm, preview.max_hr_bpm);
        assert_eq!(
            other.suggested_file_name,
            format!("2026-12-16_1800_sweet-spot-3-20.{extension}")
        );
    }
}

#[test]
fn the_suggested_file_name_rule_covers_planned_free_and_planless_rides() {
    let mut log = InMemoryLog::default();
    let planned = seed_planned(&mut log, "ride-planned");
    let free = seed_free(&mut log, "ride-free");
    let legacy = seed_plan_less(&mut log, "ride-legacy-0b0e");

    let formats = [
        (ExportFormat::Fit, "fit"),
        (ExportFormat::Tcx, "tcx"),
        (ExportFormat::Csv, "csv"),
    ];

    // Planned ride: YYYY-MM-DD_HHMM_<workout-slug>.<ext>, lower-case kebab.
    let planned_stored = read_for_export(&log, planned.as_str()).unwrap();
    for (format, extension) in formats {
        let name = suggested_file_name(format, &planned_stored.model, false, stamp());
        assert_eq!(name, format!("2026-12-16_1800_sweet-spot-3-20.{extension}"));
    }

    // Free ride: the role-play stem `free-ride`.
    let free_stored = read_for_export(&log, free.as_str()).unwrap();
    assert!(free_stored.free_ride);
    assert_eq!(free_stored.model.snapshot.workout_name, None);
    assert_eq!(free_stored.model.lap_count(), 0, "Q31 = a: no laps");
    for (format, extension) in formats {
        let name = suggested_file_name(format, &free_stored.model, true, stamp());
        assert_eq!(name, format!("2026-12-16_1800_free-ride.{extension}"));
    }
    let free_preview = export_preview(&free_stored, ExportFormat::Tcx, stamp());
    assert_eq!(free_preview.interval_count, 0);
    assert_eq!(
        free_preview.suggested_file_name,
        "2026-12-16_1800_free-ride.tcx"
    );

    // Plan-less legacy ride: `ride-<id>` — the ride id the record carries.
    let legacy_stored = read_for_export(&log, legacy.as_str()).unwrap();
    assert!(!legacy_stored.free_ride);
    assert_eq!(legacy_stored.model.snapshot.workout_name, None);
    assert_eq!(legacy_stored.model.lap_count(), 0, "Q31 = a: no laps");
    for (format, extension) in formats {
        let name = suggested_file_name(format, &legacy_stored.model, false, stamp());
        assert_eq!(
            name,
            format!("2026-12-16_1800_ride-legacy-0b0e.{extension}")
        );
    }

    // An id without the `ride-` prefix gets it: `ride-<id>`. A workout name
    // that slugs to nothing (no ASCII alphanumeric) falls back to the same
    // stem; a name with punctuation and a `×` becomes one dashed slug.
    let mut other = legacy_stored.model.clone();
    other.ride_id = RideId::new("abc 123").unwrap();
    assert_eq!(
        suggested_file_name(ExportFormat::Csv, &other, false, stamp()),
        "2026-12-16_1800_ride-abc-123.csv"
    );
    other.ride_id = RideId::new("ride-1797444000000").unwrap();
    other.snapshot.workout_name = Some("×".to_owned());
    assert_eq!(
        suggested_file_name(ExportFormat::Fit, &other, false, stamp()),
        "2026-12-16_1800_ride-1797444000000.fit"
    );
    other.snapshot.workout_name = Some("  Sweet Spot 3 × 20  ".to_owned());
    assert_eq!(
        suggested_file_name(ExportFormat::Fit, &other, false, stamp()),
        "2026-12-16_1800_sweet-spot-3-20.fit"
    );

    // Every suggested name obeys the golden shape: one dot, lower-case kebab
    // stem, no whitespace.
    let name = suggested_file_name(ExportFormat::Fit, &planned_stored.model, false, stamp());
    assert_eq!(name.matches('.').count(), 1, "the extension is the one dot");
    assert_eq!(
        name.rsplit_once('_').unwrap().1,
        "sweet-spot-3-20.fit",
        "the last underscore separates the time from the stem"
    );
    assert!(
        name.rsplit_once('_')
            .unwrap()
            .1
            .bytes()
            .all(|byte| byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || byte == b'-'
                || byte == b'.'),
        "the file name is lower-case kebab: {name}"
    );
}

#[test]
fn a_free_ride_and_a_plan_less_ride_preview_zero_laps_and_own_numbers() {
    let mut log = InMemoryLog::default();
    let free = seed_free(&mut log, "ride-free-2");
    let stored = read_for_export(&log, free.as_str()).unwrap();
    let preview = export_preview(&stored, ExportFormat::Csv, stamp());
    assert_eq!(preview.interval_count, 0);
    assert_eq!(preview.sample_count, 2);
    assert_eq!(preview.duration_ms, 2_000);
    assert_eq!(preview.ftp_w, 225);
    assert_eq!(preview.max_hr_bpm, Some(185));

    // A ride with no stored max HR answers none — never an invented value.
    let mut bare = stored.clone();
    bare.model.snapshot.max_hr_bpm = None;
    let preview = export_preview(&bare, ExportFormat::Fit, stamp());
    assert_eq!(preview.max_hr_bpm, None);

    // A workout name stored on a free ride does not leak into the name: the
    // free ride keeps the `free-ride` stem.
    let mut named = stored.clone();
    named.model.snapshot.workout_name = Some("starter-x".to_owned());
    assert_eq!(
        suggested_file_name(ExportFormat::Fit, &named.model, true, stamp()),
        "2026-12-16_1800_free-ride.fit",
        "a free ride keeps the free-ride stem"
    );
}

#[test]
fn a_finalisation_row_without_a_record_is_the_same_non_retryable_not_found() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-orphan");
    log.finalise(&ride).unwrap();

    // The finalisation index row is present but the record it indexes is gone
    // (a tombstoned or damaged store): never a half export, the same answer as
    // an unknown ride.
    log.headers.clear();
    log.samples.clear();
    log.plans.clear();

    let error = read_for_export(&log, ride.as_str()).expect_err("an orphan index row is refused");
    assert!(matches!(error, AppError::RideNotFound(_)), "{error}");
    assert!(!error.is_retryable(), "the refusal is never retryable");
}

#[test]
fn a_plan_less_ride_whose_id_has_no_slug_characters_keeps_the_plain_ride_stem() {
    let mut log = InMemoryLog::default();
    let ride = RideId::new("----").unwrap();
    let placeholder = sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap();
    log.open_ride(&header(&ride, false).with_plan_checksum(placeholder))
        .unwrap();
    log.append(&ride, &[sample(1, 0, 180, "kickr")]).unwrap();
    end_and_finalise(&mut log, &ride, 1_000);

    let stored = read_for_export(&log, ride.as_str()).unwrap();
    assert_eq!(
        suggested_file_name(ExportFormat::Csv, &stored.model, false, stamp()),
        "2026-12-16_1800_ride.csv",
        "an id with no slug characters falls back to the bare `ride` stem"
    );
}
