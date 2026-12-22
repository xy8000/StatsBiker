//! The serialised shapes the generated TypeScript must match: camelCase
//! fields and the tagged target enums are what the web UI reads.

use sb_app::{PreRideView, RepeatControl, WorkoutLibrary};
use sb_domain::{
    FtpScale, RepeatGroup, Segment, SegmentKind, Target, TargetSpec, TemplatePart, Watt, WorkoutId,
    WorkoutTemplate, build_plan,
};
use sb_ipc::{
    PreRideContext, ProfileRepeatDto, SaveSettingsDto, TargetDto, TargetValueDto, library_dto,
    pre_ride_dto,
};

#[test]
fn library_dto_carries_the_four_slots_and_the_preselection() {
    let library = WorkoutLibrary::starter();
    let preselected = WorkoutId::new("starter-sweet-spot-3x20").unwrap();
    let dto = library_dto(&library, Some(&preselected), Watt::saturating(200));
    let json = serde_json::to_value(&dto).unwrap();

    assert_eq!(json["yourWorkouts"].as_array().unwrap().len(), 0);
    let slots = json["slots"].as_array().unwrap();
    assert_eq!(slots.len(), 4);
    assert_eq!(slots[0]["slotMinutes"], 30);
    assert_eq!(slots[1]["slotMinutes"], 60);
    assert_eq!(
        slots[1]["workouts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|workout| workout["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["starter-norwegian-4x4", "starter-over-under-3x12"],
        "the 60-minute slot carries two sessions (WKT-24, §8.12)"
    );
    assert_eq!(slots[2]["slotMinutes"], 90);
    assert_eq!(slots[2]["workouts"][0]["id"], "starter-sweet-spot-3x20");
    assert_eq!(slots[2]["workouts"][0]["name"], "Sweet Spot 3 × 20");
    assert_eq!(slots[2]["workouts"][0]["durationS"], 5400);
    assert_eq!(slots[2]["workouts"][0]["repeat"]["count"], 3);
    assert_eq!(json["preselectedId"], "starter-sweet-spot-3x20");
    // BE-23, WKT-13: the load counts travel with the library contract.
    assert_eq!(json["loadedCount"], 5);
    assert_eq!(json["failedCount"], 0);

    // RC-01: every row carries its thumbnail profile (WKT-03, WKT-05).
    let profile = &slots[2]["workouts"][0]["profile"];
    assert_eq!(profile["blocks"].as_array().unwrap().len(), 7);
    assert_eq!(profile["blocks"][0]["kind"], "warmup");
    assert_eq!(profile["blocks"][0]["heightPermille"], 660);
    assert_eq!(profile["blocks"][1]["heightPermille"], 900);
    assert_eq!(profile["repeat"]["firstIndex"], 1);
    assert_eq!(profile["repeat"]["blockCount"], 5);
    assert_eq!(profile["repeat"]["times"], 3);
}

#[test]
fn target_enums_serialise_with_the_kind_tag_the_ts_union_names() {
    let power = TargetDto::Power {
        value: TargetValueDto::PercentFtp { percent: 90 },
    };
    let json = serde_json::to_value(&power).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "kind": "power", "value": { "kind": "percentFtp", "percent": 90 } })
    );

    let ramp = TargetDto::Ramp {
        from: TargetValueDto::PercentFtp { percent: 55 },
        to: TargetValueDto::Watts { watts: 200 },
    };
    let json = serde_json::to_value(&ramp).unwrap();
    assert_eq!(json["kind"], "ramp");
    assert_eq!(json["from"]["kind"], "percentFtp");
    assert_eq!(
        json["to"],
        serde_json::json!({ "kind": "watts", "watts": 200 })
    );
}

#[test]
fn pre_ride_dto_carries_the_plan_and_the_start_scale() {
    let library = WorkoutLibrary::starter();
    let template = library.get("starter-vo2max-30-15").unwrap();
    let plan = build_plan(template, None).unwrap();
    let scale = FtpScale::starting_at(Watt::saturating(200), 0);
    let total_work_kj = plan.total_work_kj(&scale).unwrap();
    let view = PreRideView {
        workout_id: template.id.clone(),
        name: template.name.clone(),
        description: template.description.clone(),
        template: template.clone(),
        repeat: template
            .repeat_group()
            .map(|group| RepeatControl::new(group.repeats)),
        plan,
        ftp: scale.base(),
        ftp_min_w: 150,
        ftp_max_w: 400,
        start_scale_percent: scale.start_percent(),
        effective_ftp: scale.effective_ftp(),
        total_work_kj,
        scale_min_percent: 50,
        scale_max_percent: 200,
    };

    let dto = pre_ride_dto(
        &view,
        PreRideContext {
            control_mode: "erg",
            devices: Vec::new(),
            ftp_is_default: true,
        },
    );
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["workoutId"], "starter-vo2max-30-15");
    assert_eq!(json["startScalePercent"], 100);
    assert_eq!(json["effectiveFtpW"], 200);
    // UI-19 follow-up: the FTP stepper's bounds travel on the check, like the
    // FTP bounds (WKT-16, operator decision 2026-12-20: internal 150–400 W).
    assert_eq!(json["ftpMinW"], 150);
    assert_eq!(json["ftpMaxW"], 400);
    assert_eq!(json["plan"]["totalDurationS"], 1800);
    assert_eq!(json["plan"]["blocks"][0]["target"]["kind"], "ramp");
    assert_eq!(
        json["plan"]["blocks"][1]["target"]["value"]["kind"],
        "percentFtp"
    );
    // RC-02: the carried control mode, the device lines, the §8.6 line and
    // the default-FTP flag travel with the check.
    assert_eq!(json["controlMode"], "erg");
    assert_eq!(json["ftpIsDefault"], true);
    assert_eq!(json["devices"], serde_json::json!([]));
    assert_eq!(
        json["missingMetrics"],
        serde_json::json!(["control", "power", "cadence", "heartRate"])
    );
    // The render-ready profile travels with the plan (WKT-04, WKT-06, WKT-10).
    assert_eq!(
        json["profile"]["blocks"][0]["heightPermille"],
        dto.profile.blocks[0].height_permille
    );
    assert_eq!(json["profile"]["repeat"]["times"], 3);
}

#[test]
fn the_plan_dto_carries_the_plan_checksum_and_follows_the_repeat_adjustment() {
    let library = WorkoutLibrary::starter();
    let template = library.get("starter-over-under-3x12").unwrap();
    let ftp = Watt::saturating(200);

    let plan = build_plan(template, None).unwrap();
    let dto = pre_ride_dto(
        &pre_ride_view_with(template, plan.clone(), ftp, None),
        pre_ride_context(),
    );
    assert_eq!(dto.plan.checksum, plan.checksum().to_string());
    assert!(dto.plan.checksum.starts_with("fnv1a64:"));

    let adjusted = build_plan(template, Some(5)).unwrap();
    let dto = pre_ride_dto(
        &pre_ride_view_with(template, adjusted.clone(), ftp, Some(5)),
        pre_ride_context(),
    );
    assert_eq!(dto.plan.checksum, adjusted.checksum().to_string());
    assert_ne!(
        dto.plan.checksum,
        build_plan(template, None).unwrap().checksum().to_string(),
        "a repeat adjustment changes the DTO's plan checksum"
    );
}

fn segment(kind: SegmentKind, label: &str, duration_s: u32, target: TargetSpec) -> Segment {
    Segment {
        kind,
        label: label.to_owned(),
        duration_s,
        target,
        cadence_rpm: None,
    }
}

fn projection_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-pre-ride-profile").unwrap(),
        "Projection",
        "Ramp, absolute watts and a repeat group.",
        false,
        None,
        vec![
            TemplatePart::Segment(segment(
                SegmentKind::Warmup,
                "Warm-up",
                300,
                TargetSpec::Ramp {
                    from: Target::PercentFtp(55),
                    to: Target::PercentFtp(65),
                },
            )),
            TemplatePart::Repeat(RepeatGroup {
                label: "Reps".into(),
                repeats: 3,
                block: vec![segment(
                    SegmentKind::Work,
                    "Work",
                    600,
                    TargetSpec::Power(Target::Absolute(Watt::saturating(198))),
                )],
                between: Some(segment(
                    SegmentKind::Recovery,
                    "Recover",
                    120,
                    TargetSpec::Power(Target::PercentFtp(60)),
                )),
            }),
            TemplatePart::Segment(segment(
                SegmentKind::Cooldown,
                "Cool-down",
                300,
                TargetSpec::Power(Target::PercentFtp(50)),
            )),
        ],
    )
    .unwrap()
}

fn pre_ride_view_with(
    template: &WorkoutTemplate,
    plan: sb_domain::Plan,
    ftp: Watt,
    repeat_count: Option<u16>,
) -> PreRideView {
    let scale = FtpScale::starting_at(ftp, 0);
    let total_work_kj = plan.total_work_kj(&scale).unwrap();
    PreRideView {
        workout_id: template.id.clone(),
        name: template.name.clone(),
        description: template.description.clone(),
        template: template.clone(),
        plan,
        repeat: repeat_count.map(RepeatControl::new),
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

fn pre_ride_context() -> PreRideContext {
    PreRideContext {
        control_mode: "erg",
        devices: Vec::new(),
        ftp_is_default: true,
    }
}

#[test]
fn pre_ride_profile_follows_the_adjusted_plan_and_ftp() {
    let template = projection_template();
    let ftp = Watt::saturating(225);

    let plan = build_plan(&template, None).unwrap();
    let dto = pre_ride_dto(
        &pre_ride_view_with(&template, plan, ftp, Some(3)),
        pre_ride_context(),
    );
    let heights: Vec<u32> = dto
        .profile
        .blocks
        .iter()
        .map(|b| b.height_permille)
        .collect();
    // Ramp 55→65 % is the ceil-mean 600; 198 W at FTP 225 is 880 (half-up);
    // 60 % is 600; 50 % is 500.
    assert_eq!(heights, vec![600, 880, 600, 880, 600, 880, 500]);
    assert_eq!(
        dto.profile.repeat,
        Some(ProfileRepeatDto {
            first_index: 1,
            block_count: 5,
            times: 3,
        })
    );

    // set_repeats rebuilds the plan: the profile grows with it and the
    // bracket covers every repetition (including the between segments).
    let plan = build_plan(&template, Some(4)).unwrap();
    let dto = pre_ride_dto(
        &pre_ride_view_with(&template, plan, ftp, Some(4)),
        pre_ride_context(),
    );
    assert_eq!(dto.profile.blocks.len(), 9);
    assert_eq!(dto.profile.repeat.as_ref().map(|r| r.block_count), Some(7));
    assert_eq!(dto.profile.repeat.as_ref().map(|r| r.times), Some(4));

    // A different athlete FTP rescales the absolute target, never the
    // percentage ones.
    let plan = build_plan(&template, None).unwrap();
    let dto = pre_ride_dto(
        &pre_ride_view_with(&template, plan, Watt::saturating(300), Some(3)),
        pre_ride_context(),
    );
    assert_eq!(dto.profile.blocks[1].height_permille, 660);
    assert_eq!(dto.profile.blocks[2].height_permille, 600);

    // A template with no repeat group carries no bracket.
    let library = WorkoutLibrary::starter();
    let long_ride = library.get("starter-the-long-ride").unwrap();
    let plan = build_plan(long_ride, None).unwrap();
    let dto = pre_ride_dto(
        &pre_ride_view_with(long_ride, plan, ftp, None),
        pre_ride_context(),
    );
    assert_eq!(dto.profile.repeat, None);
}

#[test]
fn save_settings_dto_is_a_partial_camel_case_patch() {
    // `save_settings` takes only the FTP the stepper changed; a missing field
    // leaves the stored value untouched (UI-19 follow-up). The start scale is
    // not a setting (operator rule 2026-12-20): a legacy `startScalePercent`
    // field is ignored by the DTO.
    let ftp_only: SaveSettingsDto =
        serde_json::from_value(serde_json::json!({ "ftpW": 230 })).unwrap();
    assert_eq!(ftp_only, SaveSettingsDto { ftp_w: Some(230) });

    let legacy: SaveSettingsDto =
        serde_json::from_value(serde_json::json!({ "ftpW": 250, "startScalePercent": 95 }))
            .unwrap();
    assert_eq!(legacy, SaveSettingsDto { ftp_w: Some(250) });
}
