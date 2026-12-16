//! The serialised shapes the generated TypeScript must match: camelCase
//! fields and the tagged target enums are what the web UI reads.

use sb_app::{PreRideView, RepeatControl, WorkoutLibrary};
use sb_domain::{FtpScale, Watt, WorkoutId, build_plan};
use sb_ipc::{PreRideContext, TargetDto, TargetValueDto, library_dto, pre_ride_dto};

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
    assert_eq!(slots[2]["slotMinutes"], 90);
    assert_eq!(slots[2]["workouts"][0]["id"], "starter-sweet-spot-3x20");
    assert_eq!(slots[2]["workouts"][0]["name"], "Sweet Spot 3 × 20");
    assert_eq!(slots[2]["workouts"][0]["durationS"], 5400);
    assert_eq!(slots[2]["workouts"][0]["repeat"]["count"], 3);
    assert_eq!(json["preselectedId"], "starter-sweet-spot-3x20");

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
        repeat: template
            .repeat_group()
            .map(|group| RepeatControl::new(group.repeats)),
        plan,
        ftp: scale.base(),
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
}
