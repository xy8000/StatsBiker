//! RC-03 — the summary read contract: golden JSON per new type, the null /
//! never-zero rule, the seven-zone model and the negative contract (no load,
//! no NP/IF/TSS, no gap list).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{
    DeviceLineDto, GraphPointDto, HrZoneTimeDto, PowerCurvePointDto, RideGraphDto, RideUploadDto,
    SummaryDto, SummaryIntervalDto, SweetSpotDto, SyncStateDto, ZoneShareDto,
};

const ZONE_SHARE_GOLDEN: &str = include_str!("golden/zone_share_dto.json");
const SWEET_SPOT_GOLDEN: &str = include_str!("golden/sweet_spot_dto.json");
const SUMMARY_INTERVAL_GOLDEN: &str = include_str!("golden/summary_interval_dto.json");
const GRAPH_POINT_GOLDEN: &str = include_str!("golden/graph_point_dto.json");
const RIDE_GRAPH_GOLDEN: &str = include_str!("golden/ride_graph_dto.json");
const SYNC_STATE_GOLDEN: &str = include_str!("golden/sync_state_dto.json");
const POWER_CURVE_POINT_GOLDEN: &str = include_str!("golden/power_curve_point_dto.json");
const SUMMARY_GOLDEN: &str = include_str!("golden/summary_dto.json");

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

fn sorted_keys(value: &serde_json::Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(|key| key.as_str())
        .collect();
    keys.sort_unstable();
    keys
}

fn zone_slice(
    zone: &'static str,
    name: &str,
    seconds: u32,
    share_permille: u32,
    avg_power_w: Option<u16>,
    avg_heart_rate_bpm: Option<u16>,
) -> ZoneShareDto {
    ZoneShareDto {
        zone,
        name: name.to_owned(),
        seconds,
        share_permille,
        avg_power_w,
        avg_heart_rate_bpm,
    }
}

/// The seven zones of ANA-11 in Z1→Z7 order, as a 20-minute ride would show
/// them: 60 s recovery, 300 s endurance, 540 s tempo, 240 s threshold, 60 s
/// VO₂max, nothing in Z6/Z7 — 1 200 s and 1 000 per-mille in total. Each
/// entered zone carries its own mean power and heart rate; the two zones the
/// ride never entered carry `None` on both, never 0.
fn zones() -> Vec<ZoneShareDto> {
    vec![
        zone_slice("z1", "Active recovery", 60, 50, Some(122), Some(112)),
        zone_slice("z2", "Endurance", 300, 250, Some(172), Some(138)),
        zone_slice("z3", "Tempo", 540, 450, Some(186), Some(148)),
        zone_slice("z4", "Threshold", 240, 200, Some(202), Some(155)),
        zone_slice("z5", "VO₂max", 60, 50, Some(214), Some(162)),
        zone_slice("z6", "Anaerobic", 0, 0, None, None),
        zone_slice("z7", "Neuromuscular", 0, 0, None, None),
    ]
}

fn trainer_line() -> DeviceLineDto {
    DeviceLineDto {
        id: "ble:aa:bb:cc:dd:ee:ff".into(),
        name: "Wahoo Kickr".into(),
        role: "control",
        state: "ready",
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        heart_rate: false,
        speed: false,
        missing_characteristics: Vec::new(),
        read_only_reason: None,
        contention: None,
        connection_limit: None,
        ready: true,
    }
}

fn strap_line() -> DeviceLineDto {
    DeviceLineDto {
        id: "ble:11:22:33:44:55:66".into(),
        name: "Polar H10".into(),
        role: "heartRate",
        state: "ready",
        control: false,
        simulation: false,
        resistance: false,
        power: false,
        cadence: false,
        heart_rate: true,
        speed: false,
        missing_characteristics: Vec::new(),
        read_only_reason: None,
        contention: None,
        connection_limit: None,
        ready: true,
    }
}

fn intervals() -> Vec<SummaryIntervalDto> {
    vec![
        SummaryIntervalDto {
            index: 0,
            label: "Warm-up".into(),
            duration_s: 300,
            target_w: 150,
            avg_power_w: Some(152),
            avg_cadence_rpm: Some(85),
            avg_heart_rate_bpm: Some(118),
        },
        SummaryIntervalDto {
            index: 1,
            label: "Sweet Spot 1".into(),
            duration_s: 600,
            target_w: 180,
            avg_power_w: Some(181),
            avg_cadence_rpm: Some(89),
            avg_heart_rate_bpm: Some(148),
        },
        SummaryIntervalDto {
            index: 2,
            label: "Cool-down".into(),
            duration_s: 300,
            target_w: 110,
            avg_power_w: Some(109),
            avg_cadence_rpm: Some(82),
            avg_heart_rate_bpm: Some(121),
        },
    ]
}

fn points() -> Vec<GraphPointDto> {
    vec![
        GraphPointDto {
            t_ms: 0,
            power_w: Some(148),
            heart_rate_bpm: Some(96),
        },
        GraphPointDto {
            t_ms: 300_000,
            power_w: Some(181),
            heart_rate_bpm: Some(132),
        },
        GraphPointDto {
            t_ms: 600_000,
            power_w: Some(412),
            heart_rate_bpm: Some(168),
        },
        GraphPointDto {
            t_ms: 1_200_000,
            power_w: Some(109),
            heart_rate_bpm: Some(121),
        },
    ]
}

fn graph() -> RideGraphDto {
    RideGraphDto {
        points: points(),
        min_power_w: Some(109),
        max_power_w: Some(412),
        min_heart_rate_bpm: Some(96),
        max_heart_rate_bpm: Some(168),
    }
}

/// The five HR-zone time bands of Q35 = b for the ride's own max HR 185:
/// 50–60 / 60–70 / 70–80 / 80–90 / 90–100 % of 185 bpm, with the time the
/// resolved heart-rate series spent in each band (the first 60 s of the
/// 20-minute ride were below 50 % and belong to no band) and each band's
/// per-mille share of the 19:00 total (`105 + 263 + 368 + 211 + 53 = 1 000`).
fn hr_zone_times() -> Vec<HrZoneTimeDto> {
    vec![
        HrZoneTimeDto {
            index: 1,
            low_percent: 50,
            high_percent: 60,
            low_bpm: 93,
            high_bpm: 111,
            duration_ms: 120_000,
            share_permille: 105,
        },
        HrZoneTimeDto {
            index: 2,
            low_percent: 60,
            high_percent: 70,
            low_bpm: 111,
            high_bpm: 130,
            duration_ms: 300_000,
            share_permille: 263,
        },
        HrZoneTimeDto {
            index: 3,
            low_percent: 70,
            high_percent: 80,
            low_bpm: 130,
            high_bpm: 148,
            duration_ms: 420_000,
            share_permille: 368,
        },
        HrZoneTimeDto {
            index: 4,
            low_percent: 80,
            high_percent: 90,
            low_bpm: 148,
            high_bpm: 167,
            duration_ms: 240_000,
            share_permille: 211,
        },
        HrZoneTimeDto {
            index: 5,
            low_percent: 90,
            high_percent: 100,
            low_bpm: 167,
            high_bpm: 185,
            duration_ms: 60_000,
            share_permille: 53,
        },
    ]
}

/// DATA-15: the 20-minute ride's single-ride power curve — the standard
/// durations the ride covers, best average power in watts.
fn power_curve_points() -> Vec<PowerCurvePointDto> {
    vec![
        PowerCurvePointDto {
            duration_s: 1,
            best_power_w: 412,
        },
        PowerCurvePointDto {
            duration_s: 5,
            best_power_w: 380,
        },
        PowerCurvePointDto {
            duration_s: 60,
            best_power_w: 210,
        },
        PowerCurvePointDto {
            duration_s: 1_200,
            best_power_w: 196,
        },
    ]
}

/// DATA-15 (issue 788): the all-workouts Max curve over every counted ride
/// of the store — higher than the ride's own curve at shared durations and
/// running to the 6 h end of the ladder.
fn power_curve_max_points() -> Vec<PowerCurvePointDto> {
    vec![
        PowerCurvePointDto {
            duration_s: 1,
            best_power_w: 440,
        },
        PowerCurvePointDto {
            duration_s: 5,
            best_power_w: 400,
        },
        PowerCurvePointDto {
            duration_s: 60,
            best_power_w: 230,
        },
        PowerCurvePointDto {
            duration_s: 1_200,
            best_power_w: 210,
        },
        PowerCurvePointDto {
            duration_s: 21_600,
            best_power_w: 160,
        },
    ]
}

/// A 20-minute ride with a trainer and a strap, 2026-12-16 18:00–18:20 UTC.
fn summary() -> SummaryDto {
    SummaryDto {
        ride_id: "ride-7f3a".into(),
        started_at_epoch_ms: 1_797_444_000_000,
        ended_at_epoch_ms: 1_797_445_200_000,
        duration_ms: 1_200_000,
        finalised: true,
        free_ride: false,
        avg_power_w: Some(196),
        max_power_w: Some(412),
        work_kj: Some(235),
        avg_cadence_rpm: Some(88),
        avg_heart_rate_bpm: Some(142),
        zones: zones(),
        sweet_spot: Some(SweetSpotDto {
            seconds: 480,
            share_permille: 400,
        }),
        intervals: intervals(),
        graph: graph(),
        devices: vec![trainer_line(), strap_line()],
        sync: vec![SyncStateDto {
            destination: "Intervals.icu".into(),
            state: "notConfigured",
            next_attempt_at_epoch_ms: None,
        }],
        uploads: Vec::new(),
        workout_name: Some("Sweet Spot 60".into()),
        base_ftp_w: 225,
        start_scale_n: 0,
        step_count: 0,
        effective_ftp_w: 225,
        max_hr_bpm: Some(185),
        max_hr_source: Some("measured"),
        zone_model: "zone model Z1–Z7 v1".into(),
        plan_checksum: Some("fnv1a64:0123456789abcdef".into()),
        // 1 Hz resolved export series of the 20-minute ride; the raw log of
        // its two devices holds twice as many rows.
        sample_count: 1_200,
        hr_zone_times: hr_zone_times(),
        power_curve: power_curve_points(),
        power_curve_max: power_curve_max_points(),
    }
}

/// A free ride with no power, cadence or heart-rate source at all: every
/// statistic is `null`, never a zero (WKT-23, LIVE-01).
fn summary_without_sources() -> SummaryDto {
    SummaryDto {
        ride_id: "ride-0b0e".into(),
        started_at_epoch_ms: 1_797_444_000_000,
        ended_at_epoch_ms: 1_797_444_060_000,
        duration_ms: 60_000,
        finalised: true,
        free_ride: false,
        avg_power_w: None,
        max_power_w: None,
        work_kj: None,
        avg_cadence_rpm: None,
        avg_heart_rate_bpm: None,
        zones: [
            ("z1", "Active recovery"),
            ("z2", "Endurance"),
            ("z3", "Tempo"),
            ("z4", "Threshold"),
            ("z5", "VO₂max"),
            ("z6", "Anaerobic"),
            ("z7", "Neuromuscular"),
        ]
        .iter()
        .map(|&(zone, name)| zone_slice(zone, name, 0, 0, None, None))
        .collect(),
        sweet_spot: None,
        intervals: Vec::new(),
        graph: RideGraphDto {
            points: vec![GraphPointDto {
                t_ms: 0,
                power_w: None,
                heart_rate_bpm: None,
            }],
            min_power_w: None,
            max_power_w: None,
            min_heart_rate_bpm: None,
            max_heart_rate_bpm: None,
        },
        devices: Vec::new(),
        sync: vec![SyncStateDto {
            destination: "Intervals.icu".into(),
            state: "notConfigured",
            next_attempt_at_epoch_ms: None,
        }],
        uploads: Vec::new(),
        workout_name: None,
        base_ftp_w: 200,
        start_scale_n: 0,
        step_count: 0,
        effective_ftp_w: 200,
        max_hr_bpm: None,
        max_hr_source: None,
        zone_model: "zone model Z1–Z7 v1".into(),
        plan_checksum: None,
        sample_count: 0,
        hr_zone_times: Vec::new(),
        power_curve: Vec::new(),
        power_curve_max: Vec::new(),
    }
}

// --- golden JSON per type ---------------------------------------------------

#[test]
fn zone_share_dto_golden() {
    let slice = zones().swap_remove(1);
    assert_golden(serde_json::to_value(slice).unwrap(), ZONE_SHARE_GOLDEN);
}

#[test]
fn sweet_spot_dto_golden() {
    let sweet_spot = SweetSpotDto {
        seconds: 480,
        share_permille: 400,
    };
    assert_golden(serde_json::to_value(sweet_spot).unwrap(), SWEET_SPOT_GOLDEN);
}

#[test]
fn summary_interval_dto_golden() {
    let row = intervals().swap_remove(1);
    assert_golden(serde_json::to_value(row).unwrap(), SUMMARY_INTERVAL_GOLDEN);
}

#[test]
fn graph_point_dto_golden() {
    let point = points().swap_remove(2);
    assert_golden(serde_json::to_value(point).unwrap(), GRAPH_POINT_GOLDEN);
}

#[test]
fn ride_graph_dto_golden() {
    assert_golden(serde_json::to_value(graph()).unwrap(), RIDE_GRAPH_GOLDEN);
}

#[test]
fn sync_state_dto_golden() {
    let row = SyncStateDto {
        destination: "Intervals.icu".into(),
        state: "notConfigured",
        next_attempt_at_epoch_ms: None,
    };
    assert_golden(serde_json::to_value(row).unwrap(), SYNC_STATE_GOLDEN);
}

#[test]
fn power_curve_point_dto_golden() {
    assert_golden(
        serde_json::to_value(power_curve_points().swap_remove(0)).unwrap(),
        POWER_CURVE_POINT_GOLDEN,
    );
}

#[test]
fn summary_dto_golden() {
    assert_golden(serde_json::to_value(summary()).unwrap(), SUMMARY_GOLDEN);
}

// --- the summary shape: every field of the card and nothing else ------------

#[test]
fn summary_carries_every_contract_field_and_nothing_else() {
    let json = serde_json::to_value(summary()).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "avgCadenceRpm",
            "avgHeartRateBpm",
            "avgPowerW",
            "baseFtpW",
            "devices",
            "durationMs",
            "effectiveFtpW",
            "endedAtEpochMs",
            "finalised",
            "freeRide",
            "graph",
            "hrZoneTimes",
            "intervals",
            "maxHrBpm",
            "maxHrSource",
            "maxPowerW",
            "planChecksum",
            "powerCurve",
            "powerCurveMax",
            "rideId",
            "sampleCount",
            "startScaleN",
            "startedAtEpochMs",
            "stepCount",
            "sweetSpot",
            "sync",
            "uploads",
            "workKj",
            "workoutName",
            "zoneModel",
            "zones",
        ]
    );
}

#[test]
fn the_duration_is_the_ride_s_end_minus_its_start() {
    let json = serde_json::to_value(summary()).unwrap();
    let started = json["startedAtEpochMs"].as_i64().unwrap();
    let ended = json["endedAtEpochMs"].as_i64().unwrap();
    let duration = json["durationMs"].as_i64().unwrap();
    assert_eq!(duration, ended - started);
}

#[test]
fn an_unfinalised_ride_says_so_and_still_carries_its_figures() {
    let mut dto = summary();
    dto.finalised = false;
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["finalised"], false);
    // PLT-16: finalisation gates `Done` and `Quit` on the screen; it changes
    // nothing about the ride's own figures.
    assert_eq!(json["durationMs"], 1_200_000);
    assert_eq!(json["avgPowerW"], 196);
}

// --- N.A. is null, never zero ------------------------------------------------

#[test]
fn a_ride_without_sources_is_null_never_zero() {
    let dto = summary_without_sources();
    let json = serde_json::to_value(&dto).unwrap();
    for field in [
        "avgPowerW",
        "maxPowerW",
        "workKj",
        "avgCadenceRpm",
        "avgHeartRateBpm",
    ] {
        assert!(
            json.get(field).is_some(),
            "{field} is part of the contract even when absent"
        );
        assert!(json[field].is_null(), "{field} is null, not zero (WKT-23)");
    }
    // The graph's ranges are absent too — the screen draws no trace and axes
    // over nothing rather than over a fabricated zero.
    assert!(json["graph"]["minPowerW"].is_null());
    assert!(json["graph"]["maxPowerW"].is_null());
    assert!(json["graph"]["minHeartRateBpm"].is_null());
    assert!(json["graph"]["maxHeartRateBpm"].is_null());
    for point in json["graph"]["points"].as_array().unwrap() {
        assert!(point["powerW"].is_null());
        assert!(point["heartRateBpm"].is_null());
    }
    // No intervals on a free ride, and no devices used.
    assert_eq!(json["intervals"], serde_json::json!([]));
    assert_eq!(json["devices"], serde_json::json!([]));
}

#[test]
fn a_ride_without_power_has_no_zone_classification_but_keeps_the_seven_zones() {
    let json = serde_json::to_value(summary_without_sources()).unwrap();
    let rows = json["zones"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        7,
        "the seven zones are always a row of the table"
    );
    for row in rows {
        assert_eq!(row["seconds"], 0);
        assert_eq!(row["sharePermille"], 0);
        // No power or heart-rate source: no zone carries an average — null,
        // never 0 (the RC-03 null rule applies per zone and per source).
        assert!(row["avgPowerW"].is_null());
        assert!(row["avgHeartRateBpm"].is_null());
    }
    // Nothing was classified, so there is no "of which" line at all — not a
    // zero line dressing up an absent measurement.
    assert!(json.get("sweetSpot").is_some());
    assert!(json["sweetSpot"].is_null());
}

#[test]
fn interval_averages_are_null_when_their_source_was_absent() {
    let mut dto = summary();
    for row in &mut dto.intervals {
        row.avg_cadence_rpm = None;
        row.avg_heart_rate_bpm = None;
    }
    let json = serde_json::to_value(&dto).unwrap();
    for row in json["intervals"].as_array().unwrap() {
        assert!(row["avgCadenceRpm"].is_null());
        assert!(row["avgHeartRateBpm"].is_null());
        // The planned target and the power average stay numbers.
        assert!(row["targetW"].is_number());
        assert!(row["avgPowerW"].is_number());
    }
}

#[test]
fn a_ride_with_no_heart_rate_draws_the_power_trace_only() {
    let mut dto = summary();
    for point in &mut dto.graph.points {
        point.heart_rate_bpm = None;
    }
    dto.graph.min_heart_rate_bpm = None;
    dto.graph.max_heart_rate_bpm = None;
    dto.avg_heart_rate_bpm = None;
    for row in &mut dto.intervals {
        row.avg_heart_rate_bpm = None;
    }
    for row in &mut dto.zones {
        row.avg_heart_rate_bpm = None;
    }
    let json = serde_json::to_value(&dto).unwrap();
    assert!(json["graph"]["minHeartRateBpm"].is_null());
    assert!(json["graph"]["maxHeartRateBpm"].is_null());
    assert!(json["zones"][0]["avgHeartRateBpm"].is_null());
    assert_eq!(json["zones"][0]["avgPowerW"], 122);
    assert!(
        json["graph"]["points"]
            .as_array()
            .unwrap()
            .iter()
            .all(|point| point["heartRateBpm"].is_null())
    );
    // The power trace is untouched by the missing strap.
    assert!(
        json["graph"]["points"]
            .as_array()
            .unwrap()
            .iter()
            .all(|point| point["powerW"].is_number())
    );
    assert_eq!(json["graph"]["minPowerW"], 109);
    assert_eq!(json["graph"]["maxPowerW"], 412);
    assert!(json["avgHeartRateBpm"].is_null());
}

// --- zones and Sweet Spot (ANA-11, WKT-23) -----------------------------------

#[test]
fn the_seven_zones_are_listed_in_z1_to_z7_order_and_add_up() {
    let json = serde_json::to_value(summary()).unwrap();
    let rows = json["zones"].as_array().unwrap();
    assert_eq!(rows.len(), 7);
    let words = ["z1", "z2", "z3", "z4", "z5", "z6", "z7"];
    let names = [
        "Active recovery",
        "Endurance",
        "Tempo",
        "Threshold",
        "VO₂max",
        "Anaerobic",
        "Neuromuscular",
    ];
    for (i, (word, name)) in words.iter().zip(names).enumerate() {
        assert_eq!(rows[i]["zone"], *word);
        assert_eq!(rows[i]["name"], name);
    }

    // The distribution covers the whole ride — warm-up and cool-down
    // included — and its shares add up to the whole.
    let seconds: u64 = rows
        .iter()
        .map(|row| row["seconds"].as_u64().unwrap())
        .sum();
    assert_eq!(seconds * 1000, json["durationMs"].as_u64().unwrap());
    let shares: u64 = rows
        .iter()
        .map(|row| row["sharePermille"].as_u64().unwrap())
        .sum();
    assert_eq!(shares, 1000);

    // A zone with no time is still a row of the table (NFR-23: the number
    // and the name carry the reading, never the colour alone).
    assert_eq!(rows[5]["seconds"], 0);
    assert_eq!(rows[6]["seconds"], 0);
}

#[test]
fn each_zone_carries_its_own_mean_power_and_heart_rate() {
    let json = serde_json::to_value(summary()).unwrap();
    let rows = json["zones"].as_array().unwrap();
    assert_eq!(
        sorted_keys(&rows[0]),
        [
            "avgHeartRateBpm",
            "avgPowerW",
            "name",
            "seconds",
            "sharePermille",
            "zone"
        ]
    );
    let expected = [
        (122u64, 112u64),
        (172, 138),
        (186, 148),
        (202, 155),
        (214, 162),
    ];
    for (row, (power, hr)) in rows.iter().zip(expected) {
        assert_eq!(row["avgPowerW"].as_u64().unwrap(), power);
        assert_eq!(row["avgHeartRateBpm"].as_u64().unwrap(), hr);
    }
    // A zone the ride never entered holds no samples: `null` on both, never
    // 0 — the ride had a power meter and a strap, the zone had no time.
    for row in &rows[5..] {
        assert_eq!(row["seconds"], 0);
        assert!(row["avgPowerW"].is_null());
        assert!(row["avgHeartRateBpm"].is_null());
    }
}

#[test]
fn a_missing_source_leaves_only_its_own_zone_average_null() {
    let mut dto = summary();
    for row in &mut dto.zones {
        row.avg_heart_rate_bpm = None;
    }
    let json = serde_json::to_value(&dto).unwrap();
    let rows = json["zones"].as_array().unwrap();
    for row in &rows[..5] {
        // The power meter still feeds the zone averages; the missing strap
        // leaves only the heart-rate average null.
        assert!(row["avgPowerW"].is_number());
        assert!(row["avgHeartRateBpm"].is_null());
    }
    assert_eq!(json["avgPowerW"], 196);
}

#[test]
fn sweet_spot_is_an_of_which_figure_never_an_eighth_zone() {
    let json = serde_json::to_value(summary()).unwrap();
    let rows = json["zones"].as_array().unwrap();
    assert_eq!(rows.len(), 7, "SS is a band, not an eighth segment");
    assert!(rows.iter().all(|row| row["zone"] != "ss"));

    let sweet_spot = &json["sweetSpot"];
    assert_eq!(sorted_keys(sweet_spot), ["seconds", "sharePermille"]);
    assert_eq!(sweet_spot["seconds"], 480);
    assert_eq!(sweet_spot["sharePermille"], 400);

    // SS straddles the Z3/Z4 boundary at 90 % FTP: its time fits inside the
    // time those two zones hold.
    let z3 = rows[2]["seconds"].as_u64().unwrap();
    let z4 = rows[3]["seconds"].as_u64().unwrap();
    assert!(sweet_spot["seconds"].as_u64().unwrap() <= z3 + z4);
}

#[test]
fn a_zoned_ride_outside_the_band_reads_a_zero_sweet_spot_line_not_null() {
    let mut dto = summary();
    dto.sweet_spot = Some(SweetSpotDto {
        seconds: 0,
        share_permille: 0,
    });
    let json = serde_json::to_value(&dto).unwrap();
    assert!(json.get("sweetSpot").is_some());
    assert_eq!(json["sweetSpot"]["seconds"], 0);
    assert_eq!(json["sweetSpot"]["sharePermille"], 0);
}

// --- the interval table (WKT-23) --------------------------------------------

#[test]
fn the_interval_table_has_the_six_columns_of_wkt_23_and_no_deviation() {
    let json = serde_json::to_value(summary()).unwrap();
    let rows = json["intervals"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        sorted_keys(&rows[0]),
        [
            "avgCadenceRpm",
            "avgHeartRateBpm",
            "avgPowerW",
            "durationS",
            "index",
            "label",
            "targetW",
        ]
    );
    // WKT-23: no deviation column — the deviation is the gauge's live signal.
    for row in rows {
        for key in row.as_object().unwrap().keys() {
            let key = key.to_ascii_lowercase();
            assert!(!key.contains("deviation"), "WKT-23: {key}");
            assert!(!key.contains("delta"), "WKT-23: {key}");
        }
    }
    // Rows are keyed by index in plan order.
    let indices: Vec<u64> = rows
        .iter()
        .map(|row| row["index"].as_u64().unwrap())
        .collect();
    assert_eq!(indices, [0, 1, 2]);
}

// --- the ride graph (WKT-23, Q25 = a) ----------------------------------------

#[test]
fn the_graph_carries_ride_time_power_and_heart_rate_and_no_cadence_trace() {
    let json = serde_json::to_value(summary()).unwrap();
    let graph = &json["graph"];
    assert_eq!(
        sorted_keys(graph),
        [
            "maxHeartRateBpm",
            "maxPowerW",
            "minHeartRateBpm",
            "minPowerW",
            "points"
        ]
    );
    let rows = graph["points"].as_array().unwrap();
    assert_eq!(sorted_keys(&rows[0]), ["heartRateBpm", "powerW", "tMs"]);
    // LIVE-10: cadence is a number in the stats strip, never a chart trace.
    for row in rows {
        assert!(row.get("cadenceRpm").is_none());
    }

    // `tMs` is ride-relative: the ride starts at 0 and ends inside `durationMs`.
    assert_eq!(rows[0]["tMs"], 0);
    let last = rows.last().unwrap()["tMs"].as_i64().unwrap();
    assert!(last <= json["durationMs"].as_i64().unwrap());

    // The axis ranges are the observed extremes of the trace they accompany.
    let powers: Vec<u64> = rows
        .iter()
        .map(|row| row["powerW"].as_u64().unwrap())
        .collect();
    assert_eq!(
        graph["minPowerW"].as_u64().unwrap(),
        *powers.iter().min().unwrap()
    );
    assert_eq!(
        graph["maxPowerW"].as_u64().unwrap(),
        *powers.iter().max().unwrap()
    );
    let heart_rates: Vec<u64> = rows
        .iter()
        .map(|row| row["heartRateBpm"].as_u64().unwrap())
        .collect();
    assert_eq!(
        graph["minHeartRateBpm"].as_u64().unwrap(),
        *heart_rates.iter().min().unwrap()
    );
    assert_eq!(
        graph["maxHeartRateBpm"].as_u64().unwrap(),
        *heart_rates.iter().max().unwrap()
    );
}

// --- devices used and the sync row (WKT-23, Q25 = a) -------------------------

#[test]
fn the_summary_lists_the_devices_used_as_device_lines() {
    let json = serde_json::to_value(summary()).unwrap();
    let devices = json["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 2);
    assert_eq!(devices[0]["name"], "Wahoo Kickr");
    assert_eq!(devices[0]["role"], "control");
    assert_eq!(devices[1]["name"], "Polar H10");
    assert_eq!(devices[1]["role"], "heartRate");
    // The same DeviceLineDto the home screen and the pre-ride check carry
    // (RC-01): no summary-only copy of the device line.
    assert_eq!(
        sorted_keys(&devices[0]),
        [
            "cadence",
            "connectionLimit",
            "contention",
            "control",
            "heartRate",
            "id",
            "missingCharacteristics",
            "name",
            "power",
            "readOnlyReason",
            "ready",
            "resistance",
            "role",
            "simulation",
            "speed",
            "state",
        ]
    );
}

#[test]
fn every_destination_is_not_configured_never_an_error() {
    let json = serde_json::to_value(summary()).unwrap();
    let sync = json["sync"].as_array().unwrap();
    assert!(!sync.is_empty(), "the sync row renders for v0.1");
    for row in sync {
        assert_eq!(
            sorted_keys(row),
            ["destination", "nextAttemptAtEpochMs", "state"]
        );
        // WKT-23: a destination that was never configured shows as not
        // configured, never as an error.
        assert_eq!(row["state"], "notConfigured");
        assert!(row["nextAttemptAtEpochMs"].is_null());
        assert!(row["destination"].as_str().is_some_and(|d| !d.is_empty()));
    }
}

#[test]
fn uploads_is_empty_until_an_upload_lands_and_carries_the_four_facts_after() {
    // RC-10: `uploads` is empty until uploaded — nothing queued or attempted
    // by default.
    let empty = serde_json::to_value(summary()).unwrap();
    assert_eq!(empty["uploads"], serde_json::json!([]));

    let mut uploaded = summary();
    uploaded.uploads.push(RideUploadDto {
        destination: "intervals",
        external_id: "statsbiker:ride-7f3a".into(),
        remote_id: Some("i12345678".into()),
        uploaded_at_epoch_ms: Some(1_797_445_260_000),
    });
    let json = serde_json::to_value(&uploaded).unwrap();
    let rows = json["uploads"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "one row per destination");
    assert_eq!(
        sorted_keys(&rows[0]),
        ["destination", "externalId", "remoteId", "uploadedAtEpochMs"],
        "RC-10: no state word, no load/NP/IF/TSS figure and no credential"
    );
    assert_eq!(rows[0]["destination"], "intervals");
    assert_eq!(rows[0]["externalId"], "statsbiker:ride-7f3a");
    assert_eq!(rows[0]["remoteId"], "i12345678");
    assert_eq!(rows[0]["uploadedAtEpochMs"], 1_797_445_260_000_i64);
}

// --- enum-like fields use the card's words ----------------------------------

#[test]
fn enum_like_fields_use_the_cards_words() {
    // zones[].zone: z1 … z7 (ANA-11).
    for zone in ["z1", "z2", "z3", "z4", "z5", "z6", "z7"] {
        let slice = ZoneShareDto {
            zone,
            name: "Zone".into(),
            seconds: 1,
            share_permille: 1,
            avg_power_w: Some(120),
            avg_heart_rate_bpm: Some(130),
        };
        assert_eq!(serde_json::to_value(slice).unwrap()["zone"], zone);
    }

    // sync[].state: `notConfigured` is the default of an unconfigured
    // destination; RC-11 extends the list to the six destination words.
    let row = SyncStateDto {
        destination: "Intervals.icu".into(),
        state: "notConfigured",
        next_attempt_at_epoch_ms: None,
    };
    assert_eq!(serde_json::to_value(row).unwrap()["state"], "notConfigured");
}

// --- Q18 = a, DATA-14, WKT-23: what the summary must not carry --------------

fn collect_keys<'a>(value: &'a serde_json::Value, keys: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, inner) in map {
                keys.push(key.as_str());
                collect_keys(inner, keys);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_keys(item, keys);
            }
        }
        _ => {}
    }
}

#[test]
fn sample_count_is_the_resolved_export_series_length_not_the_raw_rows() {
    // The summary's `sampleCount` is the resolved export series length (RC-05,
    // BE-31): a 1 Hz 20-minute ride is 1 200 samples even when its raw log
    // holds one row per device per second. It is a count of the series, not
    // a duration and not the raw multi-source row count.
    let json = serde_json::to_value(summary()).unwrap();
    assert_eq!(json["sampleCount"], 1_200);
    assert_eq!(json["durationMs"], 1_200_000);
    assert_eq!(json["sampleCount"].as_u64().unwrap() * 1_000, 1_200_000);
}

#[test]
fn a_ride_without_a_max_hr_carries_an_empty_hr_zone_time_list() {
    let json = serde_json::to_value(summary_without_sources()).unwrap();
    assert!(json["maxHrBpm"].is_null());
    assert!(json["maxHrSource"].is_null());
    assert_eq!(json["hrZoneTimes"], serde_json::json!([]));
    assert!(json["workoutName"].is_null());
    assert!(json["planChecksum"].is_null());
    assert_eq!(json["sampleCount"], 0);
}

/// DATA-15: a ride that recorded no power carries no power curve — an empty
/// list, never a zero point; a ride with power carries the curve in seconds
/// and watts under the stable wire names.
#[test]
fn data_15_a_ride_without_power_carries_no_power_curve() {
    let json = serde_json::to_value(summary_without_sources()).unwrap();
    assert_eq!(
        json["powerCurve"],
        serde_json::json!([]),
        "no power source => an empty curve, never zero points"
    );

    let json = serde_json::to_value(summary()).unwrap();
    let curve = json["powerCurve"].as_array().expect("an array of points");
    assert_eq!(curve.len(), 4);
    assert_eq!(sorted_keys(&curve[0]), ["bestPowerW", "durationS"]);
    assert_eq!(curve[0]["durationS"], 1);
    assert_eq!(curve[0]["bestPowerW"], 412);
    assert_eq!(curve[3]["durationS"], 1_200);
    assert_eq!(curve[3]["bestPowerW"], 196);
}

#[test]
fn the_summary_carries_no_load_no_np_if_tss_and_no_gap_list() {
    let json = serde_json::to_value(summary()).unwrap();
    let mut keys = Vec::new();
    collect_keys(&json, &mut keys);
    assert!(
        keys.len() > 40,
        "the sweep walked the whole summary, not a fragment"
    );

    for key in &keys {
        let lower = key.to_ascii_lowercase();
        // `uploads` is the ride's upload-facts list (RC-10, SYNC-01) — an
        // upload, not a training-load figure. Every other key containing
        // "load" still fails this gate.
        if lower != "uploads" {
            assert!(
                !lower.contains("load"),
                "Q18 = a: a load field leaked into the summary: {key}"
            );
        }
        assert!(
            !lower.contains("gap"),
            "WKT-23: a gap list is not part of the summary: {key}"
        );
        assert!(
            !lower.contains("deviation"),
            "WKT-23: no deviation column on the summary: {key}"
        );
        assert!(
            !matches!(
                lower.as_str(),
                "np" | "if"
                    | "tss"
                    | "normalizedpower"
                    | "normalisedpower"
                    | "intensityfactor"
                    | "variabilityindex"
            ),
            "DATA-14: the app does not compute NP/IF/TSS: {key}"
        );
    }

    // The stats the summary does carry are the short list of WKT-23.
    for stat in [
        "avgPowerW",
        "maxPowerW",
        "workKj",
        "avgCadenceRpm",
        "avgHeartRateBpm",
    ] {
        assert!(json.get(stat).is_some(), "{stat} is missing");
    }
}
