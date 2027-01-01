//! BE-05 — the summary's mapping into the RC-03 contract: every field of the
//! domain read model lands in `SummaryDto` one-to-one, a missing source stays
//! `null` (never zero), the device lines carry the wire role words and the
//! sync row is `notConfigured`.

use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, GraphPoint, IntervalSummary, InterventionKind,
    MaxHrSource, Millis, PlanChecksum, PowerCurvePoint, RideDevice, RideGraph, RideHeader, RideId,
    RideIntervention, RideRecord, RideSummary, Segment, SegmentKind, StartModeSource,
    SweetSpotSummary, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate, Zone,
    ZoneSummary, build_plan, summarize_ride,
};
use sb_ipc::summary_dto;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn zone(
    zone: Zone,
    seconds: u32,
    share_permille: u32,
    avg_power_w: Option<u16>,
    avg_heart_rate_bpm: Option<u16>,
) -> ZoneSummary {
    ZoneSummary {
        zone,
        seconds,
        share_permille,
        avg_power_w: avg_power_w.map(watts),
        avg_heart_rate_bpm,
    }
}

/// A 20-minute ride's read model with every field populated: the mapper must
/// move each one into the contract unchanged.
fn full_summary() -> RideSummary {
    RideSummary {
        ride_id: RideId::new("ride-7f3a").unwrap(),
        started_at_epoch_ms: 1_797_444_000_000,
        ended_at_epoch_ms: 1_797_445_200_000,
        duration_ms: 1_200_000,
        finalised: true,
        free_ride: false,
        avg_power_w: Some(watts(196)),
        max_power_w: Some(watts(412)),
        work_kj: Some(235),
        avg_cadence_rpm: Some(88),
        avg_heart_rate_bpm: Some(142),
        zones: vec![
            zone(Zone::Z1, 60, 50, Some(122), Some(112)),
            zone(Zone::Z2, 300, 250, Some(172), Some(138)),
            zone(Zone::Z3, 540, 450, Some(186), Some(148)),
            zone(Zone::Z4, 240, 200, Some(202), Some(155)),
            zone(Zone::Z5, 60, 50, Some(214), Some(162)),
            zone(Zone::Z6, 0, 0, None, None),
            zone(Zone::Z7, 0, 0, None, None),
        ],
        sweet_spot: Some(SweetSpotSummary {
            seconds: 480,
            share_permille: 400,
        }),
        intervals: vec![
            IntervalSummary {
                index: 0,
                label: "Warm-up".into(),
                duration_s: 300,
                target_w: watts(150),
                avg_power_w: Some(watts(152)),
                avg_cadence_rpm: Some(85),
                avg_heart_rate_bpm: Some(118),
            },
            IntervalSummary {
                index: 1,
                label: "Sweet Spot 1".into(),
                duration_s: 600,
                target_w: watts(180),
                avg_power_w: Some(watts(181)),
                avg_cadence_rpm: Some(89),
                avg_heart_rate_bpm: Some(148),
            },
        ],
        graph: RideGraph {
            points: vec![
                GraphPoint {
                    t_ms: 0,
                    power_w: Some(watts(148)),
                    heart_rate_bpm: Some(96),
                },
                GraphPoint {
                    t_ms: 1_200_000,
                    power_w: Some(watts(412)),
                    heart_rate_bpm: Some(168),
                },
            ],
            min_power_w: Some(watts(148)),
            max_power_w: Some(watts(412)),
            min_heart_rate_bpm: Some(96),
            max_heart_rate_bpm: Some(168),
        },
        power_curve: vec![
            PowerCurvePoint {
                duration_s: 1,
                best_power_w: watts(412),
            },
            PowerCurvePoint {
                duration_s: 60,
                best_power_w: watts(196),
            },
        ],
        devices: vec![
            RideDevice::new(
                DeviceId::new("ble:aa:bb:cc:dd:ee:ff"),
                "Wahoo Kickr",
                [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
            ),
            RideDevice::new(
                DeviceId::new("ble:11:22:33:44:55:66"),
                "Polar H10",
                [DeviceRole::HeartRate],
            ),
        ],
        workout_name: Some("Sweet Spot 60".into()),
        base_ftp_w: watts(225),
        start_scale_n: 0,
        step_count: 0,
        effective_ftp_w: watts(225),
        max_hr_bpm: Some(185),
        max_hr_source: Some(MaxHrSource::Measured),
        zone_model: "zone model Z1–Z7 v1".into(),
        plan_checksum: Some(PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap()),
    }
}

#[test]
fn summary_dto_maps_every_field_of_the_read_model_one_to_one() {
    let json = serde_json::to_value(summary_dto(&full_summary(), &[])).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "rideId": "ride-7f3a",
            "startedAtEpochMs": 1_797_444_000_000i64,
            "endedAtEpochMs": 1_797_445_200_000i64,
            "durationMs": 1_200_000,
            "finalised": true,
            "freeRide": false,
            "avgPowerW": 196,
            "maxPowerW": 412,
            "workKj": 235,
            "avgCadenceRpm": 88,
            "avgHeartRateBpm": 142,
            "zones": [
                {"zone": "z1", "name": "Active recovery", "seconds": 60, "sharePermille": 50, "avgPowerW": 122, "avgHeartRateBpm": 112},
                {"zone": "z2", "name": "Endurance", "seconds": 300, "sharePermille": 250, "avgPowerW": 172, "avgHeartRateBpm": 138},
                {"zone": "z3", "name": "Tempo", "seconds": 540, "sharePermille": 450, "avgPowerW": 186, "avgHeartRateBpm": 148},
                {"zone": "z4", "name": "Threshold", "seconds": 240, "sharePermille": 200, "avgPowerW": 202, "avgHeartRateBpm": 155},
                {"zone": "z5", "name": "VO₂max", "seconds": 60, "sharePermille": 50, "avgPowerW": 214, "avgHeartRateBpm": 162},
                {"zone": "z6", "name": "Anaerobic", "seconds": 0, "sharePermille": 0, "avgPowerW": null, "avgHeartRateBpm": null},
                {"zone": "z7", "name": "Neuromuscular", "seconds": 0, "sharePermille": 0, "avgPowerW": null, "avgHeartRateBpm": null},
            ],
            "sweetSpot": {"seconds": 480, "sharePermille": 400},
            "intervals": [
                {"index": 0, "label": "Warm-up", "durationS": 300, "targetW": 150, "avgPowerW": 152, "avgCadenceRpm": 85, "avgHeartRateBpm": 118},
                {"index": 1, "label": "Sweet Spot 1", "durationS": 600, "targetW": 180, "avgPowerW": 181, "avgCadenceRpm": 89, "avgHeartRateBpm": 148},
            ],
            "graph": {
                "points": [
                    {"tMs": 0, "powerW": 148, "heartRateBpm": 96},
                    {"tMs": 1_200_000, "powerW": 412, "heartRateBpm": 168},
                ],
                "minPowerW": 148,
                "maxPowerW": 412,
                "minHeartRateBpm": 96,
                "maxHeartRateBpm": 168,
            },
            "devices": [
                {
                    "id": "ble:aa:bb:cc:dd:ee:ff",
                    "name": "Wahoo Kickr",
                    "role": "control",
                    "state": "ready",
                    "control": true,
                    "simulation": true,
                    "resistance": true,
                    "power": true,
                    "cadence": true,
                    "heartRate": false,
                    "speed": false,
                    "missingCharacteristics": [],
                    "readOnlyReason": null,
                    "contention": null,
                    "connectionLimit": null,
                    "ready": true,
                },
                {
                    "id": "ble:11:22:33:44:55:66",
                    "name": "Polar H10",
                    "role": "heartRate",
                    "state": "ready",
                    "control": false,
                    "simulation": false,
                    "resistance": false,
                    "power": false,
                    "cadence": false,
                    "heartRate": true,
                    "speed": false,
                    "missingCharacteristics": [],
                    "readOnlyReason": null,
                    "contention": null,
                    "connectionLimit": null,
                    "ready": true,
                },
            ],
            "sync": [
                {
                    "destination": "Intervals.icu",
                    "state": "notConfigured",
                    "nextAttemptAtEpochMs": null,
                },
            ],
            "uploads": [],
            "workoutName": "Sweet Spot 60",
            "baseFtpW": 225,
            "startScaleN": 0,
            "stepCount": 0,
            "effectiveFtpW": 225,
            "maxHrBpm": 185,
            "maxHrSource": "measured",
            "zoneModel": "zone model Z1–Z7 v1",
            "planChecksum": "fnv1a64:0123456789abcdef",
            "sampleCount": 0,
            "hrZoneTimes": [],
            "powerCurve": [
                {"durationS": 1, "bestPowerW": 412},
                {"durationS": 60, "bestPowerW": 196},
            ],
            "powerCurveMax": [],
        })
    );
}

fn header() -> RideHeader {
    RideHeader::at_start(
        RideId::new("ride-0b0e").unwrap(),
        1_797_444_000_000,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
}

/// WKT-26 / BE-22: a free ride's summary has `freeRide: true`, no zone
/// distribution, no Sweet Spot line and no interval rows — while its stats,
/// graph and devices are still mapped from the raw record.
#[test]
fn a_free_ride_summary_has_no_zones_or_intervals_and_says_so() {
    let record = RideRecord {
        header: header().with_free_ride(),
        interventions: vec![RideIntervention::new(
            Millis::from_millis(60_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        )],
        samples: vec![sb_domain::Sample {
            seq: 1,
            at: Millis::from_millis(1_000),
            source: sb_domain::SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
            power: Some(watts(180)),
            cadence_rpm: Some(90),
            heart_rate_bpm: Some(140),
            speed_kmh: None,
        }],
        gaps: Vec::new(),
        connection_log: Vec::new(),
        plan: None,
    };
    let dto = summary_dto(&summarize_ride(&record, None, true), &[]);
    assert!(dto.free_ride, "the DTO says the ride was a free ride");
    assert!(dto.zones.is_empty(), "no zone distribution on a free ride");
    assert_eq!(dto.sweet_spot, None, "no Sweet Spot line without zones");
    assert!(dto.intervals.is_empty(), "no interval table on a free ride");
    assert_eq!(dto.avg_power_w, Some(180), "the stats are still computed");
    assert_eq!(dto.avg_cadence_rpm, Some(90));
    assert_eq!(dto.avg_heart_rate_bpm, Some(140));
    assert_eq!(dto.duration_ms, 60_000);
    assert_eq!(dto.workout_name, None, "a free ride has no plan name");
    assert_eq!(dto.max_hr_bpm, None);
    assert_eq!(dto.plan_checksum, None, "a free ride has no plan checksum");
    assert_eq!(dto.base_ftp_w, 200, "the header's own base FTP");
    assert_eq!(dto.effective_ftp_w, 200);
    assert!(
        dto.hr_zone_times.is_empty(),
        "Q35 = b: the live summary shows no HR-zone time"
    );
    assert!(
        !dto.graph.points.is_empty(),
        "the graph comes from the record"
    );

    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["freeRide"], true);
    assert_eq!(json["zones"], serde_json::json!([]));
    assert_eq!(json["intervals"], serde_json::json!([]));
    assert!(json["sweetSpot"].is_null());
}

fn one_block_plan() -> sb_domain::Plan {
    let template = WorkoutTemplate::new(
        WorkoutId::new("test-null-summary").unwrap(),
        "One block",
        "One warm-up block.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Warmup,
            label: "Warm-up".into(),
            duration_s: 60,
            target: TargetSpec::Power(sb_domain::Target::PercentFtp(50)),
            cadence_rpm: None,
        })],
    )
    .unwrap();
    build_plan(&template, None).unwrap()
}

#[test]
fn a_ride_without_sources_maps_null_never_zero() {
    let record = RideRecord {
        header: header(),
        interventions: vec![RideIntervention::new(
            Millis::from_millis(60_000),
            0,
            InterventionKind::EndedBy(EndedBy::WorkoutComplete),
        )],
        samples: Vec::new(),
        gaps: Vec::new(),
        connection_log: Vec::new(),
        plan: None,
    };
    let plan = one_block_plan();
    let summary = summarize_ride(&record, Some(&plan), true);
    let dto = summary_dto(&summary, &[]);
    assert_eq!(dto.avg_power_w, None);
    assert_eq!(dto.max_power_w, None);
    assert_eq!(dto.work_kj, None);
    assert_eq!(dto.avg_cadence_rpm, None);
    assert_eq!(dto.avg_heart_rate_bpm, None);
    assert_eq!(dto.sweet_spot, None);
    assert_eq!(dto.zones.len(), 7);
    for row in &dto.zones {
        assert_eq!(row.seconds, 0);
        assert_eq!(row.share_permille, 0);
        assert_eq!(row.avg_power_w, None);
        assert_eq!(row.avg_heart_rate_bpm, None);
    }
    assert!(dto.graph.points.is_empty());
    assert_eq!(dto.graph.min_power_w, None);
    assert_eq!(dto.graph.max_power_w, None);
    assert_eq!(dto.graph.min_heart_rate_bpm, None);
    assert_eq!(dto.graph.max_heart_rate_bpm, None);
    assert!(dto.devices.is_empty());
    // The planned block still shows its target; its averages are absent.
    assert_eq!(dto.intervals.len(), 1);
    assert_eq!(dto.intervals[0].target_w, 100);
    assert_eq!(dto.intervals[0].avg_power_w, None);
    assert_eq!(dto.intervals[0].avg_cadence_rpm, None);
    assert_eq!(dto.intervals[0].avg_heart_rate_bpm, None);
    assert_eq!(dto.duration_ms, 60_000);
    assert_eq!(
        dto.ended_at_epoch_ms - dto.started_at_epoch_ms,
        dto.duration_ms
    );
    assert_eq!(dto.workout_name.as_deref(), Some("One block"));
    assert_eq!(dto.base_ftp_w, 200);
    assert_eq!(dto.start_scale_n, 0);
    assert_eq!(dto.step_count, 0);
    assert_eq!(dto.effective_ftp_w, 200);
    assert_eq!(dto.max_hr_bpm, None);
    assert_eq!(dto.zone_model, sb_domain::ZONE_MODEL);
    assert_eq!(dto.plan_checksum, None);
    assert!(dto.hr_zone_times.is_empty());

    let json = serde_json::to_value(dto).unwrap();
    for field in [
        "avgPowerW",
        "maxPowerW",
        "workKj",
        "avgCadenceRpm",
        "avgHeartRateBpm",
        "sweetSpot",
        "minPowerW",
    ] {
        match field {
            "minPowerW" => assert!(json["graph"][field].is_null()),
            "sweetSpot" => assert!(json[field].is_null()),
            _ => assert!(json[field].is_null(), "{field} is null, never zero"),
        }
    }
    assert_eq!(
        json["sync"],
        serde_json::json!([{
        "destination": "Intervals.icu",
        "state": "notConfigured",
        "nextAttemptAtEpochMs": null
        }])
    );
    assert_eq!(
        json["uploads"],
        serde_json::json!([]),
        "RC-10: nothing is uploaded until an upload row is recorded"
    );
}

/// DATA-13 / ANA-10 (RC-05): the snapshot fields are the ride's own header
/// values — never today's settings. The header below carries 225 W base FTP
/// (the constant default is 200 W) and a 110 % start scale with two steps,
/// so the DTO can only show 225 / 10 / 2 / 252 by reading the ride itself.
#[test]
fn the_snapshot_fields_are_the_ride_s_own_header_values() {
    let mut ride_header = RideHeader::at_start(
        RideId::new("ride-225").unwrap(),
        1_797_444_000_000,
        watts(225),
        10,
        ControlMode::Erg,
        StartModeSource::Carried,
    );
    ride_header.step_count = 2;
    ride_header.effective_ftp_w = watts(252); // 225 W × 112 %
    ride_header.max_hr_bpm = Some(185);
    ride_header.plan_checksum = Some(PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap());
    let plan = one_block_plan();
    let record = RideRecord {
        header: ride_header,
        interventions: vec![RideIntervention::new(
            Millis::from_millis(60_000),
            0,
            InterventionKind::EndedBy(EndedBy::WorkoutComplete),
        )],
        samples: Vec::new(),
        gaps: Vec::new(),
        connection_log: Vec::new(),
        plan: None,
    };

    let dto = summary_dto(&summarize_ride(&record, Some(&plan), true), &[]);
    assert_eq!(dto.workout_name.as_deref(), Some("One block"));
    assert_eq!(dto.base_ftp_w, 225);
    assert_eq!(dto.start_scale_n, 10);
    assert_eq!(dto.step_count, 2);
    assert_eq!(dto.effective_ftp_w, 252);
    assert_eq!(dto.max_hr_bpm, Some(185));
    assert_eq!(
        dto.max_hr_source, None,
        "an older header with no source word maps null, never an invented word"
    );
    assert_eq!(dto.zone_model, sb_domain::ZONE_MODEL);
    assert_eq!(
        dto.plan_checksum.as_deref(),
        Some("fnv1a64:0123456789abcdef")
    );
    assert!(
        dto.hr_zone_times.is_empty(),
        "Q35 = b: the live summary shows no HR-zone time"
    );
    // The ride's snapshot is not the athlete default: FTP_DEFAULT_W is 200.
    assert_eq!(sb_domain::FTP_DEFAULT_W, 200);
    assert_ne!(dto.base_ftp_w, sb_domain::FTP_DEFAULT_W);

    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["workoutName"], "One block");
    assert_eq!(json["baseFtpW"], 225);
    assert_eq!(json["startScaleN"], 10);
    assert_eq!(json["stepCount"], 2);
    assert_eq!(json["effectiveFtpW"], 252);
    assert_eq!(json["maxHrBpm"], 185);
    assert_eq!(json["hrZoneTimes"], serde_json::json!([]));
}

/// DATA-15 (issue 788): the all-workouts Max curve maps with the same point
/// shape as the ride's own curve, and an absent Max is an empty list, never
/// `null`.
#[test]
fn data_15_the_max_curve_maps_like_the_ride_curve_and_empty_maps_to_empty() {
    let summary = full_summary();
    let max = vec![
        PowerCurvePoint {
            duration_s: 1,
            best_power_w: watts(440),
        },
        PowerCurvePoint {
            duration_s: 3_600,
            best_power_w: watts(199),
        },
        PowerCurvePoint {
            duration_s: 21_600,
            best_power_w: watts(160),
        },
    ];
    let dto = summary_dto(&summary, &max);
    assert_eq!(
        dto.power_curve.len(),
        2,
        "the ride's own curve is unchanged"
    );
    assert_eq!(dto.power_curve[0].duration_s, 1);
    assert_eq!(dto.power_curve[0].best_power_w, 412);
    assert_eq!(
        dto.power_curve_max,
        vec![
            sb_ipc::PowerCurvePointDto {
                duration_s: 1,
                best_power_w: 440,
            },
            sb_ipc::PowerCurvePointDto {
                duration_s: 3_600,
                best_power_w: 199,
            },
            sb_ipc::PowerCurvePointDto {
                duration_s: 21_600,
                best_power_w: 160,
            },
        ],
        "the Max curve maps one-to-one to the wire point shape, in order"
    );
    assert!(
        summary_dto(&summary, &[]).power_curve_max.is_empty(),
        "no counted ride with power => an empty list, never null"
    );
}
