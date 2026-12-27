//! The mid-workout ERG ↔ SIM switch (WKT-17, WKT-18, DEV-08, §8.8).
//!
//! A switch is a per-ride event: it releases or commands the setpoint, picks
//! the SIM gear, records one `ModeSwitch` row and never touches the stored
//! start mode (WKT-17), the ride clock or the recording. The rule lives here so
//! the use case (`sb-app`) only carries out the port writes the answer names.
//!
//! Operator answers 2026-12-27 encoded here:
//!
//! * a switch resets the setpoint fault and the retry ladder's backoff — the
//!   next target starts fresh at write 1 ([`SetpointMachine::command`]), and
//!   the fault of the target that was enforced is closed at the switch
//!   ([`FaultMonitor::on_mode_switch`]);
//! * a switch is **not** a block boundary: it is no time segment and starts no
//!   new interval, so the reconnect ladder is neither hurried nor reset
//!   ([`LadderStep::Untouched`] against the block-boundary [`LadderStep::Boundary`]);
//! * a switch while the control device is disconnected and reconnecting is
//!   accepted — the ride moves now, the port write follows the reconnect
//!   (no release goes into the void; the ERG target is re-applied by the
//!   reconnect itself, [`ModeSwitchEffect::deferred`]).

use crate::error::DomainError;
use crate::execution::momentary_target;
use crate::fault::FaultMonitor;
use crate::gear::{GearLevel, GearWattModel};
use crate::mode::ControlMode;
use crate::plan::Block;
use crate::reconnect::ReconnectLadder;
use crate::record::{InterventionKind, RideIntervention};
use crate::ride::Millis;
use crate::scale::FtpScale;
use crate::setpoint::SetpointMachine;
use crate::workout::Watt;

/// §8.8 rule 5: the refusal of a switch to SIM on a trainer that does not
/// expose the FTMS simulation control. The ride stays in ERG.
pub const SIM_UNSUPPORTED_REASON: &str =
    "the trainer does not expose simulation control (SIM); staying in ERG";

/// What the control link can do right now (DEV-01, DEV-05, DEV-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchLink {
    /// A connected trainer accepts control writes; the flags are its own
    /// capability report (simulation control, resistance target).
    Live { simulation: bool, resistance: bool },
    /// No control channel: a read-only trainer (DEV-01) or no device (DEV-05)
    /// — the switch is a pure mode change and writes nothing.
    RecordOnly,
    /// The control device is disconnected and its reconnect ladder is running
    /// (DEV-07): the switch is accepted as intent and applied after the
    /// reconnect.
    Reconnecting,
}

/// The ERG target a switch puts in force (SIM → ERG) or selects the SIM gear
/// against (ERG → SIM), resolved against the effective FTP in force (WKT-19).
#[derive(Debug, Clone, Copy)]
pub enum SwitchTarget<'a> {
    /// A planned ride: the executing block's target at `elapsed_ms` against
    /// the scale in force; a ramp resolves to its momentary target.
    Plan {
        block: &'a Block,
        scale: &'a FtpScale,
        elapsed_ms: i64,
    },
    /// A free ride's manual watt target (WKT-26), or the effective-FTP
    /// fallback when the ride carries no target.
    Manual(Watt),
}

impl SwitchTarget<'_> {
    /// The watts the target stands for right now.
    pub fn resolve(&self) -> Result<Watt, DomainError> {
        match self {
            SwitchTarget::Plan {
                block,
                scale,
                elapsed_ms,
            } => momentary_target(block, scale, *elapsed_ms),
            SwitchTarget::Manual(watts) => Ok(*watts),
        }
    }
}

/// Why a switch is refused (WKT-18, DEV-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchRefusal {
    /// The trainer does not expose the simulation control: the switch to SIM
    /// is refused with this reason and the ride stays in ERG.
    NoSimulation,
}

impl SwitchRefusal {
    /// The labelled reason the refusal is shown with.
    pub fn reason(self) -> &'static str {
        match self {
            SwitchRefusal::NoSimulation => SIM_UNSUPPORTED_REASON,
        }
    }
}

/// What a switch does to the reconnect ladder (DEV-07; operator answer
/// 2026-12-27): nothing. A switch is no time segment and starts no new
/// interval, so the block-boundary rule — the next control attempt due at
/// once — does not apply to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LadderStep {
    /// Leave the ladder exactly as it is: the mode switch's own answer.
    #[default]
    Untouched,
    /// A block boundary (a new interval) asks the trainer back at once:
    /// [`ReconnectLadder::hurry`] shortens the wait, the counter is kept.
    Boundary,
}

impl LadderStep {
    /// Apply the step to the reconnect ladder at monotonic time `now`.
    /// Answers whether the wait was shortened.
    pub fn apply(self, ladder: &mut ReconnectLadder, now: Millis) -> bool {
        match self {
            LadderStep::Untouched => false,
            LadderStep::Boundary => ladder.hurry(now),
        }
    }
}

/// What an accepted switch does (WKT-18, §8.8). Deliberately absent: the
/// stored start mode (WKT-17), the ride clock and the recording — a switch
/// changes none of them.
#[derive(Debug, Clone)]
pub struct ModeSwitchEffect {
    /// The mode in force after the switch.
    pub mode: ControlMode,
    /// Whether a release command goes to the trainer (ERG → SIM on a live
    /// link; never on a record-only ride).
    pub release: bool,
    /// The SIM gear the switch determines (`None` on the ERG direction).
    pub gear: Option<GearLevel>,
    /// The gear written to the trainer: only when the trainer accepts gear
    /// writes (resistance capability) — the gear is shown either way.
    pub gear_write: Option<GearLevel>,
    /// The target in ERG, resolved against the effective FTP in force.
    pub target: Option<Watt>,
    /// Whether the target is enforced by the setpoint machine (false in SIM
    /// and on a record-only ride).
    pub enforcing: bool,
    /// The setpoint machine after the switch: fresh — a new target (or none
    /// in SIM), the fault stand and the retry ladder reset (operator answer
    /// 2026-12-27).
    pub setpoint: SetpointMachine,
    /// The pending retry time after the switch: `None` — the backoff is reset.
    pub retry_due: Option<Millis>,
    /// What the switch does to the reconnect ladder: nothing.
    pub ladder: LadderStep,
    /// The switch was accepted while the control device was disconnected and
    /// reconnecting (DEV-07; operator answer 2026-12-27): the ride moves to
    /// `mode` and the effect stands, but the port write waits for the
    /// reconnect — the ERG target is re-applied by the reconnect's own
    /// re-apply path, and no release is replayed (a reconnected trainer holds
    /// no target until one is written).
    pub deferred: bool,
    /// The one `ModeSwitch` row, with the ride time and block index of the
    /// switch.
    pub intervention: RideIntervention,
}

/// The answer of [`ModeSwitch::decide`].
#[derive(Debug, Clone)]
pub enum ModeSwitchDecision {
    /// The requested mode is already in force: nothing happens, no row.
    Noop,
    /// Refused with its reason; the ride stays in `from`.
    Refused(SwitchRefusal),
    /// Accepted: the effect the use case carries out (`deferred` when the
    /// control link was reconnecting: the ride moves now, the port write
    /// follows the reconnect).
    Applied(ModeSwitchEffect),
}

/// One switch request and the ride state it is decided against.
#[derive(Debug, Clone, Copy)]
pub struct ModeSwitch<'a> {
    /// The mode in force right now.
    pub from: ControlMode,
    /// The mode asked for.
    pub to: ControlMode,
    /// The link state right now.
    pub link: SwitchLink,
    /// The ride time of the switch.
    pub at: Millis,
    /// The block the ride is in.
    pub block_index: u32,
    /// Whether the ride is paused (the ERG target is then held at the 20 %
    /// step-down and the setpoint stays diverted until resume, LIVE-12).
    pub paused: bool,
    /// The setpoint machine before the switch.
    pub setpoint: &'a SetpointMachine,
    /// The learned watts-per-gear model of the control trainer (WKT-26).
    pub gear_watts: &'a GearWattModel,
    /// The SIM gear the athlete chose this ride, if any (WKT-26: it returns).
    pub remembered_gear: Option<GearLevel>,
    /// The ERG target in force / asked for.
    pub target: SwitchTarget<'a>,
}

impl ModeSwitch<'_> {
    /// Decide the switch. Pure: the same inputs always answer the same result.
    pub fn decide(&self) -> Result<ModeSwitchDecision, DomainError> {
        if self.from == self.to {
            return Ok(ModeSwitchDecision::Noop);
        }
        // WKT-18, §8.8 rule 5: a trainer without simulation control refuses
        // the switch to SIM with its reason; the ride stays in ERG.
        if self.to == ControlMode::Sim
            && matches!(
                self.link,
                SwitchLink::Live {
                    simulation: false,
                    ..
                }
            )
        {
            return Ok(ModeSwitchDecision::Refused(SwitchRefusal::NoSimulation));
        }
        // Operator answer 2026-12-27: a switch while the control device is
        // disconnected and reconnecting is accepted — the ride moves now and
        // the port write is applied after the reconnect.
        let deferred = self.link == SwitchLink::Reconnecting;
        let target = self.target.resolve()?;
        Ok(ModeSwitchDecision::Applied(match self.to {
            ControlMode::Sim => self.enter_sim(target, deferred),
            ControlMode::Erg => self.enter_erg(target, deferred)?,
        }))
    }

    /// ERG → SIM (WKT-18, §8.8 rule 2): one release frees the setpoint, the
    /// target stays as the displayed reference, the SIM gear is determined
    /// against the current target and written when the trainer accepts it.
    fn enter_sim(&self, gear_target: Watt, deferred: bool) -> ModeSwitchEffect {
        let gear = match self.remembered_gear {
            Some(gear) => gear,
            None => self.gear_watts.gear_for_watt(gear_target),
        };
        // A record-only ride and a switch remembered while the link was
        // reconnecting write nothing: the gear is determined and shown either
        // way, and no release goes into the void.
        let (release, gear_write) = match self.link {
            SwitchLink::Live { resistance, .. } if !deferred => (true, resistance.then_some(gear)),
            _ => (false, None),
        };
        let mut setpoint = self.setpoint.clone();
        setpoint.release_to_sim();
        ModeSwitchEffect {
            mode: ControlMode::Sim,
            release,
            gear: Some(gear),
            gear_write,
            target: None,
            enforcing: false,
            setpoint,
            retry_due: None,
            ladder: LadderStep::Untouched,
            deferred,
            intervention: self.intervention(ControlMode::Sim),
        }
    }

    /// SIM → ERG (WKT-18, §8.8 rule 3): the target the plan calls for right
    /// now against the effective FTP in force (or the free ride's manual
    /// target) is commanded as a fresh target — fault stand and retry ladder
    /// reset (operator answer 2026-12-27). On a record-only ride the target
    /// stays visible, the machine stays `idle` and nothing is enforced. While
    /// the link is reconnecting the target is commanded as the ride's intent
    /// and written after the reconnect (DEV-07 re-apply).
    fn enter_erg(&self, target: Watt, deferred: bool) -> Result<ModeSwitchEffect, DomainError> {
        let (setpoint, enforcing) = match self.link {
            SwitchLink::Live { .. } | SwitchLink::Reconnecting => {
                let mut setpoint = self.setpoint.clone();
                setpoint.command(target)?;
                if self.paused {
                    // While paused the target is held at the 20 % step-down
                    // and the full target returns on resume (LIVE-12).
                    setpoint.pause();
                }
                (setpoint, true)
            }
            SwitchLink::RecordOnly => (self.setpoint.clone(), false),
        };
        Ok(ModeSwitchEffect {
            mode: ControlMode::Erg,
            release: false,
            gear: None,
            gear_write: None,
            target: Some(target),
            enforcing,
            setpoint,
            retry_due: None,
            ladder: LadderStep::Untouched,
            deferred,
            intervention: self.intervention(ControlMode::Erg),
        })
    }

    fn intervention(&self, to: ControlMode) -> RideIntervention {
        RideIntervention::new(
            self.at,
            self.block_index,
            InterventionKind::ModeSwitch { to },
        )
    }
}

impl ModeSwitchEffect {
    /// Close the ERG fault of the target the ride was enforcing at the switch
    /// (operator answer 2026-12-27): a switch is a fresh start, not a retry.
    pub fn clear_fault(&self, monitor: &mut FaultMonitor) {
        monitor.on_mode_switch(self.intervention.at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{DeviceId, Metric, SourceId};
    use crate::fault::{FaultEvent, FaultMonitor};
    use crate::gear::GearLevel;
    use crate::mode::ControlMode;
    use crate::plan::{
        Plan, Segment, SegmentKind, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate,
        build_plan,
    };
    use crate::record::{RideHeader, RideIntervention, StartModeSource};
    use crate::ride::{Millis, RideId, RideLog, Sample};
    use crate::scale::FtpScale;
    use crate::setpoint::{Diverted, Fault, SetpointMachine, SetpointState};
    use crate::workout::{Target, Watt};

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn gear(value: u8) -> GearLevel {
        GearLevel::new(value).unwrap()
    }

    fn at(ms: i64) -> Millis {
        Millis::from_millis(ms)
    }

    /// Work 10 min at 100 % FTP, then work 10 min at 80 %.
    fn plan() -> Plan {
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-mode-switch").unwrap(),
            "Mode switch",
            "Two steady blocks for the switch rule.",
            false,
            None,
            vec![
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Ten".into(),
                    duration_s: 600,
                    target: TargetSpec::Power(Target::PercentFtp(100)),
                    cadence_rpm: None,
                }),
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Eight".into(),
                    duration_s: 600,
                    target: TargetSpec::Power(Target::PercentFtp(80)),
                    cadence_rpm: None,
                }),
            ],
        )
        .unwrap();
        build_plan(&template, None).unwrap()
    }

    fn request<'a>(
        from: ControlMode,
        to: ControlMode,
        link: SwitchLink,
        setpoint: &'a SetpointMachine,
        model: &'a GearWattModel,
        target: SwitchTarget<'a>,
    ) -> ModeSwitch<'a> {
        ModeSwitch {
            from,
            to,
            link,
            at: at(120_000),
            block_index: 1,
            paused: false,
            setpoint,
            gear_watts: model,
            remembered_gear: None,
            target,
        }
    }

    fn applied(request: &ModeSwitch<'_>) -> ModeSwitchEffect {
        match request.decide().expect("the switch decides") {
            ModeSwitchDecision::Applied(effect) => effect,
            other => panic!("expected an applied switch, got {other:?}"),
        }
    }

    fn live() -> SwitchLink {
        SwitchLink::Live {
            simulation: true,
            resistance: true,
        }
    }

    /// The learned watts per gear used by the gear tests: gear 1 at 100 W,
    /// gear 3 at 180 W and gear 5 at 260 W.
    fn model() -> GearWattModel {
        GearWattModel::from_pairs([
            (gear(1), watts(100)),
            (gear(3), watts(180)),
            (gear(5), watts(260)),
        ])
    }

    fn erg_machine_at(target: Watt) -> SetpointMachine {
        let mut machine = SetpointMachine::new();
        machine.command(target).unwrap();
        machine.settled_in_band();
        machine
    }

    fn sim_machine_at(target: Watt) -> SetpointMachine {
        let mut machine = SetpointMachine::new();
        machine.command(target).unwrap();
        machine.release_to_sim();
        machine
    }

    #[test]
    fn erg_to_sim_releases_and_stops_enforcing() {
        let machine = erg_machine_at(watts(200));
        let model = model();
        let switch = request(
            ControlMode::Erg,
            ControlMode::Sim,
            live(),
            &machine,
            &model,
            SwitchTarget::Manual(watts(200)),
        );
        let effect = applied(&switch);
        assert_eq!(effect.mode, ControlMode::Sim);
        assert!(effect.release, "one release frees the setpoint");
        assert_eq!(
            effect.gear,
            Some(gear(3)),
            "the SIM gear is the learned gear at or below the target (200 W → 180 W)"
        );
        assert_eq!(
            effect.gear_write,
            Some(gear(3)),
            "the trainer accepts gear writes"
        );
        assert_eq!(effect.target, None, "ERG → SIM sets no ERG target");
        assert!(!effect.enforcing, "in SIM the target is a reference");
        assert_eq!(effect.setpoint.state(), SetpointState::Idle);
        assert_eq!(effect.setpoint.diverted(), Some(Diverted::Sim));
        assert!(!effect.setpoint.is_enforcing());
        assert_eq!(
            effect.setpoint.target(),
            Some(watts(200)),
            "the target stays the displayed reference"
        );

        // Without the resistance capability the gear is still determined and
        // shown — nothing is written (DEV-08).
        let no_resistance = ModeSwitch {
            link: SwitchLink::Live {
                simulation: true,
                resistance: false,
            },
            ..switch
        };
        let effect = applied(&no_resistance);
        assert!(
            effect.release,
            "the release does not need the resistance target"
        );
        assert_eq!(effect.gear, Some(gear(3)));
        assert_eq!(effect.gear_write, None);

        // A gear the athlete chose this ride returns and is written again.
        let remembered = ModeSwitch {
            remembered_gear: Some(gear(7)),
            ..switch
        };
        let effect = applied(&remembered);
        assert_eq!(effect.gear, Some(gear(7)));
        assert_eq!(effect.gear_write, Some(gear(7)));

        // An unknown watt/gear relation answers the fallback gear 2.
        let empty = GearWattModel::new();
        let unknown = request(
            ControlMode::Erg,
            ControlMode::Sim,
            live(),
            &machine,
            &empty,
            SwitchTarget::Manual(watts(200)),
        );
        assert_eq!(applied(&unknown).gear, Some(gear(2)));
    }

    #[test]
    fn sim_is_refused_with_a_reason_when_the_trainer_lacks_simulation() {
        let machine = sim_machine_at(watts(200));
        let model = GearWattModel::new();
        let switch = request(
            ControlMode::Erg,
            ControlMode::Sim,
            SwitchLink::Live {
                simulation: false,
                resistance: true,
            },
            &machine,
            &model,
            SwitchTarget::Manual(watts(200)),
        );
        match switch.decide().expect("a refusal is a decision") {
            ModeSwitchDecision::Refused(refusal) => {
                assert_eq!(refusal, SwitchRefusal::NoSimulation);
                assert_eq!(refusal.reason(), SIM_UNSUPPORTED_REASON);
                assert!(
                    refusal.reason().contains("simulation"),
                    "the reason names the missing simulation control"
                );
                assert!(
                    refusal.reason().contains("ERG"),
                    "and says the ride stays in ERG"
                );
            }
            other => panic!("expected a refusal, got {other:?}"),
        }

        // A record-only ride has no trainer that could refuse it: the switch
        // is a pure mode change.
        let record_only = ModeSwitch {
            link: SwitchLink::RecordOnly,
            ..switch
        };
        assert!(matches!(
            record_only.decide().unwrap(),
            ModeSwitchDecision::Applied(_)
        ));

        // Asking for the mode already in force is a no-op in either direction.
        for mode in [ControlMode::Erg, ControlMode::Sim] {
            let same = ModeSwitch {
                from: mode,
                to: mode,
                link: SwitchLink::Live {
                    simulation: false,
                    resistance: false,
                },
                ..switch
            };
            assert!(
                matches!(same.decide().unwrap(), ModeSwitchDecision::Noop),
                "asking for the mode in force is a no-op"
            );
        }
    }

    #[test]
    fn sim_to_erg_takes_the_plan_target_against_the_effective_ftp() {
        let plan = plan();
        let block = plan.block(1).expect("the 80 % block");
        // 105 % scale on a 200 W base: the effective FTP is 210 W, so the
        // 80 % block asks for 168 W — not the plan's 160 W.
        let scale = FtpScale::starting_at(watts(200), 5);
        assert_eq!(scale.effective_ftp(), watts(210));
        let machine = sim_machine_at(watts(200));
        let model = model();
        let switch = request(
            ControlMode::Sim,
            ControlMode::Erg,
            live(),
            &machine,
            &model,
            SwitchTarget::Plan {
                block,
                scale: &scale,
                elapsed_ms: 0,
            },
        );
        let effect = applied(&switch);
        assert_eq!(effect.mode, ControlMode::Erg);
        assert_eq!(
            effect.target,
            Some(watts(168)),
            "80 % of the effective 210 W FTP"
        );
        assert!(effect.enforcing);
        assert!(!effect.release, "SIM → ERG releases nothing");
        assert_eq!(effect.gear, None);
        assert_eq!(effect.setpoint.state(), SetpointState::Requested);
        assert_eq!(effect.setpoint.target(), Some(watts(168)));
        assert_eq!(
            effect.setpoint.writes(),
            1,
            "the target starts at write 1, the ordinary ladder (§9.4)"
        );
        assert_eq!(
            effect.setpoint.diverted(),
            None,
            "the SIM diversion is lifted"
        );

        // The base scale (100 %) asks for the plan's own 160 W: the target
        // follows the scale in force (WKT-19).
        let base = FtpScale::starting_at(watts(200), 0);
        let unscaled = request(
            ControlMode::Sim,
            ControlMode::Erg,
            live(),
            &machine,
            &model,
            SwitchTarget::Plan {
                block,
                scale: &base,
                elapsed_ms: 0,
            },
        );
        assert_eq!(applied(&unscaled).target, Some(watts(160)));

        // A free ride's manual watt target is taken as it is (WKT-26).
        let manual = request(
            ControlMode::Sim,
            ControlMode::Erg,
            live(),
            &machine,
            &model,
            SwitchTarget::Manual(watts(230)),
        );
        assert_eq!(applied(&manual).target, Some(watts(230)));
    }

    #[test]
    fn sim_to_erg_on_a_record_only_ride_writes_nothing_and_stays_idle() {
        let machine = sim_machine_at(watts(200));
        let model = model();
        let switch = request(
            ControlMode::Sim,
            ControlMode::Erg,
            SwitchLink::RecordOnly,
            &machine,
            &model,
            SwitchTarget::Manual(watts(160)),
        );
        let effect = applied(&switch);
        assert_eq!(effect.mode, ControlMode::Erg);
        assert_eq!(
            effect.target,
            Some(watts(160)),
            "the target stays visible on the ride"
        );
        assert!(
            !effect.enforcing,
            "nothing is enforced on a record-only ride"
        );
        assert!(!effect.release, "there is nothing to release");
        assert_eq!(
            effect.setpoint.state(),
            SetpointState::Idle,
            "the setpoint machine stays idle"
        );
        assert_eq!(
            effect.setpoint.target(),
            Some(watts(200)),
            "no target is commanded"
        );
        assert_eq!(effect.setpoint.writes(), 0);

        // The way back too: the gear is determined and shown, nothing written.
        let erg = erg_machine_at(watts(200));
        let back = request(
            ControlMode::Erg,
            ControlMode::Sim,
            SwitchLink::RecordOnly,
            &erg,
            &model,
            SwitchTarget::Manual(watts(200)),
        );
        let effect = applied(&back);
        assert_eq!(effect.mode, ControlMode::Sim);
        assert!(!effect.release, "no release on a record-only ride");
        assert_eq!(effect.gear, Some(gear(3)), "the gear is still determined");
        assert_eq!(effect.gear_write, None, "and never written");
        assert!(!effect.enforcing);
    }

    #[test]
    fn a_mode_switch_resets_the_setpoint_fault_and_backoff() {
        // ERG with an open fault at the end of the retry ladder: the six-write
        // budget is spent and the machine stands at `advisory`.
        let mut machine = erg_machine_at(watts(200));
        machine.fault(Fault::Deviation, true);
        while !matches!(machine.state(), SetpointState::Advisory) {
            machine.retry(true);
        }
        assert!(machine.writes() > 1, "the ladder was part-way or spent");

        // SIM → ERG commands the fresh target: write 1, requested, the fault
        // stand and the SIM diversion gone (operator answer 2026-12-27).
        let model = model();
        let switch = request(
            ControlMode::Sim,
            ControlMode::Erg,
            live(),
            &machine,
            &model,
            SwitchTarget::Manual(watts(220)),
        );
        let effect = applied(&switch);
        assert_eq!(effect.setpoint.state(), SetpointState::Requested);
        assert_eq!(effect.setpoint.writes(), 1);
        assert_eq!(effect.setpoint.diverted(), None);
        assert_eq!(effect.retry_due, None, "no retry time survives the switch");
        assert_eq!(effect.setpoint.target(), Some(watts(220)));

        // ERG → SIM releases the setpoint and clears the ladder as well: a
        // return to ERG starts fresh, never at the old backoff.
        let mut ladder = erg_machine_at(watts(200));
        ladder.fault(Fault::Deviation, true);
        ladder.retry(true);
        assert_eq!(ladder.state(), SetpointState::Retrying);
        assert!(ladder.writes() > 1);
        let to_sim = request(
            ControlMode::Erg,
            ControlMode::Sim,
            live(),
            &ladder,
            &model,
            SwitchTarget::Manual(watts(200)),
        );
        let effect = applied(&to_sim);
        assert_eq!(effect.setpoint.state(), SetpointState::Idle);
        assert_eq!(effect.setpoint.writes(), 0, "the ladder is reset");
        assert_eq!(effect.retry_due, None);
        assert_eq!(effect.setpoint.diverted(), Some(Diverted::Sim));

        // The fault of the target that was enforced is closed at the switch.
        let mut monitor = FaultMonitor::new();
        monitor.note_fault(
            at(118_000),
            Fault::Deviation,
            watts(200),
            Some(watts(150)),
            true,
        );
        assert_eq!(monitor.open_fault(), Some(Fault::Deviation));
        monitor.on_mode_switch(at(120_000));
        assert_eq!(monitor.open_fault(), None);
        assert_eq!(
            monitor.events().last().copied(),
            Some(FaultEvent::Cleared {
                at: at(120_000),
                fault: Fault::Deviation,
            })
        );
    }

    #[test]
    fn a_mode_switch_is_not_a_block_boundary() {
        // The control ladder failed once: one attempt made, the next due 2 s
        // after the failure (the 1, 2, 4, 8 s / 15 s cap ladder).
        let mut ladder = ReconnectLadder::new();
        ladder.start(at(1_000));
        ladder.failed(at(2_000));
        assert_eq!(ladder.attempts_made(), 1);
        assert_eq!(ladder.due_at(), Some(at(4_000)));
        let untouched = ladder;

        // A block boundary hurries the ladder: the attempt is due at once.
        let mut boundary = ladder;
        assert!(LadderStep::Boundary.apply(&mut boundary, at(2_500)));
        assert!(boundary.is_due(at(2_500)));
        assert_eq!(boundary.attempts_made(), 1);

        // A mode switch is no time segment and no block boundary: its answer
        // leaves the ladder exactly as it was.
        let machine = erg_machine_at(watts(200));
        let model = model();
        let switch = request(
            ControlMode::Erg,
            ControlMode::Sim,
            live(),
            &machine,
            &model,
            SwitchTarget::Manual(watts(200)),
        );
        let effect = applied(&switch);
        assert_eq!(effect.ladder, LadderStep::Untouched);
        assert!(!effect.ladder.apply(&mut ladder, at(2_500)));
        assert_eq!(ladder, untouched, "the ladder is left as it was");
        assert_eq!(ladder.attempts_made(), 1, "the counter is not reset");
        assert_eq!(ladder.due_at(), Some(at(4_000)));
        assert!(!ladder.is_due(at(3_999)));
    }

    #[test]
    fn a_mode_switch_while_disconnected_is_remembered_and_applied_after_reconnect() {
        let machine = erg_machine_at(watts(200));
        let model = model();
        let disconnected = request(
            ControlMode::Erg,
            ControlMode::Sim,
            SwitchLink::Reconnecting,
            &machine,
            &model,
            SwitchTarget::Manual(watts(200)),
        );
        // Operator answer 2026-12-27: accepted, not refused — the ride moves
        // to SIM at once and the one row is recorded, but nothing is written
        // into the void.
        let effect = applied(&disconnected);
        assert!(effect.deferred, "the port write waits for the reconnect");
        assert_eq!(effect.mode, ControlMode::Sim);
        assert!(!effect.release, "no release goes into the void");
        assert_eq!(
            effect.gear,
            Some(gear(3)),
            "the gear is determined and shown"
        );
        assert_eq!(
            effect.gear_write, None,
            "and not written while disconnected"
        );
        assert!(!effect.enforcing);
        assert_eq!(effect.setpoint.state(), SetpointState::Idle);
        assert_eq!(
            effect.intervention,
            RideIntervention::new(
                at(120_000),
                1,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Sim
                }
            )
        );
        // The machine that was handed in is untouched: the effect is the new
        // state, the use case installs it.
        assert_eq!(machine.state(), SetpointState::Applied);
        assert_eq!(machine.target(), Some(watts(200)));

        // The live decision on the reconnected link carries the write: one
        // release and the gear, no longer deferred.
        let reconnected = ModeSwitch {
            link: live(),
            ..disconnected
        };
        let live_effect = applied(&reconnected);
        assert!(!live_effect.deferred);
        assert!(live_effect.release);
        assert_eq!(live_effect.gear_write, Some(gear(3)));

        // The other way — SIM → ERG while disconnected: accepted as the ride's
        // intent, the plan target is commanded on a fresh ladder and written
        // by the reconnect's own re-apply (mode ERG with the target on the
        // machine), no write now.
        let sim = sim_machine_at(watts(200));
        let back = request(
            ControlMode::Sim,
            ControlMode::Erg,
            SwitchLink::Reconnecting,
            &sim,
            &model,
            SwitchTarget::Manual(watts(170)),
        );
        let effect = applied(&back);
        assert!(effect.deferred);
        assert_eq!(effect.mode, ControlMode::Erg);
        assert_eq!(effect.target, Some(watts(170)));
        assert!(effect.enforcing);
        assert!(!effect.release);
        assert_eq!(effect.setpoint.state(), SetpointState::Requested);
        assert_eq!(
            effect.setpoint.target(),
            Some(watts(170)),
            "the target the reconnect's re-apply writes"
        );
        assert_eq!(
            effect.intervention.kind,
            InterventionKind::ModeSwitch {
                to: ControlMode::Erg
            }
        );
    }

    #[test]
    fn a_mode_switch_records_one_intervention_with_timestamp_and_block_index() {
        let machine = erg_machine_at(watts(200));
        let model = model();
        let switch = ModeSwitch {
            at: at(97_500),
            block_index: 2,
            ..request(
                ControlMode::Erg,
                ControlMode::Sim,
                live(),
                &machine,
                &model,
                SwitchTarget::Manual(watts(200)),
            )
        };
        let effect = applied(&switch);
        assert_eq!(
            effect.intervention,
            RideIntervention::new(
                at(97_500),
                2,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Sim
                }
            ),
            "one row, the switch time and the block index in force"
        );

        // A round trip records one row per direction.
        let sim = sim_machine_at(watts(200));
        let back = ModeSwitch {
            at: at(120_000),
            block_index: 2,
            ..request(
                ControlMode::Sim,
                ControlMode::Erg,
                live(),
                &sim,
                &model,
                SwitchTarget::Manual(watts(200)),
            )
        };
        let second = applied(&back);
        assert_eq!(second.intervention.at, at(120_000));
        assert_eq!(second.intervention.block_index, 2);
        assert_eq!(
            second.intervention.kind,
            InterventionKind::ModeSwitch {
                to: ControlMode::Erg
            }
        );
        assert_ne!(effect.intervention, second.intervention);

        // A no-op switch records nothing at all.
        let noop = ModeSwitch {
            from: ControlMode::Erg,
            to: ControlMode::Erg,
            ..switch
        };
        assert!(matches!(noop.decide().unwrap(), ModeSwitchDecision::Noop));
    }

    #[test]
    fn the_clock_and_the_recording_are_untouched_by_a_switch() {
        let mut log = RideLog::open(RideId::new("ride-mode-switch-clock").unwrap());
        for seq in 1..=3u64 {
            log.append(Sample {
                seq,
                at: at(seq as i64 * 1_000),
                source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
                power: Some(watts(200)),
                cadence_rpm: Some(90),
                heart_rate_bpm: None,
                speed_kmh: None,
            })
            .unwrap();
        }
        let samples_before = log.samples().to_vec();
        let last_seq = log.last_seq();
        assert_eq!(last_seq, 3);

        let machine = erg_machine_at(watts(200));
        let model = model();
        let switch = ModeSwitch {
            at: at(3_000),
            ..request(
                ControlMode::Erg,
                ControlMode::Sim,
                live(),
                &machine,
                &model,
                SwitchTarget::Manual(watts(200)),
            )
        };
        let effect = applied(&switch);
        // No sample is appended, dropped or rewritten by the switch.
        assert_eq!(log.samples(), samples_before.as_slice());
        assert_eq!(log.last_seq(), last_seq);
        assert_eq!(log.len(), 3);
        // The row carries the ride time the switch happened at: the clock
        // neither pauses nor jumps.
        assert_eq!(effect.intervention.at, at(3_000));
        // And the switch leaves no gap mark and no other row behind: the only
        // record it makes is the one `ModeSwitch` intervention.
        assert!(!log.is_finalised());
    }

    #[test]
    fn a_mode_switch_never_rewrites_the_start_mode_memory() {
        // WKT-17: the ride started in ERG and the stored memory says so.
        let header = RideHeader::at_start(
            RideId::new("ride-mode-memory").unwrap(),
            1_797_444_000_000,
            watts(200),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        );
        assert_eq!(header.start_mode, ControlMode::Erg);

        let plan = plan();
        let model = model();
        let to_sim = applied(&request(
            ControlMode::Erg,
            ControlMode::Sim,
            live(),
            &erg_machine_at(watts(200)),
            &model,
            SwitchTarget::Manual(watts(200)),
        ))
        .intervention;
        let to_erg = applied(&request(
            ControlMode::Sim,
            ControlMode::Erg,
            live(),
            &sim_machine_at(watts(200)),
            &model,
            SwitchTarget::Manual(watts(200)),
        ))
        .intervention;

        // The per-ride mode at a resume follows the recorded switches ...
        let sim = crate::resume_execution(
            &plan,
            header.start_mode,
            std::slice::from_ref(&to_sim),
            120_000,
        );
        assert_eq!(sim.mode, ControlMode::Sim, "the switch rules this ride");
        // ... while the stored start-mode memory is still what it started in.
        assert_eq!(header.start_mode, ControlMode::Erg);
        assert_eq!(header.start_mode.as_str(), "erg");

        let round_trip =
            crate::resume_execution(&plan, header.start_mode, &[to_sim, to_erg], 120_000);
        assert_eq!(round_trip.mode, ControlMode::Erg);
        assert_eq!(header.start_mode, ControlMode::Erg);
        assert_eq!(header.start_mode_source, StartModeSource::Carried);
    }
}
