//! The three-tap workout flow (PLT-15, NFR-31): list → choose → GO.
//!
//! The state machine is deliberately small and lives here, in `sb-app`:
//!
//! ```text
//! Idle ──choose(id)──▶ Selected ──GO──▶ Running
//!          ▲                │
//!          └──choose(other)─┘
//! ```
//!
//! `choose` resolves the template into the session plan (the block queue) and
//! shows the pre-ride check; `GO` mints the ride, opens the log and writes the
//! first block's target at 100 % of the base FTP (`n0 = 0`, operator rule
//! 2026-12-20: the stored start scale is not read for a new ride, WKT-19).
//! Once running the host delegates pause/resume/pump/finish to the ride core
//! ([`RideCore`]) and owns the scale stepper (WKT-19, WKT-29) on top of it: a
//! step changes only this ride's `d` and it is inert while paused (LIVE-12).
//!
//! # The owned host and the borrowed flow
//!
//! [`SessionHost`] owns the state and has **no lifetime parameter**: a shell
//! can keep it in its `AppState` across Tauri commands and pass the ports per
//! call as a [`SessionPorts`] bundle (BE-04, BE-06). [`WorkoutFlow`] is the
//! borrowed wrapper over the same host — one host plus the three ports for one
//! scope — which is what the one-shot callers and the slice tests hold.
//!
//! Every snapshot of a running ride carries the live read model
//! ([`LiveReadout`], RC-02): the per-metric readings with their source, age
//! and stale flag, the current interval's averages, the plan's remaining
//! times, progress and overview, the target's zone, the lead-in remaining and
//! the signals raised on that poll.
//!
//! # Module layout
//!
//! The rule surface is split by capability (one submodule per capability,
//! each documented with the requirement ids it carries); this root keeps the
//! state model (`SessionHost`, `RunningWorkout`, the snapshot and the
//! preparation types), the [`WorkoutFlow`] facade and the re-exports of the
//! public surface. The method bodies live in the capability submodules.

use std::collections::BTreeMap;

use sb_domain::{
    Block, ConnectionLogEntry, ControlMode, DeviceId, DeviceRole, DeviceState, DomainError,
    EndRequirement, EndedBy, ErgPolicy, FTP_DEFAULT_W, FTP_MAX_W, FTP_MIN_W, Fault, FaultClass,
    FaultContext, FaultDetection, FaultEvent, FreeTarget, FtpScale, GEAR_DEFAULT, GearLearn,
    GearLevel, GearWattModel, HrZoneBand, InterventionKind, LadderStep, MaxHr, Metric, Millis,
    ModeSwitch, ModeSwitchDecision, ModeSwitchEffect, Notice, NoticeAcknowledgedBy, NoticeAction,
    NoticeBook, NoticeCause, NoticeLogEntry, NoticePhase, NoticeSeverity, NoticeSource, NoticeSpec,
    PauseEvent, Plan, RESUME_LEAD_IN, ReconnectAttempt, ReconnectLadder, ReconnectOutcome,
    RideDevice, RideGap, RideHeader, RideId, RideIntervention, RidePlanSnapshot, RunningSettings,
    SCALE_DEFAULT_N, SCALE_MAX_N, SCALE_MIN_N, SetpointAttempt, SetpointState, SettingsPatch,
    SimGear, SourcePriority, StartModeSource, SwitchLink, SwitchTarget, Watt, WorkoutId,
    WorkoutTemplate, advance_block, block_elapsed_ms, build_plan, erg_tolerance, momentary_target,
    notice_phase, reconnect_delay_ms, resume_execution, sim_entry_target,
};
use sb_ports::{
    Ack, Capabilities, ClockPort, Finalised, PortError, READ_ONLY_TRAINER_REASON,
    RememberedConnect, RememberedDevice, RideLogPort, SessionStore, TrainerPort,
};

use crate::devices::{
    BleContention, DeviceEntry, DeviceRegistry, NO_DEVICE_REASON, ResolvedSources,
};
use crate::error::AppError;
use crate::library::{LibraryListing, RepeatControl, WorkoutLibrary};
use crate::live::{
    LiveReadout, STALE_AFTER_MS, interval_avg, latest_sample_at, metric_reading, overview,
    plan_clock, plan_time_of, source_is_fresh, stale_source_metrics, target_zone_watts,
    tolerance_w,
};
use crate::memory::{DeviceMemory, remembered_identity};
use crate::notices::NoticeView;
use crate::pairing::{Paired, pair_registered};
use crate::readings::{DeviceReadings, ReadingCache, TargetMode, TargetReading, device_readings};
use crate::recovery::{RecoveredRide, recover_unfinished_ride};
use crate::session::{
    DEFAULT_POLL_WAIT, RideCore, TargetTicket, TargetWriteOutcome, is_link_error,
};
use crate::signals::{RideSignal, SignalTick, SignalTracker};

mod connection_log;
mod controls;
mod devices;
mod finish;
mod free_ride;
mod notices;
mod reconnect;
mod remembered;
mod snapshot;
mod start;
mod tick;

pub use self::free_ride::release_then_gear;

/// §8.8 rule 5: the refusal of a switch to SIM on a trainer that does not
/// expose the FTMS simulation control. The ride stays in ERG. The wording is
/// the domain switch rule's ([`sb_domain::mode_switch::SwitchRefusal`]).
pub const SIM_UNSUPPORTED_REASON: &str = sb_domain::mode_switch::SIM_UNSUPPORTED_REASON;

/// The three states the three-tap path moves through (PLT-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Selected,
    Running,
}

impl SessionState {
    pub fn as_str(self) -> &'static str {
        match self {
            SessionState::Idle => "idle",
            SessionState::Selected => "selected",
            SessionState::Running => "running",
        }
    }
}

/// The ports one session call needs, borrowed for that call.
///
/// [`SessionHost`] carries no lifetime, so it cannot keep the trainer, the log
/// or the clock; a shell that holds the host across commands builds this
/// bundle from its own runtime for each call:
///
/// ```text
/// let mut ports = SessionPorts::new(runtime.trainer.as_mut(), &mut runtime.log, &runtime.clock);
/// host.go(&mut ports)?;
/// ```
///
/// Build it from the runtime's own fields in the calling scope rather than
/// behind a `Runtime::ports(&mut self)` method: a method on the whole runtime
/// borrows the host kept beside it too.
pub struct SessionPorts<'a> {
    pub trainer: &'a mut dyn TrainerPort,
    pub log: &'a mut dyn SessionStore,
    pub clock: &'a dyn ClockPort,
}

impl<'a> SessionPorts<'a> {
    pub fn new(
        trainer: &'a mut dyn TrainerPort,
        log: &'a mut dyn SessionStore,
        clock: &'a dyn ClockPort,
    ) -> Self {
        Self {
            trainer,
            log,
            clock,
        }
    }
}

/// The max-HR fields of a session snapshot: the value, its source word and the
/// five bands derived from it (empty without a max HR, ANA-12).
fn max_hr_fields(max_hr: Option<MaxHr>) -> (Option<u8>, Option<&'static str>, Vec<HrZoneBand>) {
    (
        max_hr.map(MaxHr::bpm),
        max_hr.map(|value| value.source().word()),
        max_hr
            .and_then(MaxHr::zones)
            .map(|bands| bands.to_vec())
            .unwrap_or_default(),
    )
}

/// The athlete's pre-ride values (PLT-15, WKT-16, WKT-17, WKT-19). FTP
/// defaults to 200 W when unset. **Every new ride starts at 100 % of the base
/// FTP (`n0 = 0`)** — operator rule 2026-12-20: the stored start scale is not
/// read for a new ride; a ride that should be harder is an FTP change, never
/// a carried-over start offset (historical rides keep their own recorded
/// `start_scale_n` in the store). The control mode starts in ERG (mode memory
/// arrives with BE-21). The per-metric source priority (DEV-04, BE-16) is the
/// operator's stored ordering; an empty priority resolves every metric by
/// registration order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSettings {
    pub ftp: Watt,
    /// The mode the ride starts in (WKT-17); the ride header records it and
    /// its source.
    pub control_mode: ControlMode,
    /// The notice-tone audio category (WKT-21, NTC-03), from the stored
    /// settings. A warm-up notice sounds only while this is true.
    pub audio_notice: bool,
    /// The operator's per-metric source priority (DEV-04, BE-16).
    pub source_priority: SourcePriority,
    /// The athlete's max HR and its source in force at Start (ANA-12, BE-39):
    /// copied into the ride header; `None` on a fresh store — there is no
    /// default.
    pub max_hr: Option<MaxHr>,
}

impl SessionSettings {
    pub fn new(ftp: Watt) -> Self {
        Self {
            ftp,
            control_mode: ControlMode::Erg,
            audio_notice: true,
            source_priority: SourcePriority::new(),
            max_hr: None,
        }
    }

    /// Carry the athlete's stored max HR and its source into the ride header
    /// at Start (ANA-12, BE-39).
    pub fn with_max_hr(mut self, max_hr: Option<MaxHr>) -> Self {
        self.max_hr = max_hr;
        self
    }

    /// Start the next ride in `mode` (used by the pre-start override of
    /// WKT-17 and by tests of the ride header).
    pub fn with_control_mode(mut self, mode: ControlMode) -> Self {
        self.control_mode = mode;
        self
    }

    /// Carry the stored notice-tone switch into the ride (NTC-03, WKT-21).
    pub fn with_audio_notice(mut self, enabled: bool) -> Self {
        self.audio_notice = enabled;
        self
    }

    /// Carry the stored per-metric source priority into the host (DEV-04,
    /// BE-16).
    pub fn with_source_priority(mut self, priority: SourcePriority) -> Self {
        self.source_priority = priority;
        self
    }

    /// The start scale of a new ride: always 100 % (`n0 = SCALE_DEFAULT_N`).
    pub fn start_scale_percent(&self) -> u16 {
        (100 + SCALE_DEFAULT_N) as u16
    }

    /// The effective FTP a new ride starts at: the base FTP at 100 %.
    pub fn effective_ftp(&self) -> Watt {
        FtpScale::starting_at(self.ftp, SCALE_DEFAULT_N).effective_ftp()
    }
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self::new(Watt::saturating(FTP_DEFAULT_W))
    }
}

/// The pre-ride check (PLT-15): what the chosen workout will execute.
///
/// The template travels with the view (NFR-31, WKT-04): the profile's repeat
/// bracket is a property of the template, not of the expanded plan queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreRideView {
    pub workout_id: WorkoutId,
    pub name: String,
    pub description: String,
    pub template: WorkoutTemplate,
    pub plan: Plan,
    pub repeat: Option<RepeatControl>,
    pub ftp: Watt,
    pub ftp_min_w: u16,
    pub ftp_max_w: u16,
    pub start_scale_percent: u16,
    pub effective_ftp: Watt,
    pub total_work_kj: u32,
    pub scale_min_percent: u16,
    pub scale_max_percent: u16,
}

/// Everything the UI renders for the flow in one frame.
///
/// `live` is the live read model of RC-02 while a session runs (BE-04) and
/// `None` before `GO`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub state: SessionState,
    pub workout_id: Option<WorkoutId>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub plan: Option<Plan>,
    pub repeat: Option<RepeatControl>,
    pub total_work_kj: Option<u32>,
    pub ride_id: Option<RideId>,
    pub elapsed_ms: i64,
    pub paused: bool,
    pub in_lead_in: bool,
    /// The full target of the current block; while paused this is still the
    /// value resume will restore (LIVE-12).
    pub target_w: Option<Watt>,
    /// The value last written to the trainer: 20 % of the target while paused.
    pub written_target_w: Option<Watt>,
    pub block_index: Option<usize>,
    pub block_count: usize,
    pub setpoint: SetpointState,
    pub enforcing: bool,
    /// The control mode in force: ERG enforces the target, SIM holds no
    /// setpoint and shows the target as a reference (WKT-18, §8.8).
    pub control_mode: ControlMode,
    pub samples: usize,
    pub ftp: Watt,
    pub start_scale_percent: u16,
    pub scale_percent: u16,
    pub effective_ftp: Watt,
    /// The max HR in force for this session and its source word (`measured` /
    /// `estimated`, ANA-12): the stored value before GO, the running ride's
    /// live value while it runs — a max-HR change replaces it at once
    /// (operator rule 2026-12-27).
    pub max_hr_bpm: Option<u8>,
    pub max_hr_source: Option<&'static str>,
    /// The five heart-rate bands of `max_hr_bpm`; empty when no max HR is
    /// stored (ANA-12).
    pub hr_zones: Vec<HrZoneBand>,
    pub can_scale_up: bool,
    pub can_scale_down: bool,
    /// The live read model of the running ride (LIVE-01, LIVE-06); `None`
    /// before `GO`.
    pub live: Option<LiveReadout>,
    /// The device registry (DEV-05, BE-15): one entry per device with its
    /// state from the domain's single state machine, its role and its metrics.
    /// Empty when no device is connected — a ride may start that way.
    pub devices: Vec<DeviceEntry>,
}

/// The work one detached tick hands to the shell's I/O lanes (review #280,
/// A4/B4): the pause event, a target write that is due and every reconnect
/// attempt that is due (one per reconnecting device). All are decisions only —
/// no device call was made on the session owner.
pub struct TickWork {
    pub event: Option<PauseEvent>,
    pub target: Option<TargetTicket>,
    pub reconnect: Vec<ReconnectJob>,
}

/// One due reconnect attempt, decided on the session owner and executed on
/// the shell's device lane (review #280, B4): everything the port call needs.
#[derive(Debug, Clone)]
pub struct ReconnectJob {
    pub device_id: DeviceId,
    pub name: String,
    pub holds_control: bool,
    pub attempt_no: u32,
    pub delay_ms: i64,
    pub at: Millis,
    pub mono_at: Millis,
    pub at_epoch_ms: i64,
    /// The ladder generation this attempt belongs to: a late completion of an
    /// ended ladder must never touch the device's current ladder (#467).
    pub generation: u64,
    /// The target to re-apply once control is back (the 20 % hold while
    /// paused); `None` in SIM, on a read-only trainer and with no target.
    pub reapply_target: Option<Watt>,
}

/// What the device lane observed for a [`ReconnectJob`]: the connect answer,
/// the optional control request, and the optional target re-application.
pub struct ReconnectResult {
    pub connect: Result<Capabilities, PortError>,
    /// `Some` when a control request was attempted (`holds_control` and the
    /// connected capabilities report control).
    pub control: Option<Result<(), PortError>>,
    pub control_reacquired: bool,
    /// `Some` when `reapply_target` was written.
    pub reapply: Option<Result<Ack, PortError>>,
}

/// What `go` has to write before it can commit (review #280, A5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoWrite {
    /// Write the first ERG target.
    Target(Watt),
    /// Release the setpoint for a SIM start, then write the selected start
    /// gear (WKT-26, #346): `gear = None` when the trainer has no resistance
    /// target capability (the gear is still determined and displayed).
    ReleaseThenGear { gear: Option<GearLevel> },
}

/// The decision half of `GO`: what the command thread writes and what
/// [`SessionHost::complete_go`] needs to commit the ride.
pub struct GoPreparation {
    pub write: Option<GoWrite>,
    ride_id: RideId,
    first_target: Watt,
    checksum: sb_domain::PlanChecksum,
    start_mode: ControlMode,
    start_mode_source: StartModeSource,
    /// The SIM gear this start selected (WKT-26, #346): the rule against the
    /// first block's target; `None` for an ERG start.
    gear: Option<GearLevel>,
}

/// What a free ride's start has to write before it can commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeRideWrite {
    Release { gear: Option<GearLevel> },
}

/// The decision half of a free ride's start.
pub struct FreeRidePreparation {
    pub write: Option<FreeRideWrite>,
    ride_id: RideId,
}

/// The port write a queued ride-start or resume needs (review #280, A5):
/// nothing, a release, or a prepared ERG target ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartWrite {
    None,
    Release,
    Target(TargetTicket),
}

/// The decision half of `Resume` on an unfinished ride: the rebuilt ride and
/// everything [`SessionHost::complete_resume_unfinished_ride`] installs.
pub struct ResumePreparation {
    pub write: StartWrite,
    ride: RideCore,
    plan: Option<Plan>,
    free_ride: bool,
    execution_ended_at_ms: Option<i64>,
    scale: FtpScale,
    block_index: usize,
    block_started_at_ms: i64,
    plan_offsets: Vec<(i64, i64)>,
    last_executed: Option<Watt>,
    workout_id: Option<WorkoutId>,
    name: Option<String>,
    repeat: Option<RepeatControl>,
    start_mode: ControlMode,
    start_mode_source: StartModeSource,
    audio_notice: bool,
    /// The baseline SIM gear of a ride resumed in SIM (WKT-26, #346).
    gear: Option<GearLevel>,
}

/// What a mid-workout mode switch has to write before it can commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeWrite {
    EnterErg {
        written: Watt,
        ticket: TargetTicket,
    },
    /// An ERG → SIM switch on any ride — planned or free (WKT-26, #346):
    /// `release()` first, then `set_gear(gear)` when the trainer accepts gear
    /// writes (`gear = None` when the resistance capability is missing). Only
    /// both acknowledgements commit the mode switch.
    ReleaseThenGear {
        gear: Option<GearLevel>,
    },
}

/// The decision half of a mode switch.
pub struct ModePreparation {
    pub write: Option<ModeWrite>,
    pub noop: bool,
    pub at: Millis,
    pub mode: ControlMode,
    /// The SIM gear selected by this switch (remembered or chosen from the
    /// learned watt model against the current ERG target); `None` on ERG
    /// switches.
    pub gear: Option<GearLevel>,
    /// The domain switch rule's answer (WKT-18, §8.8): what the commit does to
    /// the ride core, the SIM gear and the record. `None` for a no-op.
    pub effect: Option<ModeSwitchEffect>,
}

/// The port outcome of a mode switch, matching [`ModeWrite`].
pub enum ModeOutcome {
    EnterErg(Result<Ack, PortError>),
    /// The release, then the gear write: `Ok(None)` when no gear write was
    /// needed (no resistance capability), `Ok(Some(ack))` when both the
    /// release and the gear write were acknowledged.
    ReleaseThenGear(Result<Option<Ack>, PortError>),
}

/// The decision half of a `set_gear` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GearPreparation {
    pub level: GearLevel,
    /// Whether the command thread writes the gear to the trainer: `false` on
    /// a record-only ride (DEV-05 no device, DEV-01 read-only trainer), where
    /// the gear is accepted and shown with no port write (WKT-26, #346).
    pub write: bool,
}

/// What a notice action has to write before it can commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeWrite {
    None,
    Target(TargetTicket),
    /// A notice-driven switch to SIM (WKT-26, #346): release, then the
    /// selected gear when the trainer accepts gear writes.
    ReleaseThenGear {
        gear: Option<GearLevel>,
    },
}

/// The decision half of a notice action.
pub struct NoticePreparation {
    pub write: NoticeWrite,
    notice_id: String,
    at: Millis,
    sim_intervention: bool,
    /// The SIM gear selected by a notice-driven switch to SIM.
    gear: Option<GearLevel>,
}

/// The port outcome of a notice action, matching [`NoticeWrite`].
pub enum NoticeOutcome {
    Target(Result<Ack, PortError>),
    ReleaseThenGear(Result<Option<Ack>, PortError>),
}

/// One learned update the core hands to the shell (WKT-26, operator decision
/// 2026-12-23): the whole updated model of the control trainer, written
/// transactionally through [`sb_ports::TrainerGearWattsPort`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GearWattUpdate {
    pub device_id: DeviceId,
    pub model: GearWattModel,
}

struct SelectedWorkout {
    template: WorkoutTemplate,
    plan: Plan,
    scale: FtpScale,
    /// The checksum of `plan` at the moment the preview was built (WKT-10,
    /// BE-25). `GO` recomputes the checksum of the plan it is about to
    /// execute and refuses on a difference: a bug guard, never a message the
    /// athlete sees for a legitimate action.
    preview_checksum: sb_domain::PlanChecksum,
}

/// The running workout, owned: the ride core, the plan and the cursor through
/// it. No port, no borrow — the host holds this between calls.
///
/// A **free ride** (WKT-26, BE-22; operator decision 2026-12-20) is the same
/// running ride with `plan: None` and `free_ride = true`: no plan, no zones,
/// SIM with a manual gear (`gear_level`, 0..=9) or ERG with a manual watt
/// target (`free_target`) — recording, the clock, pause and the connection log
/// run exactly as in a planned workout.
struct RunningWorkout {
    ride: RideCore,
    /// The executed plan: `Some` on a planned ride, restored from the stored
    /// record when an unfinished planned ride is resumed (BE-27 follow-up,
    /// migration 14) so Resume keeps executing its intervals. `None` on a free
    /// ride and on a pre-migration ride whose record carries no plan (BE-27:
    /// that continuation records without re-executing intervals).
    plan: Option<Plan>,
    /// True for a free ride (WKT-26, BE-22): the snapshot's free-ride shape,
    /// no plan, SIM with manual resistance. A resumed planned ride keeps the
    /// header's flag (`false`) even when a pre-migration record carries no
    /// plan to restore.
    free_ride: bool,
    /// The ride time of an `EndedBy` mark recovered from the record, if one was
    /// found (BE-27 follow-up, WKT-22): the ride had ended before the crash, so
    /// the resumed session records on without re-executing the plan — no
    /// boundary, no target write — and the plan's displayed target and
    /// remaining times stay where the ride ended.
    execution_ended_at_ms: Option<i64>,
    /// The wall-clock start of a ride this session opened (`clock.epoch_millis`
    /// at GO or at the free-ride start), for the SYNC-18 end decision: the
    /// wall clock from this instant to the explicit `End workout` tap, pauses
    /// included (the epoch difference, never the ride clock that pauses
    /// freeze). `None` on a ride continued after a crash — crash recovery
    /// never asks the dialog (SYNC-18).
    started_at_epoch_ms: Option<u64>,
    scale: FtpScale,
    /// The athlete's max HR and its source in force for this running ride
    /// (ANA-12, BE-39). A max-HR change during the ride replaces it at once
    /// through the domain's running-settings rule (operator rule 2026-12-27),
    /// so the snapshot's five HR bands re-derive immediately.
    max_hr: Option<MaxHr>,
    block_index: usize,
    /// Ride time the executing block began: 0 for block 0, the ride time of
    /// the manual `Next` otherwise (WKT-12).
    block_started_at_ms: i64,
    /// The plan-clock offset table of the live graph (ISSUE-274):
    /// `(start_ride_ms, offset_ms)` per block change, where
    /// `offset = plan_start_of_new_block − block_started_at_ms`. A natural
    /// boundary keeps the offset (plan start and ride time both advance by the
    /// block's duration); a manual `Next` adds the skipped remainder. Every
    /// graph sample carries `plan_t = ride_t + offset`, so a skip moves the
    /// trace together with the playhead, zone band and overview cursor.
    plan_offsets: Vec<(i64, i64)>,
    signal_tracker: SignalTracker,
    /// The target the executor last resolved for the block/ramp position. A
    /// steady block therefore writes once at its boundary and never inside it;
    /// a ramp writes when its momentary target moves.
    last_executed: Option<Watt>,
    last_written: Option<Watt>,
    workout_id: Option<WorkoutId>,
    name: Option<String>,
    description: Option<String>,
    /// The control mode this ride started in and where it came from (WKT-17):
    /// written once into the ride header at `GO`; a mid-workout switch
    /// changes the ride's mode, never these.
    start_mode: ControlMode,
    start_mode_source: StartModeSource,
    /// The SIM gear in force and whether it is a remembered choice (WKT-26
    /// rule 1, domain [`SimGear`]): kept across a switch to ERG so returning
    /// to SIM restores and re-writes the same gear; the live DTO reports it
    /// only while SIM is in force. The neutral baseline 0 is in force on a
    /// fresh free ride — even in record-only, so the screen shows a gear —
    /// but it is not a choice.
    sim_gear: SimGear,
    /// The grade-2 SIM learning state of this ride (WKT-26, operator decision
    /// 2026-12-23): settle timer and per-gear power sums.
    gear_learn: GearLearn,
    /// The manual ERG watt target of a free ride (WKT-26, operator decision
    /// 2026-12-20): `None` in SIM until the first switch to ERG adopts the
    /// default ([`FreeTarget::default_for`]), then kept across ERG → SIM →
    /// ERG so the target survives the round trip and stays the snapshot's
    /// `target_w` reference in SIM. A planned ride never carries one.
    free_target: Option<FreeTarget>,
    repeat: Option<RepeatControl>,
    /// The notice records of the ride (NTC-01, NTC-04): announcement, 8 s
    /// cooldown, standing state and the transition log.
    notice_book: NoticeBook,
    /// The ride time of the last notice sync or tick (BE-104, PLT-22): the
    /// stamp of a standing notice raised or resolved by an OS suspension
    /// signal, which arrives between two polls and carries no clock of its
    /// own. Read-only history for the notice record; never a measured value.
    last_sync_at: Millis,
    /// How many `FaultEvent`s of the ride the notice book has seen.
    fault_cursor: usize,
    /// The detection of the fault whose notice is still to be raised: a fault
    /// is silent while the ladder retries and becomes a notice at
    /// `advisory`/`warned` (§9.2).
    open_detection: Option<FaultDetection>,
    /// The stored notice-tone category at ride start (NTC-03).
    audio_notice: bool,
    /// Notice tones minted by the core and not yet delivered on a poll.
    pending_signals: Vec<RideSignal>,
    /// The automatic reconnect ladders of this ride (DEV-07, BE-18): one per
    /// device that lost its link or stopped sending — the control device and
    /// every sensor with ride data get their own 1, 2, 4, 8 s / 15 s cap
    /// ladder, so one device never delays another's attempt. Empty until a
    /// device drops.
    reconnects: Vec<DeviceReconnect>,
    /// Monotonic generation counter for the reconnect ladders (#467): every
    /// armed ladder gets a fresh generation so a completion from an ended
    /// ladder is recognised as stale instead of bumping the new one.
    reconnect_generation: u64,
    /// Ride time of the last successful sensor reconnect per device (DEV-07,
    /// NTC-01): a sensor that was just reconnected but still sends nothing
    /// gets one fresh stale window before its ladder arms again — a connect
    /// every second would be churn, not backoff.
    reconnected_at: Vec<(DeviceId, Millis)>,
    /// Every reconnect attempt of this ride, oldest first — the reconnect
    /// rows of the connection log (DEV-10, BE-20).
    reconnect_attempts: Vec<ReconnectAttempt>,
}

/// One device's reconnect ladder (DEV-07, BE-18): which device is
/// reconnecting and how far its backoff got. Only a device that holds control
/// re-requests FTMS control and re-applies the target; a sensor's ladder only
/// calls `connect` (BE-18, DEV-04).
#[derive(Debug, Clone)]
struct DeviceReconnect {
    device: DeviceId,
    ladder: ReconnectLadder,
    /// Ride time the ladder was armed (the loss edge): only a sample recorded
    /// at or after it proves the device is delivering again and ends the
    /// ladder (NTC-01).
    armed_at: Millis,
    /// The ladder's generation (see [`RunningWorkout::reconnect_generation`]).
    generation: u64,
    /// Whether this is the control device's ladder (a block boundary hurries
    /// it; a new interval needs the trainer back before the backoff expires).
    control: bool,
}

/// The session host: the three-tap flow, owned (BE-04).
///
/// This is [`WorkoutFlow`] without the borrows — the state a shell can hold in
/// its `AppState` between Tauri commands. It covers `list_library`,
/// `preselect`, `choose`, `set_repeats`, `pre_ride`, `go`, `snapshot`,
/// `pause`, `resume`, `tick`, `step_scale`, `next_block`, `pump` and
/// `finish`. The calls that touch the world take a [`SessionPorts`] bundle for
/// that call only; the rest are pure over the owned state.
///
/// No adapter type appears here: the host names the ports and the domain, and
/// the shell wires the implementations (BE-06).
pub struct SessionHost {
    library: WorkoutLibrary,
    settings: SessionSettings,
    preselection: Option<WorkoutId>,
    state: SessionState,
    selected: Option<SelectedWorkout>,
    running: Option<RunningWorkout>,
    /// The ride a crash or kill left unfinished (DATA-01, BE-27), recovered
    /// from the store. `Some` from `recover` until the athlete resolves it:
    /// `resume_unfinished_ride` continues the same ride id, `start_fresh`
    /// finalises it. While it is `Some`, `go` and `start_free_ride` refuse —
    /// no second ride is created beside an unfinished one.
    recovered: Option<RecoveredRide>,
    erg_policy: ErgPolicy,
    /// Whether control writes may reach a device (DEV-01, DEV-05).
    control_writes: ControlWrites,
    /// Whether the connected trainer exposes the FTMS simulation control
    /// (§8.8 rule 5, WKT-18): a trainer that does not refuses the switch to
    /// SIM with the reason and stays in ERG. `true` until a connect reports
    /// otherwise, so the no-capability host the slice tests build assumes the
    /// capability the shell checks for itself.
    simulation_supported: bool,
    /// Whether the connected trainer accepts the SIM gear write (WKT-26,
    /// operator decision 2026-12-23): a trainer without the resistance target
    /// keeps recording a free ride, its gear is still determined and shown
    /// but nothing is written, and `set_gear` is refused with the labelled
    /// reason. `true` until a connect reports otherwise, like
    /// [`Self::simulation_supported`].
    resistance_supported: bool,
    /// The learned watt-per-gear model of the control trainer (WKT-26,
    /// operator decision 2026-12-23), loaded by the shell from the settings
    /// store; empty when nothing was learned yet.
    gear_watts: GearWattModel,
    /// The trainer the loaded [`Self::gear_watts`] belongs to.
    gear_watts_device: Option<DeviceId>,
    /// Learned updates waiting for the shell to write them transactionally
    /// through [`sb_ports::TrainerGearWattsPort`].
    gear_watt_updates: Vec<GearWattUpdate>,
    /// The device registry (DEV-05, BE-15): every device the app knows, with
    /// its state from the domain's single state machine, its role and its
    /// metrics. Empty when no device is connected.
    devices: DeviceRegistry,
    /// The live readings of the device surface (Issue #238, E2): the newest
    /// value per (device, metric) with its monotonic stamp, fed by the ride
    /// pump and the idle read alike.
    readings: ReadingCache,
    /// The per-ride connection log (DEV-10, ERG-04, BE-20), projected from
    /// the state machines' own event lists; no event is recorded anywhere
    /// else and none is projected twice.
    connection_log: Vec<ConnectionLogEntry>,
    /// How far each source event list has been projected into
    /// `connection_log`.
    connection_cursors: ConnectionCursors,
    /// How many rows of `connection_log` are already appended to the ride
    /// record through the log port.
    connection_persisted: usize,
    /// CLU-16: the proxy path of every stream this device consumes from a
    /// foreign owner — the peripheral and the owner device it is proxied
    /// through; a path change (or a stale stream and its resume) writes one
    /// `device` row with `event=proxy via=<device id>` into the connection log.
    proxy_paths: BTreeMap<DeviceId, DeviceId>,
    /// Consecutive failed connect attempts per device (#286): the counter
    /// behind "repeated failures of a device that worked before".
    connect_failures: Vec<(DeviceId, u32)>,
    /// Devices that paired and worked before (remembered at start or ready in
    /// this session): only those can be called "not answering" honestly.
    worked_before: Vec<DeviceId>,
    /// Remembered devices whose start reconnect failed and wait for their next
    /// at-rest attempt on the DEV-07 backoff ladder (DEV-11, device report F1).
    remembered_retries: Vec<RememberedRetry>,
    /// Remembered devices whose start reconnect is still open — not yet
    /// connected and not forgotten. Keeps the standing tick alive until every
    /// remembered device has settled (device report F1).
    remembered_open: Vec<DeviceId>,
}

/// One remembered device waiting for its next at-rest reconnect attempt
/// (DEV-11, DEV-07, device report F1).
struct RememberedRetry {
    device: RememberedDevice,
    ladder: ReconnectLadder,
}

/// The per-source cursors of the connection-log projection (BE-20). Each
/// list lives in its own state machine; the projection reads it once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct ConnectionCursors {
    devices: usize,
    setpoint: usize,
    faults: usize,
    notices: usize,
    reconnects: usize,
}

impl ConnectionCursors {
    fn at_ride_start(device_transitions: usize) -> Self {
        Self {
            devices: device_transitions,
            ..Self::default()
        }
    }
}

/// Whether control writes may reach a device (DEV-01, DEV-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlWrites {
    /// No device connected at all (DEV-05): the ride starts record-only, the
    /// clock and the record run, and control writes are refused with
    /// [`NO_DEVICE_REASON`].
    NoDevice,
    /// A trainer port is wired and controllable. This is the host's default
    /// ([`SessionHost::new`]): the one-scope API and the tests that hand a
    /// host a trainer directly assume it. The shell clears it with
    /// [`SessionHost::with_no_device`] until a device has actually connected.
    Writable,
    /// A device is connected but accepts no control writes (DEV-01): the ride
    /// records and every write is refused with the labelled reason.
    ReadOnly(&'static str),
}

/// How many samples one idle read drains before the guard trips
/// (Issue #238, E3): a backlog past a thousand readings is not a live value, so
/// nothing of it is taken over — the next read drains the rest.
pub const MAX_READINGS_PER_POLL: usize = 1_000;

impl ControlWrites {
    fn accepts_writes(self) -> bool {
        matches!(self, ControlWrites::Writable)
    }

    fn read_only_reason(self) -> Option<&'static str> {
        match self {
            ControlWrites::Writable => None,
            ControlWrites::ReadOnly(reason) => Some(reason),
            ControlWrites::NoDevice => Some(NO_DEVICE_REASON),
        }
    }
}

impl SessionHost {
    pub fn new(library: WorkoutLibrary, settings: SessionSettings) -> Self {
        Self {
            library,
            settings,
            preselection: None,
            state: SessionState::Idle,
            selected: None,
            running: None,
            recovered: None,
            erg_policy: ErgPolicy::default(),
            control_writes: ControlWrites::Writable,
            simulation_supported: true,
            resistance_supported: true,
            gear_watts: GearWattModel::new(),
            gear_watts_device: None,
            gear_watt_updates: Vec::new(),
            devices: DeviceRegistry::new(),
            readings: ReadingCache::new(),
            connection_log: Vec::new(),
            connection_cursors: ConnectionCursors::default(),
            connection_persisted: 0,
            proxy_paths: BTreeMap::new(),
            connect_failures: Vec::new(),
            worked_before: Vec::new(),
            remembered_retries: Vec::new(),
            remembered_open: Vec::new(),
        }
    }

    /// How many samples the running ride has recorded (BE-104, PLT-22): the
    /// shell's background/foreground comparison of the OS lifecycle signal —
    /// an away window in which no sample arrived is a suspended stack.
    pub fn sample_count(&self) -> usize {
        self.running
            .as_ref()
            .map(|running| running.ride.samples().len())
            .unwrap_or(0)
    }

    /// Override the WKT-11 execution parameters (ramp policy, readout
    /// smoothing policy, cadence window, write bound). The defaults are the
    /// domain ones; PLT-17's settings screen configures the cadence window and
    /// the smoothing window later.
    pub fn with_erg_policy(mut self, policy: ErgPolicy) -> Self {
        self.erg_policy = policy;
        self
    }

    pub fn erg_policy(&self) -> ErgPolicy {
        self.erg_policy
    }

    /// Every setpoint write attempt of the running ride, oldest first
    /// (ERG-01, ERG-04). Empty before a ride starts or after it finished.
    pub fn setpoint_attempts(&self) -> &[SetpointAttempt] {
        self.running
            .as_ref()
            .map(|running| running.ride.setpoint().attempts())
            .unwrap_or(&[])
    }

    /// Every fault detection, clearing and automatic resolution of the
    /// running ride (ERG-02, ERG-03, ERG-04). Empty before a ride starts or
    /// after it finished.
    pub fn fault_events(&self) -> &[FaultEvent] {
        self.running
            .as_ref()
            .map(|running| running.ride.fault_events())
            .unwrap_or(&[])
    }

    /// The open fault of the running ride, if any.
    pub fn open_fault(&self) -> Option<Fault> {
        self.running
            .as_ref()
            .and_then(|running| running.ride.open_fault())
    }

    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn settings(&self) -> SessionSettings {
        self.settings.clone()
    }

    /// The control mode the running ride started in and where it came from
    /// (WKT-17, `carried` or `override`): `None` before `GO`. A mid-workout
    /// switch changes the ride, never what the workout started in.
    pub fn start_mode(&self) -> Option<(ControlMode, StartModeSource)> {
        self.running
            .as_ref()
            .map(|running| (running.start_mode, running.start_mode_source))
    }

    pub fn library(&self) -> &WorkoutLibrary {
        &self.library
    }
}

/// The borrowed three-tap flow: a [`SessionHost`] plus the ports it borrows for
/// the flow's scope.
///
/// This is the original one-scope API (list → choose → GO → pump → finish). It
/// is a thin forwarder over [`SessionHost`] — the same behaviour, the same
/// snapshots. A shell that holds the flow across commands (BE-06) uses
/// `SessionHost` directly.
pub struct WorkoutFlow<'a> {
    host: SessionHost,
    ports: SessionPorts<'a>,
}

impl<'a> WorkoutFlow<'a> {
    pub fn new(
        trainer: &'a mut dyn TrainerPort,
        log: &'a mut dyn SessionStore,
        clock: &'a dyn ClockPort,
        library: WorkoutLibrary,
        settings: SessionSettings,
    ) -> Self {
        Self {
            host: SessionHost::new(library, settings),
            ports: SessionPorts::new(trainer, log, clock),
        }
    }

    /// See [`SessionHost::with_preselection`].
    pub fn with_preselection(mut self, id: Option<WorkoutId>) -> Self {
        self.host = self.host.with_preselection(id);
        self
    }

    /// See [`SessionHost::with_erg_policy`].
    pub fn with_erg_policy(mut self, policy: ErgPolicy) -> Self {
        self.host = self.host.with_erg_policy(policy);
        self
    }

    /// See [`SessionHost::with_trainer_capabilities`] (DEV-01, BE-14): a
    /// read-only trainer records the ride without a setpoint write.
    pub fn with_trainer_capabilities(mut self, capabilities: &Capabilities) -> Self {
        self.host = self.host.with_trainer_capabilities(capabilities);
        self
    }

    /// See [`SessionHost::with_no_device`] (DEV-05, BE-15): a ride with no
    /// device at all still starts and records.
    pub fn with_no_device(mut self) -> Self {
        self.host = self.host.with_no_device();
        self
    }

    /// See [`SessionHost::devices`] (DEV-05, BE-15).
    pub fn devices(&self) -> &DeviceRegistry {
        self.host.devices()
    }

    /// See [`SessionHost::pair`] (PLT-15, BE-15): scan, connect, request
    /// control, recording every DEV-05 state in the device registry.
    pub fn pair(&mut self, timeout: std::time::Duration) -> Result<Paired, AppError> {
        self.host.pair(&mut self.ports, timeout)
    }

    /// See [`SessionHost::add_device`] (DEV-02, DEV-05): add a sensor
    /// mid-ride without ending the ride.
    pub fn add_device(&mut self, device_id: &DeviceId) -> Result<DeviceEntry, AppError> {
        self.host.add_device(&mut self.ports, device_id)
    }

    /// See [`SessionHost::source_priority`] (DEV-04, BE-16).
    pub fn source_priority(&self) -> &SourcePriority {
        self.host.source_priority()
    }

    /// See [`SessionHost::resolved_source`] (DEV-04, BE-16).
    pub fn resolved_source(&self, metric: Metric) -> Option<DeviceId> {
        self.host.resolved_source(metric)
    }

    /// See [`SessionHost::set_metric_priority`] (DEV-04, BE-16).
    pub fn set_metric_priority(
        &mut self,
        metric: Metric,
        order: Vec<DeviceId>,
    ) -> Result<SessionSnapshot, AppError> {
        self.host
            .set_metric_priority(&mut self.ports, metric, order)
    }

    /// See [`SessionHost::set_source_priority`] (DEV-04, BE-16).
    pub fn set_source_priority(
        &mut self,
        priority: SourcePriority,
    ) -> Result<SessionSnapshot, AppError> {
        self.host.set_source_priority(&mut self.ports, priority)
    }

    /// See [`SessionHost::assign_role`] (DEV-04, BE-16).
    pub fn assign_role(
        &mut self,
        device_id: &DeviceId,
        role: DeviceRole,
    ) -> Result<DeviceEntry, AppError> {
        self.host.assign_role(device_id, role)
    }

    /// See [`SessionHost::set_role`] (DEV-04, BE-16, #554).
    pub fn set_role(
        &mut self,
        device_id: &DeviceId,
        role: DeviceRole,
    ) -> Result<DeviceEntry, AppError> {
        self.host.set_role(&mut self.ports, device_id, role)
    }

    pub fn erg_policy(&self) -> ErgPolicy {
        self.host.erg_policy()
    }

    /// See [`SessionHost::setpoint_attempts`].
    pub fn setpoint_attempts(&self) -> &[SetpointAttempt] {
        self.host.setpoint_attempts()
    }

    /// See [`SessionHost::fault_events`].
    pub fn fault_events(&self) -> &[FaultEvent] {
        self.host.fault_events()
    }

    /// See [`SessionHost::open_fault`].
    pub fn open_fault(&self) -> Option<Fault> {
        self.host.open_fault()
    }

    /// See [`SessionHost::reconnect_attempts`] (DEV-07, BE-18).
    pub fn reconnect_attempts(&self) -> &[ReconnectAttempt] {
        self.host.reconnect_attempts()
    }

    /// Every gap mark of the ride, oldest first (see [`SessionHost::gaps`]).
    pub fn gaps(&self) -> &[RideGap] {
        self.host.gaps()
    }

    /// True while the OS is reported to have suspended the stack (see
    /// [`SessionHost::stack_suspended`]).
    pub fn stack_suspended(&self) -> bool {
        self.host.stack_suspended()
    }

    /// The OS suspended the app or the BLE stack mid-ride (see
    /// [`SessionHost::note_os_suspended`]).
    pub fn note_os_suspended(&mut self) {
        self.host.note_os_suspended();
    }

    /// The app is back in the foreground (see [`SessionHost::note_os_resumed`]).
    pub fn note_os_resumed(&mut self) {
        self.host.note_os_resumed();
    }

    /// See [`SessionHost::notices`].
    pub fn notices(&self) -> &[Notice] {
        self.host.notices()
    }

    /// See [`SessionHost::notice_log`].
    pub fn notice_log(&self) -> &[NoticeLogEntry] {
        self.host.notice_log()
    }

    pub fn state(&self) -> SessionState {
        self.host.state()
    }

    pub fn settings(&self) -> SessionSettings {
        self.host.settings()
    }

    pub fn library(&self) -> &WorkoutLibrary {
        self.host.library()
    }

    pub fn list_library(&self) -> LibraryListing {
        self.host.list_library()
    }

    pub fn preselect(&self) -> Option<&WorkoutTemplate> {
        self.host.preselect()
    }

    pub fn preselect_id(&self) -> Option<WorkoutId> {
        self.host.preselect_id()
    }

    /// See [`SessionHost::pre_ride`].
    pub fn pre_ride(&self) -> Option<PreRideView> {
        self.host.pre_ride()
    }

    pub fn choose(&mut self, workout_id: &str) -> Result<PreRideView, AppError> {
        self.host.choose(workout_id)
    }

    pub fn set_repeats(&mut self, count: u16) -> Result<PreRideView, AppError> {
        self.host.set_repeats(count)
    }

    pub fn go(&mut self) -> Result<SessionSnapshot, AppError> {
        self.host.go(&mut self.ports)
    }

    /// See [`SessionHost::go_with_mode`]: `GO` with an optional pre-start
    /// control-mode override (WKT-17).
    pub fn go_with_mode(
        &mut self,
        override_mode: Option<ControlMode>,
    ) -> Result<SessionSnapshot, AppError> {
        self.host.go_with_mode(&mut self.ports, override_mode)
    }

    /// See [`SessionHost::start_free_ride`]: a free ride with no plan in SIM
    /// with manual resistance, switchable to ERG with a manual watt target
    /// (WKT-26, operator decision 2026-12-20).
    pub fn start_free_ride(&mut self) -> Result<SessionSnapshot, AppError> {
        self.host.start_free_ride(&mut self.ports)
    }

    /// See [`SessionHost::set_gear`]: the free ride's SIM gear step, 0…=9
    /// (WKT-26, operator decision 2026-12-23).
    pub fn set_gear(&mut self, gear: u8) -> Result<SessionSnapshot, AppError> {
        self.host.set_gear(&mut self.ports, gear)
    }

    /// See [`SessionHost::set_free_target`]: the free ride's manual ERG watt
    /// target (WKT-26, operator decision 2026-12-20).
    pub fn set_free_target(&mut self, target_w: u16) -> Result<SessionSnapshot, AppError> {
        self.host.set_free_target(&mut self.ports, target_w)
    }

    pub fn snapshot(&mut self) -> SessionSnapshot {
        self.host.snapshot(&mut self.ports)
    }

    pub fn current_plan(&self) -> Option<&Plan> {
        self.host.current_plan()
    }

    pub fn current_block(&self) -> Option<&Block> {
        self.host.current_block()
    }

    pub fn pause(&mut self) -> Result<SessionSnapshot, AppError> {
        self.host.pause(&mut self.ports)
    }

    /// See [`SessionHost::lead_in_remaining_ms`]: milliseconds left in the
    /// resume lead-in, `None` when no lead-in is running (LIVE-12).
    pub fn lead_in_remaining_ms(&self) -> Option<i64> {
        self.host.lead_in_remaining_ms(self.ports.clock)
    }

    pub fn resume(&mut self) -> Result<SessionSnapshot, AppError> {
        self.host.resume(&mut self.ports)
    }

    pub fn tick(&mut self) -> Result<Option<PauseEvent>, AppError> {
        self.host.tick(&mut self.ports)
    }

    pub fn step_scale(&mut self, delta: i16) -> Result<SessionSnapshot, AppError> {
        self.host.step_scale(&mut self.ports, delta)
    }

    pub fn next_block(&mut self) -> Result<SessionSnapshot, AppError> {
        self.host.next_block(&mut self.ports)
    }

    /// See [`SessionHost::set_control_mode`]: the mid-workout ERG↔SIM switch
    /// (WKT-18, §8.8).
    pub fn set_control_mode(&mut self, mode: ControlMode) -> Result<SessionSnapshot, AppError> {
        self.host.set_control_mode(&mut self.ports, mode)
    }

    /// See [`SessionHost::set_ftp`]: a confirmed FTP edit — re-prices a
    /// selection, applies from the next boundary while a ride runs (WKT-16,
    /// NFR-33, BE-26).
    pub fn set_ftp(&mut self, ftp: Watt) -> Result<SessionSnapshot, AppError> {
        self.host.set_ftp(&mut self.ports, ftp)
    }

    pub fn pump(&mut self, max: usize) -> Result<usize, AppError> {
        self.host.pump(&mut self.ports, max)
    }

    pub fn finish(&mut self) -> Result<Finalised, AppError> {
        self.host.finish(&mut self.ports)
    }

    /// See [`SessionHost::end_requirement`] (SYNC-18).
    pub fn end_requirement(&self) -> EndRequirement {
        self.host.end_requirement(self.ports.clock)
    }

    /// See [`SessionHost::discard`] (SYNC-18).
    pub fn discard(&mut self) -> Result<(), AppError> {
        self.host.discard(&mut self.ports)
    }

    /// See [`SessionHost::reopen_notice`].
    pub fn reopen_notice(&mut self, notice_id: &str) -> Result<SessionSnapshot, AppError> {
        self.host.reopen_notice(&mut self.ports, notice_id)
    }

    /// See [`SessionHost::notice_action`]: the action slots an actionable
    /// notice offers in the control mode — Pause then Sim in ERG, Pause alone in
    /// SIM (ACT-02, NTC-04, NFR-30).
    pub fn notice_action(
        &mut self,
        notice_id: &str,
        action: NoticeAction,
    ) -> Result<SessionSnapshot, AppError> {
        self.host.notice_action(&mut self.ports, notice_id, action)
    }
}

/// Leave ERG for SIM (WKT-18, DEV-08, §8.8): the one release goes out only
/// when a control channel can carry it. With no control channel in force
/// (DEV-01 read-only trainer, DEV-05 no device) nothing on a trainer holds a
/// setpoint, so there is nothing to release and the switch is a pure mode
/// change; a failed release write on a connected trainer still returns the
/// error and leaves the ride in ERG.
fn wrong_state(state: SessionState, action: &'static str) -> AppError {
    AppError::WrongSessionState {
        state: state.as_str(),
        action,
    }
}

fn view_for(
    template: &WorkoutTemplate,
    plan: &Plan,
    scale: &FtpScale,
) -> Result<PreRideView, AppError> {
    let total_work_kj = plan.total_work_kj(scale)?;
    Ok(view_with(template, plan, scale, total_work_kj))
}

fn view_with(
    template: &WorkoutTemplate,
    plan: &Plan,
    scale: &FtpScale,
    total_work_kj: u32,
) -> PreRideView {
    PreRideView {
        workout_id: template.id.clone(),
        name: template.name.clone(),
        description: template.description.clone(),
        template: template.clone(),
        plan: plan.clone(),
        repeat: template
            .repeat_group()
            .and(plan.repeat_count)
            .map(RepeatControl::new),
        ftp: scale.base(),
        ftp_min_w: FTP_MIN_W,
        ftp_max_w: FTP_MAX_W,
        start_scale_percent: scale.start_percent(),
        effective_ftp: scale.effective_ftp(),
        total_work_kj,
        scale_min_percent: (100 + SCALE_MIN_N) as u16,
        scale_max_percent: (100 + SCALE_MAX_N) as u16,
    }
}

#[cfg(test)]
mod checksum_guard_tests {
    use super::*;
    use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

    #[test]
    fn scale_percent_reads_the_selected_ride_and_none_while_idle() {
        let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
        assert_eq!(host.scale_percent(), None, "idle has no scale");
        host.choose("starter-sweet-spot-3x20").unwrap();
        assert_eq!(
            host.scale_percent(),
            Some(100),
            "the selected ride's scale percentage"
        );
    }

    #[test]
    fn a_plan_mutated_after_the_preview_is_refused_at_start() {
        let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
        let preview = host.choose("starter-sweet-spot-3x20").unwrap();
        let preview_checksum = preview.plan.checksum();
        // The kind of bug the guard exists for: the selected plan object
        // changed between the preview and Start.
        host.selected.as_mut().unwrap().plan.blocks[0].duration_s += 1;

        let mut trainer = FakeTrainer::new(Capabilities {
            control: true,
            power: true,
            ..Default::default()
        });
        let mut log = InMemoryLog::default();
        let clock = ManualClock::new(1_766_000_000_000);
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let error = host.go(&mut ports).unwrap_err();
        match error {
            AppError::Domain(DomainError::PlanChecksumMismatch { expected, got }) => {
                assert_eq!(expected, preview_checksum.to_string());
                assert_ne!(expected, got);
                assert_eq!(
                    got,
                    host.selected.as_ref().unwrap().plan.checksum().to_string()
                );
            }
            other => panic!("expected a checksum guard refusal, got {other:?}"),
        }
        assert_eq!(
            host.state(),
            SessionState::Selected,
            "the selection survives a refused start"
        );
        assert!(log.headers.is_empty(), "no ride record was opened");
    }
}
