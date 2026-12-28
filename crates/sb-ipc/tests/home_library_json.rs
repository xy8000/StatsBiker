//! RC-01 — the home and library read contract: golden JSON per new type and
//! the conversions that fill the profile (WKT-03, WKT-04, WKT-05, WKT-20,
//! PLT-15, DEV-05).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test.

use sb_app::{PlannedRow, WorkoutLibrary};
use sb_domain::{
    CalendarDate, DeviceState, Segment, SegmentKind, Target, TargetSpec, TemplatePart, Watt,
    WorkoutId, WorkoutTemplate, ZONE_LOWER_BOUNDS_PERMILLE, Zone, build_plan,
};
use sb_ipc::{
    DeviceLineDto, HomeDto, ProfileBlockDto, ProfileRepeatDto, WorkoutProfileDto,
    device_state_name, library_dto, planned_entry_dto, profile_dto,
};

const DEVICE_LINE_GOLDEN: &str = include_str!("golden/device_line_dto.json");
const PROFILE_BLOCK_GOLDEN: &str = include_str!("golden/profile_block_dto.json");
const PROFILE_REPEAT_GOLDEN: &str = include_str!("golden/profile_repeat_dto.json");
const WORKOUT_PROFILE_GOLDEN: &str = include_str!("golden/workout_profile_dto.json");
const PLANNED_ENTRY_GOLDEN: &str = include_str!("golden/planned_entry_dto.json");
const PLANNED_ENTRY_UNAVAILABLE_GOLDEN: &str =
    include_str!("golden/planned_entry_unavailable_dto.json");
const HOME_GOLDEN: &str = include_str!("golden/home_dto.json");

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

fn device_line() -> DeviceLineDto {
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

fn sweet_spot() -> WorkoutTemplate {
    WorkoutLibrary::starter()
        .get("starter-sweet-spot-3x20")
        .expect("the starter library carries Sweet Spot 3 × 20")
        .clone()
}

fn absolute_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-absolute").unwrap(),
        "Absolute watts",
        "Absolute targets for the per-mille conversion.",
        false,
        None,
        vec![
            TemplatePart::Segment(segment(
                SegmentKind::Warmup,
                "Warm-up",
                300,
                TargetSpec::Power(Target::Absolute(Watt::saturating(150))),
                Some(85),
            )),
            TemplatePart::Segment(segment(
                SegmentKind::Steady,
                "200 W",
                600,
                TargetSpec::Power(Target::Absolute(Watt::saturating(200))),
                None,
            )),
            TemplatePart::Segment(segment(
                SegmentKind::Cooldown,
                "Down",
                300,
                TargetSpec::Ramp {
                    from: Target::Absolute(Watt::saturating(101)),
                    to: Target::Absolute(Watt::saturating(100)),
                },
                None,
            )),
        ],
    )
    .unwrap()
}

#[test]
fn device_line_dto_golden() {
    assert_golden(
        serde_json::to_value(device_line()).unwrap(),
        DEVICE_LINE_GOLDEN,
    );
}

#[test]
fn profile_block_dto_golden() {
    let block = ProfileBlockDto {
        index: 1,
        label: "20 min at 90 %".into(),
        kind: "work",
        duration_s: 1200,
        height_permille: 900,
        from_permille: 900,
        to_permille: 900,
        zone: "z3",
        cadence_rpm: Some(90),
    };
    assert_golden(serde_json::to_value(block).unwrap(), PROFILE_BLOCK_GOLDEN);
}

#[test]
fn profile_repeat_dto_golden() {
    let repeat = ProfileRepeatDto {
        first_index: 1,
        block_count: 5,
        times: 3,
    };
    assert_golden(serde_json::to_value(repeat).unwrap(), PROFILE_REPEAT_GOLDEN);
}

#[test]
fn workout_profile_dto_golden() {
    let profile = WorkoutProfileDto {
        blocks: vec![
            ProfileBlockDto {
                index: 0,
                label: "Warm-up".into(),
                kind: "warmup",
                duration_s: 600,
                height_permille: 600,
                from_permille: 600,
                to_permille: 600,
                zone: "z2",
                cadence_rpm: None,
            },
            ProfileBlockDto {
                index: 1,
                label: "Work".into(),
                kind: "work",
                duration_s: 120,
                height_permille: 1200,
                from_permille: 1200,
                to_permille: 1200,
                zone: "z5",
                cadence_rpm: Some(90),
            },
        ],
        repeat: Some(ProfileRepeatDto {
            first_index: 1,
            block_count: 1,
            times: 4,
        }),
        ftp_w: 200,
    };
    assert_golden(
        serde_json::to_value(profile).unwrap(),
        WORKOUT_PROFILE_GOLDEN,
    );
}

fn planned_row(id: &str, date: &str, available: bool) -> PlannedRow {
    PlannedRow {
        workout_id: WorkoutId::new(id).unwrap(),
        date: CalendarDate::parse(date).unwrap(),
        available,
    }
}

#[test]
fn planned_entry_dto_golden() {
    let library = WorkoutLibrary::starter();
    let row = planned_row("starter-sweet-spot-3x20", "2026-12-16", true);
    let entry = planned_entry_dto(&row, &library, Watt::saturating(200));
    assert_golden(serde_json::to_value(entry).unwrap(), PLANNED_ENTRY_GOLDEN);
}

/// An entry whose template is gone from the library is still rendered — never
/// dropped — with `available: false`, its workout id as the name and an empty
/// profile (WKT-20, BE-24).
#[test]
fn unavailable_planned_entry_dto_golden() {
    let library = WorkoutLibrary::starter();
    let row = planned_row("deleted-workout", "2026-12-16", false);
    let entry = planned_entry_dto(&row, &library, Watt::saturating(200));
    assert_eq!(entry.workout_id, "deleted-workout");
    assert!(!entry.available);
    assert_golden(
        serde_json::to_value(entry).unwrap(),
        PLANNED_ENTRY_UNAVAILABLE_GOLDEN,
    );

    // An available row whose template is not in the library cannot sneak
    // through as available: the library is the source of truth.
    let stale = planned_row("deleted-workout", "2026-12-16", true);
    let entry = planned_entry_dto(&stale, &library, Watt::saturating(200));
    assert!(!entry.available, "a missing template is never available");
}

#[test]
fn home_dto_golden() {
    let library = WorkoutLibrary::starter();
    let row = planned_row("starter-sweet-spot-3x20", "2026-12-16", true);
    let home = HomeDto {
        preselected_id: Some("starter-sweet-spot-3x20".into()),
        planned_today: vec![planned_entry_dto(&row, &library, Watt::saturating(200))],
        devices: vec![device_line()],
        unfinished_ride_id: Some("ride-2026-12-15-01".into()),
        can_free_ride: true,
        ftp_is_default: false,
    };
    assert_golden(serde_json::to_value(home).unwrap(), HOME_GOLDEN);
}

#[test]
fn home_dto_keeps_its_absent_fields_as_null_not_omitted() {
    let home = HomeDto {
        preselected_id: None,
        planned_today: Vec::new(),
        devices: Vec::new(),
        unfinished_ride_id: None,
        can_free_ride: false,
        ftp_is_default: true,
    };
    let json = serde_json::to_value(home).unwrap();
    assert!(json.get("preselectedId").unwrap().is_null());
    assert!(json.get("unfinishedRideId").unwrap().is_null());
    assert_eq!(json["plannedToday"], serde_json::json!([]));
    assert_eq!(json["devices"], serde_json::json!([]));
    assert_eq!(json["canFreeRide"], false);
    assert_eq!(json["ftpIsDefault"], true);
}

#[test]
fn device_state_words_are_the_dev05_vocabulary() {
    let pairs = [
        (DeviceState::Idle, "idle"),
        (DeviceState::Scanning, "scanning"),
        (DeviceState::Connecting, "connecting"),
        (DeviceState::Ready, "ready"),
        (DeviceState::Degraded, "degraded"),
        (DeviceState::Reconnecting, "reconnecting"),
        (DeviceState::Lost, "lost"),
        (DeviceState::Closed, "closed"),
    ];
    for (state, word) in pairs {
        assert_eq!(device_state_name(state), word);
    }
}

#[test]
fn profile_heights_are_percent_times_ten_and_ramps_are_the_mean() {
    let template = sweet_spot();
    let plan = template.default_plan().unwrap();
    let profile = profile_dto(&plan, &template, Watt::saturating(200));

    assert_eq!(profile.blocks.len(), 7);
    assert_eq!(profile.blocks[0].label, "Warm-up");
    assert_eq!(profile.blocks[0].kind, "warmup");
    assert_eq!(profile.blocks[0].duration_s, 900);
    // Ramp 60 → 72 % FTP: mean 66 % → 660 per-mille (cadence absent).
    assert_eq!(profile.blocks[0].height_permille, 660);
    assert_eq!(profile.blocks[0].cadence_rpm, None);
    // 90 % FTP → 900 per-mille; 60 % → 600; 50 % → 500.
    assert_eq!(profile.blocks[1].height_permille, 900);
    assert_eq!(profile.blocks[2].height_permille, 600);
    assert_eq!(profile.blocks[6].height_permille, 500);
    // A % FTP profile keeps its heights at any FTP; only the base FTP it
    // carries (the watts axis source, ADR-0008) changes.
    let at_ftp_300 = profile_dto(&plan, &template, Watt::saturating(300));
    assert_eq!(at_ftp_300.blocks, profile.blocks);
    assert_eq!(at_ftp_300.repeat, profile.repeat);
    assert_eq!(profile.ftp_w, 200);
    assert_eq!(at_ftp_300.ftp_w, 300);
}

#[test]
fn profile_carries_the_base_ftp_it_was_computed_against() {
    let template = sweet_spot();
    let plan = template.default_plan().unwrap();

    // % FTP targets: heights are FTP-independent, so the watts axis is
    // labelled from ftp_w alone.
    assert_eq!(
        profile_dto(&plan, &template, Watt::saturating(250)).ftp_w,
        250
    );

    // Absolute targets: heights are converted against the same base FTP and
    // ftp_w is the FTP in force, never an effective/scaled value.
    let absolute = absolute_template();
    let absolute_plan = absolute.default_plan().unwrap();
    let at_225 = profile_dto(&absolute_plan, &absolute, Watt::saturating(225));
    assert_eq!(at_225.ftp_w, 225);
    assert_eq!(at_225.blocks[0].height_permille, 667);
    let at_150 = profile_dto(&absolute_plan, &absolute, Watt::saturating(150));
    assert_eq!(at_150.ftp_w, 150);
    assert_eq!(at_150.blocks[0].height_permille, 1000);

    // Zero FTP (unreachable through the WKT-16 200 W default) still stamps
    // the value it was handed, with zero heights; the renderer omits W labels.
    let zero = profile_dto(&plan, &template, Watt::saturating(0));
    assert_eq!(zero.ftp_w, 0);
}

#[test]
fn every_profile_producer_inherits_ftp_w() {
    let library = WorkoutLibrary::starter();
    let dto = library_dto(&library, None, Watt::saturating(225));
    for row in dto.slots.iter().flat_map(|slot| slot.workouts.iter()) {
        assert_eq!(row.profile.ftp_w, 225, "library row {}", row.id);
    }

    let row = planned_row("starter-sweet-spot-3x20", "2026-12-16", true);
    let planned = planned_entry_dto(&row, &library, Watt::saturating(225));
    assert_eq!(planned.profile.ftp_w, 225);
    assert!(planned.available);
}

#[test]
fn absolute_targets_are_converted_to_permille_of_ftp() {
    let template = absolute_template();
    let plan = template.default_plan().unwrap();

    let at_200 = profile_dto(&plan, &template, Watt::saturating(200));
    assert_eq!(at_200.blocks[0].height_permille, 750);
    assert_eq!(at_200.blocks[0].cadence_rpm, Some(85));
    assert_eq!(at_200.blocks[1].height_permille, 1000);
    // Ramp 101 W → 100 W at FTP 200: 505 and 500 per-mille, mean 503.
    assert_eq!(at_200.blocks[2].height_permille, 503);

    let at_300 = profile_dto(&plan, &template, Watt::saturating(300));
    assert_eq!(at_300.blocks[0].height_permille, 500);
    assert_eq!(at_300.blocks[1].height_permille, 667);
    assert_eq!(at_300.blocks[2].height_permille, 335);
}

#[test]
fn absolute_conversion_rounds_half_up_and_zero_ftp_gives_zero_height() {
    let template = WorkoutTemplate::new(
        WorkoutId::new("test-rounding").unwrap(),
        "Rounding",
        "One 1 W block for the half-up case.",
        false,
        None,
        vec![TemplatePart::Segment(segment(
            SegmentKind::Steady,
            "1 W",
            60,
            TargetSpec::Power(Target::Absolute(Watt::saturating(1))),
            None,
        ))],
    )
    .unwrap();
    let plan = template.default_plan().unwrap();

    // 1 W at FTP 400: 2.5 per-mille, rounded half-up to 3.
    let rounded = profile_dto(&plan, &template, Watt::saturating(400));
    assert_eq!(rounded.blocks[0].height_permille, 3);

    // A zero FTP cannot express an absolute target relative to it.
    let zero = profile_dto(&plan, &template, Watt::saturating(0));
    assert_eq!(zero.blocks[0].height_permille, 0);
}

#[test]
fn repeat_span_covers_every_repeated_block_including_between_segments() {
    let library = WorkoutLibrary::starter();

    // Sweet Spot 3 × 20: warm-up, 3 × (20 min + 5 min between), cool-down.
    let sweet_spot = library.get("starter-sweet-spot-3x20").unwrap();
    let plan = sweet_spot.default_plan().unwrap();
    let repeat = profile_dto(&plan, sweet_spot, Watt::saturating(200))
        .repeat
        .expect("Sweet Spot has a repeat group");
    assert_eq!(repeat.first_index, 1);
    assert_eq!(repeat.block_count, 5);
    assert_eq!(repeat.times, 3);

    // Over-Under: 12 segments per repetition × 3 + 2 between = 38 blocks.
    let over_under = library.get("starter-over-under-3x12").unwrap();
    let plan = over_under.default_plan().unwrap();
    let repeat = profile_dto(&plan, over_under, Watt::saturating(200))
        .repeat
        .expect("Over-Under has a repeat group");
    assert_eq!(repeat.first_index, 1);
    assert_eq!(repeat.block_count, 38);
    assert_eq!(repeat.times, 3);
    assert_eq!(plan.blocks.len(), 40);

    // VO₂max 30/15: 16 segments per repetition × 3 + 2 between = 50 blocks.
    let vo2max = library.get("starter-vo2max-30-15").unwrap();
    let plan = vo2max.default_plan().unwrap();
    let repeat = profile_dto(&plan, vo2max, Watt::saturating(200))
        .repeat
        .expect("VO₂max has a repeat group");
    assert_eq!(repeat.first_index, 1);
    assert_eq!(repeat.block_count, 50);
    assert_eq!(repeat.times, 3);

    // The Long Ride has no repeat group: no bracket.
    let long_ride = library.get("starter-the-long-ride").unwrap();
    let plan = long_ride.default_plan().unwrap();
    assert_eq!(
        profile_dto(&plan, long_ride, Watt::saturating(200)).repeat,
        None
    );
}

#[test]
fn an_adjusted_repeat_count_redraws_the_profile_and_the_times() {
    let template = sweet_spot();
    let plan = build_plan(&template, Some(5)).unwrap();
    let profile = profile_dto(&plan, &template, Watt::saturating(200));

    // warm-up + 5 × work + 4 × between + cool-down = 11 blocks.
    assert_eq!(profile.blocks.len(), 11);
    assert_eq!(profile.blocks.len(), plan.blocks.len());
    let repeat = profile.repeat.expect("Sweet Spot has a repeat group");
    assert_eq!(repeat.first_index, 1);
    assert_eq!(repeat.block_count, 9);
    assert_eq!(repeat.times, 5);
}

#[test]
fn every_library_row_carries_its_own_profile() {
    let library = WorkoutLibrary::starter();
    let dto = library_dto(&library, None, Watt::saturating(200));

    let mut seen = 0usize;
    for row in dto.slots.iter().flat_map(|slot| slot.workouts.iter()) {
        seen += 1;
        assert!(!row.profile.blocks.is_empty(), "{} has no profile", row.id);
        assert_eq!(row.profile.blocks.len(), row.block_count);
        let profile_duration_s: u32 = row
            .profile
            .blocks
            .iter()
            .map(|block| block.duration_s)
            .sum();
        assert_eq!(profile_duration_s, row.duration_s);
    }
    assert_eq!(seen, 5);
}

#[test]
fn profile_block_zone_follows_the_domain_boundary_table_at_every_edge() {
    // FTP 1000 W makes an absolute target's heightPermille equal its watts
    // exactly, so one plan can place a block one per-mille below and at every
    // lower bound without restating any threshold: the bounds come from
    // sb-domain, the single owner of the table.
    let mut parts = Vec::new();
    let mut expected = Vec::new();
    for (index, &bound) in ZONE_LOWER_BOUNDS_PERMILLE.iter().enumerate() {
        for (permille, zone) in [(bound - 1, Zone::ALL[index]), (bound, Zone::ALL[index + 1])] {
            parts.push(TemplatePart::Segment(segment(
                SegmentKind::Steady,
                &format!("{permille} per-mille"),
                60,
                TargetSpec::Power(Target::Absolute(Watt::saturating(
                    u16::try_from(permille).unwrap(),
                ))),
                None,
            )));
            expected.push((permille, zone.word()));
        }
    }
    let template = WorkoutTemplate::new(
        WorkoutId::new("test-zone-boundaries").unwrap(),
        "Zone boundaries",
        "Both sides of every ANA-11 boundary.",
        false,
        None,
        parts,
    )
    .unwrap();
    let plan = build_plan(&template, None).unwrap();
    let profile = profile_dto(&plan, &template, Watt::saturating(1000));

    assert_eq!(profile.blocks.len(), expected.len());
    for (block, &(permille, word)) in profile.blocks.iter().zip(&expected) {
        assert_eq!(block.height_permille, permille);
        assert_eq!(block.zone, word, "{permille} per-mille");
    }

    // Every zone word round-trips through JSON text unchanged.
    let json = serde_json::to_value(&profile).unwrap();
    for (value, &(permille, word)) in json["blocks"].as_array().unwrap().iter().zip(&expected) {
        assert_eq!(value["heightPermille"], permille);
        assert_eq!(value["zone"], word);
    }
    let text = serde_json::to_string(&profile).unwrap();
    let reparsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(reparsed["blocks"], json["blocks"]);
}
