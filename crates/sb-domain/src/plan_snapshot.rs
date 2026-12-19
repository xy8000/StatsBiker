//! The executed plan snapshot stored with the ride (BE-29, DATA-01, DATA-02,
//! DATA-06, DATA-13, WKT-10, Q31 = a).
//!
//! A [`Plan`] is the adjusted object a session executes: its block queue is
//! already expanded and its targets are written as the template wrote them.
//! A [`RidePlanSnapshot`] is the immutable value of **that** plan written with
//! the ride at Start, so a finished ride keeps its workout name and its
//! interval table after the session memory is gone — the record, not the
//! shell, is the source of truth (DATA-06, DATA-13). It carries the plan's own
//! [`PlanChecksum`] (WKT-10) beside the identifiers and blocks, the target as
//! written (absolute watts or `% FTP`, one value or a ramp's two endpoints),
//! never a resolved watt figure: the target in force at a moment is recomputed
//! through the ride's own scale timeline ([`crate::summary`]), so a scale step
//! keeps moving it (WKT-19, ANA-10).
//!
//! Pure value: no I/O, no clock, no serialiser. A ride recorded before v0.2
//! carries `None` (Q31 = a): its summary has no interval table and its export
//! no laps, and nothing is synthesised from the interventions.

use crate::error::DomainError;
use crate::plan::{
    Block, CADENCE_MAX_RPM, CADENCE_MIN_RPM, MAX_REPEATS, MIN_REPEATS, Plan, PlanChecksum,
    SegmentKind, TargetSpec, WorkoutId,
};

/// One block of the executed plan, as written at Start (BE-29).
///
/// `ordinal` is the block's zero-based position in the executed queue
/// (`Block::index`); `target` is the target as the template declared it, not
/// the watts it resolves to. `kind` is the block's role in the plan — the live
/// overview names it (`warmup`, `work` …) and a resumed ride (BE-27) rebuilds
/// its executing plan from the snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanSnapshotBlock {
    pub ordinal: u32,
    pub kind: SegmentKind,
    pub label: String,
    pub duration_s: u32,
    /// The target as written: absolute watts or `% FTP`, a single value or a
    /// ramp between two endpoints.
    pub target: TargetSpec,
    pub cadence_rpm: Option<u8>,
}

/// The executed plan of one ride as it was started (BE-29, DATA-01, WKT-10).
///
/// Written once with the ride and immutable afterwards (ADR-0004): the plan a
/// preview showed is the plan the ride carries, its [`plan_checksum`] equals
/// the header's `plan_checksum`, and every later recomputation of the summary
/// reads this value rather than a plan held in memory.
///
/// [`plan_checksum`]: RidePlanSnapshot::plan_checksum
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RidePlanSnapshot {
    pub workout_id: WorkoutId,
    pub workout_name: String,
    pub repeat_count: Option<u16>,
    pub total_duration_s: u32,
    /// The checksum of the plan this snapshot names (WKT-10, BE-25).
    pub plan_checksum: PlanChecksum,
    pub blocks: Vec<PlanSnapshotBlock>,
}

impl RidePlanSnapshot {
    /// Snapshot of the adjusted plan a session starts (BE-29): every field is
    /// copied as written and the checksum is the plan's own
    /// [`Plan::checksum`]. A plan built by
    /// [`crate::plan::build_plan`] is valid by construction; call
    /// [`Self::validate`] at a storage boundary.
    pub fn from_plan(plan: &Plan) -> Self {
        Self {
            workout_id: plan.workout_id.clone(),
            workout_name: plan.name.clone(),
            repeat_count: plan.repeat_count,
            total_duration_s: plan.total_duration_s,
            plan_checksum: plan.checksum(),
            blocks: plan
                .blocks
                .iter()
                .map(|block| PlanSnapshotBlock {
                    ordinal: u32::try_from(block.index).unwrap_or(u32::MAX),
                    kind: block.kind,
                    label: block.label.clone(),
                    duration_s: block.duration_s,
                    target: block.target,
                    cadence_rpm: block.cadence_rpm,
                })
                .collect(),
        }
    }

    /// Check the snapshot's own invariants: at least one block, every block a
    /// positive duration in a valid cadence band and a valid percentage
    /// target, ordinals `0..n`, a total duration that is the sum of the block
    /// durations, a repeat count inside its band and a checksum that names the
    /// blocks it carries (BE-29, WKT-02, WKT-08, WKT-10).
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.blocks.is_empty() {
            return Err(DomainError::EmptyPlanSnapshot);
        }
        if let Some(count) = self.repeat_count {
            if !(MIN_REPEATS..=MAX_REPEATS).contains(&count) {
                return Err(DomainError::RepeatCountOutOfRange(count));
            }
        }
        let mut sum_s: u32 = 0;
        for (position, block) in self.blocks.iter().enumerate() {
            let expected = u32::try_from(position).unwrap_or(u32::MAX);
            if block.ordinal != expected {
                return Err(DomainError::SnapshotOrdinalMismatch {
                    expected,
                    got: block.ordinal,
                });
            }
            if block.duration_s == 0 {
                return Err(DomainError::SnapshotZeroDuration(block.ordinal));
            }
            if let Some(rpm) = block
                .cadence_rpm
                .filter(|rpm| !(CADENCE_MIN_RPM..=CADENCE_MAX_RPM).contains(rpm))
            {
                return Err(DomainError::CadenceOutOfRange(rpm));
            }
            block.target.validate()?;
            sum_s = sum_s.saturating_add(block.duration_s);
        }
        if self.total_duration_s != sum_s {
            return Err(DomainError::SnapshotDurationMismatch {
                total_s: self.total_duration_s,
                sum_s,
            });
        }
        let rebuilt = self.to_plan().checksum();
        if rebuilt != self.plan_checksum {
            return Err(DomainError::SnapshotChecksumMismatch {
                expected: rebuilt.to_string(),
                got: self.plan_checksum.to_string(),
            });
        }
        Ok(())
    }

    /// Rebuild the executing plan from the snapshot (BE-27 resume path): the
    /// block queue with its ordinals, kinds, labels, durations, targets as
    /// written and cadences, in snapshot order. For a valid snapshot the
    /// rebuilt plan's checksum equals [`Self::plan_checksum`].
    pub fn to_plan(&self) -> Plan {
        Plan {
            workout_id: self.workout_id.clone(),
            name: self.workout_name.clone(),
            repeat_count: self.repeat_count,
            blocks: self
                .blocks
                .iter()
                .map(|block| Block {
                    index: usize::try_from(block.ordinal).unwrap_or(0),
                    label: block.label.clone(),
                    kind: block.kind,
                    duration_s: block.duration_s,
                    target: block.target,
                    cadence_rpm: block.cadence_rpm,
                })
                .collect(),
            total_duration_s: self.total_duration_s,
        }
    }

    /// The snapshot's blocks in executed order.
    pub fn blocks(&self) -> &[PlanSnapshotBlock] {
        &self.blocks
    }

    /// The number of blocks of the executed plan.
    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Whether the snapshot carries no block (only a corrupt value can).
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The block at `ordinal`, when the snapshot has one.
    pub fn block(&self, ordinal: usize) -> Option<&PlanSnapshotBlock> {
        self.blocks.get(ordinal)
    }
}

impl From<&Plan> for RidePlanSnapshot {
    fn from(plan: &Plan) -> Self {
        Self::from_plan(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Segment, SegmentKind, TemplatePart, WorkoutTemplate, build_plan};
    use crate::workout::Target;

    fn power(percent: u16) -> TargetSpec {
        TargetSpec::Power(Target::PercentFtp(percent))
    }

    fn ramp(from: u16, to: u16) -> TargetSpec {
        TargetSpec::Ramp {
            from: Target::PercentFtp(from),
            to: Target::PercentFtp(to),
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
            label: label.into(),
            duration_s,
            target,
            cadence_rpm,
        }
    }

    /// Warm-up (ramp, cadence 85), three work blocks with a recovery between
    /// them and a cool-down: a plan that exercises every snapshot field.
    fn template() -> WorkoutTemplate {
        WorkoutTemplate::new(
            WorkoutId::new("test-be-29").unwrap(),
            "BE-29 threshold set",
            "Warm-up, three work blocks, cool-down.",
            false,
            None,
            vec![
                TemplatePart::Segment(segment(
                    SegmentKind::Warmup,
                    "Warm-up",
                    600,
                    ramp(50, 75),
                    Some(85),
                )),
                TemplatePart::Repeat(crate::plan::RepeatGroup {
                    label: "Threshold".into(),
                    repeats: 3,
                    block: vec![
                        segment(SegmentKind::Work, "Work", 480, power(100), Some(90)),
                        segment(SegmentKind::Recovery, "Recovery", 240, power(55), None),
                    ],
                    between: None,
                }),
                TemplatePart::Segment(segment(
                    SegmentKind::Cooldown,
                    "Cool-down",
                    360,
                    power(50),
                    None,
                )),
                TemplatePart::Segment(segment(
                    SegmentKind::Steady,
                    "Steady watts",
                    120,
                    TargetSpec::Power(Target::Absolute(crate::workout::Watt::new(150).unwrap())),
                    None,
                )),
            ],
        )
        .unwrap()
    }

    #[test]
    fn from_plan_copies_every_field_and_the_plan_checksum() {
        let plan = build_plan(&template(), Some(4)).unwrap();
        let snapshot = RidePlanSnapshot::from_plan(&plan);
        assert_eq!(snapshot.workout_id.as_str(), "test-be-29");
        assert_eq!(snapshot.workout_name, "BE-29 threshold set");
        assert_eq!(snapshot.repeat_count, Some(4));
        assert_eq!(snapshot.total_duration_s, plan.total_duration_s);
        assert_eq!(snapshot.plan_checksum, plan.checksum());
        assert_eq!(snapshot.blocks.len(), plan.blocks.len());
        assert_eq!(snapshot.len(), plan.len());
        assert!(!snapshot.is_empty());
        for (block, source) in snapshot.blocks.iter().zip(&plan.blocks) {
            assert_eq!(block.ordinal as usize, source.index);
            assert_eq!(block.kind, source.kind);
            assert_eq!(block.label, source.label);
            assert_eq!(block.duration_s, source.duration_s);
            assert_eq!(block.target, source.target);
            assert_eq!(block.cadence_rpm, source.cadence_rpm);
        }
        // The target is stored as written — a ramp stays a ramp, a
        // percentage stays a percentage.
        assert_eq!(snapshot.blocks[0].target, ramp(50, 75));
        assert_eq!(snapshot.blocks[1].target, power(100));
        assert_eq!(
            snapshot.blocks.last().unwrap().target,
            TargetSpec::Power(Target::Absolute(crate::workout::Watt::new(150).unwrap()))
        );
        assert_eq!(snapshot.blocks(), &snapshot.blocks[..]);
        assert_eq!(snapshot.block(1), Some(&snapshot.blocks[1]));
        assert_eq!(snapshot.block(99), None);
        // `From<&Plan>` is the same snapshot.
        assert_eq!(RidePlanSnapshot::from(&plan), snapshot);
    }

    #[test]
    fn a_snapshot_round_trips_back_to_the_executing_plan() {
        let plan = build_plan(&template(), Some(2)).unwrap();
        let snapshot = RidePlanSnapshot::from_plan(&plan);
        assert_eq!(snapshot.validate(), Ok(()));
        let rebuilt = snapshot.to_plan();
        assert_eq!(rebuilt, plan, "every executed field comes back unchanged");
        assert_eq!(
            rebuilt.checksum(),
            snapshot.plan_checksum,
            "the checksum names what the snapshot carries"
        );
        assert_eq!(RidePlanSnapshot::from_plan(&rebuilt), snapshot);
    }

    #[test]
    fn validation_refuses_an_empty_block_list() {
        let plan = build_plan(&template(), None).unwrap();
        let mut snapshot = RidePlanSnapshot::from_plan(&plan);
        snapshot.blocks.clear();
        assert_eq!(snapshot.validate(), Err(DomainError::EmptyPlanSnapshot));
        assert!(snapshot.is_empty());
    }

    #[test]
    fn validation_refuses_a_zero_duration_block() {
        let plan = build_plan(&template(), None).unwrap();
        let mut snapshot = RidePlanSnapshot::from_plan(&plan);
        snapshot.blocks[1].duration_s = 0;
        assert_eq!(
            snapshot.validate(),
            Err(DomainError::SnapshotZeroDuration(1))
        );

        let mut whole = RidePlanSnapshot::from_plan(&plan);
        whole.total_duration_s = 0;
        assert_eq!(
            whole.validate(),
            Err(DomainError::SnapshotDurationMismatch {
                total_s: 0,
                sum_s: plan.total_duration_s,
            }),
            "a zero total is refused as a mismatch, never accepted"
        );
    }

    #[test]
    fn validation_refuses_broken_ordinals_totals_cadences_targets_and_counts() {
        let plan = build_plan(&template(), Some(3)).unwrap();
        let snapshot = RidePlanSnapshot::from_plan(&plan);

        let mut ordinal = snapshot.clone();
        ordinal.blocks[2].ordinal = 7;
        assert_eq!(
            ordinal.validate(),
            Err(DomainError::SnapshotOrdinalMismatch {
                expected: 2,
                got: 7,
            })
        );

        let mut total = snapshot.clone();
        total.total_duration_s += 1;
        assert_eq!(
            total.validate(),
            Err(DomainError::SnapshotDurationMismatch {
                total_s: plan.total_duration_s + 1,
                sum_s: plan.total_duration_s,
            })
        );

        let mut cadence = snapshot.clone();
        cadence.blocks[0].cadence_rpm = Some(CADENCE_MAX_RPM + 1);
        assert_eq!(
            cadence.validate(),
            Err(DomainError::CadenceOutOfRange(CADENCE_MAX_RPM + 1))
        );
        cadence.blocks[0].cadence_rpm = Some(CADENCE_MIN_RPM - 1);
        assert_eq!(
            cadence.validate(),
            Err(DomainError::CadenceOutOfRange(CADENCE_MIN_RPM - 1))
        );

        let mut percent = snapshot.clone();
        percent.blocks[1].target = power(251);
        assert_eq!(percent.validate(), Err(DomainError::PercentOutOfRange(251)));

        let mut repeats = snapshot.clone();
        repeats.repeat_count = Some(0);
        assert_eq!(
            repeats.validate(),
            Err(DomainError::RepeatCountOutOfRange(0))
        );
        repeats.repeat_count = Some(100);
        assert_eq!(
            repeats.validate(),
            Err(DomainError::RepeatCountOutOfRange(100))
        );
        repeats.repeat_count = None;
        assert_ne!(
            repeats.to_plan().checksum(),
            repeats.plan_checksum,
            "dropping the repeat count changes what the plan hashes to"
        );
        assert!(matches!(
            repeats.validate(),
            Err(DomainError::SnapshotChecksumMismatch { .. })
        ));
    }

    #[test]
    fn validation_refuses_a_snapshot_whose_blocks_no_longer_match_its_checksum() {
        let plan = build_plan(&template(), None).unwrap();
        let snapshot = RidePlanSnapshot::from_plan(&plan);

        // A changed duration that still adds up to the same total: only the
        // checksum can catch it.
        let mut moved = snapshot.clone();
        moved.blocks[0].duration_s += 60;
        moved.blocks[1].duration_s -= 60;
        assert_eq!(moved.total_duration_s, plan.total_duration_s);
        match moved.validate() {
            Err(DomainError::SnapshotChecksumMismatch { expected, got }) => {
                assert_eq!(got, snapshot.plan_checksum.to_string());
                assert_eq!(expected, moved.to_plan().checksum().to_string());
                assert_ne!(expected, got);
            }
            other => panic!("expected a checksum mismatch, got {other:?}"),
        }

        // A changed cadence on a block the plan never gave one.
        let mut cadence = snapshot.clone();
        cadence.blocks[2].cadence_rpm = Some(90);
        assert!(matches!(
            cadence.validate(),
            Err(DomainError::SnapshotChecksumMismatch { .. })
        ));
    }

    #[test]
    fn a_plan_without_a_repeat_group_snapshots_with_none() {
        let template = WorkoutTemplate::new(
            WorkoutId::new("steady-only").unwrap(),
            "Steady",
            "One steady block.",
            false,
            None,
            vec![TemplatePart::Segment(segment(
                SegmentKind::Steady,
                "Steady",
                600,
                power(70),
                None,
            ))],
        )
        .unwrap();
        let plan = build_plan(&template, None).unwrap();
        let snapshot = RidePlanSnapshot::from_plan(&plan);
        assert_eq!(snapshot.repeat_count, None);
        assert_eq!(snapshot.blocks.len(), 1);
        assert_eq!(snapshot.validate(), Ok(()));
        assert_eq!(snapshot.to_plan(), plan);
    }
}
