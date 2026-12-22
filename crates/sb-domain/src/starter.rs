//! The shipped starter library (§8.12, WKT-24): five ordinary templates across
//! four time slots, the 60-minute slot carrying two, written in `% FTP` only so
//! the 200 W default still produces a sane ride. Nothing here is special-cased
//! in execution; they flow through the same plan builder and session as any
//! other template.

use crate::plan::{
    RepeatGroup, Segment, SegmentKind, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate,
};
use crate::workout::Target;

fn percent(percent: u16) -> TargetSpec {
    TargetSpec::Power(Target::PercentFtp(percent))
}

fn ramp(from: u16, to: u16) -> TargetSpec {
    TargetSpec::Ramp {
        from: Target::PercentFtp(from),
        to: Target::PercentFtp(to),
    }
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

fn template(
    id: &str,
    name: &str,
    description: &str,
    slot_minutes: u16,
    parts: Vec<TemplatePart>,
) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new(id).expect("starter id is non-empty"),
        name,
        description,
        true,
        Some(slot_minutes),
        parts,
    )
    .expect("starter template is valid")
}

/// The five starter sessions in slot order: 30, 60 (Norwegian 4 × 4, then
/// Over-Under 3 × 12), 90, 120 minutes.
pub fn starter_templates() -> Vec<WorkoutTemplate> {
    vec![
        vo2max_30_15(),
        norwegian_4x4(),
        over_under_3x12(),
        sweet_spot_3x20(),
        the_long_ride(),
    ]
}

/// 30 min: 5 min warm-up, 3 × (8 × [30 s at 125 %, 15 s at 60 %]) with
/// 1.5 min at 55 % between sets, 4 min down at 50 % — 24 reps, 12 min at 125 %.
fn vo2max_30_15() -> WorkoutTemplate {
    let mut block = Vec::with_capacity(16);
    for _ in 0..8 {
        block.push(segment(
            SegmentKind::Work,
            "30 s at 125 %",
            30,
            percent(125),
        ));
        block.push(segment(
            SegmentKind::Recovery,
            "15 s at 60 %",
            15,
            percent(60),
        ));
    }
    template(
        "starter-vo2max-30-15",
        "VO₂max 30/15",
        "Short shorts that hold you near VO₂max.",
        30,
        vec![
            TemplatePart::Segment(segment(SegmentKind::Warmup, "Warm-up", 300, ramp(55, 65))),
            TemplatePart::Repeat(RepeatGroup {
                label: "30/15 set".into(),
                repeats: 3,
                block,
                between: Some(segment(
                    SegmentKind::Recovery,
                    "1.5 min at 55 %",
                    90,
                    percent(55),
                )),
            }),
            TemplatePart::Segment(segment(
                SegmentKind::Cooldown,
                "Cool-down",
                240,
                percent(50),
            )),
        ],
    )
}

/// 60 min: 10 min warm-up, 4 × 4 min at 110 % with 3 min at 55 % between
/// repetitions, 3 min down at 50 % — 16 min at 110 %, 38 min total.
fn norwegian_4x4() -> WorkoutTemplate {
    template(
        "starter-norwegian-4x4",
        "Norwegian 4 × 4",
        "Four four-minute efforts with three minutes between.",
        60,
        vec![
            TemplatePart::Segment(segment(SegmentKind::Warmup, "Warm-up", 600, ramp(55, 70))),
            TemplatePart::Repeat(RepeatGroup {
                label: "4 × 4 set".into(),
                repeats: 4,
                block: vec![segment(
                    SegmentKind::Work,
                    "4 min at 110 %",
                    240,
                    percent(110),
                )],
                between: Some(segment(
                    SegmentKind::Recovery,
                    "3 min at 55 %",
                    180,
                    percent(55),
                )),
            }),
            TemplatePart::Segment(segment(
                SegmentKind::Cooldown,
                "Cool-down",
                180,
                percent(50),
            )),
        ],
    )
}

/// 60 min: 10 min warm-up, 3 × 12 min of [1 min at 105 %, 1 min at 90 %] with
/// 4 min at 60 % between sets, 6 min down at 50 %.
fn over_under_3x12() -> WorkoutTemplate {
    let mut block = Vec::with_capacity(12);
    for _ in 0..6 {
        block.push(segment(
            SegmentKind::Work,
            "1 min at 105 %",
            60,
            percent(105),
        ));
        block.push(segment(SegmentKind::Work, "1 min at 90 %", 60, percent(90)));
    }
    template(
        "starter-over-under-3x12",
        "Over-Under 3 × 12",
        "One minute over, one minute under.",
        60,
        vec![
            TemplatePart::Segment(segment(SegmentKind::Warmup, "Warm-up", 600, ramp(55, 70))),
            TemplatePart::Repeat(RepeatGroup {
                label: "Over-under set".into(),
                repeats: 3,
                block,
                between: Some(segment(
                    SegmentKind::Recovery,
                    "4 min at 60 %",
                    240,
                    percent(60),
                )),
            }),
            TemplatePart::Segment(segment(
                SegmentKind::Cooldown,
                "Cool-down",
                360,
                percent(50),
            )),
        ],
    )
}

/// 90 min: 15 min warm-up, 3 × 20 min at 90 % with 5 min at 60 % between
/// sets, 5 min down at 50 %.
fn sweet_spot_3x20() -> WorkoutTemplate {
    template(
        "starter-sweet-spot-3x20",
        "Sweet Spot 3 × 20",
        "Three twenty-minute blocks at 90 % FTP.",
        90,
        vec![
            TemplatePart::Segment(segment(SegmentKind::Warmup, "Warm-up", 900, ramp(60, 72))),
            TemplatePart::Repeat(RepeatGroup {
                label: "Sweet spot set".into(),
                repeats: 3,
                block: vec![segment(
                    SegmentKind::Work,
                    "20 min at 90 %",
                    1_200,
                    percent(90),
                )],
                between: Some(segment(
                    SegmentKind::Recovery,
                    "5 min at 60 %",
                    300,
                    percent(60),
                )),
            }),
            TemplatePart::Segment(segment(
                SegmentKind::Cooldown,
                "Cool-down",
                300,
                percent(50),
            )),
        ],
    )
}

/// 120 min: 15 min warm-up, 75 min at 65 %, 20 min at 80 % as a race-pace
/// finish, 10 min down at 55 %.
fn the_long_ride() -> WorkoutTemplate {
    template(
        "starter-the-long-ride",
        "The Long Ride",
        "Two hours easy, finishing at race pace.",
        120,
        vec![
            TemplatePart::Segment(segment(SegmentKind::Warmup, "Warm-up", 900, ramp(55, 65))),
            TemplatePart::Segment(segment(
                SegmentKind::Steady,
                "75 min at 65 %",
                4_500,
                percent(65),
            )),
            TemplatePart::Segment(segment(
                SegmentKind::Steady,
                "20 min at 80 %",
                1_200,
                percent(80),
            )),
            TemplatePart::Segment(segment(
                SegmentKind::Cooldown,
                "10 min down at 55 %",
                600,
                percent(55),
            )),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_starter_sessions_fit_their_slots() {
        let templates = starter_templates();
        assert_eq!(templates.len(), 5);
        let slots: Vec<u16> = templates
            .iter()
            .map(|template| template.slot_minutes.unwrap())
            .collect();
        assert_eq!(slots, vec![30, 60, 60, 90, 120]);
        assert_eq!(
            slots.iter().filter(|slot| **slot == 60).count(),
            2,
            "the 60-minute slot carries two sessions (Norwegian 4 × 4, Over-Under 3 × 12)"
        );

        for template in &templates {
            let plan = template.default_plan().unwrap();
            let slot = u32::from(template.slot_minutes.unwrap()) * 60;
            assert!(
                plan.total_duration_s <= slot,
                "{} must fit its slot",
                template.name
            );
            assert!(
                template.validate().is_ok(),
                "{} is an ordinary valid template",
                template.name
            );
        }
    }

    #[test]
    fn every_starter_target_is_percent_ftp() {
        fn check(spec: TargetSpec) {
            match spec {
                TargetSpec::Power(Target::PercentFtp(_)) => {}
                TargetSpec::Power(Target::Absolute(_)) => panic!("absolute target in starter"),
                TargetSpec::Ramp { from, to } => {
                    check(TargetSpec::Power(from));
                    check(TargetSpec::Power(to));
                }
            }
        }
        for template in starter_templates() {
            for part in template.parts {
                match part {
                    TemplatePart::Segment(segment) => check(segment.target),
                    TemplatePart::Repeat(group) => {
                        for segment in group.block {
                            check(segment.target);
                        }
                        if let Some(between) = group.between {
                            check(between.target);
                        }
                    }
                }
            }
        }
    }
}
