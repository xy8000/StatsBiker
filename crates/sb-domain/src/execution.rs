//! Workout block execution (WKT-11, WKT-19, LIVE-12): the pure rules that turn
//! a plan, the ride clock and the effective FTP into the target of the moment.
//!
//! The executor is split in two: this module decides **which block** is
//! executing at a ride time and **which watts** that block asks for right now
//! (a steady target or a ramp's momentary target); the session host
//! (`sb-app`) drives the writes through the setpoint machine and the trainer
//! port at the 1 Hz tick. Keeping the arithmetic here is what lets the
//! boundary and ramp rules be tested with no trainer, no clock and no port.
//!
//! WKT-11's policy parameters are domain values too:
//!
//! * the **target ramp** is a linear interpolation between the block's
//!   resolved endpoints over the block's duration, written as the momentary
//!   target (`RampPolicy::LinearMomentary`) — the same value the gauge's dot
//!   is computed against (LIVE-01);
//! * the **smoothing policy** belongs to the readout only (style guide §21:
//!   3 s by default, 0/1/3/5/10 s selectable); targets and ramps are never
//!   smoothed;
//! * the **cadence window** is the configurable rpm band the ERG fault rule
//!   (BE-10, D1) treats as the athlete pedalling; below its low bound no fault
//!   is decided (§9.3).

use crate::error::DomainError;
use crate::mode::ControlMode;
use crate::plan::{Block, Plan};
use crate::record::{InterventionKind, RideIntervention};
use crate::scale::{FtpScale, ResolvedTarget};
use crate::workout::Watt;

/// WKT-11: a block boundary's target is written within 1 s of the boundary on
/// the domain clock. The shell ticks at 1 Hz, so the boundary tick itself is
/// the write tick.
pub const BOUNDARY_WRITE_BOUND_MS: i64 = 1_000;

/// The default readout smoothing window, in seconds (style guide §21).
pub const DEFAULT_SMOOTHING_SECONDS: u8 = 3;

/// The selectable readout smoothing windows of the style guide (§21):
/// raw, 1, 3, 5 and 10 s. Three seconds is the default.
pub const SMOOTHING_WINDOWS_S: [u8; 5] = [0, 1, 3, 5, 10];

/// The default cadence window: below 60 rpm the athlete has stopped or is
/// spinning down (the TrainerRoad precedent quoted in §14.2), and 120 rpm is
/// the top of a seated sprint. It is a configurable domain parameter, not a
/// hard-coded constant of a rule.
pub const DEFAULT_CADENCE_LOW_RPM: u8 = 60;
pub const DEFAULT_CADENCE_HIGH_RPM: u8 = 120;

/// WKT-11's defined target ramp policy. A ramp is linear over the block's
/// duration and resolves to its momentary target at each write tick (LIVE-01
/// computes the gauge dot against the same momentary value).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RampPolicy {
    /// Linear interpolation between the resolved endpoints, half-up to whole
    /// watts; a steady block resolves to its single target throughout.
    #[default]
    LinearMomentary,
}

/// WKT-11's smoothing policy: it applies to the displayed power reading, never
/// to the target trace or the ramp arithmetic (style guide §21: "Smoothing
/// belongs to the readout (3 s by default, 0/1/3/5/10 s selectable), never to
/// the geometry").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmoothingPolicy {
    /// Raw reading: no smoothing window (0 s).
    Off,
    /// Mean over the last `seconds` of power samples.
    MovingWindow { seconds: u8 },
}

impl Default for SmoothingPolicy {
    fn default() -> Self {
        Self::MovingWindow {
            seconds: DEFAULT_SMOOTHING_SECONDS,
        }
    }
}

impl SmoothingPolicy {
    /// The smoothing window in seconds; 0 for a raw reading.
    pub fn window_seconds(self) -> u8 {
        match self {
            SmoothingPolicy::Off => 0,
            SmoothingPolicy::MovingWindow { seconds } => seconds,
        }
    }

    /// Build a policy from the selectable style-guide windows; any other
    /// number is refused rather than silently rounded.
    pub fn from_window_seconds(seconds: u8) -> Option<Self> {
        if !SMOOTHING_WINDOWS_S.contains(&seconds) {
            return None;
        }
        if seconds == 0 {
            Some(SmoothingPolicy::Off)
        } else {
            Some(SmoothingPolicy::MovingWindow { seconds })
        }
    }
}

/// The configurable cadence window of WKT-11 / §9.3's D1 rule: the athlete is
/// pedalling while cadence sits inside `low_rpm..=high_rpm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CadenceWindow {
    pub low_rpm: u8,
    pub high_rpm: u8,
}

impl Default for CadenceWindow {
    fn default() -> Self {
        Self {
            low_rpm: DEFAULT_CADENCE_LOW_RPM,
            high_rpm: DEFAULT_CADENCE_HIGH_RPM,
        }
    }
}

impl CadenceWindow {
    /// A window needs a positive low bound that does not exceed the high one.
    pub fn new(low_rpm: u8, high_rpm: u8) -> Result<Self, DomainError> {
        if low_rpm == 0 || low_rpm > high_rpm {
            return Err(DomainError::InvalidCadenceWindow { low_rpm, high_rpm });
        }
        Ok(Self { low_rpm, high_rpm })
    }

    /// Whether `rpm` is inside the window (bounds inclusive).
    pub fn contains(self, rpm: u8) -> bool {
        rpm >= self.low_rpm && rpm <= self.high_rpm
    }
}

/// The WKT-11 execution parameters, in one domain value. The session host
/// carries it; the settings screen (PLT-17) and the fault rules (BE-10) are
/// its future callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErgPolicy {
    pub ramp: RampPolicy,
    pub smoothing: SmoothingPolicy,
    pub cadence_window: CadenceWindow,
    /// How long after a boundary a target write may land (WKT-11: 1 s).
    pub boundary_write_bound_ms: i64,
}

impl Default for ErgPolicy {
    fn default() -> Self {
        Self {
            ramp: RampPolicy::default(),
            smoothing: SmoothingPolicy::default(),
            cadence_window: CadenceWindow::default(),
            boundary_write_bound_ms: BOUNDARY_WRITE_BOUND_MS,
        }
    }
}

/// Where a ride is in the plan at one ride-time reading: the executing block,
/// the ride time that block began, and how many boundaries this advance
/// crossed. A jump over several blocks lands on the block that is executing
/// now — the earlier targets are stale and are not written (only the latest
/// target is ever applied, §9.2 rule 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockCursor {
    pub index: usize,
    pub started_at_ms: i64,
    pub crossed: usize,
}

/// Advance the block cursor to the block executing at `ride_time_ms`.
///
/// A manual `Next` moves the cursor and its start time; the natural boundary
/// is crossed when the ride clock reaches the executing block's end — at the
/// boundary tick itself, never a tick later. The last block keeps its start
/// and is never left, so the ride can record past the plan's end.
pub fn advance_block(
    plan: &Plan,
    index: usize,
    started_at_ms: i64,
    ride_time_ms: i64,
) -> BlockCursor {
    if plan.is_empty() {
        return BlockCursor {
            index,
            started_at_ms,
            crossed: 0,
        };
    }
    let mut index = index.min(plan.blocks.len() - 1);
    let mut started = started_at_ms;
    let mut crossed = 0;
    while index + 1 < plan.blocks.len() {
        let duration_ms = i64::from(plan.blocks[index].duration_s) * 1_000;
        let boundary = started.saturating_add(duration_ms);
        if ride_time_ms < boundary {
            break;
        }
        started = boundary;
        index += 1;
        crossed += 1;
    }
    BlockCursor {
        index,
        started_at_ms: started,
        crossed,
    }
}

/// Where a stored plan stood when the app came back after a restart (BE-27
/// follow-up, DATA-01, ADR-0021): the executing block and the ride time it
/// began, the control mode in force, the ride's scale step count and the ride
/// time an `EndedBy` mark stopped execution, if one was recorded.
///
/// Everything here is a pure derivation from the stored plan and the
/// intervention log — the same rules the live path applies at every tick, not
/// a second executor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResumedExecution {
    pub block_index: usize,
    pub block_started_at_ms: i64,
    pub mode: ControlMode,
    /// The ride's own step count `d` of the last `ScaleStep` recorded, `0`
    /// when no scale step was taken.
    pub step_count: i16,
    /// The ride time of an `EndedBy` mark: execution stopped there, so a
    /// resumed ride keeps its position at that moment and writes no further
    /// setpoint. `None` while the ride is still meant to execute.
    pub ended_at_ms: Option<i64>,
}

impl ResumedExecution {
    /// Whether the record carries an `EndedBy` mark — the ride had ended
    /// before the crash, so resuming records on without re-executing the plan.
    pub fn execution_ended(&self) -> bool {
        self.ended_at_ms.is_some()
    }

    /// The ride time whose plan position governs the resume: the moment the
    /// ride ended when an `EndedBy` mark is on record, the restart time
    /// otherwise.
    pub fn execution_at_ms(&self, restart_at_ms: i64) -> i64 {
        self.ended_at_ms.unwrap_or(restart_at_ms)
    }
}

/// Rebuild the plan executor's state at a restart from the stored plan and the
/// intervention log (BE-27 follow-up, WKT-12, WKT-18, WKT-19).
///
/// The rules are the live path's own:
///
/// * natural block boundaries advance the block cursor by the plan's
///   durations on the ride clock (`advance_block`), so a restart after a
///   downtime lands on the block that is executing at `restart_at_ms` — the
///   boundaries crossed while the app was gone wrote no target and are not
///   replayed one by one (WKT-11, §9.2 rule 1);
/// * a `NextBlock` row moves the cursor to the destination block index it
///   carries and starts that block at the intervention's ride time (WKT-12);
/// * a `ScaleStep` row restores the ride's step count `d` (WKT-19, §8.9);
/// * a `ModeSwitch` row restores the control mode in force (WKT-18, §8.8);
/// * an `EndedBy` row stops execution at its ride time (WKT-22): later
///   interventions and the restart gap do not move the cursor.
///
/// `Pause`, `Resume` and `SourceSwitch` do not move the block cursor: pause
/// freezes the ride clock itself, so the recovered samples' ride times already
/// carry the frozen span, and a source switch changes no target. Interventions
/// recorded after `restart_at_ms` are ignored; stored rows are normally all
/// before it. `mode` starts at the header's start mode; the step count starts
/// at 0 (the header snapshots the state at start).
pub fn resume_execution(
    plan: &Plan,
    start_mode: ControlMode,
    interventions: &[RideIntervention],
    restart_at_ms: i64,
) -> ResumedExecution {
    let restart_at_ms = restart_at_ms.max(0);
    let mut index = 0usize;
    let mut started = 0i64;
    let mut mode = start_mode;
    let mut steps = 0i16;
    let mut ended_at: Option<i64> = None;
    for intervention in interventions {
        let at = intervention.at.as_millis().max(0);
        if at > restart_at_ms {
            break;
        }
        match &intervention.kind {
            InterventionKind::Pause
            | InterventionKind::Resume { .. }
            | InterventionKind::SourceSwitch { .. } => {}
            InterventionKind::NextBlock => {
                let cursor = advance_block(plan, index, started, at);
                let destination = usize::try_from(intervention.block_index)
                    .unwrap_or(usize::MAX)
                    .min(plan.blocks.len().saturating_sub(1));
                if destination >= cursor.index {
                    index = destination;
                    started = at;
                } else {
                    index = cursor.index;
                    started = cursor.started_at_ms;
                }
            }
            InterventionKind::ScaleStep { step_count, .. } => steps = *step_count,
            InterventionKind::ModeSwitch { to } => mode = *to,
            InterventionKind::EndedBy(_) => {
                let cursor = advance_block(plan, index, started, at);
                index = cursor.index;
                started = cursor.started_at_ms;
                ended_at = Some(at);
                break;
            }
        }
    }
    let at = ended_at.unwrap_or(restart_at_ms);
    let cursor = advance_block(plan, index, started, at);
    ResumedExecution {
        block_index: cursor.index,
        block_started_at_ms: cursor.started_at_ms,
        mode,
        step_count: steps,
        ended_at_ms: ended_at,
    }
}

/// Milliseconds into the executing block, clamped to the block's duration:
/// before the start is 0 and past the end is the full duration (a ramp holds
/// its end target while the ride keeps recording).
pub fn block_elapsed_ms(block: &Block, started_at_ms: i64, ride_time_ms: i64) -> i64 {
    let duration_ms = i64::from(block.duration_s) * 1_000;
    ride_time_ms
        .saturating_sub(started_at_ms)
        .clamp(0, duration_ms)
}

/// The block's target at `elapsed_ms` into the block, resolved against the
/// ride's effective FTP (WKT-19). A steady block returns its resolved target;
/// a ramp returns its momentary target (WKT-11, LIVE-01).
pub fn momentary_target(
    block: &Block,
    scale: &FtpScale,
    elapsed_ms: i64,
) -> Result<Watt, DomainError> {
    let resolved = scale.resolve_spec(&block.target)?;
    Ok(resolved_at(&resolved, block.duration_s, elapsed_ms))
}

fn resolved_at(resolved: &ResolvedTarget, duration_s: u32, elapsed_ms: i64) -> Watt {
    if !resolved.ramp || resolved.from == resolved.to {
        return resolved.from;
    }
    let duration_ms = i64::from(duration_s.max(1)) * 1_000;
    let at = elapsed_ms.clamp(0, duration_ms);
    if at == 0 {
        return resolved.from;
    }
    if at >= duration_ms {
        return resolved.to;
    }
    let from = i64::from(resolved.from.value());
    let to = i64::from(resolved.to.value());
    let delta = (to - from).saturating_mul(at);
    // Round to the nearest watt, ties away from zero, so an ascending and the
    // reversed descending ramp mirror each other.
    let step = if delta >= 0 {
        (delta + duration_ms / 2) / duration_ms
    } else {
        -((-delta + duration_ms / 2) / duration_ms)
    };
    Watt::saturating((from + step).clamp(0, 2_500) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::build_plan;
    use crate::plan::{Segment, SegmentKind, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate};
    use crate::record::EndedBy;
    use crate::ride::Millis;
    use crate::workout::Target;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn segment(duration_s: u32, target: TargetSpec) -> Segment {
        Segment {
            kind: SegmentKind::Work,
            label: "Block".into(),
            duration_s,
            target,
            cadence_rpm: None,
        }
    }

    fn plan_of(blocks: Vec<Segment>) -> Plan {
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-execution").unwrap(),
            "Execution",
            "Blocks for the executor arithmetic.",
            false,
            None,
            blocks.into_iter().map(TemplatePart::Segment).collect(),
        )
        .unwrap();
        build_plan(&template, None).unwrap()
    }

    #[test]
    fn a_steady_block_resolves_to_one_target_throughout() {
        let plan = plan_of(vec![segment(
            10,
            TargetSpec::Power(Target::PercentFtp(125)),
        )]);
        let scale = FtpScale::starting_at(watts(200), 0);
        let block = plan.block(0).unwrap();
        for elapsed in [0, 1, 5_000, 9_999, 10_000, 25_000] {
            assert_eq!(
                momentary_target(block, &scale, elapsed).unwrap(),
                watts(250),
                "steady block at {elapsed} ms"
            );
        }
    }

    #[test]
    fn a_ramp_resolves_to_its_momentary_target_and_holds_its_endpoints() {
        let plan = plan_of(vec![segment(
            10,
            TargetSpec::Ramp {
                from: Target::PercentFtp(50),
                to: Target::PercentFtp(100),
            },
        )]);
        let scale = FtpScale::starting_at(watts(200), 0);
        let block = plan.block(0).unwrap();
        // 100 W -> 200 W over 10 s is 10 W/s.
        assert_eq!(momentary_target(block, &scale, 0).unwrap(), watts(100));
        assert_eq!(momentary_target(block, &scale, 1_000).unwrap(), watts(110));
        assert_eq!(momentary_target(block, &scale, 4_500).unwrap(), watts(145));
        assert_eq!(momentary_target(block, &scale, 9_999).unwrap(), watts(200));
        assert_eq!(momentary_target(block, &scale, 10_000).unwrap(), watts(200));
        assert_eq!(
            momentary_target(block, &scale, 30_000).unwrap(),
            watts(200),
            "past the end the ramp holds its end target"
        );
    }

    #[test]
    fn a_descending_ramp_mirrors_the_ascending_rounding() {
        let plan = plan_of(vec![segment(
            2,
            TargetSpec::Ramp {
                from: Target::Absolute(watts(101)),
                to: Target::Absolute(watts(100)),
            },
        )]);
        let scale = FtpScale::starting_at(watts(200), 0);
        let block = plan.block(0).unwrap();
        // Halfway is 100.5: half-up on the way up and half-away on the way
        // down are the same nearest-watt rule.
        assert_eq!(momentary_target(block, &scale, 1_000).unwrap(), watts(100));
        let up = plan_of(vec![segment(
            2,
            TargetSpec::Ramp {
                from: Target::Absolute(watts(100)),
                to: Target::Absolute(watts(101)),
            },
        )]);
        assert_eq!(
            momentary_target(up.block(0).unwrap(), &scale, 1_000).unwrap(),
            watts(101)
        );
    }

    #[test]
    fn the_ramp_endpoints_are_scaled_against_the_effective_ftp() {
        let plan = plan_of(vec![segment(
            4,
            TargetSpec::Ramp {
                from: Target::PercentFtp(50),
                to: Target::PercentFtp(100),
            },
        )]);
        let scale = FtpScale::starting_at(watts(200), 10);
        let block = plan.block(0).unwrap();
        // 110 % of 200 W = 220 W: 110 W -> 220 W over 4 s.
        assert_eq!(momentary_target(block, &scale, 0).unwrap(), watts(110));
        assert_eq!(momentary_target(block, &scale, 2_000).unwrap(), watts(165));
        assert_eq!(momentary_target(block, &scale, 4_000).unwrap(), watts(220));
    }

    #[test]
    fn the_cursor_crosses_a_boundary_on_the_boundary_tick_and_never_before() {
        let plan = plan_of(vec![
            segment(10, TargetSpec::Power(Target::PercentFtp(50))),
            segment(10, TargetSpec::Power(Target::PercentFtp(100))),
            segment(10, TargetSpec::Power(Target::PercentFtp(75))),
        ]);
        let on_boundary = advance_block(&plan, 0, 0, 9_999);
        assert_eq!(on_boundary.index, 0);
        assert_eq!(on_boundary.crossed, 0);
        let at_boundary = advance_block(&plan, 0, 0, 10_000);
        assert_eq!(at_boundary.index, 1);
        assert_eq!(at_boundary.started_at_ms, 10_000);
        assert_eq!(at_boundary.crossed, 1);
        let next = advance_block(&plan, 1, 10_000, 20_000);
        assert_eq!(next.index, 2);
        assert_eq!(next.started_at_ms, 20_000);
        // Past the last block's end the cursor stays on the last block.
        let end = advance_block(&plan, 2, 20_000, 99_000);
        assert_eq!(end.index, 2);
        assert_eq!(end.started_at_ms, 20_000);
        assert_eq!(end.crossed, 0);
    }

    #[test]
    fn a_jump_over_two_boundaries_lands_on_the_executing_block() {
        let plan = plan_of(vec![
            segment(10, TargetSpec::Power(Target::PercentFtp(50))),
            segment(10, TargetSpec::Power(Target::PercentFtp(100))),
            segment(10, TargetSpec::Power(Target::PercentFtp(75))),
        ]);
        let jumped = advance_block(&plan, 0, 0, 25_000);
        assert_eq!(jumped.index, 2);
        assert_eq!(jumped.started_at_ms, 20_000);
        assert_eq!(jumped.crossed, 2);
    }

    #[test]
    fn the_cadence_window_is_configurable_and_validated() {
        let default = CadenceWindow::default();
        assert_eq!(default.low_rpm, 60);
        assert_eq!(default.high_rpm, 120);
        assert!(default.contains(60));
        assert!(default.contains(120));
        assert!(!default.contains(59));
        assert!(!default.contains(121));

        let tight = CadenceWindow::new(70, 95).unwrap();
        assert!(tight.contains(70) && tight.contains(95));
        assert!(!tight.contains(69) && !tight.contains(96));

        assert_eq!(
            CadenceWindow::new(0, 90).unwrap_err(),
            DomainError::InvalidCadenceWindow {
                low_rpm: 0,
                high_rpm: 90
            }
        );
        assert_eq!(
            CadenceWindow::new(100, 90).unwrap_err(),
            DomainError::InvalidCadenceWindow {
                low_rpm: 100,
                high_rpm: 90
            }
        );
    }

    #[test]
    fn the_smoothing_policy_defaults_to_three_seconds_and_refuses_other_windows() {
        let policy = SmoothingPolicy::default();
        assert_eq!(policy.window_seconds(), 3);
        assert_eq!(
            SmoothingPolicy::from_window_seconds(0),
            Some(SmoothingPolicy::Off)
        );
        for seconds in [1, 3, 5, 10] {
            assert_eq!(
                SmoothingPolicy::from_window_seconds(seconds),
                Some(SmoothingPolicy::MovingWindow { seconds })
            );
        }
        for refused in [2, 4, 7, 11] {
            assert_eq!(SmoothingPolicy::from_window_seconds(refused), None);
        }
    }

    #[test]
    fn the_default_erg_policy_carries_the_wkt_11_parameters() {
        let policy = ErgPolicy::default();
        assert_eq!(policy.ramp, RampPolicy::LinearMomentary);
        assert_eq!(policy.smoothing.window_seconds(), 3);
        assert_eq!(policy.cadence_window, CadenceWindow::default());
        assert_eq!(policy.boundary_write_bound_ms, 1_000);
    }

    fn three_block_plan() -> Plan {
        plan_of(vec![
            segment(10, TargetSpec::Power(Target::PercentFtp(50))),
            segment(10, TargetSpec::Power(Target::PercentFtp(100))),
            segment(20, TargetSpec::Power(Target::PercentFtp(75))),
        ])
    }

    fn at(ms: i64, block_index: u32, kind: InterventionKind) -> RideIntervention {
        RideIntervention::new(Millis::from_millis(ms), block_index, kind)
    }

    #[test]
    fn a_resumed_plan_lands_on_the_block_executing_at_the_restart() {
        let plan = three_block_plan();
        let inside_first = resume_execution(&plan, ControlMode::Erg, &[], 5_000);
        assert_eq!(inside_first.block_index, 0);
        assert_eq!(inside_first.block_started_at_ms, 0);
        assert_eq!(inside_first.mode, ControlMode::Erg);
        assert_eq!(inside_first.step_count, 0);
        assert!(!inside_first.execution_ended());

        // The downtime crossed the block 0 boundary (10 s): the cursor lands on
        // block 1 as of its boundary, not one tick later and never on block 0.
        let on_boundary = resume_execution(&plan, ControlMode::Erg, &[], 10_000);
        assert_eq!(on_boundary.block_index, 1);
        assert_eq!(on_boundary.block_started_at_ms, 10_000);
        // A jump over two boundaries lands on the third block, which started
        // at 20 s; the crossed boundaries are not replayed.
        let jumped = resume_execution(&plan, ControlMode::Erg, &[], 25_000);
        assert_eq!(jumped.block_index, 2);
        assert_eq!(jumped.block_started_at_ms, 20_000);
        // Past the last block the plan holds its last block (WKT-11).
        let past_end = resume_execution(&plan, ControlMode::Erg, &[], 99_000);
        assert_eq!(past_end.block_index, 2);
        assert_eq!(past_end.block_started_at_ms, 20_000);
    }

    #[test]
    fn a_resumed_plan_follows_next_scale_and_mode_interventions() {
        let plan = three_block_plan();
        let interventions = vec![
            at(3_000, 1, InterventionKind::NextBlock),
            at(
                4_000,
                1,
                InterventionKind::ScaleStep {
                    step_count: 5,
                    effective_ftp_w: watts(210),
                },
            ),
            at(
                6_000,
                1,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Sim,
                },
            ),
            at(7_000, 1, InterventionKind::Pause),
            at(8_000, 1, InterventionKind::Resume { lead_in_ms: 5_000 }),
        ];
        let resumed = resume_execution(&plan, ControlMode::Erg, &interventions, 9_000);
        assert_eq!(
            resumed.block_index, 1,
            "Next moved to the destination block"
        );
        assert_eq!(
            resumed.block_started_at_ms, 3_000,
            "the manual Next restarts its block at the intervention time"
        );
        assert_eq!(
            resumed.step_count, 5,
            "the last ScaleStep carries the count d"
        );
        assert_eq!(resumed.mode, ControlMode::Sim, "the last ModeSwitch rules");
        assert!(!resumed.execution_ended());

        // A natural boundary after a manual Next still moves on from the
        // manual start: block 1 ends 10 s after Next, so 13 s is block 2.
        let after_boundary = resume_execution(&plan, ControlMode::Erg, &interventions, 13_000);
        assert_eq!(after_boundary.block_index, 2);
        assert_eq!(after_boundary.block_started_at_ms, 13_000);

        // Interventions recorded after the restart are ignored.
        let earlier = resume_execution(&plan, ControlMode::Erg, &interventions, 2_000);
        assert_eq!(earlier.block_index, 0);
        assert_eq!(earlier.mode, ControlMode::Erg);
        assert_eq!(earlier.step_count, 0);
    }

    #[test]
    fn an_ended_by_mark_stops_plan_execution_at_its_own_time() {
        let plan = three_block_plan();
        let interventions = vec![
            at(4_000, 0, InterventionKind::Pause),
            at(12_000, 1, InterventionKind::EndedBy(EndedBy::Athlete)),
            at(15_000, 2, InterventionKind::NextBlock),
        ];
        let resumed = resume_execution(&plan, ControlMode::Erg, &interventions, 60_000);
        assert!(resumed.execution_ended());
        assert_eq!(resumed.ended_at_ms, Some(12_000));
        assert_eq!(resumed.execution_at_ms(60_000), 12_000);
        assert_eq!(
            resumed.block_index, 1,
            "position is where the ride ended, not where the app came back"
        );
        assert_eq!(resumed.block_started_at_ms, 10_000);
    }

    #[test]
    fn advancing_an_empty_plan_keeps_the_cursor_as_given() {
        let empty = Plan {
            workout_id: WorkoutId::new("empty-execution").unwrap(),
            name: "Empty".into(),
            repeat_count: None,
            blocks: Vec::new(),
            total_duration_s: 0,
        };
        assert!(empty.is_empty());
        let cursor = advance_block(&empty, 3, 1_000, 99_000);
        assert_eq!(
            cursor,
            BlockCursor {
                index: 3,
                started_at_ms: 1_000,
                crossed: 0,
            },
            "an empty plan has no boundary to cross and moves nothing"
        );
    }

    #[test]
    fn block_elapsed_runs_from_zero_to_the_full_duration_and_clamps() {
        let plan = three_block_plan();
        let block = plan.block(0).unwrap();
        assert_eq!(block.duration_s, 10);
        assert_eq!(block_elapsed_ms(block, 0, 0), 0, "start of the block");
        assert_eq!(block_elapsed_ms(block, 0, 5_000), 5_000, "middle");
        assert_eq!(
            block_elapsed_ms(block, 0, 10_000),
            10_000,
            "end of the block"
        );
        assert_eq!(
            block_elapsed_ms(block, 0, 25_000),
            10_000,
            "past the end the ramp holds its end target"
        );
        assert_eq!(
            block_elapsed_ms(block, 5_000, 2_000),
            0,
            "before the block start is 0"
        );
        assert_eq!(
            block_elapsed_ms(block, 5_000, 15_000),
            10_000,
            "a block that starts late still ends after its own duration"
        );
        // The same elapsed value drives the momentary target of a ramp.
        let ramp_plan = plan_of(vec![segment(
            10,
            TargetSpec::Ramp {
                from: Target::PercentFtp(50),
                to: Target::PercentFtp(100),
            },
        )]);
        let ramp_block = ramp_plan.block(0).unwrap();
        let scale = FtpScale::starting_at(watts(200), 0);
        let elapsed = block_elapsed_ms(ramp_block, 2_000, 7_000);
        assert_eq!(elapsed, 5_000);
        assert_eq!(
            momentary_target(ramp_block, &scale, elapsed).unwrap(),
            watts(150)
        );
    }

    #[test]
    fn a_next_block_row_never_moves_the_cursor_backwards() {
        let plan = three_block_plan();
        // At 12 s the ride executes block 1 (10..20 s). A stored NextBlock row
        // whose destination is the earlier block 0 must not rewind the cursor;
        // the natural position stands.
        let interventions = vec![at(12_000, 0, InterventionKind::NextBlock)];
        let resumed = resume_execution(&plan, ControlMode::Erg, &interventions, 13_000);
        assert_eq!(resumed.block_index, 1);
        assert_eq!(resumed.block_started_at_ms, 10_000);
        assert_eq!(resumed.mode, ControlMode::Erg);
        assert_eq!(resumed.step_count, 0);

        // A destination past the last block clamps to the last block, and a
        // NextBlock to the block already executing restarts it at that time.
        let at_last = vec![at(12_000, 99, InterventionKind::NextBlock)];
        let clamped = resume_execution(&plan, ControlMode::Erg, &at_last, 13_000);
        assert_eq!(clamped.block_index, 2);
        assert_eq!(clamped.block_started_at_ms, 12_000);

        let same_block = vec![at(12_000, 1, InterventionKind::NextBlock)];
        let restarted = resume_execution(&plan, ControlMode::Erg, &same_block, 13_000);
        assert_eq!(restarted.block_index, 1);
        assert_eq!(restarted.block_started_at_ms, 12_000);
    }

    #[test]
    fn the_off_smoothing_policy_reads_raw_with_a_zero_window() {
        let off = SmoothingPolicy::from_window_seconds(0).unwrap();
        assert_eq!(off, SmoothingPolicy::Off);
        assert_eq!(off.window_seconds(), 0, "raw reading has no window");
        assert_ne!(
            SmoothingPolicy::Off.window_seconds(),
            DEFAULT_SMOOTHING_SECONDS
        );
        assert_eq!(
            SmoothingPolicy::Off,
            SmoothingPolicy::Off,
            "the off policy is one value, chosen by the 0 s window"
        );
    }
}
