//! BE-37 — DATA-05: FIT writer over the BE-31 `ExportModel`.
//!
//! Every test builds a stored ride, derives its export model with `ride_export`
//! and writes the FIT activity file with `to_fit`. The bytes are decoded by
//! two independent decoders: `fitparser` (an external crate, never the
//! writer) for the field-level assertions, and `rustyfit`'s decoder with its
//! CRC validation on for the integrity check.

use fitparser::{FitDataRecord, Value};
use sb_adapter_export::fit::{
    BASE_FTP_FIELD_NAME, DEVELOPER_APPLICATION_ID, EVENT_FIELD_SOURCE_METRIC,
    EVENT_FIELD_SOURCE_NEW, EVENT_FIELD_SOURCE_OLD, EVENT_FIELD_SOURCE_TIME_MS,
    LAP_FIELD_TARGET_POWER, SOURCE_METRIC_FIELD_NAME, SOURCE_NEW_FIELD_NAME, SOURCE_OLD_FIELD_NAME,
    SOURCE_TIME_MS_FIELD_NAME, START_SCALE_FIELD_NAME, STEP_COUNT_FIELD_NAME,
    TARGET_POWER_FIELD_NAME, ZONE_MODEL_FIELD_NAME,
};
use sb_adapter_export::{Format, export, to_csv, to_fit};
use sb_domain::{
    Block, ControlMode, DeviceId, DeviceRole, EndedBy, GapCause, InterventionKind, Metric, Millis,
    Plan, RideDevice, RideGap, RideHeader, RideId, RideIntervention, RidePlanSnapshot, RideRecord,
    Sample, SegmentKind, SourceId, StartModeSource, Target, TargetSpec, Watt, WorkoutId,
    ride_export,
};

const START_EPOCH_MS: u64 = 1_700_000_000_000; // 2023-11-14T22:13:20Z
const START_UNIX_S: i64 = 1_700_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn device(id: &str) -> DeviceId {
    DeviceId::new(id)
}

fn ride_id() -> RideId {
    RideId::new("ride-37").unwrap()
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
        workout_id: WorkoutId::new("be-37-set").unwrap(),
        name: "BE-37 set".into(),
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

/// A planned ride: three blocks of 300 s + 600 s + 120 s with samples in each,
/// a heart-rate strap and no cadence/speed sensor.
fn planned_ride() -> RideRecord {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let strap = RideDevice::new(device("strap"), "Strap", [DeviceRole::HeartRate]);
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
    let hdr = header(vec![kickr, strap])
        .with_plan_checksum(snapshot.plan_checksum)
        .with_max_hr(Some(sb_domain::MaxHr::estimated(186).unwrap()));
    let mut samples = Vec::new();
    let mut seq = 1u64;
    for (step, at_ms) in [0i64, 150_000, 300_000, 600_000, 900_000, 950_000]
        .into_iter()
        .enumerate()
    {
        samples.push(power_tick(seq, at_ms, "kickr", 200 + step as u16));
        seq += 1;
        samples.push(hr_tick(seq, at_ms, "strap", 140 + step as u8));
        seq += 1;
    }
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

/// A ride with only power — no heart-rate strap, no cadence sensor, no speed
/// sensor.
fn power_only_ride() -> RideRecord {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let samples = vec![
        power_tick(1, 0, "kickr", 201),
        power_tick(2, 1_000, "kickr", 203),
    ];
    record(
        header(vec![kickr]),
        samples,
        vec![ended(2_000)],
        Vec::new(),
        None,
    )
}

fn decode(bytes: &[u8]) -> Vec<FitDataRecord> {
    fitparser::from_bytes(bytes).expect("fitparser decodes the FIT file with CRC validation on")
}

fn of_kind(records: &[FitDataRecord], kind: fitparser::profile::MesgNum) -> Vec<&FitDataRecord> {
    records.iter().filter(|r| r.kind() == kind).collect()
}

fn field<'a>(record: &'a FitDataRecord, name: &str) -> Option<&'a Value> {
    record
        .fields()
        .iter()
        .find(|f| f.name() == name)
        .map(|f| f.value())
}

fn u16_field(record: &FitDataRecord, name: &str) -> Option<u16> {
    match field(record, name) {
        Some(Value::UInt16(value)) => Some(*value),
        _ => None,
    }
}

/// A scaled `m/s × 1000` FIT field as its integer value (fitparser applies
/// the profile's 1000 scale and hands back metres per second as a float;
/// its component expansion surfaces a FIT `speed` reading as
/// `enhanced_speed`).
fn speed_scaled(record: &FitDataRecord, name: &str) -> Option<u32> {
    let value = field(record, name).or_else(|| field(record, "enhanced_speed"))?;
    match value {
        Value::Float64(value) => Some((value * 1000.0).round() as u32),
        Value::UInt32(value) => Some(*value),
        Value::UInt16(value) => Some(u32::from(*value)),
        _ => None,
    }
}

fn u8_field(record: &FitDataRecord, name: &str) -> Option<u8> {
    match field(record, name) {
        Some(Value::UInt8(value)) => Some(*value),
        _ => None,
    }
}

fn u32_field(record: &FitDataRecord, name: &str) -> Option<u32> {
    match field(record, name) {
        Some(Value::UInt32(value)) => Some(*value),
        _ => None,
    }
}

fn string_field(record: &FitDataRecord, name: &str) -> Option<String> {
    match field(record, name) {
        Some(Value::String(value)) => Some(value.clone()),
        _ => None,
    }
}

/// A timestamp field as Unix seconds (fitparser converts `date_time` fields
/// to a local-zone `DateTime`; its Unix timestamp is zone-independent).
fn unix_seconds(record: &FitDataRecord, name: &str) -> Option<i64> {
    match field(record, name) {
        Some(Value::Timestamp(value)) => Some(value.timestamp()),
        _ => None,
    }
}

fn seconds_field(record: &FitDataRecord, name: &str) -> Option<f64> {
    match field(record, name) {
        Some(Value::Float64(value)) => Some(*value),
        Some(Value::UInt32(value)) => Some(f64::from(*value)),
        Some(Value::UInt16(value)) => Some(f64::from(*value)),
        _ => None,
    }
}

/// The arithmetic mean of the resolved power readings the records carry.
fn mean_power(records: &[&FitDataRecord]) -> f64 {
    let powers: Vec<f64> = records
        .iter()
        .filter_map(|record| u16_field(record, "power").map(f64::from))
        .collect();
    assert!(!powers.is_empty(), "the fixture carries power readings");
    powers.iter().sum::<f64>() / powers.len() as f64
}

#[test]
fn fit_round_trip_matches_sample_count_start_duration_and_average_power() {
    let model = ride_export(&multisource_ride_with_gap_and_failover());
    let bytes = to_fit(&model).unwrap();
    assert_eq!(
        &bytes[8..12],
        b".FIT",
        "the FIT file header carries the .FIT marker"
    );
    assert_eq!(export(&model, Format::Fit).unwrap(), bytes);
    assert_eq!(to_fit(&model).unwrap(), bytes, "deterministic bytes");

    // The independent decoder (fitparser) validates the header and file CRC.
    let decoded = decode(&bytes);
    let records = of_kind(&decoded, fitparser::profile::MesgNum::Record);
    assert_eq!(records.len(), model.sample_count);
    assert_eq!(records.len(), model.rows().len());
    assert_eq!(
        records.len(),
        5,
        "one record per resolved row, not raw rows"
    );

    // The second decoder (rustyfit) validates the CRC with its default checksum.
    let mut reader: &[u8] = &bytes;
    let mut decoder = rustyfit::Decoder::new();
    let fit = decoder
        .decode(&mut reader)
        .expect("rustyfit decodes the file with CRC validation on")
        .expect("one FIT sequence");
    assert_ne!(fit.crc, 0);
    assert_eq!(
        fit.messages
            .iter()
            .filter(|message| message.num == rustyfit::profile::typedef::MesgNum::RECORD)
            .count(),
        model.sample_count
    );

    let sessions = of_kind(&decoded, fitparser::profile::MesgNum::Session);
    assert_eq!(sessions.len(), 1);
    let session = sessions[0];
    let start = unix_seconds(session, "start_time").unwrap();
    assert_eq!(start, START_UNIX_S, "start time equal");
    let elapsed = seconds_field(session, "total_elapsed_time").unwrap();
    assert!(
        (elapsed - model.duration_ms as f64 / 1000.0).abs() <= 1.0,
        "duration within 1 s: {elapsed} vs {} ms",
        model.duration_ms
    );
    let session_avg = f64::from(u16_field(session, "avg_power").unwrap());
    let mean = mean_power(&records);
    assert!(
        (session_avg - mean).abs() <= mean * 0.001,
        "average power within 0.1 %: decoded {session_avg} vs mean {mean}"
    );
    assert_eq!(
        u16_field(session, "max_power"),
        model
            .power_w
            .iter()
            .map(|p| p.value)
            .max()
            .map(|v| v as u16)
    );
    assert_eq!(
        unix_seconds(
            of_kind(&decoded, fitparser::profile::MesgNum::Activity)[0],
            "timestamp"
        ),
        Some(START_UNIX_S + model.duration_ms.div_euclid(1000))
    );
}

#[test]
fn threshold_power_reads_back_as_the_effective_ftp() {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let snapshot = plan_snapshot(vec![percent_block(0, "Work", 60, 100)]);
    let hdr = RideHeader::at_start(
        ride_id(),
        START_EPOCH_MS,
        watts(225),
        10,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![kickr])
    .with_plan_checksum(snapshot.plan_checksum);
    let rec = record(
        hdr,
        vec![
            power_tick(1, 0, "kickr", 247),
            power_tick(2, 1_000, "kickr", 249),
        ],
        vec![ended(60_000)],
        Vec::new(),
        Some(snapshot),
    );
    let model = ride_export(&rec);
    assert_eq!(
        model.snapshot.effective_ftp_w.value(),
        248,
        "225 W at 110 % scale = 247.5 W, rounded half-up to 248 W"
    );
    assert_ne!(
        model.snapshot.effective_ftp_w.value(),
        model.snapshot.base_ftp_w.value()
    );

    let decoded = decode(&to_fit(&model).unwrap());
    let session = of_kind(&decoded, fitparser::profile::MesgNum::Session)[0];
    assert_eq!(u16_field(session, "threshold_power"), Some(248));
    assert_eq!(
        u16_field(session, "threshold_power"),
        Some(model.snapshot.effective_ftp_w.value())
    );
}

#[test]
fn laps_carry_target_power_in_a_developer_field() {
    let model = ride_export(&planned_ride());
    let decoded = decode(&to_fit(&model).unwrap());
    let laps = of_kind(&decoded, fitparser::profile::MesgNum::Lap);
    assert_eq!(laps.len(), model.laps.len());
    assert_eq!(laps.len(), model.lap_count());
    assert_eq!(laps.len(), 3);

    for (index, (decoded_lap, lap)) in laps.iter().zip(&model.laps).enumerate() {
        assert_eq!(
            field(decoded_lap, "message_index"),
            Some(&Value::SInt64(index as i64))
        );
        let target = decoded_lap
            .fields()
            .iter()
            .find(|field| field.name() == TARGET_POWER_FIELD_NAME)
            .expect("the lap's target-power developer field is present");
        assert_eq!(target.number(), LAP_FIELD_TARGET_POWER);
        assert_eq!(target.value(), &Value::UInt16(lap.target_w.value()));
        assert_eq!(
            unix_seconds(decoded_lap, "start_time"),
            Some(START_UNIX_S + lap.start_ms.div_euclid(1000))
        );
        assert_eq!(
            unix_seconds(decoded_lap, "timestamp"),
            Some(START_UNIX_S + lap.end_ms.div_euclid(1000))
        );
        let duration = seconds_field(decoded_lap, "total_elapsed_time").unwrap();
        assert_eq!(
            duration,
            (lap.end_ms - lap.start_ms) as f64 / 1000.0,
            "lap total_elapsed_time in seconds"
        );
    }
    assert_eq!(
        laps.iter()
            .map(|lap| u16_field(lap, TARGET_POWER_FIELD_NAME).unwrap())
            .collect::<Vec<_>>(),
        vec![100, 200, 80],
        "50 %, 100 % and 40 % of 200 W as ridden"
    );
}

#[test]
fn gap_events_count_equals_the_records_gaps() {
    let model = ride_export(&multisource_ride_with_gap_and_failover());
    assert_eq!(model.gaps.len(), 1);
    let decoded = decode(&to_fit(&model).unwrap());
    let events = of_kind(&decoded, fitparser::profile::MesgNum::Event);

    let markers: Vec<&FitDataRecord> = events
        .iter()
        .copied()
        .filter(|event| string_field(event, "event").as_deref() == Some("user_marker"))
        .collect();
    let gaps: Vec<&FitDataRecord> = markers
        .iter()
        .copied()
        .filter(|event| field(event, SOURCE_METRIC_FIELD_NAME).is_none())
        .collect();
    assert_eq!(gaps.len(), model.gaps.len(), "one event per stored gap");

    let gap = &model.gaps[0];
    let decoded_gap = gaps[0];
    assert_eq!(
        string_field(decoded_gap, "event_type").as_deref(),
        Some("marker")
    );
    assert_eq!(
        unix_seconds(decoded_gap, "timestamp"),
        Some(START_UNIX_S + gap.start.as_millis().div_euclid(1000))
    );
    assert_eq!(
        u32_field(decoded_gap, "data"),
        Some(gap.duration_ms() as u32)
    );

    assert!(
        events.iter().any(
            |event| string_field(event, "event").as_deref() == Some("timer")
                && string_field(event, "event_type").as_deref() == Some("start")
        ),
        "the timer start event is written"
    );
    assert!(
        events.iter().any(
            |event| string_field(event, "event").as_deref() == Some("timer")
                && string_field(event, "event_type").as_deref() == Some("stop")
        ),
        "the timer stop event is written"
    );
}

#[test]
fn a_failover_event_names_both_devices_and_the_time_in_developer_fields() {
    let model = ride_export(&multisource_ride_with_gap_and_failover());
    assert_eq!(model.source_changes.len(), 1);
    let decoded = decode(&to_fit(&model).unwrap());
    let events = of_kind(&decoded, fitparser::profile::MesgNum::Event);

    let failovers: Vec<&FitDataRecord> = events
        .iter()
        .copied()
        .filter(|event| field(event, SOURCE_METRIC_FIELD_NAME).is_some())
        .collect();
    assert_eq!(failovers.len(), model.source_changes.len());

    let change = &model.source_changes[0];
    let decoded_event = failovers[0];
    assert_eq!(
        string_field(decoded_event, "event").as_deref(),
        Some("user_marker")
    );
    assert_eq!(
        string_field(decoded_event, "event_type").as_deref(),
        Some("marker")
    );
    assert_eq!(
        unix_seconds(decoded_event, "timestamp"),
        Some(START_UNIX_S + change.t_ms.div_euclid(1000))
    );
    assert_eq!(
        string_field(decoded_event, SOURCE_METRIC_FIELD_NAME).as_deref(),
        Some(change.metric.word())
    );
    assert_eq!(
        string_field(decoded_event, SOURCE_OLD_FIELD_NAME).as_deref(),
        Some("assioma")
    );
    assert_eq!(
        string_field(decoded_event, SOURCE_NEW_FIELD_NAME).as_deref(),
        Some("kickr")
    );
    assert_eq!(
        u32_field(decoded_event, SOURCE_TIME_MS_FIELD_NAME),
        Some(change.t_ms as u32)
    );
    let mut failover_fields: Vec<u8> = decoded_event
        .fields()
        .iter()
        .filter(|field| {
            matches!(
                field.name(),
                SOURCE_METRIC_FIELD_NAME
                    | SOURCE_OLD_FIELD_NAME
                    | SOURCE_NEW_FIELD_NAME
                    | SOURCE_TIME_MS_FIELD_NAME
            )
        })
        .map(|field| field.number())
        .collect();
    failover_fields.sort_unstable();
    assert_eq!(
        failover_fields,
        vec![
            EVENT_FIELD_SOURCE_METRIC,
            EVENT_FIELD_SOURCE_OLD,
            EVENT_FIELD_SOURCE_NEW,
            EVENT_FIELD_SOURCE_TIME_MS,
        ]
    );
}

#[test]
fn session_carries_the_snapshot_developer_fields() {
    let kickr = RideDevice::new(
        device("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    );
    let snapshot = plan_snapshot(vec![percent_block(0, "Work", 60, 100)]);
    let hdr = RideHeader::at_start(
        ride_id(),
        START_EPOCH_MS,
        watts(225),
        10,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![kickr])
    .with_plan_checksum(snapshot.plan_checksum);
    let rec = record(
        hdr,
        vec![
            power_tick(1, 0, "kickr", 245),
            power_tick(2, 30_000, "kickr", 250),
        ],
        vec![
            RideIntervention::new(
                Millis::from_millis(30_000),
                0,
                InterventionKind::ScaleStep {
                    step_count: 5,
                    effective_ftp_w: watts(231),
                },
            ),
            ended(60_000),
        ],
        Vec::new(),
        Some(snapshot),
    );
    let model = ride_export(&rec);
    let decoded = decode(&to_fit(&model).unwrap());
    let session = of_kind(&decoded, fitparser::profile::MesgNum::Session)[0];

    let value = |name: &str| {
        session
            .fields()
            .iter()
            .find(|field| field.name() == name)
            .unwrap_or_else(|| panic!("session carries the {name} developer field"))
    };
    assert_eq!(value(BASE_FTP_FIELD_NAME).number(), 0);
    assert_eq!(
        value(BASE_FTP_FIELD_NAME).value(),
        &Value::UInt16(model.snapshot.base_ftp_w.value())
    );
    assert_eq!(
        value(START_SCALE_FIELD_NAME).value(),
        &Value::SInt16(model.snapshot.start_scale_n)
    );
    assert_eq!(
        value(STEP_COUNT_FIELD_NAME).value(),
        &Value::SInt16(model.snapshot.step_count)
    );
    assert_eq!(
        value(ZONE_MODEL_FIELD_NAME).value(),
        &Value::String(model.snapshot.zone_model.clone())
    );
    assert_eq!(model.snapshot.base_ftp_w.value(), 225);
    assert_eq!(model.snapshot.start_scale_n, 10);
    assert_eq!(model.snapshot.step_count, 0, "the header starts at step 0");
    // The application that declared the developer fields is StatsBiker.
    let developer_ids = of_kind(&decoded, fitparser::profile::MesgNum::DeveloperDataId);
    assert_eq!(developer_ids.len(), 1);
    assert_eq!(
        field(developer_ids[0], "application_id"),
        Some(&Value::Array(
            DEVELOPER_APPLICATION_ID
                .iter()
                .map(|byte| Value::Byte(*byte))
                .collect()
        )),
        "the file names the StatsBiker developer application"
    );
}

#[test]
fn plan_less_and_free_rides_have_zero_laps_but_records_and_a_session() {
    for rec in [free_ride(), plan_less_legacy_ride()] {
        let model = ride_export(&rec);
        assert!(model.laps.is_empty());
        let decoded = decode(&to_fit(&model).unwrap());
        assert!(
            of_kind(&decoded, fitparser::profile::MesgNum::Lap).is_empty(),
            "no lap message for a free or plan-less ride (Q31 = a)"
        );
        assert_eq!(
            of_kind(&decoded, fitparser::profile::MesgNum::Record).len(),
            model.sample_count
        );
        let session = of_kind(&decoded, fitparser::profile::MesgNum::Session);
        assert_eq!(session.len(), 1);
        assert_eq!(u16_field(session[0], "num_laps"), Some(0));
        assert_eq!(
            u16_field(session[0], "threshold_power"),
            Some(model.snapshot.effective_ftp_w.value())
        );
    }
}

#[test]
fn a_ride_without_hr_cadence_or_speed_writes_no_fabricated_value() {
    let model = ride_export(&power_only_ride());
    assert!(model.heart_rate_bpm.is_empty());
    assert!(model.cadence_rpm.is_empty());
    assert!(model.speed_kmh.is_empty());
    let decoded = decode(&to_fit(&model).unwrap());
    let records = of_kind(&decoded, fitparser::profile::MesgNum::Record);
    assert_eq!(records.len(), model.sample_count);
    for record in &records {
        let names: Vec<&str> = record.fields().iter().map(|field| field.name()).collect();
        assert!(names.contains(&"power"));
        assert!(names.contains(&"timestamp"));
        for absent in ["heart_rate", "cadence", "speed", "enhanced_speed"] {
            assert!(
                !names.contains(&absent),
                "no {absent} field is fabricated for a ride that carried none"
            );
        }
    }
    let session = of_kind(&decoded, fitparser::profile::MesgNum::Session)[0];
    for absent in [
        "avg_heart_rate",
        "max_heart_rate",
        "avg_cadence",
        "max_cadence",
        "avg_speed",
        "max_speed",
    ] {
        assert!(
            field(session, absent).is_none(),
            "no {absent} value is fabricated in the session"
        );
    }
}

#[test]
fn records_match_the_export_rows_without_resampling_or_rounding() {
    let model = ride_export(&multisource_ride_with_gap_and_failover());
    let rows = model.rows();
    let decoded = decode(&to_fit(&model).unwrap());
    let records = of_kind(&decoded, fitparser::profile::MesgNum::Record);
    assert_eq!(records.len(), rows.len());

    for (record, row) in records.iter().zip(&rows) {
        assert_eq!(
            unix_seconds(record, "timestamp"),
            Some(START_UNIX_S + row.t_ms.div_euclid(1000)),
            "record timestamp is the row's UTC second"
        );
        assert_eq!(
            u16_field(record, "power").map(u32::from),
            row.power_w,
            "stored watts are written verbatim"
        );
        assert_eq!(
            u8_field(record, "heart_rate").map(u32::from),
            row.heart_rate_bpm,
            "missing HR stays absent, present HR is verbatim"
        );
        assert_eq!(
            u8_field(record, "cadence").map(u32::from),
            row.cadence_rpm,
            "missing cadence stays absent, present cadence is verbatim"
        );
        let expected_speed = match row.speed_kmh {
            Some(34) => Some(9444),
            Some(35) => Some(9722),
            Some(other) => panic!("unexpected fixture speed {other} km/h"),
            None => None,
        };
        assert_eq!(speed_scaled(record, "speed"), expected_speed);
    }

    // The CSV writer carries the same resolved rows: one line per record.
    let csv = to_csv(&model);
    assert_eq!(csv.lines().count() - 1, records.len());
    let speed_record = records
        .iter()
        .find(|record| speed_scaled(record, "speed") == Some(9444))
        .expect("the 34 km/h speed row enters the FIT file");
    assert_eq!(
        unix_seconds(speed_record, "timestamp"),
        Some(START_UNIX_S + 1),
        "the speed reading is the row at t_ms = 1_000"
    );
}

#[test]
fn an_empty_ride_still_writes_a_valid_fit_file() {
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
    let bytes = to_fit(&model).unwrap();
    let decoded = decode(&bytes);
    assert!(of_kind(&decoded, fitparser::profile::MesgNum::Record).is_empty());
    let session = of_kind(&decoded, fitparser::profile::MesgNum::Session);
    assert_eq!(session.len(), 1);
    assert_eq!(
        u16_field(session[0], "threshold_power"),
        Some(model.snapshot.effective_ftp_w.value())
    );
    let mut reader: &[u8] = &bytes;
    assert!(
        rustyfit::Decoder::new()
            .decode(&mut reader)
            .unwrap()
            .is_some()
    );
}
