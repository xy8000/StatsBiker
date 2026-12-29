//! RC-02 — the pre-ride and live read contract: golden JSON per new type
//! (and for the two DTOs that gained fields) plus the conversions that fill
//! the pre-ride check and the §8.6 "3 + 1" line.
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_app::{
    Capabilities, DeviceEntry, DeviceKind, IntervalAvg, LiveReadout, MetricReading, NoticeView,
    OverviewBlock, PreRideView, RideSignal, SessionSnapshot, SessionState, SignalKind,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, DeviceState, Fault, FtpScale, Metric, Millis, NoticeBook,
    NoticeCause, NoticePhase, NoticeSeverity, NoticeSource, NoticeSpec, RideId, Segment,
    SegmentKind, SetpointState, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
    Zone, build_plan,
};
use sb_ipc::{
    DeviceLineDto, IntervalAvgDto, LiveGraphDto, LiveReadoutDto, LiveSampleDto, NoticeDto,
    OverviewBlockDto, PreRideContext, SessionStateDto, SignalDto, live_readout_dto,
    missing_metrics, pre_ride_dto, session_state,
};

const INTERVAL_AVG_GOLDEN: &str = include_str!("golden/interval_avg_dto.json");
const OVERVIEW_BLOCK_GOLDEN: &str = include_str!("golden/overview_block_dto.json");
const LIVE_SAMPLE_GOLDEN: &str = include_str!("golden/live_sample_dto.json");
const LIVE_GRAPH_GOLDEN: &str = include_str!("golden/live_graph_dto.json");
const NOTICE_GOLDEN: &str = include_str!("golden/notice_dto.json");
const NOTICE_SIM_GOLDEN: &str = include_str!("golden/notice_dto_sim.json");
const SIGNAL_GOLDEN: &str = include_str!("golden/signal_dto.json");
const LIVE_READOUT_GOLDEN: &str = include_str!("golden/live_readout_dto.json");
const PRE_RIDE_GOLDEN: &str = include_str!("golden/pre_ride_dto.json");
const SESSION_STATE_GOLDEN: &str = include_str!("golden/session_state_dto.json");

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

fn segment(
    kind: SegmentKind,
    label: &str,
    duration_s: u32,
    target: TargetSpec,
    cadence_rpm: Option<u8>,
) -> Segment {
    Segment {
        kind,
        label: label.to_owned(),
        duration_s,
        target,
        cadence_rpm,
    }
}

/// Two blocks — a ramp warm-up and a 100 % FTP work block — keep the goldens
/// readable while still exercising a ramp target and a cadence value.
fn pre_ride_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-pre-ride").unwrap(),
        "Golden pre-ride",
        "Two blocks for the pre-ride check.",
        false,
        None,
        vec![
            TemplatePart::Segment(segment(
                SegmentKind::Warmup,
                "Warm-up",
                300,
                TargetSpec::Ramp {
                    from: Target::PercentFtp(50),
                    to: Target::PercentFtp(75),
                },
                None,
            )),
            TemplatePart::Segment(segment(
                SegmentKind::Work,
                "Work",
                60,
                TargetSpec::Power(Target::PercentFtp(100)),
                Some(90),
            )),
        ],
    )
    .unwrap()
}

/// The registry entry the snapshot carries: the same trainer as
/// [`trainer_line`], so the DTO's device line is pinned against the registry
/// mapping (BE-15).
fn trainer_entry() -> DeviceEntry {
    DeviceEntry {
        id: DeviceId::new("ble:aa:bb:cc:dd:ee:ff"),
        name: "Wahoo Kickr".into(),
        role: DeviceRole::Control,
        state: DeviceState::Ready,
        capabilities: Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        },
        kind: DeviceKind::Trainer,
        rssi: Some(-58),
        contention: None,
        connection_limit: None,
    }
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

fn pre_ride_view() -> PreRideView {
    let template = pre_ride_template();
    let plan = build_plan(&template, None).unwrap();
    let scale = FtpScale::starting_at(Watt::saturating(200), 0);
    let total_work_kj = plan.total_work_kj(&scale).unwrap();
    PreRideView {
        workout_id: template.id.clone(),
        name: template.name.clone(),
        description: template.description.clone(),
        template,
        repeat: None,
        plan,
        ftp: scale.base(),
        ftp_min_w: 150,
        ftp_max_w: 400,
        start_scale_percent: scale.start_percent(),
        effective_ftp: scale.effective_ftp(),
        total_work_kj,
        scale_min_percent: 50,
        scale_max_percent: 200,
    }
}

fn context(devices: Vec<DeviceLineDto>) -> PreRideContext {
    PreRideContext {
        control_mode: "erg",
        devices,
        ftp_is_default: true,
    }
}

fn notice_actionable() -> NoticeDto {
    NoticeDto {
        id: "notice-02".into(),
        severity: "warning",
        tone: true,
        phase: "warmup",
        title: "Trainer is not following the target".into(),
        body: "Target 180 W · measured 96 W · attempt 2 of 6. Still retrying.".into(),
        actionability: "actionable",
        actions: Some(vec!["pause", "sim"]),
        raised_at_ms: 420_000,
        clears_at_ms: 428_000,
        standing: true,
        state: "escalated",
    }
}

fn notice_recoverable() -> NoticeDto {
    NoticeDto {
        id: "notice-01".into(),
        severity: "warning",
        tone: false,
        phase: "work",
        title: "Trainer is not following the target".into(),
        body: "Target 240 W · measured 188 W · attempt 1 of 6. Still retrying.".into(),
        actionability: "recoverable",
        actions: None,
        raised_at_ms: 840_000,
        clears_at_ms: 848_000,
        standing: true,
        state: "acknowledged",
    }
}

fn live_readout() -> LiveReadoutDto {
    LiveReadoutDto {
        power_w: Some(187),
        power_source: Some("Wahoo Kickr:power".into()),
        power_age_ms: Some(300),
        power_stale: false,
        cadence_rpm: Some(88),
        cadence_source: Some("Wahoo Kickr:cadence".into()),
        cadence_age_ms: Some(2_400),
        cadence_stale: true,
        heart_rate_bpm: None,
        heart_rate_source: None,
        heart_rate_age_ms: None,
        heart_rate_stale: false,
        interval_avg: IntervalAvgDto {
            power_w: Some(183),
            heart_rate_bpm: None,
            cadence_rpm: Some(89),
        },
        block_remaining_ms: 480_000,
        workout_remaining_ms: 1_020_000,
        plan_elapsed_ms: Some(900_000),
        target_zone: Some("z4"),
        tolerance_w: Some(10),
        overview: vec![
            OverviewBlockDto {
                label: "Warm-up".into(),
                kind: "warmup",
                duration_s: 300,
                zone: "z2",
                height_permille: 625,
                from_permille: 500,
                to_permille: 750,
                target_w: 125,
                from_w: 100,
                to_w: 150,
            },
            OverviewBlockDto {
                label: "Work".into(),
                kind: "work",
                duration_s: 60,
                zone: "z4",
                height_permille: 1000,
                from_permille: 1000,
                to_permille: 1000,
                target_w: 200,
                from_w: 200,
                to_w: 200,
            },
        ],
        graph: LiveGraphDto {
            samples: vec![
                LiveSampleDto {
                    t_ms: 0,
                    plan_t_ms: Some(0),
                    power_w: Some(168),
                    heart_rate_bpm: None,
                },
                LiveSampleDto {
                    t_ms: 60_000,
                    plan_t_ms: Some(60_000),
                    power_w: Some(176),
                    heart_rate_bpm: None,
                },
                LiveSampleDto {
                    t_ms: 120_000,
                    plan_t_ms: Some(120_000),
                    power_w: Some(181),
                    heart_rate_bpm: None,
                },
            ],
        },
        progress_permille: 500,
        free_ride: false,
        gear_level: None,
        lead_in_remaining_ms: 0,
        erg_regulates_on: Some("Wahoo Kickr:power".into()),
        notices: vec![notice_recoverable()],
        signals: vec![SignalDto {
            id: "shortCountdownStart-4".into(),
            kind: "shortCountdownStart",
            block_index: Some(1),
            notice_id: None,
            countdown_ms: Some(15_000),
            beep_interval_ms: None,
        }],
    }
}

fn free_ride_readout() -> LiveReadoutDto {
    LiveReadoutDto {
        power_w: Some(196),
        power_source: Some("Wahoo Kickr:power".into()),
        power_age_ms: Some(250),
        power_stale: false,
        cadence_rpm: Some(90),
        cadence_source: Some("Wahoo Kickr:cadence".into()),
        cadence_age_ms: Some(250),
        cadence_stale: false,
        heart_rate_bpm: None,
        heart_rate_source: None,
        heart_rate_age_ms: None,
        heart_rate_stale: false,
        interval_avg: IntervalAvgDto {
            power_w: Some(191),
            heart_rate_bpm: None,
            cadence_rpm: Some(89),
        },
        block_remaining_ms: 0,
        workout_remaining_ms: 0,
        plan_elapsed_ms: None,
        target_zone: None,
        tolerance_w: None,
        overview: Vec::new(),
        graph: LiveGraphDto {
            samples: vec![
                LiveSampleDto {
                    t_ms: 0,
                    plan_t_ms: None,
                    power_w: Some(196),
                    heart_rate_bpm: None,
                },
                LiveSampleDto {
                    t_ms: 60_000,
                    plan_t_ms: None,
                    power_w: Some(201),
                    heart_rate_bpm: Some(142),
                },
            ],
        },
        progress_permille: 0,
        free_ride: true,
        gear_level: Some(3),
        lead_in_remaining_ms: 0,
        erg_regulates_on: Some("Wahoo Kickr:power".into()),
        notices: Vec::new(),
        signals: Vec::new(),
    }
}

fn snapshot() -> SessionSnapshot {
    let view = pre_ride_view();
    SessionSnapshot {
        state: SessionState::Running,
        workout_id: Some(view.workout_id.clone()),
        name: Some(view.name.clone()),
        description: Some(view.description.clone()),
        plan: Some(view.plan.clone()),
        repeat: None,
        total_work_kj: Some(view.total_work_kj),
        ride_id: Some(RideId::new("ride-01").unwrap()),
        elapsed_ms: 900_000,
        paused: false,
        in_lead_in: false,
        target_w: Some(Watt::saturating(200)),
        written_target_w: Some(Watt::saturating(200)),
        block_index: Some(1),
        block_count: 2,
        setpoint: SetpointState::Applied,
        enforcing: true,
        control_mode: ControlMode::Erg,
        samples: 900,
        ftp: view.ftp,
        start_scale_percent: view.start_scale_percent,
        scale_percent: 100,
        max_hr_bpm: None,
        max_hr_source: None,
        hr_zones: Vec::new(),
        effective_ftp: view.effective_ftp,
        can_scale_up: true,
        can_scale_down: true,
        live: None,
        devices: vec![trainer_entry()],
    }
}

/// BE-04's live read model carrying the same numbers as the `live_readout()`
/// DTO fixture, so the one-to-one mapping is pinned field by field.
fn app_live_readout() -> LiveReadout {
    let kickr = || Some(DeviceId::new("Wahoo Kickr"));
    LiveReadout {
        power: MetricReading {
            value: Some(Watt::saturating(187)),
            source: kickr(),
            age_ms: Some(300),
            stale: false,
        },
        cadence: MetricReading {
            value: Some(88),
            source: kickr(),
            age_ms: Some(2_400),
            stale: true,
        },
        heart_rate: MetricReading {
            value: None,
            source: None,
            age_ms: None,
            stale: false,
        },
        interval_avg: IntervalAvg {
            power_w: Some(Watt::saturating(183)),
            heart_rate_bpm: None,
            cadence_rpm: Some(89),
        },
        block_remaining_ms: 480_000,
        workout_remaining_ms: 1_020_000,
        plan_elapsed_ms: Some(900_000),
        target_zone: Some(Zone::Z4),
        tolerance_w: Some(Watt::saturating(10)),
        overview: vec![
            OverviewBlock {
                label: "Warm-up".into(),
                kind: "warmup",
                duration_s: 300,
                zone: Zone::Z2,
                height_permille: 625,
                from_permille: 500,
                to_permille: 750,
                target_w: Watt::saturating(125),
                from_w: Watt::saturating(100),
                to_w: Watt::saturating(150),
            },
            OverviewBlock {
                label: "Work".into(),
                kind: "work",
                duration_s: 60,
                zone: Zone::Z4,
                height_permille: 1000,
                from_permille: 1000,
                to_permille: 1000,
                target_w: Watt::saturating(200),
                from_w: Watt::saturating(200),
                to_w: Watt::saturating(200),
            },
        ],
        graph: vec![
            sb_app::LiveSample {
                t_ms: 0,
                plan_t_ms: Some(0),
                power_w: Some(Watt::saturating(168)),
                heart_rate_bpm: None,
            },
            sb_app::LiveSample {
                t_ms: 60_000,
                plan_t_ms: Some(60_000),
                power_w: Some(Watt::saturating(176)),
                heart_rate_bpm: None,
            },
            sb_app::LiveSample {
                t_ms: 120_000,
                plan_t_ms: Some(120_000),
                power_w: Some(Watt::saturating(181)),
                heart_rate_bpm: None,
            },
        ],
        progress_permille: 500,
        free_ride: false,
        gear_level: None,
        lead_in_remaining_ms: 0,
        erg_regulates_on: Some(DeviceId::new("Wahoo Kickr")),
        notices: Vec::new(),
        signals: vec![RideSignal {
            id: "shortCountdownStart-4".into(),
            kind: SignalKind::ShortCountdownStart,
            block_index: Some(1),
            notice_id: None,
            countdown_ms: Some(15_000),
            beep_interval_ms: None,
        }],
    }
}

// --- golden JSON per type ---------------------------------------------------

#[test]
fn interval_avg_dto_golden() {
    let avg = IntervalAvgDto {
        power_w: Some(183),
        heart_rate_bpm: Some(142),
        cadence_rpm: Some(89),
    };
    assert_golden(serde_json::to_value(avg).unwrap(), INTERVAL_AVG_GOLDEN);
}

#[test]
fn overview_block_dto_golden() {
    let block = OverviewBlockDto {
        label: "Work 20 min".into(),
        kind: "work",
        duration_s: 1200,
        zone: "z3",
        height_permille: 900,
        from_permille: 900,
        to_permille: 900,
        target_w: 203,
        from_w: 203,
        to_w: 203,
    };
    assert_golden(serde_json::to_value(block).unwrap(), OVERVIEW_BLOCK_GOLDEN);
}

#[test]
fn live_sample_dto_golden() {
    let sample = LiveSampleDto {
        t_ms: 120_000,
        plan_t_ms: Some(120_000),
        power_w: Some(203),
        heart_rate_bpm: Some(141),
    };
    assert_golden(serde_json::to_value(sample).unwrap(), LIVE_SAMPLE_GOLDEN);
}

#[test]
fn live_graph_dto_golden() {
    let graph = LiveGraphDto {
        samples: vec![
            LiveSampleDto {
                t_ms: 0,
                plan_t_ms: Some(0),
                power_w: Some(149),
                heart_rate_bpm: Some(118),
            },
            LiveSampleDto {
                t_ms: 1_000,
                plan_t_ms: Some(1_000),
                power_w: Some(152),
                heart_rate_bpm: None,
            },
        ],
    };
    assert_golden(serde_json::to_value(graph).unwrap(), LIVE_GRAPH_GOLDEN);
}

#[test]
fn notice_dto_golden() {
    assert_golden(
        serde_json::to_value(notice_actionable()).unwrap(),
        NOTICE_GOLDEN,
    );
}

#[test]
fn signal_dto_golden() {
    let signal = SignalDto {
        id: "noticeTone-7".into(),
        kind: "noticeTone",
        block_index: Some(1),
        notice_id: Some("notice-02".into()),
        countdown_ms: None,
        beep_interval_ms: None,
    };
    assert_golden(serde_json::to_value(signal).unwrap(), SIGNAL_GOLDEN);
}

#[test]
fn live_readout_dto_golden() {
    assert_golden(
        serde_json::to_value(live_readout()).unwrap(),
        LIVE_READOUT_GOLDEN,
    );
}

#[test]
fn pre_ride_dto_golden() {
    let dto = pre_ride_dto(&pre_ride_view(), context(vec![trainer_line()]));
    assert_golden(serde_json::to_value(dto).unwrap(), PRE_RIDE_GOLDEN);
}

#[test]
fn session_state_dto_golden() {
    let mut dto: SessionStateDto = session_state(&snapshot());
    dto.live = Some(live_readout());
    assert_golden(serde_json::to_value(dto).unwrap(), SESSION_STATE_GOLDEN);
}

// --- the pre-ride check: mode, devices, the §8.6 "3 + 1" line ---------------

#[test]
fn pre_ride_carries_the_sim_mode_and_a_full_device_set() {
    let dto = pre_ride_dto(
        &pre_ride_view(),
        PreRideContext {
            control_mode: "sim",
            devices: vec![trainer_line(), strap_line()],
            ftp_is_default: false,
        },
    );
    let json = serde_json::to_value(&dto).unwrap();

    assert_eq!(json["controlMode"], "sim");
    assert_eq!(json["ftpIsDefault"], false);
    assert_eq!(json["devices"].as_array().unwrap().len(), 2);
    assert_eq!(json["devices"][1]["role"], "heartRate");
    assert_eq!(json["devices"][1]["state"], "ready");
    // Trainer plus strap cover every capability: the primary path, no extra
    // step named (§8.6).
    assert_eq!(json["missingMetrics"], serde_json::json!([]));
}

#[test]
fn missing_metrics_names_each_uncovered_capability_in_its_fixed_order() {
    // Trainer and strap ready: nothing missing.
    assert_eq!(
        missing_metrics(&[trainer_line(), strap_line()]),
        Vec::<&str>::new()
    );

    // No strap: heart rate is the one "1 more step" metric of §8.6.
    assert_eq!(missing_metrics(&[trainer_line()]), vec!["heartRate"]);

    // No trainer: control, power and cadence are gone, heart rate remains.
    assert_eq!(
        missing_metrics(&[strap_line()]),
        vec!["control", "power", "cadence"]
    );

    // No device at all: a ride may still start (DEV-05), and every capability
    // is named.
    assert_eq!(
        missing_metrics(&[]),
        vec!["control", "power", "cadence", "heartRate"]
    );

    // A remembered device that is not ready (lost, reconnecting, scanning)
    // supplies nothing: the metric is still named.
    let mut lost_trainer = trainer_line();
    lost_trainer.state = "lost";
    lost_trainer.ready = false;
    assert_eq!(
        missing_metrics(&[lost_trainer, strap_line()]),
        vec!["control", "power", "cadence"]
    );

    // A read-only trainer (DEV-01: no Control Point) is ready for power and
    // cadence but holds no control.
    let mut read_only = trainer_line();
    read_only.control = false;
    assert_eq!(
        missing_metrics(&[read_only.clone(), strap_line()]),
        vec!["control"]
    );

    // A second ready trainer supplies what the first cannot: capability is
    // resolved across every ready line, never per device.
    let mut second_trainer = trainer_line();
    second_trainer.id = "ble:00:11:22:33:44:55".into();
    second_trainer.name = "Kickr Core".into();
    assert_eq!(
        missing_metrics(&[read_only, second_trainer, strap_line()]),
        Vec::<&str>::new()
    );
}

#[test]
fn pre_ride_names_the_read_only_trainers_missing_control_point() {
    use sb_app::{Capabilities, MissingCharacteristic, MissingCharacteristics};
    use sb_ipc::device_line;

    let capabilities = Capabilities {
        control: false,
        simulation: false,
        resistance: false,
        power: true,
        cadence: true,
        missing: MissingCharacteristics::CONTROL_POINT,
        ..Capabilities::default()
    };
    let line = device_line(
        "ble:aa:bb:cc:dd:ee:ff",
        "Read-only Kickr",
        "control",
        "ready",
        &capabilities,
        true,
        sb_ipc::DeviceNote::default(),
    );
    assert!(!line.control, "DEV-01: read-only is control = false");
    assert!(line.power && line.cadence, "recording stays allowed");
    assert_eq!(line.missing_characteristics, vec!["controlPoint"]);
    assert_eq!(
        line.read_only_reason.as_deref(),
        Some(MissingCharacteristic::ControlPoint.reason()),
        "the labelled reason names the missing characteristic"
    );

    let dto = pre_ride_dto(&pre_ride_view(), context(vec![line]));
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["devices"][0]["control"], false);
    assert_eq!(
        json["devices"][0]["missingCharacteristics"],
        serde_json::json!(["controlPoint"])
    );
    assert_eq!(
        json["devices"][0]["readOnlyReason"],
        MissingCharacteristic::ControlPoint.reason()
    );
    assert_eq!(
        json["missingMetrics"],
        serde_json::json!(["control", "heartRate"])
    );
}

#[test]
fn pre_ride_names_the_missing_metric_and_go_is_not_blocked() {
    // §8.6: a missing sensor is named on the check and GO still starts the
    // ride — nothing in the DTO marks the check as unstartable.
    let dto = pre_ride_dto(&pre_ride_view(), context(vec![trainer_line()]));
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["missingMetrics"], serde_json::json!(["heartRate"]));
    assert_eq!(json["controlMode"], "erg");

    // The device line itself is still carried with its state.
    assert_eq!(json["devices"][0]["name"], "Wahoo Kickr");
    assert_eq!(json["devices"][0]["heartRate"], false);
}

// --- the live readout: missing metrics, staleness, free ride ---------------
#[test]
fn a_missing_metric_is_null_in_value_source_and_age_and_never_stale() {
    let json = serde_json::to_value(live_readout()).unwrap();
    // All three keys are present and null: absent is `null`, never omitted
    // and never zero (LIVE-01 `N.A.`, LIVE-06).
    assert!(json.get("heartRateBpm").is_some());
    assert!(json["heartRateBpm"].is_null());
    assert!(json["heartRateSource"].is_null());
    assert!(json["heartRateAgeMs"].is_null());
    assert_eq!(json["heartRateStale"], false);
    assert!(json["intervalAvg"]["heartRateBpm"].is_null());
}

#[test]
fn a_stale_source_keeps_its_value_and_age_while_the_others_keep_updating() {
    let readout = live_readout();
    let json = serde_json::to_value(&readout).unwrap();

    // Cadence is stale: the last value and its age stay on screen.
    assert_eq!(json["cadenceRpm"], 88);
    assert_eq!(json["cadenceAgeMs"], 2_400);
    assert_eq!(json["cadenceStale"], true);
    // Power is fresh from the same device and keeps updating (LIVE-06).
    assert_eq!(json["powerW"], 187);
    assert_eq!(json["powerAgeMs"], 300);
    assert_eq!(json["powerStale"], false);
    assert_eq!(json["powerSource"], "Wahoo Kickr:power");
    assert_eq!(json["cadenceSource"], "Wahoo Kickr:cadence");
    assert_eq!(json["ergRegulatesOn"], "Wahoo Kickr:power");
}

#[test]
fn a_free_ride_has_no_plan_zone_or_remaining_time_and_shows_its_gear_and_graph() {
    let json = serde_json::to_value(free_ride_readout()).unwrap();
    assert_eq!(json["freeRide"], true);
    assert!(json["targetZone"].is_null());
    assert!(json["toleranceW"].is_null());
    assert_eq!(json["overview"], serde_json::json!([]));
    assert_eq!(json["progressPermille"], 0);
    assert_eq!(json["blockRemainingMs"], 0);
    assert_eq!(json["workoutRemainingMs"], 0);
    assert!(
        json["planElapsedMs"].is_null(),
        "no plan clock on a free ride"
    );
    assert_eq!(json["gearLevel"], 3);
    assert_eq!(json["notices"], serde_json::json!([]));
    assert_eq!(json["signals"], serde_json::json!([]));
    // Operator decision 2026-12-20: a free ride draws the watts actually
    // ridden — the same live series as a planned ride, with no plan band.
    let samples = json["graph"]["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 2);
    assert_eq!(samples[0]["powerW"], 196);
    assert!(samples[0]["heartRateBpm"].is_null());
    assert_eq!(samples[1]["tMs"], 60_000);
    assert_eq!(samples[1]["powerW"], 201);
    assert_eq!(samples[1]["heartRateBpm"], 142);
    // A free ride still reports its metrics and their freshness.
    assert_eq!(json["powerW"], 196);
    assert_eq!(json["cadenceStale"], false);
}

#[test]
fn session_state_carries_the_free_target_bounds_and_the_manual_target() {
    let mut running = snapshot();
    running.workout_id = None;
    running.name = None;
    running.description = None;
    running.plan = None;
    running.repeat = None;
    running.total_work_kj = None;
    running.block_index = None;
    running.block_count = 0;
    running.target_w = Some(Watt::saturating(250));
    running.written_target_w = Some(Watt::saturating(250));
    running.control_mode = ControlMode::Erg;
    let json = serde_json::to_value(session_state(&running)).unwrap();
    assert_eq!(json["targetW"], 250);
    assert_eq!(json["writtenTargetW"], 250);
    assert_eq!(json["controlMode"], "erg");
    // WKT-26 (operator decision 2026-12-20): the core's domain bounds and
    // stepper step travel on every snapshot so the UI computes none of them.
    assert_eq!(json["freeTargetMinW"], 25);
    assert_eq!(json["freeTargetMaxW"], 1500);
    assert_eq!(json["freeTargetStepW"], 5);
}

#[test]
fn interval_avg_keeps_nulls_per_metric() {
    let avg = IntervalAvgDto {
        power_w: None,
        heart_rate_bpm: Some(141),
        cadence_rpm: None,
    };
    let json = serde_json::to_value(avg).unwrap();
    assert!(json["powerW"].is_null());
    assert_eq!(json["heartRateBpm"], 141);
    assert!(json["cadenceRpm"].is_null());
}

#[test]
fn overview_blocks_carry_zone_and_height_and_no_index() {
    let block = OverviewBlockDto {
        label: "Warm-up".into(),
        kind: "warmup",
        duration_s: 300,
        zone: "z2",
        height_permille: 625,
        from_permille: 550,
        to_permille: 700,
        target_w: 141,
        from_w: 124,
        to_w: 158,
    };
    let json = serde_json::to_value(block).unwrap();
    assert_eq!(json["zone"], "z2");
    assert_eq!(json["heightPermille"], 625);
    // The block's target in watts is a plain number (a ramp's is its endpoint mean);
    // the endpoints ride beside it so the graph and the ride screen draw the slope.
    assert_eq!(json["targetW"], 141);
    assert_eq!(json["fromW"], 124);
    assert_eq!(json["toW"], 158);
    assert_eq!(json["fromPermille"], 550);
    assert_eq!(json["toPermille"], 700);
    assert!(json.get("index").is_none());
}

#[test]
fn the_live_graph_series_holds_power_and_heart_rate_only() {
    // LIVE-10: cadence is a number in the stats strip, never a trace — the
    // series never carries it, and a missing channel is an explicit null.
    let json = serde_json::to_value(live_readout()).unwrap();
    let samples = json["graph"]["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 3);
    assert_eq!(samples[0]["tMs"], 0);
    assert_eq!(samples[0]["planTMs"], 0);
    assert_eq!(samples[0]["powerW"], 168);
    assert!(samples[0]["heartRateBpm"].is_null());
    for sample in samples {
        let keys: Vec<&str> = sample
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        assert_eq!(
            sorted,
            vec!["heartRateBpm", "planTMs", "powerW", "tMs"],
            "ISSUE-274: the plan-clock time travels with every sample"
        );
    }
    let mut keys = Vec::new();
    collect_keys(&json["graph"], &mut keys);
    for key in keys {
        assert!(
            !key.to_ascii_lowercase().contains("cadence"),
            "LIVE-10: cadence leaked into the live graph series: {key}"
        );
    }
}

// --- notices and signals ----------------------------------------------------

#[test]
fn the_two_action_slots_exist_only_while_actionable_in_fixed_order() {
    let actionable = serde_json::to_value(notice_actionable()).unwrap();
    assert_eq!(actionable["actionability"], "actionable");
    assert_eq!(actionable["actions"], serde_json::json!(["pause", "sim"]));

    let recoverable = serde_json::to_value(notice_recoverable()).unwrap();
    assert_eq!(recoverable["actionability"], "recoverable");
    // NTC-04: no action group at all while the fault is recoverable.
    assert!(recoverable.get("actions").is_some());
    assert!(recoverable["actions"].is_null());
    // NTC-03: no tone once the first interval has begun.
    assert_eq!(recoverable["tone"], false);
    assert_eq!(recoverable["phase"], "work");
}

#[test]
fn the_notice_cooldown_is_eight_seconds_from_the_raise() {
    let json = serde_json::to_value(notice_actionable()).unwrap();
    let raised = json["raisedAtMs"].as_i64().unwrap();
    let clears = json["clearsAtMs"].as_i64().unwrap();
    assert_eq!(clears - raised, 8_000);
}

#[test]
fn the_workout_end_signal_has_no_block_and_no_notice() {
    let end = SignalDto {
        id: "workoutEnd-9".into(),
        kind: "workoutEnd",
        block_index: None,
        notice_id: None,
        countdown_ms: None,
        beep_interval_ms: None,
    };
    let json = serde_json::to_value(end).unwrap();
    assert_eq!(json["id"], "workoutEnd-9");
    assert_eq!(json["kind"], "workoutEnd");
    assert!(json["blockIndex"].is_null());
    assert!(json["noticeId"].is_null());
    assert!(json["countdownMs"].is_null());
    assert!(json["beepIntervalMs"].is_null());

    let boundary = SignalDto {
        id: "intervalBoundary-10".into(),
        kind: "intervalBoundary",
        block_index: Some(1),
        notice_id: None,
        countdown_ms: None,
        beep_interval_ms: None,
    };
    let json = serde_json::to_value(boundary).unwrap();
    assert_eq!(json["kind"], "intervalBoundary");
    assert_eq!(json["blockIndex"], 1);
    assert!(json["noticeId"].is_null());
}

#[test]
fn a_countdown_signal_carries_its_id_and_timing() {
    // WKT-21: the core owns the 4 s countdown and the 1 s beep spacing; the UI
    // reads both from the DTO instead of deriving them.
    let countdown = SignalDto {
        id: "countdownStart-3".into(),
        kind: "countdownStart",
        block_index: Some(2),
        notice_id: None,
        countdown_ms: Some(4_000),
        beep_interval_ms: Some(1_000),
    };
    let json = serde_json::to_value(countdown).unwrap();
    assert_eq!(json["id"], "countdownStart-3");
    assert_eq!(json["countdownMs"], 4_000);
    assert_eq!(json["beepIntervalMs"], 1_000);

    // A short (≤ 15 s) interval's bip knows the whole interval until the
    // boundary; there is only one short beep, so no beep spacing.
    let short = SignalDto {
        id: "shortCountdownStart-4".into(),
        kind: "shortCountdownStart",
        block_index: Some(3),
        notice_id: None,
        countdown_ms: Some(15_000),
        beep_interval_ms: None,
    };
    let json = serde_json::to_value(short).unwrap();
    assert_eq!(json["countdownMs"], 15_000);
    assert!(json["beepIntervalMs"].is_null());
}

#[test]
fn a_signal_dto_maps_the_app_signal_one_to_one() {
    let signal = sb_app::RideSignal {
        id: "countdownStart-3".into(),
        kind: sb_app::SignalKind::CountdownStart,
        block_index: Some(2),
        notice_id: None,
        countdown_ms: Some(4_000),
        beep_interval_ms: Some(1_000),
    };
    assert_eq!(
        SignalDto::from(&signal),
        SignalDto {
            id: "countdownStart-3".into(),
            kind: "countdownStart",
            block_index: Some(2),
            notice_id: None,
            countdown_ms: Some(4_000),
            beep_interval_ms: Some(1_000),
        }
    );
}

#[test]
fn enum_like_fields_use_the_cards_lower_case_words() {
    // The vocabulary of the RC-02 card, spelled exactly as the UI reads it.
    // controlMode
    for mode in ["erg", "sim"] {
        let dto = pre_ride_dto(
            &pre_ride_view(),
            PreRideContext {
                control_mode: mode,
                devices: vec![trainer_line()],
                ftp_is_default: false,
            },
        );
        assert_eq!(serde_json::to_value(dto).unwrap()["controlMode"], mode);
    }

    // targetZone and overview[].zone: z1 … z7 (ANA-11).
    for zone in ["z1", "z2", "z3", "z4", "z5", "z6", "z7"] {
        let mut readout = live_readout();
        readout.target_zone = Some(zone);
        readout.overview = vec![OverviewBlockDto {
            label: "Block".into(),
            kind: "work",
            duration_s: 60,
            zone,
            height_permille: 900,
            from_permille: 900,
            to_permille: 900,
            target_w: 180,
            from_w: 180,
            to_w: 180,
        }];
        let json = serde_json::to_value(readout).unwrap();
        assert_eq!(json["targetZone"], zone);
        assert_eq!(json["overview"][0]["zone"], zone);
    }

    // notice severity, phase, actionability, state.
    for severity in ["info", "success", "warning", "danger"] {
        let mut notice = notice_actionable();
        notice.severity = severity;
        let json = serde_json::to_value(notice).unwrap();
        assert_eq!(json["severity"], severity);
    }
    for phase in ["warmup", "work"] {
        let mut notice = notice_actionable();
        notice.phase = phase;
        assert_eq!(serde_json::to_value(notice).unwrap()["phase"], phase);
    }
    for actionability in ["recoverable", "actionable"] {
        let mut notice = notice_actionable();
        notice.actionability = actionability;
        assert_eq!(
            serde_json::to_value(notice).unwrap()["actionability"],
            actionability
        );
    }
    for state in ["raised", "escalated", "acknowledged", "resolved"] {
        let mut notice = notice_actionable();
        notice.state = state;
        assert_eq!(serde_json::to_value(notice).unwrap()["state"], state);
    }

    // signal kinds.
    for kind in [
        "countdownStart",
        "shortCountdownStart",
        "intervalBoundary",
        "workoutEnd",
        "noticeTone",
    ] {
        let signal = SignalDto {
            id: format!("{kind}-1"),
            kind,
            block_index: None,
            notice_id: None,
            countdown_ms: None,
            beep_interval_ms: None,
        };
        assert_eq!(serde_json::to_value(signal).unwrap()["kind"], kind);
    }
}

// --- session state: the live readout hangs off the polled snapshot -----------

#[test]
fn session_state_leaves_live_null_when_the_snapshot_carries_no_readout() {
    // Before GO the snapshot has no live read model: the field is present and
    // null (RC-02), not omitted.
    let dto = session_state(&snapshot());
    assert!(dto.live.is_none());
    let json = serde_json::to_value(&dto).unwrap();
    assert!(json.get("live").is_some());
    assert!(json["live"].is_null());
}

#[test]
fn session_state_reflects_the_state_per_device() {
    // BE-15: the snapshot DTO carries one line per registry entry with that
    // device's own DEV-05 state word, role and capabilities.
    let mut running = snapshot();
    running.devices = vec![
        trainer_entry(),
        DeviceEntry {
            id: DeviceId::new("ble:11:22:33:44:55:66"),
            name: "Polar H10".into(),
            role: DeviceRole::HeartRate,
            state: DeviceState::Degraded,
            capabilities: Capabilities {
                heart_rate: true,
                ..Capabilities::default()
            },
            kind: DeviceKind::HeartRate,
            rssi: Some(-64),
            contention: None,
            connection_limit: None,
        },
    ];
    let dto = session_state(&running);
    assert_eq!(dto.devices.len(), 2);
    assert_eq!(dto.devices[0].id, "ble:aa:bb:cc:dd:ee:ff");
    assert_eq!(dto.devices[0].state, "ready");
    assert!(dto.devices[0].ready);
    assert_eq!(dto.devices[1].role, "heartRate");
    assert_eq!(dto.devices[1].state, "degraded");
    assert!(!dto.devices[1].ready, "degraded is not ready");
    assert!(dto.devices[1].heart_rate);
    assert_eq!(dto.devices[1].read_only_reason, None);
}

#[test]
fn live_readout_dto_maps_the_app_read_model_field_by_field() {
    // The one-to-one mapping of BE-04's read model onto the RC-02 contract
    // with BE-11's notice list mapping (empty in this fixture).
    let mut expected = live_readout();
    expected.notices = Vec::new();
    assert_eq!(live_readout_dto(&app_live_readout()), expected);
}

#[test]
fn the_plan_clock_of_the_read_model_maps_uncapped_into_the_dto() {
    // ISSUE-332: a ride that continues past the plan end reports the plan
    // clock past the plan length, while the remaining time and the progress
    // stay clamped to the plan (they belong to the overview, not to the graph).
    let mut live = app_live_readout();
    live.plan_elapsed_ms = Some(3_100_000);
    live.workout_remaining_ms = 0;
    live.progress_permille = 1000;
    let dto = live_readout_dto(&live);
    assert_eq!(dto.plan_elapsed_ms, Some(3_100_000));
    assert_eq!(dto.workout_remaining_ms, 0);
    assert_eq!(dto.progress_permille, 1000);
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["planElapsedMs"], 3_100_000);
}

#[test]
fn the_tolerance_band_maps_from_the_app_read_model_and_is_null_without_a_target() {
    // The ERG-02 band arrives as whole watts on the contract (LIVE-01); the
    // gauge reads it instead of computing max(10 W, 5 % of target).
    let mut live = app_live_readout();
    assert_eq!(live_readout_dto(&live).tolerance_w, Some(10));
    live.tolerance_w = Some(Watt::saturating(17));
    assert_eq!(live_readout_dto(&live).tolerance_w, Some(17));

    // A read model without a resolvable target carries no band: present, null.
    live.tolerance_w = None;
    let json = serde_json::to_value(live_readout_dto(&live)).unwrap();
    assert!(json.get("toleranceW").is_some());
    assert!(json["toleranceW"].is_null());
}

#[test]
fn a_notice_record_maps_to_the_notice_dto_with_fixed_slots_and_copy() {
    // BE-11: the live model's notice record becomes the RC-02 NoticeDto.
    let mut book = NoticeBook::new();
    let id = book.raise(NoticeSpec {
        at: Millis::from_millis(6_000),
        cause: NoticeCause::Fault(Fault::Deviation),
        severity: NoticeSeverity::Warning,
        phase: NoticePhase::Warmup,
        audio_enabled: true,
        recoverable: true,
        mode: ControlMode::Erg,
        announce: true,
        target_w: Watt::new(200).unwrap(),
        measured_w: Some(Watt::new(185).unwrap()),
        attempts: 2,
        block_index: 0,
    });
    book.evaluate_actionability(Millis::from_millis(7_000), ControlMode::Erg, false);
    let view = NoticeView::from_notice(book.get(&id).unwrap());

    let mut live = app_live_readout();
    live.notices = vec![view];
    let dto = live_readout_dto(&live);
    assert_eq!(dto.notices.len(), 1);
    let notice = &dto.notices[0];
    assert_eq!(notice.id, id);
    assert_eq!(notice.severity, "warning");
    assert!(notice.tone, "warm-up notice with audio enabled");
    assert_eq!(notice.phase, "warmup");
    assert_eq!(notice.title, "Trainer is not following the target");
    assert!(notice.body.contains("Target 200 W"));
    assert!(notice.body.contains("measured 185 W"));
    assert!(notice.body.contains("attempt 2"));
    assert!(notice.body.contains("Choose Pause or Sim."));
    assert_eq!(notice.actionability, "actionable");
    assert_eq!(notice.actions, Some(vec!["pause", "sim"]));
    assert_eq!(notice.raised_at_ms, 6_000);
    assert_eq!(notice.clears_at_ms, 14_000, "raised + 8 000 ms");
    assert!(notice.standing);
    assert_eq!(notice.state, "escalated");

    // The recoverable shape carries no actions at all (NTC-04).
    let mut book = NoticeBook::new();
    let id = book.raise(NoticeSpec {
        at: Millis::from_millis(0),
        cause: NoticeCause::Fault(Fault::NoResponse),
        severity: NoticeSeverity::Warning,
        phase: NoticePhase::Work,
        audio_enabled: true,
        recoverable: true,
        mode: ControlMode::Erg,
        announce: true,
        target_w: Watt::new(200).unwrap(),
        measured_w: Some(Watt::new(150).unwrap()),
        attempts: 1,
        block_index: 1,
    });
    let recoverable = sb_ipc::notice_view_dto(&NoticeView::from_notice(book.get(&id).unwrap()));
    assert_eq!(recoverable.actionability, "recoverable");
    assert_eq!(recoverable.actions, None);
    assert!(!recoverable.tone);
    assert_eq!(recoverable.phase, "work");
    assert!(recoverable.body.contains("still retrying"));
}

/// NTC-04, NFR-30 — a notice raised while the ride is in SIM maps to the DTO
/// with the Pause slot alone (`["pause"]`, no `sim`) and the body sentence
/// `Choose Pause.`; the DTO is the golden the UI renders its slots from.
#[test]
fn ntc_04_a_notice_raised_in_sim_maps_to_the_pause_only_dto() {
    let mut book = NoticeBook::new();
    let id = book.raise(NoticeSpec {
        at: Millis::from_millis(420_000),
        cause: NoticeCause::Fault(Fault::Deviation),
        severity: NoticeSeverity::Warning,
        phase: NoticePhase::Warmup,
        audio_enabled: true,
        recoverable: false,
        mode: ControlMode::Sim,
        announce: true,
        target_w: Watt::new(180).unwrap(),
        measured_w: Some(Watt::new(96).unwrap()),
        attempts: 2,
        block_index: 0,
    });
    let view = NoticeView::from_notice(book.get(&id).unwrap());
    assert_eq!(view.notice.actionability.word(), "actionable");
    assert!(view.body.ends_with("Choose Pause."), "{}", view.body);
    assert!(
        !view.body.contains("Sim"),
        "SIM offers no Sim slot: {}",
        view.body
    );
    let dto = sb_ipc::notice_view_dto(&view);
    assert_eq!(dto.actionability, "actionable");
    assert_eq!(dto.actions, Some(vec!["pause"]));
    assert_golden(serde_json::to_value(&dto).unwrap(), NOTICE_SIM_GOLDEN);
}

#[test]
fn a_standing_only_source_notice_maps_with_clears_equal_to_raised_and_no_actions() {
    // NTC-01, #325: the stale-source notice carries no DTO field of its own —
    // standing-only is `clearsAtMs == raisedAtMs`, `standing: true`,
    // `tone: false`, no actions, state `raised`.
    let mut book = NoticeBook::new();
    let id = book.raise(NoticeSpec {
        at: Millis::from_millis(9_000),
        cause: NoticeCause::SourceStale(NoticeSource::new(
            DeviceId::new("ble:11:22:33:44:55:66"),
            "Polar H10",
            vec![Metric::HeartRate],
        )),
        severity: NoticeSeverity::Warning,
        phase: NoticePhase::Work,
        audio_enabled: true,
        recoverable: true,
        mode: ControlMode::Erg,
        announce: false,
        target_w: Watt::saturating(0),
        measured_w: None,
        attempts: 1,
        block_index: 1,
    });
    let dto = sb_ipc::notice_view_dto(&NoticeView::from_notice(book.get(&id).unwrap()));
    assert_eq!(dto.id, "source-ble:11:22:33:44:55:66-1");
    assert_eq!(dto.severity, "warning");
    assert!(!dto.tone);
    assert_eq!(dto.phase, "work");
    assert_eq!(dto.title, "Heart rate sensor not sending");
    assert_eq!(
        dto.body,
        "No heart-rate data from Polar H10. The system is still retrying."
    );
    assert_eq!(dto.actionability, "recoverable");
    assert_eq!(dto.actions, None);
    assert_eq!(dto.raised_at_ms, 9_000);
    assert_eq!(dto.clears_at_ms, dto.raised_at_ms, "no announcement window");
    assert!(dto.standing);
    assert_eq!(dto.state, "raised");

    // Two notices can stand at once: the ERG fault notice and the source one
    // are both mapped, in raise order, with their own fields.
    let fault_id = book.raise(NoticeSpec {
        at: Millis::from_millis(10_000),
        cause: NoticeCause::Fault(Fault::Deviation),
        severity: NoticeSeverity::Warning,
        phase: NoticePhase::Work,
        audio_enabled: true,
        recoverable: false,
        mode: ControlMode::Erg,
        announce: true,
        target_w: Watt::new(200).unwrap(),
        measured_w: Some(Watt::new(150).unwrap()),
        attempts: 3,
        block_index: 1,
    });
    let notices: Vec<NoticeDto> = book
        .notices()
        .iter()
        .map(|notice| sb_ipc::notice_view_dto(&NoticeView::from_notice(notice)))
        .collect();
    assert_eq!(notices.len(), 2);
    assert_eq!(notices[0].id, id);
    assert_eq!(notices[1].id, fault_id);
    assert_eq!(notices[1].actionability, "actionable");
    assert_eq!(notices[1].actions, Some(vec!["pause", "sim"]));
    assert_eq!(notices[1].clears_at_ms, 18_000);
}

#[test]
fn session_state_carries_the_live_readout_of_a_running_snapshot() {
    let mut running = snapshot();
    running.live = Some(app_live_readout());
    let dto = session_state(&running);
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["live"]["powerW"], 187);
    assert_eq!(json["live"]["powerSource"], "Wahoo Kickr:power");
    assert_eq!(json["live"]["overview"].as_array().unwrap().len(), 2);
    assert_eq!(json["live"]["notices"].as_array().unwrap().len(), 0);
    assert_eq!(json["live"]["signals"][0]["kind"], "shortCountdownStart");
    assert_eq!(json["live"]["targetZone"], "z4");
    assert_eq!(json["live"]["overview"][0]["targetW"], 125);
    assert_eq!(
        json["live"]["graph"]["samples"].as_array().unwrap().len(),
        3
    );
    assert_eq!(json["live"]["toleranceW"], 10);
    assert_eq!(json["live"]["cadenceStale"], true);
    assert_eq!(json["live"]["heartRateBpm"], serde_json::Value::Null);
}

// --- Q18 = a / Q19 = a: no load figure, no max HR ----------------------------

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
fn the_pre_ride_check_and_its_plan_carry_no_load_figure_and_no_max_hr() {
    // Q18 = a: we do not compute workout load — no `load` field anywhere.
    // Q19 = a: no `maxHrBpm` in v0.1; it arrives with ANA-12 in v0.4.
    let dto = pre_ride_dto(&pre_ride_view(), context(vec![trainer_line()]));
    let json = serde_json::to_value(&dto).unwrap();
    let mut keys = Vec::new();
    collect_keys(&json, &mut keys);

    for key in &keys {
        assert!(
            !key.to_ascii_lowercase().contains("load"),
            "Q18 = a: a load field leaked into the pre-ride check: {key}"
        );
        assert_ne!(
            *key, "maxHrBpm",
            "Q19 = a: max HR is not part of the v0.1 pre-ride check"
        );
    }
    // The estimate fields the check does carry stay duration and work kJ.
    assert_eq!(json["plan"]["totalDurationS"], 360);
    assert_eq!(json["plan"]["totalWorkKj"], 50);
}
