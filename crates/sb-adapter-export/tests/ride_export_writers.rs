//! BE-36 — DATA-05: TCX and CSV writers over the BE-31 `ExportModel`.
//!
//! Every test builds a stored ride, derives its export model with `ride_export`
//! and writes both formats from that one model. The parity walk parses both
//! files (the CSV by splitting lines and cells, the TCX with the small XML
//! parser below) and proves they carry the same timestamps and the same stored
//! values — the resolved series only, without resampling and without invented
//! zeros.

use sb_adapter_export::{Format, export, to_csv, to_tcx};
use sb_domain::{
    Block, ControlMode, DeviceId, DeviceRole, EndedBy, GapCause, InterventionKind, Metric, Millis,
    Plan, RideDevice, RideGap, RideHeader, RideId, RideIntervention, RidePlanSnapshot, RideRecord,
    Sample, SegmentKind, SourceId, StartModeSource, Target, TargetSpec, Watt, WorkoutId,
    ride_export,
};

const START_EPOCH_MS: u64 = 1_700_000_000_000; // 2023-11-14T22:13:20Z

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn device(id: &str) -> DeviceId {
    DeviceId::new(id)
}

fn ride_id() -> RideId {
    RideId::new("ride-36").unwrap()
}

fn header(devices: Vec<RideDevice>) -> RideHeader {
    RideHeader::at_start(
        ride_id(),
        START_EPOCH_MS,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(devices)
}

fn record(
    header: RideHeader,
    samples: Vec<Sample>,
    interventions: Vec<RideIntervention>,
    gaps: Vec<RideGap>,
    plan: Option<RidePlanSnapshot>,
) -> RideRecord {
    RideRecord {
        header,
        interventions,
        samples,
        gaps,
        connection_log: Vec::new(),
        plan,
    }
}

fn tick(seq: u64, at_ms: i64, dev: &str, metric: Metric) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(device(dev), metric),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn power_tick(seq: u64, at_ms: i64, dev: &str, watts_value: u16) -> Sample {
    let mut sample = tick(seq, at_ms, dev, Metric::Power);
    sample.power = Some(watts(watts_value));
    sample
}

fn hr_tick(seq: u64, at_ms: i64, dev: &str, bpm: u8) -> Sample {
    let mut sample = tick(seq, at_ms, dev, Metric::HeartRate);
    sample.heart_rate_bpm = Some(bpm);
    sample
}

fn speed_tick(seq: u64, at_ms: i64, dev: &str, kmh: u16) -> Sample {
    let mut sample = tick(seq, at_ms, dev, Metric::Speed);
    sample.speed_kmh = Some(kmh);
    sample
}

fn percent_block(index: usize, label: &str, duration_s: u32, percent: u16) -> Block {
    Block {
        index,
        label: label.into(),
        kind: SegmentKind::Work,
        duration_s,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    }
}

fn ended(at_ms: i64) -> RideIntervention {
    RideIntervention::new(
        Millis::from_millis(at_ms),
        0,
        InterventionKind::EndedBy(EndedBy::Athlete),
    )
}

fn source_switch(
    at_ms: i64,
    block_index: u32,
    metric: Metric,
    from: &str,
    to: &str,
) -> RideIntervention {
    RideIntervention::new(
        Millis::from_millis(at_ms),
        block_index,
        InterventionKind::SourceSwitch {
            metric,
            from: Some(device(from)),
            to: Some(device(to)),
        },
    )
}

fn plan_snapshot(blocks: Vec<Block>) -> RidePlanSnapshot {
    let total_duration_s = blocks.iter().map(|block| block.duration_s).sum();
    let plan = Plan {
        workout_id: WorkoutId::new("be-36-set").unwrap(),
        name: "BE-36 set".into(),
        repeat_count: Some(1),
        blocks,
        total_duration_s,
    };
    RidePlanSnapshot::from_plan(&plan)
}

/// A multi-source ride: two power meters, a cadence-capable trainer, a heart
/// rate strap and a speed sensor; a power failover midway and a recorded gap.
fn multisource_ride_with_gap_and_failover() -> RideRecord {
    let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
    );
    let strap = RideDevice::new(device("strap"), "Strap", [DeviceRole::HeartRate]);
    let csc = RideDevice::new(device("csc"), "Speed sensor", [DeviceRole::Speed]);

    let mut samples = Vec::new();
    let mut seq = 1u64;
    for (step, at_ms) in [0i64, 1_000, 2_000].into_iter().enumerate() {
        samples.push(power_tick(seq, at_ms, "assioma", 200 + step as u16 * 5));
        seq += 1;
        let mut trainer = power_tick(seq, at_ms, "kickr", 260 + step as u16);
        trainer.cadence_rpm = Some(90 + step as u8);
        samples.push(trainer);
        seq += 1;
        samples.push(hr_tick(seq, at_ms, "strap", 150 + step as u8));
        seq += 1;
    }
    samples.push(speed_tick(seq, 1_000, "csc", 34));
    seq += 1;
    samples.push(speed_tick(seq, 6_000, "csc", 35));
    seq += 1;
    for (step, at_ms) in [6_000i64, 7_000].into_iter().enumerate() {
        samples.push(power_tick(seq, at_ms, "assioma", 215 + step as u16));
        seq += 1;
        let mut trainer = power_tick(seq, at_ms, "kickr", 275 + step as u16);
        trainer.cadence_rpm = Some(93 + step as u8);
        samples.push(trainer);
        seq += 1;
        if at_ms == 6_000 {
            samples.push(hr_tick(seq, at_ms, "strap", 160));
            seq += 1;
        }
    }

    let gap = RideGap::new(
        SourceId::new(device("assioma"), Metric::Power),
        Millis::from_millis(2_000),
        Millis::from_millis(6_000),
        GapCause::NoSample,
        4,
    );

    record(
        header(vec![assioma, kickr, strap, csc]),
        samples,
        vec![
            source_switch(4_000, 0, Metric::Power, "assioma", "kickr"),
            ended(8_000),
        ],
        vec![gap],
        None,
    )
}

/// A planned ride: three blocks of 300 s + 600 s + 120 s and samples in each.
fn planned_ride() -> RideRecord {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let snapshot = plan_snapshot(vec![
        Block {
            index: 0,
            label: "Warm-up".into(),
            kind: SegmentKind::Warmup,
            duration_s: 300,
            target: TargetSpec::Power(Target::PercentFtp(50)),
            cadence_rpm: None,
        },
        percent_block(1, "Work", 600, 100),
        percent_block(2, "Cool-down", 120, 40),
    ]);
    let hdr = header(vec![kickr]).with_plan_checksum(snapshot.plan_checksum);
    let samples = [0i64, 150_000, 300_000, 600_000, 900_000, 950_000]
        .into_iter()
        .enumerate()
        .map(|(step, at_ms)| power_tick(step as u64 + 1, at_ms, "kickr", 200 + step as u16))
        .collect();
    record(
        hdr,
        samples,
        vec![ended(1_020_000)],
        Vec::new(),
        Some(snapshot),
    )
}

fn free_ride() -> RideRecord {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    // A free ride carries no laps even if a plan object were attached.
    let snapshot = plan_snapshot(vec![percent_block(0, "Work", 60, 100)]);
    let samples = vec![
        power_tick(1, 0, "kickr", 180),
        power_tick(2, 1_000, "kickr", 185),
    ];
    record(
        header(vec![kickr]).with_free_ride(),
        samples,
        vec![ended(60_000)],
        Vec::new(),
        Some(snapshot),
    )
}

fn plan_less_legacy_ride() -> RideRecord {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let samples = vec![
        power_tick(1, 0, "kickr", 190),
        power_tick(2, 1_000, "kickr", 195),
    ];
    record(
        header(vec![kickr]),
        samples,
        vec![ended(2_000)],
        Vec::new(),
        None,
    )
}

#[derive(Debug, PartialEq, Eq)]
struct CsvRow {
    t_ms: i64,
    power_w: Option<u32>,
    cadence_rpm: Option<u32>,
    heart_rate_bpm: Option<u32>,
    speed_kmh: Option<u32>,
}

fn parse_csv(csv: &str) -> (String, Vec<CsvRow>) {
    let mut lines = csv.lines();
    let header = lines.next().expect("CSV header").to_owned();
    let rows = lines
        .map(|line| {
            let cells: Vec<&str> = line.split(',').collect();
            assert_eq!(cells.len(), 5, "five CSV columns in {line:?}");
            let number = |cell: &str| -> Option<u32> {
                if cell.is_empty() {
                    None
                } else {
                    Some(
                        cell.parse()
                            .unwrap_or_else(|_| panic!("not an integer: {cell:?}")),
                    )
                }
            };
            CsvRow {
                t_ms: cells[0].parse().expect("t_ms"),
                power_w: number(cells[1]),
                cadence_rpm: number(cells[2]),
                heart_rate_bpm: number(cells[3]),
                speed_kmh: number(cells[4]),
            }
        })
        .collect();
    (header, rows)
}

fn parse_utc_ms(text: &str) -> i64 {
    let body = text
        .strip_suffix('Z')
        .unwrap_or_else(|| panic!("UTC timestamp must end in Z: {text:?}"));
    let (date, time) = body.split_once('T').expect("T between date and time");
    let mut fields = date.split('-');
    let year: i64 = fields.next().expect("year").parse().expect("year");
    let month: i64 = fields.next().expect("month").parse().expect("month");
    let day: i64 = fields.next().expect("day").parse().expect("day");
    let (hms, frac) = match time.split_once('.') {
        Some((hms, frac)) => (hms, Some(frac)),
        None => (time, None),
    };
    let mut clock = hms.split(':');
    let hour: i64 = clock.next().expect("hour").parse().expect("hour");
    let minute: i64 = clock.next().expect("minute").parse().expect("minute");
    let second: i64 = clock.next().expect("second").parse().expect("second");
    let millis: i64 = match frac {
        Some(frac) => {
            let mut padded = frac.to_owned();
            while padded.len() < 3 {
                padded.push('0');
            }
            padded.parse().expect("fraction")
        }
        None => 0,
    };
    days_from_civil(year, month, day) * 86_400_000
        + hour * 3_600_000
        + minute * 60_000
        + second * 1_000
        + millis
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = (year - era * 400) as u64;
    let mp = if month > 2 { month - 3 } else { month + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

#[test]
fn csv_has_one_row_per_resolved_series_timestamp_not_per_raw_sample() {
    let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
    );
    let strap = RideDevice::new(device("strap"), "Strap", [DeviceRole::HeartRate]);
    let mut samples = Vec::new();
    let mut seq = 1u64;
    for (step, at_ms) in [0i64, 1_000, 2_000].into_iter().enumerate() {
        samples.push(power_tick(seq, at_ms, "assioma", 200 + step as u16 * 5));
        seq += 1;
        let mut trainer = power_tick(seq, at_ms, "kickr", 260 + step as u16);
        trainer.cadence_rpm = Some(90 + step as u8);
        samples.push(trainer);
        seq += 1;
        samples.push(hr_tick(seq, at_ms, "strap", 150 + step as u8));
        seq += 1;
    }
    let rec = record(
        header(vec![assioma, kickr, strap]),
        samples,
        vec![ended(3_000)],
        Vec::new(),
        None,
    );
    assert_eq!(rec.samples.len(), 9, "raw multi-source rows");
    let model = ride_export(&rec);
    assert_eq!(model.sample_count, 3, "the resolved series length");
    assert_eq!(model.rows().len(), model.sample_count);

    let csv = to_csv(&model);
    let (header_line, rows) = parse_csv(&csv);
    assert_eq!(
        header_line,
        "t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh"
    );
    assert_eq!(rows.len(), model.sample_count, "never the raw row count");
    assert_eq!(
        rows,
        vec![
            CsvRow {
                t_ms: 0,
                power_w: Some(200),
                cadence_rpm: Some(90),
                heart_rate_bpm: Some(150),
                speed_kmh: None,
            },
            CsvRow {
                t_ms: 1_000,
                power_w: Some(205),
                cadence_rpm: Some(91),
                heart_rate_bpm: Some(151),
                speed_kmh: None,
            },
            CsvRow {
                t_ms: 2_000,
                power_w: Some(210),
                cadence_rpm: Some(92),
                heart_rate_bpm: Some(152),
                speed_kmh: None,
            },
        ]
    );
    assert!(
        !csv.contains("260") && !csv.contains("265") && !csv.contains("270"),
        "the second power meter never enters the CSV"
    );
    assert_eq!(
        to_csv(&model).as_bytes(),
        export(&model, Format::Csv).unwrap().as_slice()
    );
}

#[test]
fn empty_cells_stay_empty_and_missing_metrics_are_not_written_as_zero() {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let rec = record(
        header(vec![kickr]),
        vec![
            power_tick(1, 0, "kickr", 200),
            power_tick(2, 1_000, "kickr", 205),
        ],
        vec![ended(2_000)],
        Vec::new(),
        None,
    );
    let model = ride_export(&rec);
    let csv = to_csv(&model);
    assert_eq!(
        csv,
        "t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh\n0,200,,,\n1000,205,,,\n"
    );
    let doc = xml::parse(&to_tcx(&model)).expect("well-formed TCX");
    assert!(doc.all("HeartRateBpm").is_empty());
    assert!(doc.all("Cadence").is_empty());
    assert!(doc.all("Speed").is_empty());
    assert_eq!(doc.all("Watts").len(), 2);
}

#[test]
fn tcx_trackpoints_match_the_csv_timestamps_and_values_in_a_multisource_ride_with_a_gap() {
    let rec = multisource_ride_with_gap_and_failover();
    assert_eq!(rec.samples.len(), 16, "raw rows across the sources");
    let model = ride_export(&rec);
    assert_eq!(model.sample_count, 5);
    assert_eq!(model.gaps.len(), 1);
    assert_eq!(model.source_changes.len(), 1);

    let csv = to_csv(&model);
    let (_, csv_rows) = parse_csv(&csv);
    assert_eq!(csv_rows.len(), 5, "one row per resolved timestamp");

    let tcx = to_tcx(&model);
    let doc = xml::parse(&tcx).expect("well-formed TCX");
    let trackpoints = doc.all("Trackpoint");
    assert_eq!(
        trackpoints.len(),
        csv_rows.len(),
        "one trackpoint per resolved export row"
    );

    for (point, csv_row) in trackpoints.iter().zip(&csv_rows) {
        let time = point.child("Time").expect("Time").trimmed();
        let t_ms = parse_utc_ms(time) - START_EPOCH_MS as i64;
        assert_eq!(t_ms, csv_row.t_ms, "trackpoint time equals the CSV t_ms");

        let hr = point.child("HeartRateBpm").map(|node| {
            node.child("Value")
                .expect("Value")
                .trimmed()
                .parse()
                .unwrap()
        });
        assert_eq!(hr, csv_row.heart_rate_bpm);
        let cadence = point
            .child("Cadence")
            .map(|node| node.trimmed().parse().unwrap());
        assert_eq!(cadence, csv_row.cadence_rpm);
        let watts = point
            .child("Extensions")
            .map(|ext| ext.child("TPX").expect("TPX"))
            .and_then(|tpx| tpx.child("Watts"))
            .map(|node| node.trimmed().parse().unwrap());
        assert_eq!(watts, csv_row.power_w);
        let speed = point
            .child("Extensions")
            .map(|ext| ext.child("TPX").expect("TPX"))
            .and_then(|tpx| tpx.child("Speed"))
            .map(|node| node.trimmed().parse::<f64>().expect("Speed number"));
        match csv_row.speed_kmh {
            Some(kmh) => {
                let back = (speed.expect("Speed element") * 3.6).round() as u32;
                assert_eq!(back, kmh, "speed is the same reading in m/s");
            }
            None => assert!(speed.is_none()),
        }
    }

    // Explicitly: the resolved power is the assioma before the failover and
    // the kickr from the switch on; no interleaved second meter, no synthetic
    // row across the gap.
    let powers: Vec<u32> = csv_rows.iter().map(|row| row.power_w.unwrap()).collect();
    assert_eq!(powers, vec![200, 205, 210, 275, 276]);
    assert_eq!(
        csv_rows.iter().map(|row| row.t_ms).collect::<Vec<_>>(),
        vec![0, 1_000, 2_000, 6_000, 7_000],
        "the gap stays empty: no sample between 2 s and 6 s"
    );
    assert!(doc.all("Position").is_empty(), "no invented GPS position");
    assert_eq!(doc.root().name, "TrainingCenterDatabase");
    assert_eq!(
        doc.root().attr("xmlns"),
        Some("http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2")
    );
}

#[test]
fn a_source_failover_keeps_a_single_series_and_the_same_timestamps() {
    let rec = multisource_ride_with_gap_and_failover();
    let model = ride_export(&rec);
    let csv = to_csv(&model);
    let (_, rows) = parse_csv(&csv);
    let tcx = to_tcx(&model);
    let doc = xml::parse(&tcx).expect("well-formed TCX");
    let times: Vec<i64> = doc
        .all("Trackpoint")
        .iter()
        .map(|point| {
            parse_utc_ms(point.child("Time").expect("Time").trimmed()) - START_EPOCH_MS as i64
        })
        .collect();
    assert_eq!(times, rows.iter().map(|row| row.t_ms).collect::<Vec<_>>());
    let watts: Vec<u32> = doc
        .all("Watts")
        .iter()
        .map(|node| node.trimmed().parse().unwrap())
        .collect();
    assert_eq!(
        watts,
        vec![200, 205, 210, 275, 276],
        "one continuous resolved series across the failover"
    );
    assert_eq!(rows.iter().filter(|row| row.power_w.is_some()).count(), 5);
}

#[test]
fn a_planned_ride_writes_one_lap_per_plan_block() {
    let rec = planned_ride();
    let model = ride_export(&rec);
    assert_eq!(model.lap_count(), 3);
    let csv = to_csv(&model);
    let (_, csv_rows) = parse_csv(&csv);
    let tcx = to_tcx(&model);
    let doc = xml::parse(&tcx).expect("well-formed TCX");

    let laps = doc.all("Lap");
    assert_eq!(laps.len(), 3);
    let expected_start_ms = [0i64, 300_000, 900_000];
    let expected_durations = ["300", "600", "120"];
    let expected_counts = [2usize, 2, 2];
    let mut seen_times = Vec::new();
    for ((lap, start_ms), (duration, count)) in laps
        .iter()
        .zip(expected_start_ms)
        .zip(expected_durations.into_iter().zip(expected_counts))
    {
        let start = lap.attr("StartTime").expect("Lap StartTime");
        assert_eq!(
            parse_utc_ms(start) - START_EPOCH_MS as i64,
            start_ms,
            "lap start is the block's ride-relative start"
        );
        assert_eq!(
            lap.child("TotalTimeSeconds")
                .expect("TotalTimeSeconds")
                .trimmed(),
            duration
        );
        let track = lap.child("Track").expect("lap Track");
        let points = track.children_named("Trackpoint");
        assert_eq!(points.len(), count, "trackpoints in the lap's window");
        for point in points {
            seen_times.push(
                parse_utc_ms(point.child("Time").expect("Time").trimmed()) - START_EPOCH_MS as i64,
            );
        }
    }
    assert_eq!(
        seen_times,
        csv_rows.iter().map(|row| row.t_ms).collect::<Vec<_>>(),
        "every CSV row is a trackpoint in exactly one lap, in order"
    );
    assert!(doc.all("Position").is_empty());
}

#[test]
fn a_free_ride_and_a_plan_less_legacy_ride_have_no_lap_element() {
    for (name, rec) in [
        ("free ride", free_ride()),
        ("plan-less legacy ride", plan_less_legacy_ride()),
    ] {
        let model = ride_export(&rec);
        assert_eq!(model.lap_count(), 0, "{name}");
        let csv = to_csv(&model);
        let (_, rows) = parse_csv(&csv);
        let doc = xml::parse(&to_tcx(&model)).expect("well-formed TCX");
        assert!(
            doc.all("Lap").is_empty(),
            "{name}: the export carries the samples with no Lap element"
        );
        let trackpoints = doc.all("Trackpoint");
        assert_eq!(trackpoints.len(), rows.len(), "{name}");
        assert_eq!(
            doc.all("Track").len(),
            1,
            "{name}: the trackpoints sit in one Track under the activity"
        );
        let activity = doc
            .all("Activity")
            .into_iter()
            .next()
            .expect("one Activity");
        assert_eq!(
            activity.child("Track").map(|t| t.name.as_str()),
            Some("Track")
        );
    }
}

#[test]
fn a_ride_with_no_hr_has_no_hr_elements_and_a_ride_with_hr_does() {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let without = record(
        header(vec![kickr.clone()]),
        vec![power_tick(1, 0, "kickr", 200)],
        vec![ended(1_000)],
        Vec::new(),
        None,
    );
    let doc = xml::parse(&to_tcx(&ride_export(&without))).expect("well-formed TCX");
    assert!(doc.all("HeartRateBpm").is_empty());
    assert!(doc.all("Value").is_empty());

    let strap = RideDevice::new(device("strap"), "Strap", [DeviceRole::HeartRate]);
    let with = record(
        header(vec![kickr, strap]),
        vec![power_tick(1, 0, "kickr", 200), hr_tick(2, 0, "strap", 149)],
        vec![ended(1_000)],
        Vec::new(),
        None,
    );
    let doc = xml::parse(&to_tcx(&ride_export(&with))).expect("well-formed TCX");
    let hr = doc.all("HeartRateBpm");
    assert_eq!(hr.len(), 1);
    assert_eq!(hr[0].child("Value").expect("Value").trimmed(), "149");
}

#[test]
fn stored_integers_are_written_verbatim_without_resampling_or_rounding() {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
    );
    let strap = RideDevice::new(device("strap"), "Strap", [DeviceRole::HeartRate]);
    let csc = RideDevice::new(device("csc"), "Speed sensor", [DeviceRole::Speed]);
    let mut first = power_tick(1, 0, "kickr", 203);
    first.cadence_rpm = Some(87);
    let mut second = power_tick(2, 2_500, "kickr", 207);
    second.cadence_rpm = Some(83);
    let rec = record(
        header(vec![kickr, strap, csc]),
        vec![
            first,
            hr_tick(3, 0, "strap", 149),
            speed_tick(4, 0, "csc", 34),
            second,
            hr_tick(5, 2_500, "strap", 151),
            speed_tick(6, 2_500, "csc", 35),
        ],
        vec![ended(3_000)],
        Vec::new(),
        None,
    );
    let model = ride_export(&rec);
    let csv = to_csv(&model);
    assert_eq!(
        csv,
        "t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh\n\
         0,203,87,149,34\n\
         2500,207,83,151,35\n"
    );
    let doc = xml::parse(&to_tcx(&model)).expect("well-formed TCX");
    let points = doc.all("Trackpoint");
    assert_eq!(points.len(), 2);
    assert_eq!(
        points[0].child("Time").expect("Time").trimmed(),
        "2023-11-14T22:13:20Z"
    );
    assert_eq!(
        points[1].child("Time").expect("Time").trimmed(),
        "2023-11-14T22:13:22.5Z",
        "a 2 500 ms offset keeps its milliseconds"
    );
    assert_eq!(
        points[0]
            .child("HeartRateBpm")
            .unwrap()
            .child("Value")
            .unwrap()
            .trimmed(),
        "149"
    );
    assert_eq!(points[0].child("Cadence").unwrap().trimmed(), "87");
    assert_eq!(points[1].child("Cadence").unwrap().trimmed(), "83");
    let tpx0 = points[0]
        .child("Extensions")
        .unwrap()
        .child("TPX")
        .expect("TPX");
    assert_eq!(tpx0.child("Watts").unwrap().trimmed(), "203");
    assert_eq!(tpx0.child("Speed").unwrap().trimmed(), "9.444");
    let tpx1 = points[1]
        .child("Extensions")
        .unwrap()
        .child("TPX")
        .expect("TPX");
    assert_eq!(tpx1.child("Watts").unwrap().trimmed(), "207");
    assert_eq!(tpx1.child("Speed").unwrap().trimmed(), "9.722");
    assert_eq!(
        tpx0.attr("xmlns"),
        Some("http://www.garmin.com/xmlschemas/ActivityExtension/v2")
    );
    assert_eq!(
        doc.all("Trackpoint")
            .iter()
            .map(|point| parse_utc_ms(point.child("Time").unwrap().trimmed())
                - START_EPOCH_MS as i64)
            .collect::<Vec<_>>(),
        vec![0, 2_500]
    );
}

#[test]
fn an_empty_ride_still_writes_valid_csv_and_tcx() {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let rec = record(
        header(vec![kickr]),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        None,
    );
    let model = ride_export(&rec);
    assert_eq!(model.sample_count, 0);
    assert_eq!(
        to_csv(&model),
        "t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh\n"
    );
    let doc = xml::parse(&to_tcx(&model)).expect("well-formed TCX");
    assert_eq!(doc.root().name, "TrainingCenterDatabase");
    assert!(doc.all("Trackpoint").is_empty());
    assert!(doc.all("Lap").is_empty());
    assert_eq!(
        doc.all("Id")[0].trimmed(),
        "2023-11-14T22:13:20Z",
        "the Activity Id is the ride's start"
    );
    assert_eq!(doc.all("Activity")[0].attr("Sport"), Some("Biking"));
}

#[test]
fn the_test_xml_parser_rejects_malformed_documents() {
    assert!(xml::parse("<a><b></a>").is_err());
    assert!(xml::parse("<a>").is_err());
    assert!(xml::parse("<a x=1/>").is_err());
    assert!(xml::parse("<a/><b/>").is_err());
    assert!(xml::parse("<a>&bogus;</a>").is_err());
    assert!(xml::parse("<?xml version=\"1.0\"?><a><b/></a>").is_ok());
}

// The parser is deliberately small and strict: it understands the XML subset
// the TCX writer emits (declaration, elements, quoted attributes, text,
// entities, comments) and rejects unbalanced or malformed markup. It is a test
// helper only — the adapter writes the document by hand and has no external
// XML dependency.
mod xml {
    #[derive(Debug, Clone)]
    pub struct Node {
        pub name: String,
        pub attrs: Vec<(String, String)>,
        pub children: Vec<Node>,
        pub text: String,
    }

    impl Node {
        pub fn attr(&self, name: &str) -> Option<&str> {
            self.attrs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
        }

        pub fn child(&self, name: &str) -> Option<&Node> {
            self.children.iter().find(|child| child.name == name)
        }

        pub fn children_named<'a>(&'a self, name: &str) -> Vec<&'a Node> {
            self.children
                .iter()
                .filter(|child| child.name == name)
                .collect()
        }

        fn collect<'a>(&'a self, out: &mut Vec<&'a Node>) {
            out.push(self);
            for child in &self.children {
                child.collect(out);
            }
        }

        pub fn all<'a>(&'a self, name: &str) -> Vec<&'a Node> {
            let mut nodes = Vec::new();
            self.collect(&mut nodes);
            nodes.into_iter().filter(|node| node.name == name).collect()
        }

        pub fn trimmed(&self) -> &str {
            self.text.trim()
        }
    }

    pub struct Document {
        root: Node,
    }

    impl Document {
        pub fn root(&self) -> &Node {
            &self.root
        }

        pub fn all<'a>(&'a self, name: &str) -> Vec<&'a Node> {
            self.root.all(name)
        }
    }

    pub fn parse(input: &str) -> Result<Document, String> {
        let mut parser = Parser { input, pos: 0 };
        parser.skip_ws();
        if !parser.starts_with("<?xml") {
            return Err("missing XML declaration".into());
        }
        match parser.rest().find("?>") {
            Some(end) => parser.pos += end + 2,
            None => return Err("unterminated XML declaration".into()),
        }
        parser.skip_ws();
        let root = parser.element()?;
        parser.skip_ws();
        if parser.pos != input.len() {
            return Err(format!("trailing content at byte {}", parser.pos));
        }
        Ok(Document { root })
    }

    /// How a start tag ended: self-closing (`/>`) or open (`>`).
    enum ElementHead {
        Empty(Vec<(String, String)>),
        Open(Vec<(String, String)>),
    }

    struct Parser<'a> {
        input: &'a str,
        pos: usize,
    }

    impl<'a> Parser<'a> {
        fn rest(&self) -> &'a str {
            &self.input[self.pos..]
        }

        fn starts_with(&self, text: &str) -> bool {
            self.rest().starts_with(text)
        }

        fn bump(&mut self, text: &str) -> bool {
            if self.starts_with(text) {
                self.pos += text.len();
                true
            } else {
                false
            }
        }

        fn skip_ws(&mut self) {
            while let Some(ch) = self.rest().chars().next() {
                if ch.is_whitespace() {
                    self.pos += ch.len_utf8();
                } else {
                    break;
                }
            }
        }

        fn name(&mut self) -> Result<String, String> {
            let start = self.pos;
            while let Some(ch) = self.rest().chars().next() {
                if ch.is_whitespace() || matches!(ch, '>' | '/' | '=' | '<' | '"' | '\'') {
                    break;
                }
                self.pos += ch.len_utf8();
            }
            if self.pos == start {
                Err(format!("expected a name at byte {}", self.pos))
            } else {
                Ok(self.input[start..self.pos].to_owned())
            }
        }

        fn element(&mut self) -> Result<Node, String> {
            if !self.bump("<") {
                return Err(format!("expected '<' at byte {}", self.pos));
            }
            let name = self.name()?;
            let attrs = match self.parse_attributes()? {
                ElementHead::Empty(attrs) => {
                    return Ok(Node {
                        name,
                        attrs,
                        children: Vec::new(),
                        text: String::new(),
                    });
                }
                ElementHead::Open(attrs) => attrs,
            };
            self.parse_children(name, attrs)
        }

        /// Read the attributes of a start tag up to `/>` or `>`.
        fn parse_attributes(&mut self) -> Result<ElementHead, String> {
            let mut attrs = Vec::new();
            loop {
                self.skip_ws();
                if self.bump("/>") {
                    return Ok(ElementHead::Empty(attrs));
                }
                if self.bump(">") {
                    return Ok(ElementHead::Open(attrs));
                }
                let (attr_name, raw) = self.parse_attribute()?;
                if attrs.iter().any(|(known, _)| known == &attr_name) {
                    return Err(format!("duplicate attribute {attr_name}"));
                }
                attrs.push((attr_name, decode(&raw)?));
            }
        }

        /// Read one `name="value"` attribute up to its closing quote; the
        /// value stays raw, the caller decodes its entities.
        fn parse_attribute(&mut self) -> Result<(String, String), String> {
            let attr_name = self.name()?;
            self.skip_ws();
            if !self.bump("=") {
                return Err(format!("expected '=' after attribute {attr_name}"));
            }
            self.skip_ws();
            let quote = match self.rest().chars().next() {
                Some(ch @ ('"' | '\'')) => ch,
                _ => return Err(format!("attribute {attr_name} needs a quoted value")),
            };
            self.pos += quote.len_utf8();
            let start = self.pos;
            while let Some(ch) = self.rest().chars().next() {
                if ch == quote {
                    break;
                }
                if ch == '<' {
                    return Err(format!("unescaped '<' in attribute {attr_name}"));
                }
                self.pos += ch.len_utf8();
            }
            let raw = self.input[start..self.pos].to_owned();
            if !self.bump(&quote.to_string()) {
                return Err(format!("unclosed attribute {attr_name}"));
            }
            Ok((attr_name, raw))
        }

        /// Read the children and text of an open element up to its own
        /// closing tag.
        fn parse_children(
            &mut self,
            name: String,
            attrs: Vec<(String, String)>,
        ) -> Result<Node, String> {
            let mut children = Vec::new();
            let mut text = String::new();
            loop {
                if self.pos >= self.input.len() {
                    return Err(format!("unclosed element <{name}>"));
                }
                if self.bump("</") {
                    self.close_tag(&name)?;
                    return Ok(Node {
                        name,
                        attrs,
                        children,
                        text,
                    });
                }
                if self.bump("<!--") {
                    self.skip_comment()?;
                    continue;
                }
                if self.starts_with("<") {
                    children.push(self.element()?);
                    continue;
                }
                text.push_str(&self.read_text()?);
            }
        }

        /// Check the closing tag already opened by `</`: a name, optional
        /// whitespace, `>` and the element's own name.
        fn close_tag(&mut self, name: &str) -> Result<(), String> {
            let close = self.name()?;
            self.skip_ws();
            if !self.bump(">") {
                return Err(format!("expected '>' after </{close}>"));
            }
            if close != name {
                return Err(format!("mismatched closing tag </{close}> for <{name}>"));
            }
            Ok(())
        }

        /// Skip the body of a comment after its `<!--` opener.
        fn skip_comment(&mut self) -> Result<(), String> {
            match self.rest().find("-->") {
                Some(end) => {
                    self.pos += end + 3;
                    Ok(())
                }
                None => Err("unclosed comment".into()),
            }
        }

        /// Read the character data up to the next `<` and decode its
        /// entities.
        fn read_text(&mut self) -> Result<String, String> {
            let start = self.pos;
            while let Some(ch) = self.rest().chars().next() {
                if ch == '<' {
                    break;
                }
                self.pos += ch.len_utf8();
            }
            decode(&self.input[start..self.pos])
        }
    }

    fn decode(raw: &str) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = raw;
        while let Some(index) = rest.find('&') {
            out.push_str(&rest[..index]);
            let after = &rest[index + 1..];
            let Some(end) = after.find(';') else {
                return Err("unterminated entity".into());
            };
            let entity = &after[..end];
            match entity {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                other if other.starts_with("#x") || other.starts_with("#X") => {
                    let value = u32::from_str_radix(&other[2..], 16)
                        .map_err(|_| format!("bad hex entity &{other};"))?;
                    out.push(
                        char::from_u32(value).ok_or_else(|| format!("bad code point &{other};"))?,
                    );
                }
                other if other.starts_with('#') => {
                    let value: u32 = other[1..]
                        .parse()
                        .map_err(|_| format!("bad numeric entity &{other};"))?;
                    out.push(
                        char::from_u32(value).ok_or_else(|| format!("bad code point &{other};"))?,
                    );
                }
                other => return Err(format!("unknown entity &{other};")),
            }
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        Ok(out)
    }
}
