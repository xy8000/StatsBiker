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

/// The ERG target a ride's ERG → SIM switch selects its gear against (WKT-26,
/// #346): the free ride's manual watt target, or the planned ride's momentary
/// plan target at `at`; either falls back to the effective FTP when the ride
/// carries no target at all (a pre-migration recovery with no plan in memory,
/// [`sim_entry_target`]).
fn sim_gear_target(running: &RunningWorkout, at: Millis) -> Watt {
    let current = if running.is_free_ride() {
        running.free_target.map(FreeTarget::watts)
    } else {
        running.momentary_target_at(at)
    };
    sim_entry_target(current, running.scale.effective_ftp())
}

/// Merge the ride mean of `only` (`Some(gear)`) or of every pending gear
/// (`None`) into the control trainer's model (WKT-26, operator decision
/// 2026-12-23); each gear is merged at most once per ride. Pushes one update
/// carrying the whole model for the shell to write transactionally.
fn flush_gear_watt(
    running: &mut RunningWorkout,
    device: Option<&DeviceId>,
    model: &mut GearWattModel,
    updates: &mut Vec<GearWattUpdate>,
    only: Option<GearLevel>,
) {
    let Some(device_id) = device else {
        return;
    };
    let changed = match only {
        Some(gear) => running.gear_learn.flush(gear, model),
        None => running.gear_learn.flush_all(model),
    };
    if changed {
        updates.push(GearWattUpdate {
            device_id: device_id.clone(),
            model: model.clone(),
        });
    }
}

/// The port outcome of a release-then-gear write (WKT-26, #346): the release
/// first, then the gear when the trainer accepts gear writes. A trainer that
/// is gone (DEV-07 lost link, disconnected) writes nothing — the gear is still
/// selected and shown, like a record-only ride — while a connected trainer's
/// refusal stays an error that leaves the ride in ERG (§8.8).
pub fn release_then_gear(
    trainer: &mut dyn TrainerPort,
    gear: Option<GearLevel>,
) -> Result<Option<Ack>, PortError> {
    trainer.release()?;
    let Some(level) = gear else {
        return Ok(None);
    };
    match trainer.set_gear(level) {
        Ok(ack) => Ok(Some(ack)),
        Err(PortError::Disconnected(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Adopt the capabilities a connected trainer reported (DEV-01, BE-14): a
/// read-only trainer (`control == false`) records the ride without a setpoint
/// write and refuses control writes with its labelled reason; simulation and
/// resistance support follow the same report. Shared by the connect path, the
/// blocking reconnect and the device lane's reconnect completion.
fn adopt_trainer_capabilities(
    control_writes: &mut ControlWrites,
    simulation_supported: &mut bool,
    resistance_supported: &mut bool,
    capabilities: &Capabilities,
) {
    *control_writes = if capabilities.control {
        ControlWrites::Writable
    } else {
        ControlWrites::ReadOnly(
            capabilities
                .read_only_reason()
                .unwrap_or(READ_ONLY_TRAINER_REASON),
        )
    };
    *simulation_supported = capabilities.simulation;
    *resistance_supported = capabilities.resistance;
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

/// The plan time at which `block_index` starts: the sum of the durations of
/// every block before it (ISSUE-274's plan-clock table).
fn plan_start_ms(plan: &Plan, block_index: usize) -> i64 {
    plan.blocks
        .iter()
        .take(block_index.min(plan.len()))
        .map(|block| i64::from(block.duration_s) * 1_000)
        .sum()
}

impl RunningWorkout {
    /// Whether this ride is a free ride (WKT-26, BE-22): no plan, SIM with
    /// manual resistance. Read from the field, not from `plan.is_none()`: a
    /// pre-migration ride resumed after a restart has no plan in memory (BE-27)
    /// but is not a free ride.
    fn is_free_ride(&self) -> bool {
        self.free_ride
    }

    /// The reconnect ladder of `device`, if one is running (DEV-07).
    fn ladder_mut(&mut self, device: &DeviceId) -> Option<&mut ReconnectLadder> {
        self.reconnects
            .iter_mut()
            .find(|entry| &entry.device == device)
            .map(|entry| &mut entry.ladder)
    }

    /// Whether `device` is reconnecting right now (DEV-07).
    fn device_reconnecting(&self, device: &DeviceId) -> bool {
        self.reconnects
            .iter()
            .any(|entry| &entry.device == device && entry.ladder.is_active())
    }

    /// The ladder of `device` finished (connected or recovered on its own):
    /// reset it (attempts back to zero) and drop it from the ride's set.
    fn end_ladder(&mut self, device: &DeviceId) {
        if let Some(entry) = self
            .reconnects
            .iter_mut()
            .find(|entry| &entry.device == device)
        {
            entry.ladder.succeeded();
        }
        self.reconnects.retain(|entry| &entry.device != device);
    }

    /// Whether the control device's reconnect ladder is active right now.
    fn control_reconnecting(&self) -> bool {
        self.reconnects
            .iter()
            .any(|entry| entry.control && entry.ladder.is_active())
    }

    /// A new interval wants the trainer back: the block-boundary rule of the
    /// reconnect ladder (`LadderStep::Boundary`, #467, DEV-07) shortens the
    /// control ladder's wait so its next attempt is due immediately. A mode
    /// switch is no block boundary and never comes through here (operator
    /// answer 2026-12-27).
    fn hurry_control_reconnect(&mut self, mono_now: Millis) {
        for entry in self.reconnects.iter_mut() {
            if entry.control {
                LadderStep::Boundary.apply(&mut entry.ladder, mono_now);
            }
        }
    }

    /// The reconnect ladder of the control device while one runs (DEV-07).
    fn control_ladder_mut(&mut self) -> Option<&mut ReconnectLadder> {
        self.reconnects
            .iter_mut()
            .find(|entry| entry.control && entry.ladder.is_active())
            .map(|entry| &mut entry.ladder)
    }

    /// Record that a sensor's reconnect connected at `at` (ride time): its
    /// stale-while-linked re-arm waits one fresh stale window (NTC-01).
    fn note_reconnected(&mut self, device: &DeviceId, at: Millis) {
        self.reconnected_at.retain(|(known, _)| known != device);
        self.reconnected_at.push((device.clone(), at));
    }

    /// Whether `device` was reconnected inside the current stale window: a
    /// just-connected sensor gets its stale window before the ladder arms
    /// again.
    fn reconnected_within_stale_window(&self, device: &DeviceId, now: Millis) -> bool {
        self.reconnected_at.iter().any(|(known, at)| {
            known == device && now.as_millis().saturating_sub(at.as_millis()) < STALE_AFTER_MS
        })
    }

    /// A confirmed FTP edit acts on the running ride **at once** (WKT-16,
    /// operator rule 2026-12-27): the domain's running-settings rule re-bases
    /// the scale on the new base with `n = n0 + d` carried over, then the
    /// executing block is re-priced against the new effective FTP and the
    /// repriced target goes out as a target intent through the setpoint ladder.
    /// While paused the trainer keeps its 20 % hold and the pause records the
    /// repriced resume target; SIM and a read-only trainer write nothing.
    fn reprice_for_ftp_change(
        &mut self,
        clock: &dyn ClockPort,
        ftp: Watt,
    ) -> Result<Option<TargetTicket>, AppError> {
        let rebased =
            RunningSettings::new(self.scale, self.max_hr).apply_patch(&SettingsPatch {
                ftp_w: Some(ftp),
                ..SettingsPatch::default()
            })?;
        self.scale = rebased.scale();
        if self.execution_ended_at_ms.is_some() {
            return Ok(None);
        }
        let ride_time = self.ride.ride_time(clock);
        let Some(target) = self.momentary_target_at(ride_time) else {
            return Ok(None);
        };
        if self.ride.is_paused() {
            // The pause holds 20 % on the trainer; the repriced full target is
            // what resume restores.
            self.ride.reprice_pause_target(target);
            return Ok(None);
        }
        self.last_executed = Some(target);
        if self.ride.mode() != ControlMode::Erg || !self.ride.control_enabled() {
            return Ok(None);
        }
        let ticket = self.ride.prepare_target_intent(target, ride_time)?;
        if self.control_reconnecting() {
            return Ok(None);
        }
        Ok(ticket)
    }

    /// The ride time whose plan position governs the display, execution and
    /// boundaries: the ride time normally, the `EndedBy` moment when the ride
    /// ended before the crash (BE-27 follow-up).
    fn plan_time_ms(&self, ride_time: Millis) -> i64 {
        self.execution_ended_at_ms.unwrap_or(ride_time.as_millis())
    }

    /// Append one plan-clock offset entry for the live graph at the block
    /// change at `start_ride_ms` (ISSUE-274). Two entries for the same ride
    /// instant collapse into the later one, so the table stays strictly
    /// ordered by ride time.
    fn record_plan_offset(&mut self, start_ride_ms: i64, offset_ms: i64) {
        if let Some(last) = self.plan_offsets.last_mut()
            && last.0 == start_ride_ms
        {
            last.1 = offset_ms;
            return;
        }
        self.plan_offsets.push((start_ride_ms, offset_ms));
    }

    /// The momentary target of the executing block at `ride_time` (WKT-11):
    /// steady blocks hold their resolved target, ramps travel. `None` on a
    /// free ride, which has no plan and no target.
    fn momentary_target_at(&self, ride_time: Millis) -> Option<Watt> {
        let block = self.plan.as_ref()?.block(self.block_index)?;
        let elapsed = block_elapsed_ms(
            block,
            self.block_started_at_ms,
            self.plan_time_ms(ride_time),
        );
        momentary_target(block, &self.scale, elapsed).ok()
    }

    /// The notice phase of the executing block (WKT-11): a free ride has no
    /// plan, so any notice it could raise is `work` — there is no warm-up
    /// phase to name.
    fn notice_phase_now(&self) -> NoticePhase {
        match &self.plan {
            Some(plan) => notice_phase(plan, self.block_index),
            None => NoticePhase::Work,
        }
    }

    /// Raise the standing `Radio suspended` notice (BE-104, PLT-22, DEV-06,
    /// D-APK-12 (7)) when the OS reports the stack suspended and no record is
    /// open yet: one standing-only notice — no announcement, no cooldown, no
    /// action slots — stamped with the ride time of the last sync. A second
    /// suspension signal while it stands raises nothing.
    fn raise_suspended_radio_notice(&mut self) {
        if self.notice_book.open_stack_suspended_notice().is_some() {
            return;
        }
        self.notice_book.raise(NoticeSpec {
            at: self.last_sync_at,
            cause: NoticeCause::StackSuspended,
            severity: NoticeSeverity::Warning,
            phase: self.notice_phase_now(),
            audio_enabled: self.audio_notice,
            recoverable: true,
            mode: self.ride.mode(),
            announce: false,
            target_w: Watt::saturating(0),
            measured_w: None,
            attempts: 1,
            block_index: self.block_index as u32,
        });
    }

    /// Resolve the standing `Radio suspended` notice (BE-104, PLT-22): the
    /// radio is back (`note_os_resumed`) or the stack is no longer reported
    /// suspended. `acknowledged system` + `resolved`; the next suspension
    /// raises a new record.
    fn resolve_suspended_radio_notice(&mut self) {
        self.notice_book.resolve_stack_suspended(self.last_sync_at);
    }

    /// One tick of the block executor (WKT-11): advance across a block
    /// boundary at the boundary tick, write the new block's target once
    /// against the effective FTP, resolve ramps to their momentary target,
    /// drive the ERG-01 retry ladder when a write was refused transiently and
    /// keep the previous target when it was refused permanently.
    ///
    /// Pause and the resume lead-in freeze the ride clock, so no boundary
    /// moves and no write happens while they last (LIVE-12). In SIM the block
    /// cursor and the displayed target still advance but no setpoint is
    /// written (WKT-18).
    fn execute(&mut self, ports: &mut SessionPorts<'_>, policy: &ErgPolicy) {
        if let Some(ticket) = self.execute_step(ports.clock, policy) {
            self.write_ticket_now(ticket, ports.trainer, ports.clock);
        }
    }

    /// The executor's decision half (review #280, B4): the same block/ramp
    /// decision as [`Self::execute`], but a target that must be written is
    /// prepared as a [`TargetTicket`] and the port call is left to the
    /// caller's I/O lane. `None` when no write is due.
    fn execute_step(&mut self, clock: &dyn ClockPort, policy: &ErgPolicy) -> Option<TargetTicket> {
        // A free ride has no plan: no block boundary and no plan target. Its
        // manual ERG target (WKT-26, operator decision 2026-12-20) runs the
        // same §9.4 retry ladder through the tick when a write was not taken
        // (only with a control channel — a record-only ride never writes).
        let Some(plan) = self.plan.as_ref() else {
            if self.free_ride && self.ride.mode() == ControlMode::Erg && self.ride.control_enabled()
            {
                return self.retry_free_target_step(clock);
            }
            return None;
        };
        if self.execution_ended_at_ms.is_some() {
            return None;
        }
        // The policy carries the WKT-11 parameters; the ramp policy is the
        // sole resolution rule today and the cadence window feeds BE-10.
        debug_assert_eq!(policy.ramp, sb_domain::RampPolicy::LinearMomentary);
        let now = self.ride.ride_time(clock);
        if self.ride.is_paused() || self.ride.in_lead_in() {
            return None;
        }

        let cursor = advance_block(
            plan,
            self.block_index,
            self.block_started_at_ms,
            now.as_millis(),
        );
        let crossed_boundary = cursor.crossed > 0;
        let plan_start = plan_start_ms(plan, cursor.index);
        if crossed_boundary {
            self.block_index = cursor.index;
            self.block_started_at_ms = cursor.started_at_ms;
            // ISSUE-274: the plan clock advances by the block's duration as
            // the ride clock reaches its boundary — the offset is unchanged;
            // after a manual skip the earlier offset carries over.
            self.record_plan_offset(cursor.started_at_ms, plan_start - cursor.started_at_ms);
            // WKT-16, operator rule 2026-12-27: an FTP edit already re-based
            // the scale the moment it was confirmed, so this block resolves on
            // the new base FTP with `n = n0 + d` carried over (§8.9).
            // #467: a new interval needs the trainer back. Shorten the control
            // ladder's backoff so the attempt runs in this tick instead of
            // waiting out up to 15 s.
            self.hurry_control_reconnect(Millis::from_millis(clock.monotonic_millis() as i64));
        }

        // `plan` is re-borrowed below: the FTP re-base is a `&mut self` and the
        // reference taken before the boundary does not outlive it.
        let block = self
            .plan
            .as_ref()
            .and_then(|plan| plan.block(self.block_index))?;
        let elapsed = block_elapsed_ms(block, self.block_started_at_ms, now.as_millis());
        let Ok(desired) = momentary_target(block, &self.scale, elapsed) else {
            return None;
        };

        // ERG-01: one target in flight. A due retry re-writes the identical
        // target; until it is due no other target replaces the pending one. A
        // block boundary is a new target (§9.2 rule 1) and resets the ladder.
        if !crossed_boundary && let Some(due) = self.ride.retry_due() {
            if now < due {
                return None;
            }
            return self.ride.prepare_retry(now);
        }

        // A boundary writes the new block's target once; inside a block only
        // a ramp whose momentary target moved writes again.
        let needs_write = crossed_boundary || self.last_executed != Some(desired);
        if !needs_write {
            return None;
        }
        self.last_executed = Some(desired);
        if self.ride.mode() != ControlMode::Erg || !self.ride.control_enabled() {
            return None;
        }
        // The target intent is always recorded (the reconnect re-applies it
        // from the setpoint), but while the control link is reconnecting the
        // write is not sent into the void: the reconnect's own re-apply path
        // delivers this new interval's target once control is back.
        let ticket = self.ride.prepare_target_intent(desired, now).ok().flatten();
        if self.control_reconnecting() {
            None
        } else {
            ticket
        }
    }

    /// Execute one prepared target ticket immediately through a trainer port
    /// (the synchronous path of the direct use cases and tests); the shell's
    /// I/O lane completes the same ticket through [`Self::complete_ticket`].
    fn write_ticket_now(
        &mut self,
        ticket: TargetTicket,
        trainer: &mut dyn TrainerPort,
        clock: &dyn ClockPort,
    ) -> TargetWriteOutcome {
        let result = trainer.set_target(ticket.target);
        let at = self.ride.ride_time(clock);
        self.complete_ticket(ticket, result, at)
    }

    /// Apply a ticket's port outcome to the ride and keep `last_written`
    /// honest: only an acknowledged write is the last written target.
    fn complete_ticket(
        &mut self,
        ticket: TargetTicket,
        outcome: Result<Ack, PortError>,
        at: Millis,
    ) -> TargetWriteOutcome {
        let outcome = self.ride.complete_target_write(ticket, outcome, at);
        if matches!(outcome, TargetWriteOutcome::Acknowledged) {
            self.last_written = Some(ticket.target);
        }
        outcome
    }

    /// Append one intervention row for this ride at `at` with the current block
    /// index (WKT-12, WKT-18, ACT-02). Callers append only after the action
    /// succeeded, so a refused or no-op action leaves no row.
    fn record_intervention(
        &self,
        log: &mut dyn RideLogPort,
        at: Millis,
        kind: InterventionKind,
    ) -> Result<(), AppError> {
        let block_index = u32::try_from(self.block_index).unwrap_or(u32::MAX);
        let intervention = RideIntervention::new(at, block_index, kind);
        log.append_intervention(self.ride.ride(), &intervention)?;
        Ok(())
    }

    fn retry_free_target_step(&mut self, clock: &dyn ClockPort) -> Option<TargetTicket> {
        if self.ride.is_paused() || self.ride.in_lead_in() {
            return None;
        }
        let now = self.ride.ride_time(clock);
        let due = self.ride.retry_due()?;
        if now < due {
            return None;
        }
        self.ride.prepare_retry(now)
    }

    /// Keep the notice book in step with the ride at ride time `now` (BE-11,
    /// NTC-01, NTC-04; §9.2, §9.5, §9.7):
    ///
    /// 1. BE-10's fault events: a cleared or resolved fault closes its notice
    ///    automatically (`acknowledged_by = system`, notice resolved); a new
    ///    detection is remembered for step 2.
    /// 2. A fault whose setpoint machine reached `advisory` or `warned` raises
    ///    its notice — the ladder is silent while retrying (§9.2). Phase and
    ///    tone are frozen here; a warm-up notice with audio on mints its
    ///    `noticeTone` signal for the next poll (NTC-03).
    /// 3. The open notice's attempt count follows the setpoint ladder.
    /// 4. C2 is re-evaluated on every call: a recoverable notice escalates in
    ///    place when the fault stops being recoverable (same id, phase, tone
    ///    and deadline; the slots the control mode offers appear, §9.7).
    /// 5. The 8 s cooldown runs on the ride clock and ends every announcement
    ///    at its deadline, logging `cleared automatically` while the record
    ///    stays open as the standing state. No tap, dialog or poll moves the
    ///    deadline.
    ///
    /// 6. A non-control source whose displayed readings went stale (no data
    ///    within twice the expected period, the LIVE-06 rule, read from the
    ///    same [`stale_source_metrics`] call) raises one standing-only notice
    ///    per device — no announcement, no dialog, no tone, no action slots,
    ///    `clears_at == raised_at`. Its first fresh sample resolves it. A
    ///    standing source notice never blocks an ERG fault notice and is never
    ///    escalated or given action slots.
    fn sync_notices(&mut self, now: Millis, devices: &DeviceRegistry, resolved: &ResolvedSources) {
        self.last_sync_at = now;
        let audio_notice = self.audio_notice;
        let notice_phase = self.notice_phase_now();
        self.apply_fault_events();
        self.raise_fault_notice(now, notice_phase, audio_notice);
        self.refresh_pending_attempts();
        self.update_notice_actionability(now);
        let stale = stale_source_metrics(self.ride.samples(), now.as_millis(), resolved);
        self.raise_stale_source_notices(now, notice_phase, audio_notice, devices, &stale);
        self.resolve_fresh_source_notices(now, &stale);
        // 7. The suspended-radio standing notice (PLT-22, DEV-06,
        // D-APK-12 (7)): one standing-only record exactly while the stack is
        // reported suspended — raised for the whole ride state on every sync,
        // resolved the moment the stack resumes.
        if self.ride.stack_suspended() {
            self.raise_suspended_radio_notice();
        } else {
            self.resolve_suspended_radio_notice();
        }
    }

    /// BE-10's fault events: a cleared or resolved fault closes its notice
    /// automatically (`acknowledged_by = system`, notice resolved); a new
    /// detection is remembered for the fault-notice step.
    fn apply_fault_events(&mut self) {
        let event_count = self.ride.fault_events().len();
        if event_count <= self.fault_cursor {
            return;
        }
        let events: Vec<FaultEvent> = self.ride.fault_events()[self.fault_cursor..].to_vec();
        self.fault_cursor = event_count;
        for event in events {
            match event {
                FaultEvent::Detected {
                    at,
                    fault,
                    class,
                    target,
                    measured_w,
                } => {
                    self.open_detection = Some(FaultDetection {
                        at,
                        fault,
                        class,
                        target,
                        measured_w,
                    });
                }
                FaultEvent::Cleared { at, fault } | FaultEvent::Resolved { at, fault, .. } => {
                    self.notice_book.resolve_fault(at, fault);
                    if self.open_detection.is_some_and(|d| d.fault == fault) {
                        self.open_detection = None;
                    }
                }
            }
        }
    }

    /// A fault whose setpoint machine reached `advisory` or `warned` raises
    /// its notice — the ladder is silent while retrying (§9.2). Phase and
    /// tone are frozen here; a warm-up notice with audio on mints its
    /// `noticeTone` signal for the next poll (NTC-03).
    fn raise_fault_notice(&mut self, now: Millis, notice_phase: NoticePhase, audio_notice: bool) {
        if self.notice_book.open_fault_notice().is_some() {
            return;
        }
        let Some(fault) = self.ride.open_fault() else {
            return;
        };
        if !matches!(
            self.ride.setpoint().state(),
            SetpointState::Advisory | SetpointState::Warned
        ) {
            return;
        }
        let detection = self
            .open_detection
            .filter(|detection| detection.fault == fault);
        let target = detection
            .map(|detection| detection.target)
            .or_else(|| self.ride.pending_target())
            .unwrap_or_else(|| Watt::saturating(0));
        let measured_w = detection.and_then(|detection| detection.measured_w);
        let attempts = self.attempts_for(target);
        let control_ready = self.ride.control_ready();
        let recoverable = control_ready && fault.class() == FaultClass::Transient;
        let id = self.notice_book.raise(NoticeSpec {
            at: now,
            cause: NoticeCause::Fault(fault),
            severity: NoticeSeverity::Warning,
            phase: notice_phase,
            audio_enabled: audio_notice,
            recoverable,
            mode: self.ride.mode(),
            announce: true,
            target_w: target,
            measured_w,
            attempts,
            block_index: self.block_index as u32,
        });
        let (tone, phase) = match self.notice_book.get(&id) {
            Some(notice) => (notice.tone, notice.phase),
            None => (false, notice_phase),
        };
        if let Some(signal) =
            self.signal_tracker
                .notice_tone(&id, Some(self.block_index), phase.word(), tone)
        {
            self.pending_signals.push(signal);
        }
    }

    /// The open notice's attempt count follows the setpoint ladder.
    fn refresh_pending_attempts(&mut self) {
        if let Some(target) = self.ride.pending_target() {
            let attempts = self.attempts_for(target);
            self.notice_book.refresh_attempts(target, attempts);
        }
    }

    /// C2 is re-evaluated on every call: a recoverable notice escalates in
    /// place when the fault stops being recoverable (same id, phase, tone and
    /// deadline; the slots the control mode offers appear — Pause then Sim in
    /// ERG, Pause only in SIM, NTC-04) and an actionable notice follows the
    /// mode as it changes. The 8 s cooldown runs on the ride clock and ends
    /// every announcement at its deadline, logging `cleared automatically`
    /// while the record stays open as the standing state. No tap, dialog or
    /// poll moves the deadline.
    fn update_notice_actionability(&mut self, now: Millis) {
        let recoverable = match self.ride.open_fault() {
            Some(fault) => self.ride.control_ready() && fault.class() == FaultClass::Transient,
            None => true,
        };
        self.notice_book
            .evaluate_actionability(now, self.ride.mode(), recoverable);
        self.notice_book.expire(now);
    }

    /// A non-control source whose displayed readings went stale (no data
    /// within twice the expected period, the LIVE-06 rule, read from the same
    /// [`stale_source_metrics`] call) raises one standing-only notice per
    /// device — no announcement, no dialog, no tone, no action slots,
    /// `clears_at == raised_at`. A standing source notice never blocks an ERG
    /// fault notice and is never escalated or given action slots.
    fn raise_stale_source_notices(
        &mut self,
        now: Millis,
        notice_phase: NoticePhase,
        audio_notice: bool,
        devices: &DeviceRegistry,
        stale: &[(DeviceId, Vec<Metric>)],
    ) {
        for (device, metrics) in stale {
            let Some(entry) = devices.get(device) else {
                continue;
            };
            if entry.role == DeviceRole::Control
                || self.notice_book.open_source_notice(device).is_some()
            {
                continue;
            }
            let name = if entry.name.trim().is_empty() {
                device.as_str().to_owned()
            } else {
                entry.name.clone()
            };
            self.notice_book.raise(NoticeSpec {
                at: now,
                cause: NoticeCause::SourceStale(NoticeSource::new(
                    device.clone(),
                    name,
                    metrics.clone(),
                )),
                severity: NoticeSeverity::Warning,
                phase: notice_phase,
                audio_enabled: audio_notice,
                recoverable: true,
                mode: self.ride.mode(),
                announce: false,
                target_w: Watt::saturating(0),
                measured_w: None,
                attempts: 1,
                block_index: self.block_index as u32,
            });
        }
    }

    /// The first fresh sample of a device takes its standing notice back —
    /// whether the reconnect brought it or the sensor just started sending
    /// again.
    fn resolve_fresh_source_notices(&mut self, now: Millis, stale: &[(DeviceId, Vec<Metric>)]) {
        let mut fresh: Vec<DeviceId> = Vec::new();
        for notice in self.notice_book.open_notices() {
            let NoticeCause::SourceStale(source) = &notice.cause else {
                continue;
            };
            if stale.iter().any(|(known, _)| known == &source.device) {
                continue;
            }
            fresh.push(source.device.clone());
        }
        for device in fresh {
            self.notice_book.resolve_source_stale(now, &device);
        }
    }

    /// Writes attempted for `target` on this ride, at least 1 (the notice
    /// text's attempt count, §9.5).
    fn attempts_for(&self, target: Watt) -> u32 {
        let count = self
            .ride
            .setpoint()
            .attempts()
            .iter()
            .filter(|attempt| attempt.target == target)
            .count();
        u32::try_from(count).unwrap_or(u32::MAX).max(1)
    }

    /// Feed the newly pumped samples into the SIM gear-watt learning of this
    /// ride (WKT-26, operator decision 2026-12-23; both ride kinds since
    /// #346): only in SIM, only for the settled gear (one
    /// [`sb_domain::GEAR_WATT_SETTLE_MS`] after the last gear/mode change),
    /// only power
    /// of the resolved source (DEV-04, the number the screen shows) with
    /// cadence > 0, fresh and > 0 W.
    fn observe_gear_learning(
        &mut self,
        start: usize,
        count: usize,
        resolved_power: Option<&DeviceId>,
        now_ride_ms: i64,
        learn_enabled: bool,
    ) {
        if !learn_enabled || self.ride.mode() != ControlMode::Sim || self.ride.is_paused() {
            return;
        }
        let Some(gear) = self.sim_gear.level() else {
            return;
        };
        if self.gear_learn.is_flushed(gear) {
            return;
        }
        let samples = self.ride.samples();
        let end = start.saturating_add(count).min(samples.len());
        let mut last_cadence = samples[..start].iter().rev().find_map(|s| s.cadence_rpm);
        let mut observations: Vec<(i64, u16, Option<u8>)> = Vec::new();
        for sample in &samples[start..end] {
            if let Some(cadence) = sample.cadence_rpm {
                last_cadence = Some(cadence);
            }
            if resolved_power.is_none_or(|device| &sample.source.device != device) {
                continue;
            }
            let Some(power) = sample.power else {
                continue;
            };
            observations.push((sample.at.as_millis(), power.value(), last_cadence));
        }
        for (at_ms, power_w, cadence) in observations {
            if now_ride_ms.saturating_sub(at_ms) >= STALE_AFTER_MS {
                continue;
            }
            if cadence.unwrap_or(0) == 0 || power_w == 0 {
                continue;
            }
            // The domain owns the settling window and the per-gear sum.
            self.gear_learn
                .observe(gear, at_ms, Watt::saturating(power_w));
        }
    }

    /// The live read model at `ride_time`: the newest sample per metric, the
    /// interval's averages, the plan's remaining times and progress, the
    /// target's zone, the plan's overview, the notices and their tone signals
    /// (RC-02, BE-04, BE-11).
    fn live_readout(
        &self,
        ride_time: Millis,
        lead_in_remaining_ms: i64,
        signals: Vec<RideSignal>,
        resolved: &ResolvedSources,
        erg_regulates_on: Option<DeviceId>,
    ) -> LiveReadout {
        let now_ms = ride_time.as_millis();
        let plan_now_ms = self.plan_time_ms(ride_time);
        let samples = self.ride.samples();
        let free_ride = self.is_free_ride();
        // A free ride has no plan: no remaining times, no progress and no
        // target zone or overview. Operator decision 2026-12-20: it does draw
        // the live graph of the watts actually ridden (WKT-26), so the series
        // is filled from the ride's own samples like a planned ride's.
        let (block_remaining_ms, workout_remaining_ms, progress_permille) = match self.plan.as_ref()
        {
            Some(plan) => {
                let clock = plan_clock(
                    plan,
                    self.block_index,
                    self.block_started_at_ms,
                    plan_now_ms,
                );
                (
                    clock.block_remaining_ms,
                    clock.workout_remaining_ms,
                    clock.progress_permille,
                )
            }
            None => (0, 0, 0),
        };
        LiveReadout {
            power: metric_reading(
                samples,
                now_ms,
                STALE_AFTER_MS,
                resolved.get(Metric::Power),
                |s| s.power,
            ),
            cadence: metric_reading(
                samples,
                now_ms,
                STALE_AFTER_MS,
                resolved.get(Metric::Cadence),
                |s| s.cadence_rpm,
            ),
            heart_rate: metric_reading(
                samples,
                now_ms,
                STALE_AFTER_MS,
                resolved.get(Metric::HeartRate),
                |s| s.heart_rate_bpm,
            ),
            // The AVG column of a free ride is the whole ride's mean — the
            // ride began at time 0 and has no intervals.
            interval_avg: interval_avg(samples, self.block_started_at_ms),
            block_remaining_ms,
            workout_remaining_ms,
            // ISSUE-332: the unclamped plan clock of this poll — the same
            // `plan_time_of` the graph samples are stamped with, so the
            // screen's playhead and the x axis follow the samples past the
            // plan end while the overview stays at 1000 per-mille.
            plan_elapsed_ms: (!free_ride).then(|| plan_time_of(&self.plan_offsets, plan_now_ms)),
            target_zone: if free_ride {
                None
            } else {
                self.momentary_target_at(ride_time)
                    .and_then(|target| target_zone_watts(target, &self.scale))
            },
            // The ERG-02 band of the same resolved target: the one rule the
            // D1 fault decision reads, so gauge and notice cannot disagree.
            // It follows the momentary target of the block at this instant
            // (issue #324 F2), so a ramp's middle third travels with its
            // centre dot instead of standing at the ramp's start.
            tolerance_w: if free_ride {
                // LIVE-01 / ERG-02 (issue #348): a free ride with a manual
                // watt target carries the same band as a planned block —
                // `max(10 W, 5 % of target)`, the one rule the D1 fault
                // decision reads, so the gauge and a notice cannot disagree.
                // Without a target (SIM before the first visit to ERG) the
                // band stays empty and the gauge renders greyed.
                self.free_target.map(|target| erg_tolerance(target.watts()))
            } else {
                self.plan.as_ref().and_then(|plan| {
                    let block = plan.block(self.block_index)?;
                    let elapsed = block_elapsed_ms(block, self.block_started_at_ms, plan_now_ms);
                    tolerance_w(block, &self.scale, elapsed)
                })
            },
            // The overview is the plan's profile: against the base FTP, so a
            // `% FTP` block keeps its height and zone while the scale steps;
            // the watts resolve against the ride's own scale (issue #324).
            overview: match self.plan.as_ref() {
                Some(plan) => overview(plan, self.scale.base(), &self.scale),
                None => Vec::new(),
            },
            graph: crate::live::live_graph(
                samples,
                (!free_ride).then_some(self.plan_offsets.as_slice()),
            ),
            progress_permille,
            free_ride,
            // The SIM gear is in force only while SIM governs the trainer
            // (WKT-26, operator decision 2026-12-23): in ERG the ride holds
            // its ERG target instead and the gear stat is empty — switching
            // back to SIM shows the same gear again. Both ride kinds carry a
            // gear in SIM since #346.
            gear_level: if self.ride.mode() == ControlMode::Sim {
                self.sim_gear.level().map(GearLevel::value)
            } else {
                None
            },
            lead_in_remaining_ms,
            erg_regulates_on,
            notices: self
                .notice_book
                .notices()
                .iter()
                .map(NoticeView::from_notice)
                .collect(),
            signals,
        }
    }

    /// Observe the executing interval at `ride_time` and return the signals
    /// that became due on this poll (WKT-21). Every signal is raised once per
    /// interval: the tracker's once-only flags, not the caller, decide it.
    fn observe_signals(&mut self, ride_time: Millis) -> Vec<RideSignal> {
        let Some(plan) = self.plan.as_ref() else {
            // A free ride has no plan and therefore no intervals: no
            // countdown, boundary or workout-end signals (WKT-21, WKT-26).
            return Vec::new();
        };
        let Some(block) = plan.block(self.block_index) else {
            return Vec::new();
        };
        let elapsed_in_block = self
            .plan_time_ms(ride_time)
            .saturating_sub(self.block_started_at_ms);
        let remaining_ms = (i64::from(block.duration_s) * 1_000).saturating_sub(elapsed_in_block);
        self.signal_tracker.observe(SignalTick {
            block_index: self.block_index,
            duration_s: block.duration_s,
            remaining_ms,
            is_last_block: self.block_index + 1 >= plan.len(),
            suppressed: self.ride.suppresses_prompts(),
        })
    }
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

/// How many consecutive connect failures of a previously working device
/// raise the "not answering — another program may be using it" note (#286).
const CONTENTION_FAILURES: u32 = 3;

/// Field-level helper of [`SessionHost::note_connect_success`]: usable while
/// another field of the host is borrowed (the running ride).
fn note_connect_success_in(
    devices: &mut DeviceRegistry,
    failures: &mut Vec<(DeviceId, u32)>,
    worked_before: &mut Vec<DeviceId>,
    device: &DeviceId,
) {
    failures.retain(|(id, _)| id != device);
    if !worked_before.contains(device) {
        worked_before.push(device.clone());
    }
    devices.set_contention(device, None);
    // A link the adapter took clears the connection-limit sentence (DEV-14).
    devices.set_connection_limit(device, None);
}

/// Record the adapter's connection limit on the device line when `error` is a
/// limit refusal (DEV-14, device report F4): the links observed right now —
/// the ready devices other than this one — and the maximum the stack named,
/// when it named one. Answers whether `error` was a limit refusal.
///
/// A limit refusal never raises or counts a contention note: the limit is the
/// adapter's, never another program's, so a stale contention suspicion on the
/// same line is cleared.
fn note_connection_limit_in(
    devices: &mut DeviceRegistry,
    device: &DeviceId,
    error: &PortError,
) -> bool {
    if error.failure_reason() != Some(sb_domain::DeviceFailure::OutOfSlots) {
        return false;
    }
    let observed = devices
        .entries()
        .iter()
        .filter(|entry| &entry.id != device && entry.state == DeviceState::Ready)
        .count() as u32;
    let max = error
        .diagnostic_detail()
        .and_then(sb_domain::ConnectionLimit::max_named_in);
    devices.set_connection_limit(device, Some(sb_domain::ConnectionLimit::new(observed, max)));
    devices.set_contention(device, None);
    true
}

/// Field-level helper of [`SessionHost::note_connect_failure`].
fn note_connect_failure_in(
    devices: &mut DeviceRegistry,
    failures: &mut Vec<(DeviceId, u32)>,
    worked_before: &[DeviceId],
    device: &DeviceId,
    error: &PortError,
) {
    // DEV-14 (F4): an adapter out of connection slots is no contention with
    // another program and no "not answering" count.
    if note_connection_limit_in(devices, device, error) {
        return;
    }
    if error.is_contention() {
        devices.set_contention(device, Some(BleContention::Busy));
        return;
    }
    let count = match failures.iter_mut().find(|(id, _)| id == device) {
        Some((_, count)) => {
            *count += 1;
            *count
        }
        None => {
            failures.push((device.clone(), 1));
            1
        }
    };
    if count >= CONTENTION_FAILURES && worked_before.contains(device) {
        devices.set_contention(device, Some(BleContention::NoAnswer));
    }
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
            connect_failures: Vec::new(),
            worked_before: Vec::new(),
            remembered_retries: Vec::new(),
            remembered_open: Vec::new(),
        }
    }

    /// Start with no device connected (DEV-05): `GO` opens a record-only ride
    /// and records without a setpoint write. The shell starts this way until a
    /// device has connected — a ride may start with no device at all if that
    /// is all there is.
    pub fn with_no_device(mut self) -> Self {
        self.set_no_device();
        self
    }

    /// See [`Self::with_no_device`], for a host a shell already holds.
    pub fn set_no_device(&mut self) {
        self.control_writes = ControlWrites::NoDevice;
    }

    /// Apply the capabilities the trainer reported at connect (DEV-01,
    /// BE-14): a read-only trainer (`control == false`) records the ride
    /// without a setpoint write and refuses control writes with its labelled
    /// reason.
    pub fn with_trainer_capabilities(mut self, capabilities: &Capabilities) -> Self {
        self.set_trainer_capabilities(capabilities);
        self
    }

    /// See [`Self::with_trainer_capabilities`], for a host already held by a
    /// shell that pairs after construction.
    pub fn set_trainer_capabilities(&mut self, capabilities: &Capabilities) {
        adopt_trainer_capabilities(
            &mut self.control_writes,
            &mut self.simulation_supported,
            &mut self.resistance_supported,
            capabilities,
        );
    }

    /// Whether the paired trainer accepts control writes (DEV-01).
    pub fn trainer_control(&self) -> bool {
        self.control_writes.accepts_writes()
    }

    /// The labelled reason control writes are refused with, when they are
    /// (DEV-01 read-only trainer, or DEV-05 no device connected).
    pub fn read_only_reason(&self) -> Option<&'static str> {
        self.control_writes.read_only_reason()
    }

    /// Every device the registry holds, one entry each (DEV-05, BE-15).
    pub fn devices(&self) -> &DeviceRegistry {
        &self.devices
    }

    /// Mutable access to the registry for the device pairing use case (BE-48),
    /// which records what a scan advertised and moves the named device through
    /// the same DEV-05 machine.
    pub(crate) fn devices_mut(&mut self) -> &mut DeviceRegistry {
        &mut self.devices
    }

    /// Carry a device registry into the host: a shell that rebuilds its host
    /// after a finish keeps the devices it paired (BE-15).
    pub fn with_devices(mut self, devices: DeviceRegistry) -> Self {
        self.devices = devices;
        self
    }

    /// The operator's per-metric source priority in force (DEV-04, BE-16).
    pub fn source_priority(&self) -> &SourcePriority {
        &self.settings.source_priority
    }

    /// Carry a stored per-metric source priority into the host (DEV-04,
    /// BE-16), e.g. when the shell rebuilds it after a settings write.
    pub fn with_source_priority(mut self, priority: SourcePriority) -> Self {
        self.settings.source_priority = priority;
        self
    }

    /// Replace the host's in-memory per-metric source priority without
    /// recording a switch: the forget use case (DEV-11, BE-49) has already
    /// stored the stripped priority and records its own source change.
    pub(crate) fn apply_source_priority(&mut self, priority: SourcePriority) {
        self.settings.source_priority = priority;
    }

    /// The resolved source of every metric right now (DEV-04, BE-16): the
    /// highest-priority ready device that measures each metric, else the
    /// first ready source in registration order.
    pub fn resolved_sources(&self) -> ResolvedSources {
        ResolvedSources::resolve(&self.devices, &self.settings.source_priority)
    }

    /// The resolved source device of one metric, `None` when no ready device
    /// measures it (DEV-04, BE-16). Speed is resolved too; no v0.1 screen
    /// shows a speed value (ADR-0009).
    pub fn resolved_source(&self, metric: Metric) -> Option<DeviceId> {
        self.resolved_sources().get(metric).cloned()
    }

    /// The device whose own power measurement the ERG loop regulates on
    /// (DEV-04, BE-16): the control device while it is ready and measures
    /// power. With no Power Match an external meter never replaces this.
    pub fn erg_regulates_on(&self) -> Option<DeviceId> {
        self.devices
            .control_entry()
            .filter(|entry| entry.ready() && entry.supplies(Metric::Power))
            .map(|entry| entry.id.clone())
    }

    /// The device surface's live readings right now (Issue #238, E2, E5, E6):
    /// the newest value per device and per value type from the readings cache,
    /// the five value types for the metrics the registry resolved, and the
    /// target in force while a ride runs — pure over the owned state, the
    /// monotonic clock is passed in.
    ///
    /// Age and staleness are measured against the **monotonic** clock, never
    /// the ride time: a ride time freezes in the pause (LIVE-12) while a
    /// silent sensor on the device surface still has to read stale after
    /// two seconds (E2).
    pub fn device_readings(&self, clock: &dyn ClockPort) -> DeviceReadings {
        let now_ms = i64::try_from(clock.monotonic_millis()).unwrap_or(i64::MAX);
        let resolved = self.resolved_sources();
        let erg_regulates_on = self.erg_regulates_on();
        let target = self.target_reading();
        device_readings(
            &self.readings,
            now_ms,
            STALE_AFTER_MS,
            &self.devices,
            &resolved,
            erg_regulates_on.as_ref(),
            target.as_ref(),
        )
    }

    /// The target in force while a ride runs (Issue #238, E5): the **written**
    /// ERG target in watts — in the pause the 20 % the trainer really holds
    /// (LIVE-12), never the plan value — or the manual SIM resistance in
    /// percent, with the control device it is written to. `None` without a
    /// ride, in a mode that writes no target, or with no control device.
    fn target_reading(&self) -> Option<TargetReading> {
        let running = self.running.as_ref()?;
        let device_id = self.devices.control_entry()?.id.clone();
        match running.ride.mode() {
            ControlMode::Erg => running.last_written.map(|watts| TargetReading {
                value: watts.value(),
                mode: TargetMode::Erg,
                device_id,
            }),
            ControlMode::Sim => running.sim_gear.level().map(|gear| TargetReading {
                value: u16::from(gear.value()),
                mode: TargetMode::Sim,
                device_id,
            }),
        }
    }

    /// The ride header's device list and role assignment (DEV-04, DATA-14):
    /// every registry entry with its name and the roles it holds, in
    /// registration order. Written once into the header at `GO`.
    fn ride_devices(&self) -> Vec<RideDevice> {
        self.devices
            .entries()
            .iter()
            .map(|entry| RideDevice::new(entry.id.clone(), entry.name.clone(), entry.roles()))
            .collect()
    }

    /// Record one DEV-04 source-switch / DATA-05 failover intervention for
    /// every metric whose resolved source changed while a ride runs. A metric
    /// that had no resolved source before the change writes no marker (adding
    /// a second source beside the existing one is not a failover); a source
    /// replaced by another — by reordering the priority or because the source
    /// dropped and a fallback took over — does.
    fn record_source_changes(
        &mut self,
        ports: &mut SessionPorts<'_>,
        before: &ResolvedSources,
    ) -> Result<(), AppError> {
        self.record_source_changes_with(ports.log, ports.clock, before)
    }

    /// See [`Self::record_source_changes`], over the log and clock ports
    /// directly so a use case that holds no [`SessionPorts`] bundle (the
    /// device pairing of BE-48, the forget use case of BE-49) records the
    /// same intervention.
    pub(crate) fn record_source_changes_with(
        &mut self,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
        before: &ResolvedSources,
    ) -> Result<(), AppError> {
        if self.state != SessionState::Running {
            return Ok(());
        }
        let after = ResolvedSources::resolve(&self.devices, &self.settings.source_priority);
        let Some(running) = self.running.as_mut() else {
            return Ok(());
        };
        for metric in Metric::ALL {
            let from = before.get(metric);
            let to = after.get(metric);
            // A failover is a move to another resolved source. A source that
            // simply went away (reconnecting or lost, no fallback ready) is a
            // gap, not a source switch: recording `to: None` would hide every
            // later sample of that source from the export timeline.
            if let (Some(from), Some(to)) = (from, to)
                && from != to
            {
                let at = running.ride.ride_time(clock);
                running.record_intervention(
                    log,
                    at,
                    InterventionKind::SourceSwitch {
                        metric,
                        from: Some(from.clone()),
                        to: Some(to.clone()),
                    },
                )?;
            }
        }
        Ok(())
    }

    /// Replace one metric's source priority at runtime (DEV-04, BE-16). While
    /// a ride runs, a resolved source that changes is written to the ride as
    /// one `SourceSwitch` intervention at the current ride time and block
    /// index; the control role is never touched and no device reconnects.
    /// The new source takes effect on the next snapshot (its newest recorded
    /// sample becomes the reading), within one sample step.
    pub fn set_metric_priority(
        &mut self,
        ports: &mut SessionPorts<'_>,
        metric: Metric,
        order: Vec<DeviceId>,
    ) -> Result<SessionSnapshot, AppError> {
        let before = self.resolved_sources();
        let mut next = self.settings.source_priority.clone();
        next.set_order(metric, order)?;
        self.settings.source_priority = next;
        self.record_source_changes(ports, &before)?;
        Ok(self.snapshot(ports))
    }

    /// Replace the whole per-metric source priority at once (DEV-04, BE-16).
    /// Same mid-ride marker behaviour as [`Self::set_metric_priority`].
    pub fn set_source_priority(
        &mut self,
        ports: &mut SessionPorts<'_>,
        priority: SourcePriority,
    ) -> Result<SessionSnapshot, AppError> {
        let before = self.resolved_sources();
        self.settings.source_priority = priority;
        self.record_source_changes(ports, &before)?;
        Ok(self.snapshot(ports))
    }

    /// Assign a DEV-04 role to a registered device (BE-16). A refused
    /// assignment (a second control device, taking control away, a device
    /// without a Control Point, or a metric role the device cannot measure)
    /// is [`AppError::RoleRefused`] with its name and leaves the entry
    /// untouched.
    pub fn assign_role(
        &mut self,
        device_id: &DeviceId,
        role: DeviceRole,
    ) -> Result<DeviceEntry, AppError> {
        Ok(self.devices.assign_role(device_id, role)?.clone())
    }

    /// Assign a DEV-04 role and let the port's control link follow the role
    /// (BE-16, #554): promoting a controllable trainer to `control` when no
    /// other device holds it adopts that trainer's capabilities and requests
    /// control on the port — the same path pairing and the remembered
    /// reconnect take — so the ERG loop writes to it and
    /// [`Self::erg_regulates_on`] names it. A device that already holds
    /// `control` keeps it (no hand-over between two connected trainers), a
    /// second device cannot take it while it is held, a device without the
    /// Control Point cannot take it, and a metric role needs the capability
    /// it names; every refusal leaves the entry and the port untouched.
    pub fn set_role(
        &mut self,
        ports: &mut SessionPorts<'_>,
        device_id: &DeviceId,
        role: DeviceRole,
    ) -> Result<DeviceEntry, AppError> {
        let entry = self.assign_role(device_id, role)?;
        if entry.role == DeviceRole::Control && entry.capabilities.control {
            self.set_trainer_capabilities(&entry.capabilities);
            let control = ports.trainer.request_control();
            let at_epoch_ms = ports.clock.epoch_millis() as i64;
            self.complete_role_control(device_id, control, at_epoch_ms);
        }
        Ok(entry)
    }

    /// The completion half of a role change whose control request the port
    /// answered (DEV-04, BE-16, #554, BE-14): a refused control request marks
    /// the promoted trainer `degraded` — the role stays, the device line says
    /// it is not ready, and the reconnect path re-requests control.
    pub fn complete_role_control(
        &mut self,
        device_id: &DeviceId,
        control: Result<(), sb_ports::PortError>,
        at_epoch_ms: i64,
    ) {
        if control.is_err() {
            let _ =
                self.devices
                    .transition(device_id, sb_domain::DeviceState::Degraded, at_epoch_ms);
        }
    }

    /// Reconnect one remembered device before the first tap (DEV-11, BE-17):
    /// connect by the remembered id without a scan. The device is listed from
    /// the start with the name and role it last had: when it does not answer
    /// the entry stays in the registry as `lost` so the home and pre-ride
    /// lines name it; when it does it returns `ready` with its remembered role
    /// restored (unless the device no longer reports the capability that role
    /// names). The remembered control trainer sets the host's control
    /// capabilities and re-requests control, exactly like [`Self::pair`].
    pub fn reconnect_remembered(
        &mut self,
        ports: &mut SessionPorts<'_>,
        device: &RememberedDevice,
    ) -> Result<DeviceEntry, AppError> {
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        self.begin_reconnect_remembered(device, at_epoch_ms);
        let connect = ports
            .trainer
            .connect_remembered(&remembered_identity(device));
        let control = match &connect {
            Ok(answered) if device.role == DeviceRole::Control && answered.capabilities.control => {
                Some(ports.trainer.request_control())
            }
            _ => None,
        };
        self.complete_reconnect_remembered(device, connect, control, at_epoch_ms, ports)
    }

    /// The decision half of the remembered-device start reconnect (#281): the
    /// device is listed from the first frame as `connecting` with its
    /// remembered name and role; **no device call** is made here. The shell
    /// runs the connect on its device lane after the shell is built and hands
    /// the outcome to [`Self::complete_reconnect_remembered`].
    pub fn begin_reconnect_remembered(&mut self, device: &RememberedDevice, at_epoch_ms: i64) {
        if self.devices.get(&device.id).is_none() {
            // No scan ran before the reconnect: the remembered role names the
            // kind and the signal is unknown until a scan reports one (BE-46).
            let kind = DeviceRegistry::kind_for_role(device.role);
            self.devices.register(
                device.id.clone(),
                device.name.clone(),
                device.role,
                kind,
                None,
            );
        }
        // A remembered device paired and worked before (#286).
        if !self.worked_before.contains(&device.id) {
            self.worked_before.push(device.id.clone());
        }
        if !self.remembered_open.contains(&device.id) {
            self.remembered_open.push(device.id.clone());
        }
        if self.devices.get(&device.id).map(|entry| entry.state) == Some(DeviceState::Idle) {
            let _ = self
                .devices
                .transition(&device.id, DeviceState::Connecting, at_epoch_ms);
        }
    }

    /// The remembered devices whose next at-rest reconnect attempt is due at
    /// `now` (monotonic ms, DEV-11 + DEV-07, device report F1). Each returned
    /// device is reserved (in flight) until its completion is reported; the
    /// shell's standing tick hands them to the device lane.
    pub fn due_remembered_retries(&mut self, now: Millis) -> Vec<RememberedDevice> {
        self.remembered_retries
            .iter_mut()
            .filter_map(|retry| {
                retry
                    .ladder
                    .begin_attempt(now)
                    .map(|_| retry.device.clone())
            })
            .collect()
    }

    /// Whether a remembered start reconnect is still pending: a device not yet
    /// connected or forgotten, or one with an active at-rest retry. Keeps the
    /// standing tick alive until every remembered device settled (F1).
    pub fn remembered_work_pending(&self) -> bool {
        !self.remembered_open.is_empty() || !self.remembered_retries.is_empty()
    }

    /// Clear the at-rest retry and the open start-reconnect bookkeeping of
    /// `device`: a successful connect or a forget ends its retries (DEV-11,
    /// device report F1).
    pub fn clear_remembered_retry(&mut self, device: &DeviceId) {
        self.remembered_retries
            .retain(|retry| &retry.device.id != device);
        self.remembered_open.retain(|open| open != device);
    }

    /// Arm or advance the at-rest retry of one remembered device (DEV-11,
    /// DEV-07): the first failure starts the ladder (first retry 1 s later),
    /// every further failed attempt takes the next backoff step of the ladder
    /// (2, 4, 8 s and the 15 s cap).
    fn remembered_retry_failed(&mut self, device: &RememberedDevice, at: Millis) {
        if !self.remembered_open.contains(&device.id) {
            self.remembered_open.push(device.id.clone());
        }
        if let Some(retry) = self
            .remembered_retries
            .iter_mut()
            .find(|retry| retry.device.id == device.id)
        {
            retry.device = device.clone();
            retry.ladder.failed(at);
        } else {
            let mut ladder = ReconnectLadder::new();
            ladder.start(at);
            self.remembered_retries.push(RememberedRetry {
                device: device.clone(),
                ladder,
            });
        }
    }

    /// The record half of the remembered-device start reconnect (#281/#282):
    /// applies the connect and optional control-request outcome the device
    /// lane observed — registry transitions, role fallback, control
    /// capabilities, the contention note (#286), the source-change record and
    /// the stored identity.
    ///
    /// DEV-11, DEV-13 (report F5): a remembered device that answers under a
    /// changed platform address is adopted — the registry entry, the stored
    /// remembered row and the stored source priority take the id it answered
    /// under, so the next start reconnects the new address instead of asking
    /// for the stale one until the device is forgotten.
    pub fn complete_reconnect_remembered(
        &mut self,
        device: &RememberedDevice,
        connect: Result<RememberedConnect, PortError>,
        control: Option<Result<(), PortError>>,
        at_epoch_ms: i64,
        ports: &mut SessionPorts<'_>,
    ) -> Result<DeviceEntry, AppError> {
        let before = self.resolved_sources();
        match connect {
            Ok(answered) => {
                let RememberedConnect {
                    id: answered_id,
                    capabilities,
                } = answered;
                let device = if answered_id == device.id {
                    device.clone()
                } else {
                    let adopted = RememberedDevice {
                        id: answered_id.clone(),
                        name: device.name.clone(),
                        role: device.role,
                    };
                    self.adopt_device_address(&device.id, &answered_id);
                    self.persist_remembered_address(&adopted, &device.id, ports)?;
                    adopted
                };
                // A successful connect clears the at-rest retry and settles
                // the open start reconnect of this device (DEV-11, F1).
                self.clear_remembered_retry(&device.id);
                let mut entry = self
                    .devices
                    .connected(&device.id, &device.name, &capabilities, at_epoch_ms)?
                    .clone();
                // The remembered role comes back unless the device no longer
                // reports the capability it names; then the derived
                // measurement role is the closest honest answer.
                let fallback = entry
                    .role
                    .metric()
                    .filter(|metric| !entry.supplies(*metric))
                    .and_then(|_| DeviceRegistry::measurement_role(&capabilities))
                    .filter(|fallback| *fallback != entry.role);
                if let Some(role) = fallback {
                    entry = self.devices.assign_role(&device.id, role)?.clone();
                }
                if entry.role == DeviceRole::Control {
                    self.set_trainer_capabilities(&capabilities);
                    if capabilities.control && matches!(control, Some(Err(_))) {
                        // The link answered but not the control request:
                        // degraded, not lost (BE-14). Startup continues and
                        // the device line says it is not ready.
                        let _ =
                            self.devices
                                .transition(&device.id, DeviceState::Degraded, at_epoch_ms);
                    }
                }
                self.note_connect_success(&device.id);
                let entry = self.devices.get(&device.id).cloned().unwrap_or(entry);
                // DEV-11: the stored row carries the role the device holds
                // now (a role that fell back or was assigned is remembered).
                let remembered =
                    RememberedDevice::new(entry.id.clone(), entry.name.clone(), entry.role);
                DeviceMemory::new(&mut *ports.log).remember_device(&remembered)?;
                self.record_source_changes(ports, &before)?;
                Ok(entry)
            }
            Err(error) => {
                self.note_connect_failure(&device.id, &error);
                if self.devices.get(&device.id).map(|entry| entry.state) == Some(DeviceState::Idle)
                {
                    let _ =
                        self.devices
                            .transition(&device.id, DeviceState::Connecting, at_epoch_ms);
                }
                let _ = self
                    .devices
                    .transition(&device.id, DeviceState::Lost, at_epoch_ms);
                if error.failure_reason() == Some(sb_domain::DeviceFailure::OutOfSlots) {
                    // DEV-14 (F4): a full adapter is not retried — a second
                    // attempt cannot clear the limit. The device stays `lost`,
                    // the at-rest ladder is cleared and the operator frees a
                    // link and connects again.
                    self.clear_remembered_retry(&device.id);
                    return Err(AppError::Port(error));
                }
                // DEV-11 + DEV-07 (device report F1): a remembered device that
                // does not answer keeps the retried state and its own at-rest
                // backoff ladder (1, 2, 4, 8 s, capped at 15 s) until it
                // answers or is forgotten.
                let at = Millis::from_millis(ports.clock.monotonic_millis() as i64);
                self.remembered_retry_failed(device, at);
                let _ = self
                    .devices
                    .transition(&device.id, DeviceState::Reconnecting, at_epoch_ms);
                Err(AppError::Port(error))
            }
        }
    }

    /// DEV-11, DEV-13 (report F5): a remembered device answered under a new
    /// platform address — every piece of host bookkeeping keyed by its old id
    /// follows it: the registry entry keeps its name, role, state,
    /// capabilities and signal and takes the new id, and the worked-before
    /// record, failure counter, open start reconnect, at-rest retry and gear
    /// model follow the device.
    fn adopt_device_address(&mut self, old: &DeviceId, new: &DeviceId) {
        self.devices.adopt_address(old, new);
        for id in &mut self.worked_before {
            if id == old {
                *id = new.clone();
            }
        }
        for id in &mut self.remembered_open {
            if id == old {
                *id = new.clone();
            }
        }
        for (id, _) in &mut self.connect_failures {
            if id == old {
                *id = new.clone();
            }
        }
        for retry in &mut self.remembered_retries {
            if &retry.device.id == old {
                retry.device.id = new.clone();
            }
        }
        if self.gear_watts_device.as_ref() == Some(old) {
            self.gear_watts_device = Some(new.clone());
        }
    }

    /// DEV-11, DEV-13 (report F5): the stored identity follows the address the
    /// device answered under — the remembered row takes the new id (with its
    /// name and role), the stale row of the old address is removed, and the
    /// stored per-metric source priority replaces the old id in place.
    fn persist_remembered_address(
        &mut self,
        device: &RememberedDevice,
        old_id: &DeviceId,
        ports: &mut SessionPorts<'_>,
    ) -> Result<(), AppError> {
        {
            let mut memory = DeviceMemory::new(&mut *ports.log);
            memory.remember_device(device)?;
        }
        ports.log.forget_device(old_id)?;
        let priority = {
            let mut settings = crate::settings::Settings::new(&mut *ports.log);
            settings.rename_device(old_id, &device.id)?
        };
        self.apply_source_priority(priority);
        Ok(())
    }

    /// Reconcile the at-rest registry with the port's live links (DEV-11,
    /// DEV-13, report F5): a remembered device that dropped while no ride
    /// runs — a sensor strap taken off, a trainer gone — moves from
    /// `ready`/`degraded` to `lost` and is armed on the DEV-07 at-rest retry
    /// ladder (1, 2, 4, 8 s, capped at 15 s) instead of reading `ready` until
    /// the next device read. A device the adapter refused for its connection
    /// limit (DEV-14) and a device that never worked are not armed. Called by
    /// the shell's standing tick while no ride runs.
    pub fn reconcile_at_rest(
        &mut self,
        ports: &mut SessionPorts<'_>,
        now: Millis,
        at_epoch_ms: i64,
    ) {
        self.sync_control_state(ports.trainer.state(), at_epoch_ms);
        self.sync_linked_devices(&mut *ports.trainer, at_epoch_ms);
        let lost: Vec<DeviceEntry> = self
            .devices
            .entries()
            .iter()
            .filter(|entry| entry.state == DeviceState::Lost)
            .cloned()
            .collect();
        for entry in lost {
            if !self.worked_before.contains(&entry.id) || entry.connection_limit.is_some() {
                continue;
            }
            if self
                .remembered_retries
                .iter()
                .any(|retry| retry.device.id == entry.id)
            {
                continue;
            }
            let device = RememberedDevice {
                id: entry.id.clone(),
                name: entry.name.clone(),
                role: entry.role,
            };
            self.remembered_retry_failed(&device, now);
            let _ = self
                .devices
                .transition(&entry.id, DeviceState::Reconnecting, at_epoch_ms);
        }
    }

    /// Record a successful connect (#286): the contention note clears and the
    /// consecutive-failure count resets.
    fn note_connect_success(&mut self, device: &DeviceId) {
        note_connect_success_in(
            &mut self.devices,
            &mut self.connect_failures,
            &mut self.worked_before,
            device,
        );
    }

    /// Record an adapter connection-limit refusal on the device line (DEV-14,
    /// device report F4) without touching the contention counters: the
    /// pairing/add path writes no contention note, only the limit sentence.
    pub(crate) fn note_connection_limit(&mut self, device: &DeviceId, error: &PortError) {
        note_connection_limit_in(&mut self.devices, device, error);
    }

    /// Record one failed connect attempt (#286): an adapter-classified busy /
    /// permission refusal is named at once; otherwise a device that paired and
    /// worked before is named after three consecutive failures as "not
    /// answering". The words never claim another program for certain.
    fn note_connect_failure(&mut self, device: &DeviceId, error: &PortError) {
        note_connect_failure_in(
            &mut self.devices,
            &mut self.connect_failures,
            &self.worked_before,
            device,
            error,
        );
    }

    /// `pair_trainer` (PLT-15): scan, connect, request control through the one
    /// port, recording every DEV-05 state in the registry (BE-15). The
    /// capabilities the connect answered with are applied to the host
    /// (DEV-01): a read-only trainer records without a setpoint write.
    pub fn pair(
        &mut self,
        ports: &mut SessionPorts<'_>,
        timeout: std::time::Duration,
    ) -> Result<Paired, AppError> {
        let before = self.resolved_sources();
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let paired = pair_registered(ports.trainer, timeout, &mut self.devices, at_epoch_ms)?;
        self.set_trainer_capabilities(&paired.capabilities);
        self.record_source_changes(ports, &before)?;
        Ok(paired)
    }

    /// Connect one more device beside the trainer (DEV-02, DEV-05): a sensor
    /// discovery found is added to the registry and starts streaming without
    /// ending a running ride — the ride keeps its id, its clock and its
    /// samples, and the device's readings arrive under `SourceId(device,
    /// metric)` on the next `pump`. A sensor is never a control source
    /// (DEV-04): no setpoint is written.
    ///
    /// The registry records `Connecting` then `Ready` with the capabilities
    /// the connect answered with (its role and metrics follow them); a failed
    /// connect leaves a known device `Lost`.
    pub fn add_device(
        &mut self,
        ports: &mut SessionPorts<'_>,
        device_id: &DeviceId,
    ) -> Result<DeviceEntry, AppError> {
        self.add_device_with(ports.trainer, ports.log, ports.clock, device_id)
    }

    /// See [`Self::add_device`], over the trainer, log and clock ports
    /// directly: the device pairing use case (BE-48) connects the named device
    /// through exactly this path without holding a [`SessionPorts`] bundle.
    pub(crate) fn add_device_with(
        &mut self,
        trainer: &mut dyn TrainerPort,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
        device_id: &DeviceId,
    ) -> Result<DeviceEntry, AppError> {
        let before = self.resolved_sources();
        let at_epoch_ms = clock.epoch_millis() as i64;
        let name = self
            .devices
            .get(device_id)
            .map(|entry| entry.name.clone())
            .or_else(|| self.devices.advertised_name(device_id).map(str::to_owned))
            .unwrap_or_else(|| device_id.as_str().to_owned());
        let result = match trainer.connect(device_id) {
            Ok(capabilities) => {
                let entry = self
                    .devices
                    .connected(device_id, &name, &capabilities, at_epoch_ms)?
                    .clone();
                self.clear_remembered_retry(device_id);
                self.note_connect_success(device_id);
                self.record_source_changes_with(log, clock, &before)?;
                Ok(entry)
            }
            Err(error) => {
                self.note_connect_failure(device_id, &error);
                if let Some(state) = self.devices.get(device_id).map(|entry| entry.state) {
                    if matches!(state, DeviceState::Idle | DeviceState::Scanning) {
                        let _ = self.devices.transition(
                            device_id,
                            DeviceState::Connecting,
                            at_epoch_ms,
                        );
                    }
                    let _ = self
                        .devices
                        .transition(device_id, DeviceState::Lost, at_epoch_ms);
                }
                Err(AppError::Port(error))
            }
        };
        if self.running.is_some() {
            let synced = self.sync_connection_log_with(log, clock);
            if result.is_ok() {
                synced?;
            }
        }
        result
    }

    /// Follow the port's DEV-05 state into the registry for the device that
    /// holds the control role (DEV-05: the state is exposed per device). Only
    /// a move the domain machine allows is applied; a jump it does not allow
    /// (e.g. `lost` straight back to `ready`) belongs to the reconnect use
    /// case (DEV-07, BE-18). While the reconnect ladder runs, that use case
    /// owns the control device state and the port's per-attempt `lost` must
    /// not overwrite the exposed `reconnecting`.
    ///
    /// Public for the shell's device reads (#334): `devices_state()` and
    /// `device_readings()` ask the port for its control state at stand too,
    /// where no ride tick runs, so a dropped control link reads `lost`.
    pub fn sync_control_state(&mut self, port_state: DeviceState, at_epoch_ms: i64) {
        if self.reconnecting() {
            return;
        }
        let Some(entry) = self.devices.control_entry().cloned() else {
            return;
        };
        if entry.state == port_state || !entry.state.can_move_to(port_state) {
            return;
        }
        let _ = self.devices.transition(&entry.id, port_state, at_epoch_ms);
    }

    /// Follow the port's linked devices into the registry for the sensors
    /// (HR-Tracker #236, B1): a registered non-control device in `ready` or
    /// `degraded` whose link the port no longer holds moves to `lost`. Called
    /// on every ride tick and pump, and by the shell before each device read,
    /// so a strap that is taken off reads `lost` / `Not connected` instead of
    /// a fake `Ready`. Returns the devices that just lost their link — the
    /// loss edge the reconnect ladder and the gap cause read (DEV-07, DEV-06).
    pub fn sync_linked_devices(
        &mut self,
        trainer: &mut dyn TrainerPort,
        at_epoch_ms: i64,
    ) -> Vec<DeviceId> {
        let linked = trainer.linked_devices();
        let before: Vec<DeviceId> = self
            .devices
            .entries()
            .iter()
            .filter(|entry| matches!(entry.state, DeviceState::Ready | DeviceState::Degraded))
            .map(|entry| entry.id.clone())
            .collect();
        self.devices.sync_linked_devices(&linked, at_epoch_ms);
        before
            .into_iter()
            .filter(|id| {
                self.devices
                    .get(id)
                    .is_some_and(|entry| entry.state == DeviceState::Lost)
            })
            .collect()
    }

    /// Every reconnect attempt of the running ride, oldest first (DEV-07,
    /// DEV-10, BE-20). Empty before a ride starts or after it finished.
    pub fn reconnect_attempts(&self) -> &[ReconnectAttempt] {
        self.running
            .as_ref()
            .map(|running| running.reconnect_attempts.as_slice())
            .unwrap_or(&[])
    }

    /// Whether the control device is reconnecting right now (DEV-07). The
    /// sensor ladders of the same ride are per device and never make the
    /// control state sync stand down.
    pub fn reconnecting(&self) -> bool {
        let Some(control) = self.devices.control_entry() else {
            return false;
        };
        self.running
            .as_ref()
            .is_some_and(|running| running.device_reconnecting(&control.id))
    }

    /// Whether `device` is reconnecting right now (DEV-07): each device has its
    /// own ladder, the control device and every sensor it drives.
    pub fn device_reconnecting(&self, id: &DeviceId) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.device_reconnecting(id))
    }

    /// Every gap mark of the running ride, oldest first (BE-19, DEV-06,
    /// NFR-06): a source's silence past twice its expected period, with start,
    /// end and cause — stored in the ride record, never filled by
    /// interpolation. Empty before a ride starts or when no source was silent.
    pub fn gaps(&self) -> &[RideGap] {
        self.running
            .as_ref()
            .map(|running| running.ride.gaps())
            .unwrap_or(&[])
    }

    /// True while the OS is reported to have suspended the stack (PLT-22,
    /// DEV-06): the gaps being written carry `os_suspended` and the screens
    /// can state the suspended stack instead of showing stale values as live.
    pub fn stack_suspended(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.ride.stack_suspended())
    }

    /// The per-ride connection log of the current (or last finished) ride,
    /// oldest first (DEV-10, ERG-04, BE-20). It is a projection of the state
    /// machines' own event lists: device transitions, setpoint attempts,
    /// fault decisions, notice transitions and reconnect attempts — nothing
    /// is recorded here that those lists do not hold.
    pub fn connection_log(&self) -> &[ConnectionLogEntry] {
        &self.connection_log
    }

    /// Project every source event not yet in the connection log (in-memory
    /// only; the store write happens in [`Self::persist_connection_log`]).
    fn sync_connection_log_in_memory(&mut self, clock: &dyn ClockPort) {
        let (fresh, next_cursors) = {
            let Some(running) = self.running.as_ref() else {
                return;
            };
            let ride_time = running.ride.ride_time(clock);
            let now_epoch_ms = clock.epoch_millis() as i64;
            let transitions = self.devices.transitions();
            let setpoint = running.ride.setpoint().attempts();
            let faults = running.ride.fault_events();
            let notices = running.notice_book.log();
            let reconnects = running.reconnect_attempts.as_slice();
            let cursors = self.connection_cursors;
            let mut fresh: Vec<ConnectionLogEntry> = Vec::new();
            for transition in transitions.iter().skip(cursors.devices) {
                // The registry stamps an epoch; the log is ride-relative like
                // every other ride event. The delta is the gap between the
                // transition and this projection, exact for the immediate
                // syncs below (and across a pause, where ride time stands).
                let late_ms = now_epoch_ms.saturating_sub(transition.at_epoch_ms).max(0);
                let at_ms = (ride_time.as_millis() - late_ms).max(0);
                fresh.push(ConnectionLogEntry::device(
                    Millis::from_millis(at_ms),
                    transition.device.clone(),
                    transition.from,
                    transition.to,
                ));
            }
            for attempt in setpoint.iter().skip(cursors.setpoint) {
                fresh.push(ConnectionLogEntry::from_setpoint_attempt(attempt));
            }
            for event in faults.iter().skip(cursors.faults) {
                fresh.push(ConnectionLogEntry::from_fault_event(event));
            }
            for entry in notices.iter().skip(cursors.notices) {
                fresh.push(ConnectionLogEntry::from_notice_log_entry(entry));
            }
            for attempt in reconnects.iter().skip(cursors.reconnects) {
                fresh.push(ConnectionLogEntry::from_reconnect_attempt(attempt));
            }
            let next = ConnectionCursors {
                devices: transitions.len(),
                setpoint: setpoint.len(),
                faults: faults.len(),
                notices: notices.len(),
                reconnects: reconnects.len(),
            };
            (fresh, next)
        };
        self.connection_cursors = next_cursors;
        if !fresh.is_empty() {
            let mut fresh = fresh;
            // Stable chronological merge; for equal timestamps the collection
            // order (device, setpoint, fault, notice, reconnect) is causal.
            fresh.sort_by_key(|entry| entry.at.as_millis());
            self.connection_log.extend(fresh);
        }
    }

    /// Append every connection-log row not yet written to the ride record
    /// through the log port. One row is one transaction, like an intervention.
    fn persist_connection_log(&mut self, log: &mut dyn RideLogPort) -> Result<(), AppError> {
        let Some(ride) = self
            .running
            .as_ref()
            .map(|running| running.ride.ride().clone())
        else {
            return Ok(());
        };
        let start = self.connection_persisted;
        for entry in self.connection_log.iter().skip(start) {
            log.append_connection_entry(&ride, entry)?;
        }
        self.connection_persisted = self.connection_log.len();
        Ok(())
    }

    /// Project the state machines' events into the connection log and write
    /// the new rows through the ride record (DEV-10, ERG-04, BE-20).
    fn sync_connection_log(&mut self, ports: &mut SessionPorts<'_>) -> Result<(), AppError> {
        self.sync_connection_log_with(ports.log, ports.clock)
    }

    /// See [`Self::sync_connection_log`], over the log and clock ports
    /// directly (BE-48 pairing and BE-49 forget hold their own ports, no
    /// [`SessionPorts`]).
    pub(crate) fn sync_connection_log_with(
        &mut self,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<(), AppError> {
        self.sync_connection_log_in_memory(clock);
        self.persist_connection_log(log)
    }

    /// The OS suspended the app and the BLE stack mid-ride (PLT-22, DEV-06,
    /// D-APK-12 (7)): every source of the running ride is from now on in a
    /// gap whose cause is the suspended stack, until a sample arrives again or
    /// the ride ends, and the core raises its one standing `Radio suspended`
    /// notice. A no-op before `GO` and after the ride finished.
    pub fn note_os_suspended(&mut self) {
        if let Some(running) = self.running.as_mut() {
            running.ride.note_os_suspended();
            running.raise_suspended_radio_notice();
        }
    }

    /// The app is back in the foreground (PLT-22, DEV-06): later gaps take
    /// their cause from the link again; the gaps opened while suspended keep
    /// `os_suspended` until a sample closes them, and the standing
    /// `Radio suspended` notice resolves.
    pub fn note_os_resumed(&mut self) {
        if let Some(running) = self.running.as_mut() {
            running.ride.note_os_resumed();
            running.resolve_suspended_radio_notice();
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

    /// Arm the automatic reconnect ladder of every device of a running ride
    /// that lost its link or stopped sending (DEV-07, BE-18): the control
    /// device and every non-control source with ride data. A sensor arms on
    /// the loss edge — its link just dropped (`link_lost`) or its own readings
    /// went stale while the link still reports up (no data within twice the
    /// expected period, LIVE-06) — never merely because it is listed `lost`
    /// before the ride started (an absent remembered strap would otherwise
    /// retry all ride). At most one ladder runs per device. The device shows
    /// `reconnecting` from now on and the first attempt is due 1 s later. The
    /// ride itself is untouched — no finish, no second ride or segment.
    fn arm_reconnect_if_lost(&mut self, ports: &mut SessionPorts<'_>, link_lost: &[DeviceId]) {
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let mono_at = Millis::from_millis(ports.clock.monotonic_millis() as i64);
        let Self {
            running,
            devices,
            settings,
            ..
        } = self;
        let Some(running) = running.as_mut() else {
            return;
        };
        let now = running.ride.ride_time(ports.clock);
        let mut to_arm: Vec<DeviceId> = link_lost.to_vec();
        // The control device is reconnecting when the port reported its link
        // lost (DEV-05, sync_control_state); a sensor whose link is still up
        // but whose readings went stale is re-subscribed the same way.
        if let Some(control) = devices.control_entry()
            && control.state == DeviceState::Lost
            && !to_arm.contains(&control.id)
        {
            to_arm.push(control.id.clone());
        }
        let resolved = ResolvedSources::resolve(devices, &settings.source_priority);
        for (device, _) in stale_source_metrics(running.ride.samples(), now.as_millis(), &resolved)
        {
            if devices.get(&device).is_some()
                && !to_arm.contains(&device)
                && !running.reconnected_within_stale_window(&device, now)
            {
                to_arm.push(device);
            }
        }
        for device in to_arm {
            if running.device_reconnecting(&device) {
                continue;
            }
            let Some(entry) = devices.get(&device).cloned() else {
                continue;
            };
            if matches!(
                entry.state,
                DeviceState::Idle
                    | DeviceState::Scanning
                    | DeviceState::Connecting
                    | DeviceState::Closed
            ) {
                continue;
            }
            let mut ladder = ReconnectLadder::new();
            ladder.start(mono_at);
            running.reconnect_generation = running.reconnect_generation.wrapping_add(1);
            let generation = running.reconnect_generation;
            running.reconnects.push(DeviceReconnect {
                device: device.clone(),
                ladder,
                armed_at: now,
                generation,
                control: entry.role == DeviceRole::Control,
            });
            // DEV-06, NFR-06: a link that just dropped is why its sources are
            // silent — the gap reads `link_lost`, not `no_sample`. A device the
            // link still holds but that stopped notifying (the silent drop) or
            // that the port still reports Ready stays `no_sample` (ADR-0013).
            if link_lost.contains(&device) || entry.state == DeviceState::Lost {
                running.ride.note_link_lost(&device);
            }
            let _ = devices.transition(&device, DeviceState::Reconnecting, at_epoch_ms);
        }
    }

    /// End the reconnect ladder of every reconnecting device that is sending
    /// again (NTC-01, DEV-07): the first fresh sample resolves its standing
    /// notice and puts the device back to `ready` without inventing an attempt
    /// row — the device came back on its own (the SIM→ERG / device-sends-again
    /// path included). The ladder resets to `attempts_made = 0`, so the next
    /// disturbance starts at 1 s again (#467).
    fn settle_recovered_sources(&mut self, clock: &dyn ClockPort) {
        let Self {
            running, devices, ..
        } = self;
        let Some(running) = running.as_mut() else {
            return;
        };
        let now_ms = running.ride.ride_time(clock).as_millis();
        let recovered: Vec<DeviceId> = running
            .reconnects
            .iter()
            .filter(|entry| {
                entry.ladder.is_active()
                    && source_is_fresh(running.ride.samples(), now_ms, &entry.device)
                    && latest_sample_at(running.ride.samples(), &entry.device)
                        .is_some_and(|at| at >= entry.armed_at)
            })
            .map(|entry| entry.device.clone())
            .collect();
        if recovered.is_empty() {
            return;
        }
        let at_epoch_ms = clock.epoch_millis() as i64;
        for device in recovered {
            running.end_ladder(&device);
            running.reconnected_at.retain(|(known, _)| known != &device);
            let _ = devices.transition(&device, DeviceState::Ready, at_epoch_ms);
        }
    }

    /// One due reconnect attempt per reconnecting device of the running ride
    /// (DEV-07, BE-18): connect the lost device by id, re-request FTMS control
    /// only on the device that holds control, re-apply the last target only
    /// there (ERG-01/ERG-03), and record every attempt in the reconnect log.
    /// A sensor attempt is the connect and nothing else: no control request,
    /// no target write. The ride clock, record, id and segment are never
    /// touched — the ride keeps running between attempts.
    fn drive_reconnect(&mut self, ports: &mut SessionPorts<'_>) {
        let mono_now = Millis::from_millis(ports.clock.monotonic_millis() as i64);
        let due: Vec<DeviceId> = self
            .running
            .as_ref()
            .map(|running| {
                running
                    .reconnects
                    .iter()
                    .filter(|entry| entry.ladder.is_active() && entry.ladder.is_due(mono_now))
                    .map(|entry| entry.device.clone())
                    .collect()
            })
            .unwrap_or_default();
        for device_id in due {
            self.drive_reconnect_device(ports, &device_id, mono_now);
        }
    }

    /// One due attempt of one device's ladder (see [`Self::drive_reconnect`]).
    fn drive_reconnect_device(
        &mut self,
        ports: &mut SessionPorts<'_>,
        device_id: &DeviceId,
        mono_now: Millis,
    ) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        let Some(attempt_no) = running
            .reconnects
            .iter_mut()
            .find(|entry| &entry.device == device_id)
            .and_then(|entry| entry.ladder.begin_attempt(mono_now))
        else {
            return;
        };
        let now = running.ride.ride_time(ports.clock);
        let delay_ms = reconnect_delay_ms(attempt_no);
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let entry = self.devices.get(device_id).cloned();
        let name = entry
            .as_ref()
            .map(|entry| entry.name.clone())
            .unwrap_or_else(|| device_id.as_str().to_owned());
        let holds_control = entry
            .as_ref()
            .is_some_and(|entry| entry.role == DeviceRole::Control);

        let capabilities = match ports.trainer.connect(device_id) {
            Ok(capabilities) => capabilities,
            Err(error) => {
                note_connect_failure_in(
                    &mut self.devices,
                    &mut self.connect_failures,
                    &self.worked_before,
                    device_id,
                    &error,
                );
                record_reconnect_failure(
                    running,
                    ReconnectFailure::from_error(
                        device_id, attempt_no, now, mono_now, delay_ms, &error, false,
                    ),
                );
                return;
            }
        };

        let mut control_reacquired = false;
        if holds_control && capabilities.control {
            match ports.trainer.request_control() {
                Ok(()) => control_reacquired = true,
                Err(error) => {
                    note_connect_failure_in(
                        &mut self.devices,
                        &mut self.connect_failures,
                        &self.worked_before,
                        device_id,
                        &error,
                    );
                    record_reconnect_failure(
                        running,
                        ReconnectFailure::from_error(
                            device_id, attempt_no, now, mono_now, delay_ms, &error, false,
                        ),
                    );
                    return;
                }
            }
        }

        // The link is back: the registry shows the device ready with the
        // capabilities this connect reported, and the host follows them.
        let _ = self
            .devices
            .connected(device_id, &name, &capabilities, at_epoch_ms);
        note_connect_success_in(
            &mut self.devices,
            &mut self.connect_failures,
            &mut self.worked_before,
            device_id,
        );
        if holds_control {
            adopt_trainer_capabilities(
                &mut self.control_writes,
                &mut self.simulation_supported,
                &mut self.resistance_supported,
                &capabilities,
            );
        }

        // Re-apply the last target (DEV-07, ERG-01) — only for the device that
        // holds control: the setpoint target in ERG, the 20 % hold while
        // paused, nothing in SIM or read-only. A sensor reconnect writes
        // nothing to the trainer: no extra setpoint attempt, no target write.
        // A switch taken while the link was reconnecting left its target on
        // the setpoint machine (operator answer 2026-12-27): the re-apply
        // below writes it once control is back.
        let mut target_reapplied = None;
        if holds_control {
            match running.ride.reapply_after_reconnect(ports.trainer, now) {
                Ok(written) => {
                    target_reapplied = written;
                    if let Some(target) = written {
                        running.last_written = Some(target);
                    }
                }
                Err(AppError::Port(error))
                    if matches!(
                        error,
                        sb_ports::PortError::Disconnected(_) | sb_ports::PortError::Unavailable(_)
                    ) =>
                {
                    // The link dropped again during the re-apply: the attempt
                    // did not restore the ride, so the ladder schedules the
                    // next one and the device stays `reconnecting`.
                    let _ =
                        self.devices
                            .transition(device_id, DeviceState::Reconnecting, at_epoch_ms);
                    record_reconnect_failure(
                        running,
                        ReconnectFailure::from_error(
                            device_id,
                            attempt_no,
                            now,
                            mono_now,
                            delay_ms,
                            &error,
                            control_reacquired,
                        ),
                    );
                    return;
                }
                // The link itself is up; a refused target write is the ERG-01
                // fault path's business (the attempt still connected), not a
                // reason to re-run the connection ladder.
                Err(_) => {}
            }
        }

        running.end_ladder(device_id);
        if !holds_control {
            running.note_reconnected(device_id, now);
        }
        running.reconnect_attempts.push(ReconnectAttempt {
            device: device_id.clone(),
            attempt: attempt_no,
            at: now,
            delay_ms,
            outcome: ReconnectOutcome::Connected,
            control_reacquired,
            target_reapplied,
        });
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

    /// The planned-today entry or last ridden workout PLT-15 highlights in the
    /// chooser. Until the planned list exists the caller passes what it has;
    /// an id not in the library falls back to the first template.
    pub fn with_preselection(mut self, id: Option<WorkoutId>) -> Self {
        self.preselection = id;
        self
    }

    /// Replace the pre-selected id in place (WKT-20, BE-24): the shell
    /// recomputes the §8.6 rule — today's first planned entry, else the last
    /// workout ridden, else the first template — from the store before it
    /// answers the home read or the chooser list.
    pub fn set_preselection(&mut self, id: Option<WorkoutId>) {
        self.preselection = id;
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

    /// Use case 1 — list the workout library.
    pub fn list_library(&self) -> LibraryListing {
        self.library.list()
    }

    /// The chooser's highlighted entry (PLT-15): planned-today/last-ridden
    /// when supplied, otherwise the first template so a fresh install works.
    pub fn preselect(&self) -> Option<&WorkoutTemplate> {
        self.preselection
            .as_ref()
            .and_then(|id| self.library.get(id.as_str()))
            .or_else(|| self.library.preselect_default())
    }

    pub fn preselect_id(&self) -> Option<WorkoutId> {
        self.preselect().map(|template| template.id.clone())
    }

    /// The pre-ride check of the chosen workout as it stands (BE-06's
    /// `pre_ride_check`), rebuilt from the selection — `choose` and
    /// `set_repeats` returned the same view. `None` before a choice, while a
    /// ride runs, or if the selection cannot be priced at its scale (a plan
    /// validated at `choose` always can).
    pub fn pre_ride(&self) -> Option<PreRideView> {
        let selected = self.selected.as_ref()?;
        let total_work_kj = selected.plan.total_work_kj(&selected.scale).ok()?;
        Some(view_with(
            &selected.template,
            &selected.plan,
            &selected.scale,
            total_work_kj,
        ))
    }

    // --- Recovery of an unfinished ride (DATA-01, BE-27) -------------------

    /// Recover the ride a crash, kill or power cut left unfinished, if the
    /// store holds one. The shell calls this once at app start. It records the
    /// restart gap(s) (see [`recover_unfinished_ride`]) and keeps the ride
    /// offered — `Resume` continues it, `Start fresh` finalises it — so
    /// `go` / `start_free_ride` refuse while it waits. Idempotent: a second
    /// call returns the already recovered ride and writes nothing; a host that
    /// is not idle has nothing to recover (`None`).
    pub fn recover(
        &mut self,
        ports: &mut SessionPorts<'_>,
    ) -> Result<Option<RecoveredRide>, AppError> {
        if self.recovered.is_some() {
            return Ok(self.recovered.clone());
        }
        if self.state != SessionState::Idle {
            return Ok(None);
        }
        let recovered = recover_unfinished_ride(ports)?;
        self.recovered = recovered.clone();
        Ok(recovered)
    }

    /// The ride a crash left unfinished, if it is still waiting: the home
    /// screen's `unfinishedRideId` with `Resume` / `Start fresh` (BE-27).
    pub fn unfinished_ride(&self) -> Option<&RecoveredRide> {
        self.recovered.as_ref()
    }

    /// The unfinished ride's id, `None` when there is none or it was resolved.
    pub fn unfinished_ride_id(&self) -> Option<&RideId> {
        self.recovered.as_ref().map(|recovered| &recovered.ride_id)
    }

    /// Carry a recovered unfinished ride into a rebuilt host: the shell
    /// rebuilds its host after a settings write or a finish, and the offer
    /// must survive that (BE-27).
    pub fn with_unfinished_ride(mut self, recovered: Option<RecoveredRide>) -> Self {
        self.recovered = recovered;
        self
    }

    /// `Resume` (DATA-01, BE-27, BE-27 follow-up): continue the unfinished ride
    /// — the same ride id, the same stored record, the same sample sequence.
    /// The recovered samples rebuild the ride log and the ride clock continues
    /// at the restart time (after the `app_restart` gap, which stays on record).
    ///
    /// A planned ride whose record stores its executed plan (migration 14)
    /// rebuilds the plan executor from that plan and the intervention log
    /// (`sb_domain::resume_execution`): the running block, the ride time it
    /// began, the target in force — against the restored scale — and the
    /// remaining interval/block time follow from the stored plan at the
    /// restart, and the ERG setpoint is written at once, as the live path does
    /// at a boundary (never in SIM, never on a read-only trainer, never after
    /// an `EndedBy` mark). The scale is the header's base FTP and start scale
    /// plus the last `ScaleStep` on record; the control mode is the last
    /// `ModeSwitch` (the header's start mode when none was recorded). A
    /// pre-migration record carries no plan and resumes as before: it records
    /// without re-executing intervals. A free ride re-arms its SIM session
    /// with one release like its first start. Refused with
    /// [`AppError::NoUnfinishedRide`] when nothing waits and with
    /// [`AppError::WrongSessionState`] while a ride is already running.
    pub fn resume_unfinished_ride(
        &mut self,
        ports: &mut SessionPorts<'_>,
    ) -> Result<SessionSnapshot, AppError> {
        let prep = self.prepare_resume_unfinished_ride(ports.log, ports.clock)?;
        let mut release = Ok(());
        let mut target_outcome = None;
        match prep.write {
            StartWrite::Release => release = ports.trainer.release(),
            StartWrite::Target(ticket) => {
                target_outcome = Some(ports.trainer.set_target(ticket.target));
            }
            StartWrite::None => {}
        }
        self.complete_resume_unfinished_ride(prep, release, target_outcome, ports.log, ports.clock)
    }

    /// The decision half of `Resume` on an unfinished ride (review #280, A5):
    /// rebuilds the ride and the executing plan from the stored record and
    /// decides the write the command thread makes before the ride is
    /// installed.
    pub fn prepare_resume_unfinished_ride(
        &mut self,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<ResumePreparation, AppError> {
        let Some(recovered) = self.recovered.clone() else {
            return Err(AppError::NoUnfinishedRide);
        };
        if self.state == SessionState::Running {
            return Err(wrong_state(self.state, "resume the unfinished ride"));
        }
        let record = log.read_record(&recovered.ride_id)?.ok_or_else(|| {
            AppError::Port(PortError::Store(format!(
                "ride {} is not stored",
                recovered.ride_id
            )))
        })?;
        let header = record.header.clone();
        let restart_at = Millis::from_millis(recovered.restart_at_ms);
        // The ride's executed plan (BE-29): the record carries the snapshot,
        // and a resumed ride rebuilds the executing plan from it (BE-27).
        let plan = record.plan.as_ref().map(RidePlanSnapshot::to_plan);
        // The plan executor's state at the restart: the stored plan plus the
        // interventions up to the restart.
        let execution = plan.as_ref().map(|plan| {
            resume_execution(
                plan,
                header.start_mode,
                &record.interventions,
                recovered.restart_at_ms,
            )
        });
        let mode = execution.map_or(header.start_mode, |execution| execution.mode);
        // The ride's own scale snapshot (DATA-13).
        let steps = execution.map_or_else(
            || {
                record
                    .interventions
                    .iter()
                    .rev()
                    .find_map(|intervention| match intervention.kind {
                        InterventionKind::ScaleStep { step_count, .. } => Some(step_count),
                        _ => None,
                    })
                    .unwrap_or(0)
            },
            |execution| execution.step_count,
        );
        let mut scale = FtpScale::starting_at(header.base_ftp_w, header.start_scale_n);
        if steps != 0 {
            let _ = scale.step(steps);
        }
        let mut ride = RideCore::continue_after(
            clock,
            recovered.ride_id.clone(),
            mode,
            &record.samples,
            &record.gaps,
            restart_at,
        )?;
        if let Some(reason) = self.control_writes.read_only_reason() {
            ride = ride.read_only(reason);
        }
        let mut write = StartWrite::None;
        if header.free_ride && self.control_writes.accepts_writes() {
            // A free ride keeps its SIM session (WKT-26): one release re-arms
            // the trainer's simulation mode, exactly like its first start.
            write = StartWrite::Release;
        }
        // The target the plan calls for at the restart is written at once in
        // ERG (the write the boundary tick would make, WKT-11, §9.2 rule 1) and
        // becomes `last_executed` so the next tick does not write it twice.
        let mut last_executed = None;
        if let (Some(plan), Some(execution)) = (plan.as_ref(), execution)
            && let Some(block) = plan.block(execution.block_index)
        {
            let elapsed = block_elapsed_ms(
                block,
                execution.block_started_at_ms,
                execution.execution_at_ms(recovered.restart_at_ms),
            );
            if let Ok(target) = momentary_target(block, &scale, elapsed) {
                last_executed = Some(target);
                if execution.mode == ControlMode::Erg
                    && !execution.execution_ended()
                    && self.control_writes.accepts_writes()
                    && let Ok(Some(ticket)) = ride.prepare_target_intent(target, restart_at)
                {
                    write = StartWrite::Target(ticket);
                }
            }
        }
        let workout_id = plan.as_ref().map(|plan| plan.workout_id.clone());
        let name = plan.as_ref().map(|plan| plan.name.clone());
        let repeat = plan
            .as_ref()
            .and_then(|plan| plan.repeat_count)
            .map(RepeatControl::new);
        let block_index = execution.map_or(0, |execution| execution.block_index);
        let block_started_at_ms = execution.map_or(0, |execution| execution.block_started_at_ms);
        // A ride resumed in SIM carries the baseline gear 0 (WKT-26, #346):
        // the SIM gear stepper needs a gear to show, and a resumed ride has no
        // ERG switch behind it to select one against — no gear write is made
        // on the resume, and the baseline is not a choice (the domain's
        // `SimGear::in_force` stays unchosen), like a freshly opened free
        // ride.
        let gear = (mode == ControlMode::Sim).then_some(GearLevel::default());
        // ISSUE-274: the restored block position seeds the plan-clock table.
        let plan_offsets = match (plan.as_ref(), header.free_ride) {
            (Some(plan), false) => {
                vec![(0, plan_start_ms(plan, block_index) - block_started_at_ms)]
            }
            _ => Vec::new(),
        };
        Ok(ResumePreparation {
            write,
            ride,
            plan,
            free_ride: header.free_ride,
            execution_ended_at_ms: execution.and_then(|execution| execution.ended_at_ms),
            scale,
            block_index,
            block_started_at_ms,
            plan_offsets,
            last_executed,
            workout_id,
            name,
            repeat,
            start_mode: header.start_mode,
            start_mode_source: header.start_mode_source,
            audio_notice: self.settings.audio_notice,
            gear,
        })
    }

    /// The commit half of `Resume` on an unfinished ride (review #280, A5):
    /// installs the running state once the release answered; the restart
    /// target's outcome lands through the same ticket completion as a live
    /// write.
    pub fn complete_resume_unfinished_ride(
        &mut self,
        prep: ResumePreparation,
        release: Result<(), PortError>,
        target_outcome: Option<Result<Ack, PortError>>,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<SessionSnapshot, AppError> {
        let ResumePreparation {
            write,
            mut ride,
            plan,
            free_ride,
            execution_ended_at_ms,
            scale,
            block_index,
            block_started_at_ms,
            plan_offsets,
            last_executed,
            workout_id,
            name,
            repeat,
            start_mode,
            start_mode_source,
            audio_notice,
            gear,
        } = prep;
        let ticket = match write {
            StartWrite::Release => {
                release?;
                ride.note_released();
                None
            }
            StartWrite::Target(ticket) => Some(ticket),
            StartWrite::None => None,
        };
        self.selected = None;
        self.running = Some(RunningWorkout {
            ride,
            plan,
            free_ride,
            execution_ended_at_ms,
            started_at_epoch_ms: None,
            scale,
            max_hr: self.settings.max_hr,
            block_index,
            block_started_at_ms,
            plan_offsets,
            signal_tracker: SignalTracker::new(),
            last_executed,
            last_written: None,
            workout_id,
            name,
            description: None,
            start_mode,
            start_mode_source,
            sim_gear: gear.map_or_else(SimGear::default, SimGear::in_force),
            gear_learn: GearLearn::default(),
            free_target: None,
            repeat,
            notice_book: NoticeBook::new(),
            last_sync_at: Millis::from_millis(block_started_at_ms),
            fault_cursor: 0,
            open_detection: None,
            audio_notice,
            pending_signals: Vec::new(),
            reconnects: Vec::new(),
            reconnect_generation: 0,
            reconnected_at: Vec::new(),
            reconnect_attempts: Vec::new(),
        });
        self.state = SessionState::Running;
        self.recovered = None;
        self.connection_log.clear();
        self.connection_persisted = 0;
        self.connection_cursors =
            ConnectionCursors::at_ride_start(self.devices.transitions().len());
        if let Some(ticket) = ticket {
            let at = self
                .running
                .as_ref()
                .map_or(ticket.at, |running| running.ride.ride_time(clock));
            let outcome = target_outcome.unwrap_or(Err(PortError::Unavailable(
                "the restart target did not answer",
            )));
            self.complete_target_write(ticket, outcome, at, log, clock);
        }
        let snapshot = self.snapshot_for(clock);
        self.sync_connection_log_with(log, clock)?;
        Ok(snapshot)
    }

    /// `Start fresh` (DATA-01, BE-27): finalise the unfinished ride now so the
    /// next `go` / `start_free_ride` mints a new ride id. The ride ends where
    /// the app came back: one `EndedBy(athlete)` mark at the restart moment is
    /// appended when the record carries none (the restart gap then lies
    /// inside the ride), and `finalise` records the finalisation once. A
    /// repeat `finalise` at the store returns the same value; the host forgets
    /// the recovered ride, so a second `start_fresh` is
    /// [`AppError::NoUnfinishedRide`].
    pub fn start_fresh(&mut self, ports: &mut SessionPorts<'_>) -> Result<Finalised, AppError> {
        let Some(recovered) = self.recovered.clone() else {
            return Err(AppError::NoUnfinishedRide);
        };
        let record = ports.log.read_record(&recovered.ride_id)?.ok_or_else(|| {
            AppError::Port(sb_ports::PortError::Store(format!(
                "ride {} is not stored",
                recovered.ride_id
            )))
        })?;
        let already_ended = record
            .interventions
            .iter()
            .any(|intervention| matches!(intervention.kind, InterventionKind::EndedBy(_)));
        if !already_ended {
            let last_sample_at_ms = record.samples.last().map_or(0, |s| s.at.as_millis());
            let at = Millis::from_millis(recovered.restart_at_ms.max(last_sample_at_ms));
            let block_index = record
                .interventions
                .last()
                .map_or(0, |intervention| intervention.block_index);
            let ended =
                RideIntervention::new(at, block_index, InterventionKind::EndedBy(EndedBy::Athlete));
            ports.log.append_intervention(&recovered.ride_id, &ended)?;
        }
        let finalised = ports.log.finalise(&recovered.ride_id)?;
        self.recovered = None;
        Ok(finalised)
    }

    /// Use case 2a — choose a workout and build the session plan. Tap 2 of
    /// PLT-15 moves `Idle -> Selected`; choosing another entry while selected
    /// replaces the plan.
    pub fn choose(&mut self, workout_id: &str) -> Result<PreRideView, AppError> {
        if self.state == SessionState::Running {
            return Err(wrong_state(self.state, "choose a workout"));
        }
        let template = self
            .library
            .get(workout_id)
            .cloned()
            .ok_or_else(|| AppError::WorkoutNotFound(workout_id.to_owned()))?;
        let plan = build_plan(&template, None)?;
        let preview_checksum = plan.checksum();
        let scale = FtpScale::starting_at(self.settings.ftp, SCALE_DEFAULT_N);
        let view = view_for(&template, &plan, &scale)?;
        self.selected = Some(SelectedWorkout {
            template,
            plan,
            scale,
            preview_checksum,
        });
        self.state = SessionState::Selected;
        Ok(view)
    }

    /// Use case 2b — the repeat stepper before Start (WKT-06, WKT-08). Whole
    /// blocks only, `1..=99`; duration, work and the block queue follow.
    pub fn set_repeats(&mut self, count: u16) -> Result<PreRideView, AppError> {
        let state = self.state;
        if state != SessionState::Selected {
            return Err(wrong_state(state, "change the repeat count"));
        }
        let Some(selected) = self.selected.as_mut() else {
            return Err(wrong_state(state, "change the repeat count"));
        };
        let plan = build_plan(&selected.template, Some(count))?;
        let view = view_for(&selected.template, &plan, &selected.scale)?;
        selected.preview_checksum = plan.checksum();
        selected.plan = plan;
        Ok(view)
    }

    /// Use case 3 — `GO` on the pre-ride check. Writes the first block's
    /// target and only then enters `Running`; if the trainer refuses the write
    /// the flow stays `Selected` and the selection is kept for a retry. Starts
    /// in the carried mode of `settings.control_mode` (equivalent to
    /// [`Self::go_with_mode`] with `None`).
    pub fn go(&mut self, ports: &mut SessionPorts<'_>) -> Result<SessionSnapshot, AppError> {
        self.go_with_mode(ports, None)
    }

    /// `GO` with an optional pre-start control-mode override (WKT-17).
    ///
    /// `override_mode` is the mode chosen on the pre-ride check. `None`, or
    /// the carried mode itself, starts in `settings.control_mode` and records
    /// the source as `carried`; a different mode is recorded as the ride's
    /// start mode with source `override`. The header is written once, when the
    /// ride starts — a later switch or fallback never rewrites it.
    pub fn go_with_mode(
        &mut self,
        ports: &mut SessionPorts<'_>,
        override_mode: Option<ControlMode>,
    ) -> Result<SessionSnapshot, AppError> {
        let prep = self.prepare_go(ports.clock, override_mode)?;
        let result = match prep.write {
            Some(GoWrite::Target(target)) => ports.trainer.set_target(target).map(|_| ()),
            Some(GoWrite::ReleaseThenGear { gear }) => {
                release_then_gear(ports.trainer, gear).map(|_| ())
            }
            None => Ok(()),
        };
        self.complete_go(prep, result, ports.log, ports.clock)
    }

    /// The decision half of `GO` (review #280, A5): validates the selection,
    /// computes the ride id and the write the first target needs; the port is
    /// called on the command's own thread and the rollback/commit lands in
    /// [`Self::complete_go`].
    pub fn prepare_go(
        &mut self,
        clock: &dyn ClockPort,
        override_mode: Option<ControlMode>,
    ) -> Result<GoPreparation, AppError> {
        if let Some(recovered) = &self.recovered {
            return Err(AppError::UnfinishedRide(
                recovered.ride_id.as_str().to_owned(),
            ));
        }
        let carried = self.settings.control_mode;
        let (start_mode, start_mode_source) = match override_mode {
            Some(mode) if mode != carried => (mode, StartModeSource::Override),
            _ => (carried, StartModeSource::Carried),
        };
        if self.state != SessionState::Selected {
            return Err(wrong_state(self.state, "start the workout"));
        }
        let Some(selected) = self.selected.as_ref() else {
            return Err(wrong_state(self.state, "start the workout"));
        };
        // WKT-10, BE-25: the executed plan object is the previewed one.
        let executed_checksum = selected.plan.checksum();
        if executed_checksum != selected.preview_checksum {
            let expected = selected.preview_checksum.to_string();
            let got = executed_checksum.to_string();
            return Err(DomainError::PlanChecksumMismatch { expected, got }.into());
        }
        let Some(block) = selected.plan.block(0) else {
            return Err(DomainError::EmptyTemplate.into());
        };
        let first_target = selected.scale.resolve_spec(&block.target)?.start();
        let ride_id = RideId::new(format!("ride-{}", clock.epoch_millis()))?;
        // A SIM start selects its gear by the same rule as an ERG → SIM
        // switch, against the first block's target (WKT-26, #346); an ERG
        // start carries no gear.
        let gear =
            (start_mode == ControlMode::Sim).then(|| self.gear_watts.gear_for_watt(first_target));
        let write = if self.control_writes.accepts_writes() {
            Some(match start_mode {
                ControlMode::Erg => GoWrite::Target(first_target),
                ControlMode::Sim => GoWrite::ReleaseThenGear {
                    // DEV-08: without the resistance target capability the
                    // gear is still determined and shown, nothing is written.
                    gear: if self.resistance_supported {
                        gear
                    } else {
                        None
                    },
                },
            })
        } else {
            None
        };
        Ok(GoPreparation {
            write,
            ride_id,
            first_target,
            checksum: executed_checksum,
            start_mode,
            start_mode_source,
            gear,
        })
    }

    /// The commit half of `GO` (review #280, A5): a refused first write leaves
    /// the selection in place and opens no ride record; an acknowledged one
    /// opens the record (header only after the ack) and installs the running
    /// state.
    pub fn complete_go(
        &mut self,
        prep: GoPreparation,
        result: Result<(), PortError>,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<SessionSnapshot, AppError> {
        if let Err(error) = result {
            return Err(error.into());
        }
        let Some(selected) = self.selected.take() else {
            return Err(wrong_state(self.state, "start the workout"));
        };
        if selected.plan.checksum() != prep.checksum {
            self.selected = Some(selected);
            return Err(wrong_state(self.state, "start the workout"));
        }
        let mut ride = RideCore::open_with_mode(clock, prep.ride_id.clone(), prep.start_mode);
        if let Some(reason) = self.control_writes.read_only_reason() {
            ride = ride.read_only(reason);
        }
        let started_at = ride.ride_time(clock);
        let writable = self.control_writes.accepts_writes();
        if writable {
            match prep.start_mode {
                ControlMode::Erg => {
                    ride.note_initial_target_acknowledged(prep.first_target, started_at)?
                }
                ControlMode::Sim => ride.note_started_in_sim(prep.first_target)?,
            }
        }
        let plan_snapshot = RidePlanSnapshot::from_plan(&selected.plan);
        let started_at_epoch_ms = clock.epoch_millis();
        let header = RideHeader::at_start(
            ride.ride().clone(),
            started_at_epoch_ms,
            selected.scale.base(),
            selected.scale.start_n(),
            prep.start_mode,
            prep.start_mode_source,
        )
        .with_max_hr(self.settings.max_hr)
        .with_plan_checksum(prep.checksum)
        .with_devices(self.ride_devices());
        if let Err(error) = ride.open_planned_record(log, &header, &plan_snapshot) {
            self.selected = Some(selected);
            return Err(error);
        }
        let repeat = selected
            .template
            .repeat_group()
            .and(selected.plan.repeat_count)
            .map(RepeatControl::new);
        let block_started_at_ms = ride.ride_time(clock).as_millis();
        let executed = writable.then_some(prep.first_target);
        let gear_learn = match prep.gear {
            Some(_) => {
                let mut learn = GearLearn::default();
                learn.reset_window(block_started_at_ms);
                learn
            }
            None => GearLearn::default(),
        };
        self.running = Some(RunningWorkout {
            ride,
            plan: Some(selected.plan),
            free_ride: false,
            execution_ended_at_ms: None,
            started_at_epoch_ms: Some(started_at_epoch_ms),
            scale: selected.scale,
            max_hr: self.settings.max_hr,
            block_index: 0,
            block_started_at_ms,
            plan_offsets: Vec::new(),
            signal_tracker: SignalTracker::new(),
            last_executed: executed,
            last_written: (writable && prep.start_mode == ControlMode::Erg)
                .then_some(prep.first_target),
            workout_id: Some(selected.template.id),
            name: Some(selected.template.name),
            description: Some(selected.template.description),
            start_mode: prep.start_mode,
            start_mode_source: prep.start_mode_source,
            sim_gear: prep.gear.map_or_else(SimGear::default, SimGear::in_force),
            gear_learn,
            free_target: None,
            repeat,
            notice_book: NoticeBook::new(),
            last_sync_at: Millis::from_millis(block_started_at_ms),
            fault_cursor: 0,
            open_detection: None,
            audio_notice: self.settings.audio_notice,
            pending_signals: Vec::new(),
            reconnects: Vec::new(),
            reconnect_generation: 0,
            reconnected_at: Vec::new(),
            reconnect_attempts: Vec::new(),
        });
        self.state = SessionState::Running;
        // WKT-17: the mode memory follows the start mode at Start.
        self.settings.control_mode = prep.start_mode;
        self.connection_log.clear();
        self.connection_persisted = 0;
        self.connection_cursors =
            ConnectionCursors::at_ride_start(self.devices.transitions().len());
        let snapshot = self.snapshot_for(clock);
        self.sync_connection_log_with(log, clock)?;
        Ok(snapshot)
    }

    /// Load the learned watt-per-gear model of the control trainer (WKT-26,
    /// operator decision 2026-12-23): the shell reads it from the settings
    /// store (migration 0026) when the trainer connects and hands it over.
    pub fn set_trainer_gear_watts(&mut self, device_id: DeviceId, model: GearWattModel) {
        self.gear_watts_device = Some(device_id);
        self.gear_watts = model;
    }

    /// Builder form of [`Self::set_trainer_gear_watts`] for tests.
    pub fn with_trainer_gear_watts(mut self, device_id: DeviceId, model: GearWattModel) -> Self {
        self.set_trainer_gear_watts(device_id, model);
        self
    }

    /// The loaded learned watt-per-gear model of the control trainer.
    pub fn trainer_gear_watts(&self) -> &GearWattModel {
        &self.gear_watts
    }

    /// The trainer the loaded gear model belongs to.
    pub fn trainer_gear_watts_device(&self) -> Option<&DeviceId> {
        self.gear_watts_device.as_ref()
    }

    /// Drain the learned model updates for the shell to write transactionally
    /// through [`sb_ports::TrainerGearWattsPort`].
    pub fn take_gear_watt_updates(&mut self) -> Vec<GearWattUpdate> {
        std::mem::take(&mut self.gear_watt_updates)
    }

    /// Start a free ride (WKT-26, BE-22; operator decision 2026-12-20): a
    /// session with no plan from the Home entry — SIM with the neutral gear 0
    /// and no target at start, switchable to ERG with a manual watt target.
    ///
    /// The ride opens in SIM with one release through the port and, when the
    /// trainer accepts resistance writes, the neutral baseline gear
    /// [`GEAR_DEFAULT`] through the port's gear command. No setpoint is
    /// written at start: the setpoint machine stays idle and the snapshot's
    /// `target_w` is `None` until the athlete switches to ERG (WKT-26,
    /// operator decision 2026-12-20). Recording, gaps, the connection log and
    /// `finish` run exactly as in a workout; the immutable header carries
    /// `free_ride = true` with start mode SIM (source `override` — the free
    /// ride chose SIM, it is not a workout's mode memory). A read-only or
    /// absent trainer starts a record-only free ride: no release, no gear
    /// write, no target — its gear still reads 0 for the screen, and its ERG
    /// switch stays record-only too.
    ///
    /// The WKT-17 mode memory is what a *workout* started in: a free ride
    /// neither reads nor writes it. A workout started after the free ride was
    /// finalised mints a new ride id — it never appends to the free ride. A
    /// running ride refuses a second free ride; a pending selection is
    /// dropped by starting the free ride.
    pub fn start_free_ride(
        &mut self,
        ports: &mut SessionPorts<'_>,
    ) -> Result<SessionSnapshot, AppError> {
        let prep = self.prepare_start_free_ride(ports.clock)?;
        let result = match prep.write {
            Some(FreeRideWrite::Release { gear }) => ports
                .trainer
                .release()
                .and_then(|()| match gear {
                    Some(level) => ports.trainer.set_gear(level).map(|_| ()),
                    None => Ok(()),
                })
                .map_err(AppError::Port),
            None => Ok(()),
        };
        self.complete_start_free_ride(prep, result, ports.log, ports.clock)
    }

    /// The decision half of a free ride's start (review #280, A5): validates
    /// the state, mints the ride id and decides the release (+ baseline gear)
    /// the command thread writes.
    pub fn prepare_start_free_ride(
        &mut self,
        clock: &dyn ClockPort,
    ) -> Result<FreeRidePreparation, AppError> {
        if self.state == SessionState::Running {
            return Err(wrong_state(self.state, "start a free ride"));
        }
        if let Some(recovered) = &self.recovered {
            // DATA-01, BE-27: the unfinished ride waits for Resume or Start
            // fresh; a free ride is no second ride beside it.
            return Err(AppError::UnfinishedRide(
                recovered.ride_id.as_str().to_owned(),
            ));
        }
        let ride_id = RideId::new(format!("ride-{}", clock.epoch_millis()))?;
        let write = if self.control_writes.accepts_writes() {
            let gear = if self.resistance_supported {
                Some(GearLevel::new(GEAR_DEFAULT)?)
            } else {
                None
            };
            Some(FreeRideWrite::Release { gear })
        } else {
            None
        };
        Ok(FreeRidePreparation { write, ride_id })
    }

    /// The commit half of a free ride's start (review #280, A5): opens the
    /// header and installs the running state once the release answered.
    pub fn complete_start_free_ride(
        &mut self,
        prep: FreeRidePreparation,
        result: Result<(), AppError>,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<SessionSnapshot, AppError> {
        result?;
        let mut ride = RideCore::open_with_mode(clock, prep.ride_id, ControlMode::Sim);
        if let Some(reason) = self.control_writes.read_only_reason() {
            ride = ride.read_only(reason);
        }
        if let Some(FreeRideWrite::Release { gear: _ }) = prep.write {
            ride.note_released();
        }
        let started_at_epoch_ms = clock.epoch_millis();
        let header = RideHeader::at_start(
            ride.ride().clone(),
            started_at_epoch_ms,
            self.settings.ftp,
            SCALE_DEFAULT_N,
            ControlMode::Sim,
            StartModeSource::Override,
        )
        .with_max_hr(self.settings.max_hr)
        .with_free_ride()
        .with_devices(self.ride_devices());
        // A free ride writes no plan snapshot (BE-33, Q31 = a): the record
        // carries `plan: None` and the summary has no intervals.
        ride.open_record(log, &header)?;
        let scale = FtpScale::starting_at(self.settings.ftp, SCALE_DEFAULT_N);
        let block_started_at_ms = ride.ride_time(clock).as_millis();
        let audio_notice = self.settings.audio_notice;
        self.selected = None;
        self.running = Some(RunningWorkout {
            ride,
            plan: None,
            free_ride: true,
            execution_ended_at_ms: None,
            started_at_epoch_ms: Some(started_at_epoch_ms),
            scale,
            max_hr: self.settings.max_hr,
            block_index: 0,
            block_started_at_ms,
            plan_offsets: Vec::new(),
            signal_tracker: SignalTracker::new(),
            last_executed: None,
            last_written: None,
            workout_id: None,
            name: None,
            description: None,
            start_mode: ControlMode::Sim,
            start_mode_source: StartModeSource::Override,
            sim_gear: SimGear::baseline(),
            gear_learn: {
                let mut learn = GearLearn::default();
                learn.reset_window(block_started_at_ms);
                learn
            },
            free_target: None,
            repeat: None,
            notice_book: NoticeBook::new(),
            last_sync_at: Millis::from_millis(block_started_at_ms),
            fault_cursor: 0,
            open_detection: None,
            audio_notice,
            pending_signals: Vec::new(),
            reconnects: Vec::new(),
            reconnect_generation: 0,
            reconnected_at: Vec::new(),
            reconnect_attempts: Vec::new(),
        });
        self.state = SessionState::Running;
        self.connection_log.clear();
        self.connection_persisted = 0;
        self.connection_cursors =
            ConnectionCursors::at_ride_start(self.devices.transitions().len());
        let snapshot = self.snapshot_for(clock);
        self.sync_connection_log_with(log, clock)?;
        Ok(snapshot)
    }

    /// Set the SIM gear of a running ride (WKT-26, operator decision
    /// 2026-12-23; both ride kinds since #346): the level is validated to
    /// `0…=9`, written through the port's gear command (`TrainerPort::set_gear`)
    /// and shown from the next snapshot as `live.gear_level`. Refused —
    /// changing nothing — before a ride, in ERG ([`AppError::GearUnavailableInErg`]),
    /// for a value above 9 and on a trainer without the resistance target
    /// with a control channel (the labelled reason). On a **record-only
    /// ride** (DEV-05 no device, DEV-01 read-only trainer) the gear is
    /// accepted and shown with no port write, like the free-ride ERG target.
    /// No target is written and no erg setpoint is touched.
    pub fn set_gear(
        &mut self,
        ports: &mut SessionPorts<'_>,
        gear: u8,
    ) -> Result<SessionSnapshot, AppError> {
        let prep = self.prepare_gear(gear)?;
        let result = prep.write.then(|| ports.trainer.set_gear(prep.level));
        self.complete_gear(prep, result, ports.log, ports.clock)
    }

    /// The decision half of `set_gear` (review #280, A5): validates the ride
    /// state, the mode, the bounds and the capability; the write runs on the
    /// command's own thread.
    pub fn prepare_gear(&mut self, gear: u8) -> Result<GearPreparation, AppError> {
        if self.state != SessionState::Running {
            return Err(wrong_state(self.state, "set the gear"));
        }
        let level = GearLevel::new(gear)?;
        let Some(running) = self.running.as_ref() else {
            return Err(wrong_state(self.state, "set the gear"));
        };
        if running.ride.mode() != ControlMode::Sim {
            return Err(AppError::GearUnavailableInErg);
        }
        // Record-only (DEV-05 no device, DEV-01 read-only trainer): the gear
        // is the athlete's intent and is accepted and shown with no port
        // write, like the free ride's ERG target.
        let record_only =
            running.ride.read_only_reason().is_some() || !self.control_writes.accepts_writes();
        if record_only {
            return Ok(GearPreparation {
                level,
                write: false,
            });
        }
        if !self.resistance_supported {
            return Err(sb_ports::PortError::Unsupported(
                sb_ports::MissingCharacteristic::TargetResistance.reason(),
            )
            .into());
        }
        Ok(GearPreparation { level, write: true })
    }

    /// The commit half of `set_gear`: only an acknowledged write — and every
    /// accepted record-only press — moves the displayed gear; the athlete's
    /// choice is remembered across ERG → SIM and the SIM learning window
    /// restarts at the new gear.
    pub fn complete_gear(
        &mut self,
        prep: GearPreparation,
        result: Option<Result<Ack, PortError>>,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<SessionSnapshot, AppError> {
        if let Some(result) = result {
            result?;
        }
        {
            let Self {
                running,
                gear_watts,
                gear_watts_device,
                gear_watt_updates,
                ..
            } = self;
            let Some(running) = running.as_mut() else {
                return Err(wrong_state(self.state, "set the gear"));
            };
            let previous = running.sim_gear.level();
            if previous != Some(prep.level) {
                flush_gear_watt(
                    running,
                    gear_watts_device.as_ref(),
                    gear_watts,
                    gear_watt_updates,
                    previous,
                );
            }
            let at_ms = running.ride.ride_time(clock).as_millis();
            running.ride.note_control_ready();
            // A stepper press is a remembered choice (WKT-26 rule 1).
            running.sim_gear.choose(prep.level);
            running.gear_learn.reset_window(at_ms);
        }
        let snapshot = self.snapshot_for(clock);
        self.sync_connection_log_with(log, clock)?;
        Ok(snapshot)
    }

    /// Set the manual ERG watt target of a running free ride (WKT-26,
    /// operator decision 2026-12-20): the value is validated by the domain to
    /// the documented [`FreeTarget`] bounds (`25..=1500 W`) and written
    /// through the existing ERG setpoint path — the setpoint machine, the
    /// §9.4 retry ladder and the §9.7 notice/diagnosis, exactly like a planned
    /// block target. The target stays the snapshot's `target_w` (and
    /// `written_target_w` once acknowledged) and is kept across a switch back
    /// to SIM and to ERG again.
    ///
    /// Refused — changing nothing — before a ride, on a planned ride or a free
    /// ride in SIM ([`AppError::FreeTargetUnavailable`]), for a value outside
    /// the bounds ([`DomainError::FreeTargetOutOfRange`]) and while paused
    /// ([`DomainError::RidePaused`], the 20 % hold and resume own the setpoint
    /// while paused). On a record-only free ride (DEV-05 no device, DEV-01
    /// read-only trainer) the target is accepted and shown with no port write,
    /// like the ERG switch itself.
    pub fn set_free_target_intent(
        &mut self,
        ports: &mut SessionPorts<'_>,
        target_w: u16,
    ) -> Result<(SessionSnapshot, Option<TargetTicket>), AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "set the free-ride target"));
        };
        if !running.is_free_ride() || running.ride.mode() != ControlMode::Erg {
            return Err(AppError::FreeTargetUnavailable);
        }
        let target = FreeTarget::new(target_w)?;
        if running.ride.is_paused() {
            return Err(DomainError::RidePaused.into());
        }
        let mut ticket = None;
        if running.ride.control_enabled() {
            let at = running.ride.ride_time(ports.clock);
            ticket = running
                .ride
                .prepare_target_intent(target.watts(), at)
                .ok()
                .flatten();
        }
        // The target is the athlete's intent and is shown at once; the write
        // goes out as a ticket and only an acknowledgement moves
        // `written_target_w` (review #280, C1/C3).
        running.free_target = Some(target);
        let snapshot = self.snapshot(ports);
        self.sync_connection_log(ports)?;
        Ok((snapshot, ticket))
    }

    pub fn set_free_target(
        &mut self,
        ports: &mut SessionPorts<'_>,
        target_w: u16,
    ) -> Result<SessionSnapshot, AppError> {
        let (_, ticket) = self.set_free_target_intent(ports, target_w)?;
        if let Some(ticket) = ticket {
            self.complete_target_write_now(ticket, ports);
        }
        let snapshot = self.snapshot(ports);
        self.sync_connection_log(ports)?;
        Ok(snapshot)
    }

    /// Apply one prepared target ticket's port outcome in the synchronous path
    /// (direct use cases and tests): the port is called here, the outcome goes
    /// through the same completion the shell's I/O lane posts.
    fn complete_target_write_now(
        &mut self,
        ticket: TargetTicket,
        ports: &mut SessionPorts<'_>,
    ) -> TargetWriteOutcome {
        let result = ports.trainer.set_target(ticket.target);
        let at = self
            .running
            .as_ref()
            .map_or(ticket.at, |running| running.ride.ride_time(ports.clock));
        self.complete_target_write(ticket, result, at, ports.log, ports.clock)
    }

    /// Complete a prepared target ticket (review #280, C1–C3): `outcome` is
    /// what the port call made outside the session owner answered; `last_written`
    /// moves only on an acknowledgement. The single entry point both the
    /// synchronous path and the shell's I/O lane use.
    pub fn complete_target_write(
        &mut self,
        ticket: TargetTicket,
        outcome: Result<Ack, PortError>,
        at: Millis,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> TargetWriteOutcome {
        let outcome = match self.running.as_mut() {
            Some(running) => running.complete_ticket(ticket, outcome, at),
            None => TargetWriteOutcome::Refused,
        };
        if self.running.is_some() {
            let _ = self.sync_connection_log_with(log, clock);
        }
        outcome
    }

    /// The whole flow in one frame, with the live read model while running.
    ///
    /// On a running ride this observes the executing interval at the current
    /// ride time, so the returned `live.signals` are the signals of **this**
    /// poll: each countdown, boundary and workout-end signal appears in
    /// exactly one snapshot (WKT-21).
    pub fn snapshot(&mut self, ports: &mut SessionPorts<'_>) -> SessionSnapshot {
        self.snapshot_for(ports.clock)
    }

    /// The whole flow in one frame from the clock alone (review #280, A5):
    /// the phase-completion half of the shell's commands holds no trainer
    /// port, and the snapshot never read one — only the clock and the store.
    pub fn snapshot_for(&mut self, clock: &dyn ClockPort) -> SessionSnapshot {
        let (stored_max_hr_bpm, stored_max_hr_source, stored_hr_zones) =
            max_hr_fields(self.settings.max_hr);
        let snapshot = match self.state {
            SessionState::Idle => {
                let scale = FtpScale::starting_at(self.settings.ftp, SCALE_DEFAULT_N);
                SessionSnapshot {
                    state: SessionState::Idle,
                    workout_id: None,
                    name: None,
                    description: None,
                    plan: None,
                    repeat: None,
                    total_work_kj: None,
                    ride_id: None,
                    elapsed_ms: 0,
                    paused: false,
                    in_lead_in: false,
                    target_w: None,
                    written_target_w: None,
                    block_index: None,
                    block_count: 0,
                    setpoint: SetpointState::Idle,
                    enforcing: false,
                    control_mode: self.settings.control_mode,
                    samples: 0,
                    ftp: scale.base(),
                    start_scale_percent: scale.start_percent(),
                    scale_percent: scale.percent(),
                    effective_ftp: scale.effective_ftp(),
                    max_hr_bpm: stored_max_hr_bpm,
                    max_hr_source: stored_max_hr_source,
                    hr_zones: stored_hr_zones,
                    can_scale_up: false,
                    can_scale_down: false,
                    live: None,
                    devices: self.devices.entries().to_vec(),
                }
            }
            SessionState::Selected => {
                let selected = self.selected.as_ref().expect("selected state has a plan");
                let target_w = selected
                    .plan
                    .block(0)
                    .and_then(|block| selected.scale.resolve_spec(&block.target).ok())
                    .map(|resolved| resolved.start());
                SessionSnapshot {
                    state: SessionState::Selected,
                    workout_id: Some(selected.template.id.clone()),
                    name: Some(selected.template.name.clone()),
                    description: Some(selected.template.description.clone()),
                    plan: Some(selected.plan.clone()),
                    repeat: selected
                        .template
                        .repeat_group()
                        .and(selected.plan.repeat_count)
                        .map(RepeatControl::new),
                    total_work_kj: selected.plan.total_work_kj(&selected.scale).ok(),
                    ride_id: None,
                    elapsed_ms: 0,
                    paused: false,
                    in_lead_in: false,
                    target_w,
                    written_target_w: None,
                    block_index: Some(0),
                    block_count: selected.plan.blocks.len(),
                    setpoint: SetpointState::Idle,
                    enforcing: false,
                    control_mode: self.settings.control_mode,
                    samples: 0,
                    ftp: selected.scale.base(),
                    start_scale_percent: selected.scale.start_percent(),
                    scale_percent: selected.scale.percent(),
                    effective_ftp: selected.scale.effective_ftp(),
                    max_hr_bpm: stored_max_hr_bpm,
                    max_hr_source: stored_max_hr_source,
                    hr_zones: stored_hr_zones,
                    can_scale_up: false,
                    can_scale_down: false,
                    live: None,
                    devices: self.devices.entries().to_vec(),
                }
            }
            SessionState::Running => {
                let resolved =
                    ResolvedSources::resolve(&self.devices, &self.settings.source_priority);
                let erg_regulates_on = self.erg_regulates_on();
                let running = self.running.as_mut().expect("running state has a ride");
                let ride_time = running.ride.ride_time(clock);
                running.sync_notices(ride_time, &self.devices, &resolved);
                let mut signals: Vec<RideSignal> = std::mem::take(&mut running.pending_signals);
                signals.extend(running.observe_signals(ride_time));
                let lead_in_remaining_ms = running.ride.lead_in_remaining_ms(clock);
                let live = running.live_readout(
                    ride_time,
                    lead_in_remaining_ms,
                    signals,
                    &resolved,
                    erg_regulates_on,
                );
                let target_w = if running.is_free_ride() {
                    // WKT-26, operator decision 2026-12-20: a free ride has
                    // no plan target; its manual ERG target is the snapshot's
                    // target while set, kept as the SIM reference after the
                    // round trip. `None` until the first switch to ERG.
                    running.free_target.map(FreeTarget::watts)
                } else {
                    running.momentary_target_at(ride_time)
                };
                // A plan in memory is what has blocks and a scale to step; a
                // free ride and a pre-migration resumed continuation (BE-27)
                // whose record carries no plan have none.
                let planned = running.plan.is_some();
                let (running_max_hr_bpm, running_max_hr_source, running_hr_zones) =
                    max_hr_fields(running.max_hr);
                SessionSnapshot {
                    state: SessionState::Running,
                    workout_id: running.workout_id.clone(),
                    name: running.name.clone(),
                    description: running.description.clone(),
                    plan: running.plan.clone(),
                    repeat: running.repeat,
                    total_work_kj: running
                        .plan
                        .as_ref()
                        .and_then(|plan| plan.total_work_kj(&running.scale).ok()),
                    ride_id: Some(running.ride.ride().clone()),
                    elapsed_ms: ride_time.as_millis(),
                    paused: running.ride.is_paused(),
                    in_lead_in: running.ride.in_lead_in(),
                    target_w,
                    written_target_w: running.last_written,
                    block_index: planned.then_some(running.block_index),
                    block_count: running.plan.as_ref().map_or(0, |plan| plan.blocks.len()),
                    setpoint: running.ride.setpoint().state(),
                    enforcing: running.ride.setpoint().is_enforcing(),
                    control_mode: running.ride.mode(),
                    samples: running.ride.samples().len(),
                    ftp: running.scale.base(),
                    start_scale_percent: running.scale.start_percent(),
                    scale_percent: running.scale.percent(),
                    effective_ftp: running.scale.effective_ftp(),
                    max_hr_bpm: running_max_hr_bpm,
                    max_hr_source: running_max_hr_source,
                    hr_zones: running_hr_zones,
                    can_scale_up: planned
                        && !running.ride.is_paused()
                        && running.scale.can_step_up(),
                    can_scale_down: planned
                        && !running.ride.is_paused()
                        && running.scale.can_step_down(),
                    live: Some(live),
                    devices: self.devices.entries().to_vec(),
                }
            }
        };
        // DEV-10, ERG-04: the snapshot's notice sync can add a notice
        // transition or fault decision; project it so `connection_log()` is
        // current at every observation. The store write follows on the next
        // state-changing call and at `finish`.
        if self.state == SessionState::Running {
            self.sync_connection_log_in_memory(clock);
        }
        snapshot
    }

    pub fn current_plan(&self) -> Option<&Plan> {
        self.running
            .as_ref()
            .and_then(|running| running.plan.as_ref())
            .or_else(|| self.selected.as_ref().map(|selected| &selected.plan))
    }

    pub fn current_block(&self) -> Option<&Block> {
        self.running
            .as_ref()
            .and_then(|running| {
                running
                    .plan
                    .as_ref()
                    .and_then(|plan| plan.block(running.block_index))
            })
            .or_else(|| {
                self.selected
                    .as_ref()
                    .and_then(|selected| selected.plan.block(0))
            })
    }

    /// Milliseconds left in the running ride's resume lead-in at the clock's
    /// current monotonic reading (LIVE-12), or `None` when no lead-in is
    /// running — no ride, paused, or the lead-in has already cleared.
    ///
    /// The same figure the snapshot's `live.leadInRemainingMs` carries, read
    /// without building a snapshot: the shell's tick loop asks for it to plan
    /// its next wake on the lead-in end instead of waiting up to a full tick
    /// period past the 5 s (LIVE-12, 2026-12-20). The lead-in rule itself
    /// stays in the domain; this is only the read model of it.
    pub fn lead_in_remaining_ms(&self, clock: &dyn ClockPort) -> Option<i64> {
        let running = self.running.as_ref()?;
        running
            .ride
            .in_lead_in()
            .then(|| running.ride.lead_in_remaining_ms(clock))
    }

    /// Pause (LIVE-12): 20 % of the current target, the clock frozen, prompts
    /// suppressed. The flow stays `Running`; the state is the snapshot's
    /// `paused`. In SIM the clock freezes and prompts are suppressed with no
    /// setpoint write (WKT-18).
    ///
    /// A pause that actually stops the ride appends one `Pause` intervention
    /// at the frozen ride time and the current block index (WKT-12). Pausing
    /// while already paused is a no-op (the athlete may tap twice) and
    /// records nothing, and a refused pause records nothing.
    pub fn pause_intent(
        &mut self,
        ports: &mut SessionPorts<'_>,
    ) -> Result<(SessionSnapshot, Option<TargetTicket>), AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "pause"));
        };
        let was_paused = running.ride.is_paused();
        let (_applied, ticket) = running.ride.prepare_pause(ports.clock)?;
        if !was_paused {
            let at = running.ride.ride_time(ports.clock);
            running.record_intervention(ports.log, at, InterventionKind::Pause)?;
        }
        let snapshot = self.snapshot(ports);
        self.sync_connection_log(ports)?;
        Ok((snapshot, ticket))
    }

    /// Snapshot the ride after a synchronous write completion without losing
    /// the per-poll signals the intent's snapshot already observed (WKT-21:
    /// every signal appears in exactly one snapshot).
    fn snapshot_carrying_signals(
        &mut self,
        ports: &mut SessionPorts<'_>,
        from: &SessionSnapshot,
    ) -> SessionSnapshot {
        let signals = from
            .live
            .as_ref()
            .map(|live| live.signals.clone())
            .unwrap_or_default();
        let mut snapshot = self.snapshot(ports);
        if let Some(live) = snapshot.live.as_mut() {
            live.signals = signals;
        }
        snapshot
    }

    /// Finish a synchronous intent: a prepared target ticket is written now
    /// and the answer is re-snapshotted carrying the signals the intent
    /// already observed (WKT-21); an intent with no ticket answers its own
    /// snapshot unchanged.
    fn finish_target_intent(
        &mut self,
        ports: &mut SessionPorts<'_>,
        snapshot: SessionSnapshot,
        ticket: Option<TargetTicket>,
    ) -> Result<SessionSnapshot, AppError> {
        let Some(ticket) = ticket else {
            return Ok(snapshot);
        };
        self.complete_target_write_now(ticket, ports);
        let snapshot = self.snapshot_carrying_signals(ports, &snapshot);
        self.sync_connection_log(ports)?;
        Ok(snapshot)
    }

    pub fn pause(&mut self, ports: &mut SessionPorts<'_>) -> Result<SessionSnapshot, AppError> {
        let (snapshot, ticket) = self.pause_intent(ports)?;
        self.finish_target_intent(ports, snapshot, ticket)
    }

    /// Resume (LIVE-12): the full target immediately and the 5 s lead-in,
    /// which is not workout time. In SIM the lead-in runs with no write.
    ///
    /// The resume is recorded at `Continue` with the 5 s lead-in span in its
    /// payload (`Resume { lead_in_ms }`, WKT-12); the ride clock is still
    /// frozen at Continue (the lead-in is not workout time), so the row
    /// carries the ride time the pause stopped at. A resume that is refused
    /// — nothing is paused — records nothing.
    pub fn resume_intent(
        &mut self,
        ports: &mut SessionPorts<'_>,
    ) -> Result<(SessionSnapshot, Option<TargetTicket>), AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "resume"));
        };
        let (resumed, ticket) = running.ride.prepare_resume(ports.clock)?;
        if running.plan.is_some() {
            running.last_executed = Some(resumed.target);
        }
        let at = running.ride.ride_time(ports.clock);
        let lead_in_ms = RESUME_LEAD_IN.as_millis() as u64;
        running.record_intervention(ports.log, at, InterventionKind::Resume { lead_in_ms })?;
        let snapshot = self.snapshot(ports);
        self.sync_connection_log(ports)?;
        Ok((snapshot, ticket))
    }

    pub fn resume(&mut self, ports: &mut SessionPorts<'_>) -> Result<SessionSnapshot, AppError> {
        let (snapshot, ticket) = self.resume_intent(ports)?;
        self.finish_target_intent(ports, snapshot, ticket)
    }

    /// One tick: advance the lead-in, then run the block executor (WKT-11).
    /// The boundary write lands on the tick where the ride clock reaches the
    /// boundary, never a tick later.
    pub fn tick(&mut self, ports: &mut SessionPorts<'_>) -> Result<Option<PauseEvent>, AppError> {
        let state = self.state;
        let policy = self.erg_policy;
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let before = self.resolved_sources();
        let event = {
            let Self {
                running,
                devices,
                settings,
                ..
            } = self;
            let Some(running) = running.as_mut() else {
                return Err(wrong_state(state, "tick"));
            };
            let event = running.ride.tick(ports.clock);
            running.execute(ports, &policy);
            let now = running.ride.ride_time(ports.clock);
            let resolved = ResolvedSources::resolve(devices, &settings.source_priority);
            running.sync_notices(now, devices, &resolved);
            event
        };
        // DEV-05: the registry follows the port's state machine (a degraded
        // link after a refused write shows as `degraded`, a drop as `lost`).
        self.sync_control_state(ports.trainer.state(), at_epoch_ms);
        // HR-Tracker #236 (B1): a sensor link that is gone reads `lost`.
        let link_lost = self.sync_linked_devices(ports.trainer, at_epoch_ms);
        // DEV-07 (BE-18): a lost link — the trainer's or a sensor's — starts
        // that device's reconnect ladder; a due attempt reconnects, re-acquires
        // control and re-applies the last target only on the control device,
        // while the ride keeps running.
        self.arm_reconnect_if_lost(ports, &link_lost);
        self.settle_recovered_sources(ports.clock);
        self.drive_reconnect(ports);
        // DEV-04: a dropped source that was resolved falls back to the next
        // ready source, and the failover is written to the ride.
        self.record_source_changes(ports, &before)?;
        self.sync_connection_log(ports)?;
        Ok(event)
    }

    /// One tick with the blocking device work left out (review #280, A4/B4):
    /// the same lead-in, executor, notice, registry and failover decisions as
    /// [`Self::tick`], but a target write is returned as a [`TargetTicket`]
    /// and a due reconnect as a [`ReconnectJob`] for the shell's I/O lanes.
    /// `ports.trainer` is only read (cached state and linked devices); no
    /// device call is made on the session owner.
    pub fn tick_detached(&mut self, ports: &mut SessionPorts<'_>) -> Result<TickWork, AppError> {
        let state = self.state;
        let policy = self.erg_policy;
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let before = self.resolved_sources();
        let (event, target) = {
            let Self {
                running,
                devices,
                settings,
                ..
            } = self;
            let Some(running) = running.as_mut() else {
                return Err(wrong_state(state, "tick"));
            };
            let event = running.ride.tick(ports.clock);
            let target = running.execute_step(ports.clock, &policy);
            let now = running.ride.ride_time(ports.clock);
            let resolved = ResolvedSources::resolve(devices, &settings.source_priority);
            running.sync_notices(now, devices, &resolved);
            (event, target)
        };
        // DEV-05: the registry follows the port's state machine (a degraded
        // link after a refused write shows as `degraded`, a drop as `lost`).
        self.sync_control_state(ports.trainer.state(), at_epoch_ms);
        // HR-Tracker #236 (B1): a sensor link that is gone reads `lost`.
        let link_lost = self.sync_linked_devices(ports.trainer, at_epoch_ms);
        // DEV-07 (BE-18): a lost link — the trainer's or a sensor's — starts
        // that device's reconnect ladder; every due attempt is returned as a
        // job for the shell's device lane.
        self.arm_reconnect_if_lost(ports, &link_lost);
        self.settle_recovered_sources(ports.clock);
        let reconnect = self.prepare_reconnect(ports.clock);
        // DEV-04: a dropped source that was resolved falls back to the next
        // ready source, and the failover is written to the ride.
        self.record_source_changes(ports, &before)?;
        self.sync_connection_log(ports)?;
        Ok(TickWork {
            event,
            target,
            reconnect,
        })
    }

    /// The decision half of every reconnect attempt due right now (review #280,
    /// B4): per active ladder that is due, which device, which attempt number
    /// and backoff, and — only for the device that holds control — which target
    /// to re-apply. An empty list when nothing is due; the trainer and a
    /// sensor can be due in the same tick.
    pub fn prepare_reconnect(&mut self, clock: &dyn ClockPort) -> Vec<ReconnectJob> {
        let Self {
            running, devices, ..
        } = self;
        let Some(running) = running.as_mut() else {
            return Vec::new();
        };
        let mono_now = Millis::from_millis(clock.monotonic_millis() as i64);
        let now = running.ride.ride_time(clock);
        let at_epoch_ms = clock.epoch_millis() as i64;
        let mut jobs = Vec::new();
        for reconnect in running.reconnects.iter_mut() {
            // Reserve the attempt: while a job is in flight the ladder stays
            // quiet, so the 1 Hz tick cannot queue a second job for the same
            // attempt (#467).
            let Some(attempt_no) = reconnect.ladder.begin_attempt(mono_now) else {
                continue;
            };
            let device_id = reconnect.device.clone();
            let generation = reconnect.generation;
            let delay_ms = reconnect_delay_ms(attempt_no);
            let entry = devices.get(&device_id).cloned();
            let name = entry
                .as_ref()
                .map(|entry| entry.name.clone())
                .unwrap_or_else(|| device_id.as_str().to_owned());
            let holds_control = entry
                .as_ref()
                .is_some_and(|entry| entry.role == DeviceRole::Control);
            // A sensor's reconnect writes nothing to the trainer: only the
            // device that holds control re-applies the target (DEV-07, ERG-01).
            let reapply_target = if holds_control {
                running.ride.reconnect_reapply_target()
            } else {
                None
            };
            jobs.push(ReconnectJob {
                device_id,
                name,
                holds_control,
                attempt_no,
                delay_ms,
                at: now,
                mono_at: mono_now,
                at_epoch_ms,
                generation,
                reapply_target,
            });
        }
        jobs
    }

    /// The record half of one reconnect attempt (review #280, B4): applies the
    /// connect / request-control / target-reapply outcome the device lane
    /// observed — registry transitions, reconnect log row, setpoint re-apply
    /// and the connection log.
    pub fn complete_reconnect(
        &mut self,
        job: ReconnectJob,
        result: ReconnectResult,
        ports: &mut SessionPorts<'_>,
    ) -> Result<(), AppError> {
        {
            let clock = ports.clock;
            let mono_now = Millis::from_millis(clock.monotonic_millis() as i64);
            let Self {
                running,
                devices,
                connect_failures,
                worked_before,
                ..
            } = self;
            let Some(running) = running.as_mut() else {
                return Ok(());
            };
            // A completion is only valid for the ladder that produced it:
            // when the ladder already ended (the device came back on its own)
            // or a fresh ladder was armed (a second disturbance), the late
            // answer must not bump the current attempt count or schedule its
            // backoff (#467).
            let current = running.reconnects.iter().any(|entry| {
                entry.device == job.device_id
                    && entry.generation == job.generation
                    && entry.ladder.is_active()
                    && entry.ladder.next_attempt() == Some(job.attempt_no)
            });
            if !current {
                return Ok(());
            }
            let at_now = running.ride.ride_time(clock);
            let capabilities = match result.connect {
                Ok(capabilities) => capabilities,
                Err(error) => {
                    note_connect_failure_in(
                        devices,
                        connect_failures,
                        worked_before,
                        &job.device_id,
                        &error,
                    );
                    record_reconnect_failure(
                        running,
                        ReconnectFailure::from_error(
                            &job.device_id,
                            job.attempt_no,
                            at_now,
                            mono_now,
                            job.delay_ms,
                            &error,
                            false,
                        ),
                    );
                    self.sync_connection_log(ports)?;
                    return Ok(());
                }
            };
            if let Some(Err(error)) = result.control {
                note_connect_failure_in(
                    devices,
                    connect_failures,
                    worked_before,
                    &job.device_id,
                    &error,
                );
                record_reconnect_failure(
                    running,
                    ReconnectFailure::from_error(
                        &job.device_id,
                        job.attempt_no,
                        at_now,
                        mono_now,
                        job.delay_ms,
                        &error,
                        false,
                    ),
                );
                self.sync_connection_log(ports)?;
                return Ok(());
            }
            let control_reacquired = result.control_reacquired;
            let _ = devices.connected(&job.device_id, &job.name, &capabilities, job.at_epoch_ms);
            note_connect_success_in(devices, connect_failures, worked_before, &job.device_id);
            if job.holds_control {
                adopt_trainer_capabilities(
                    &mut self.control_writes,
                    &mut self.simulation_supported,
                    &mut self.resistance_supported,
                    &capabilities,
                );
            }

            // Re-apply the last target (DEV-07, ERG-01) — only for the device
            // that holds control: the setpoint target in ERG, the 20 % hold
            // while paused, nothing in SIM or read-only. A sensor's reconnect
            // writes nothing to the trainer. A switch taken while the link was
            // reconnecting left its target on the setpoint machine (operator
            // answer 2026-12-27): the re-apply writes it once control is back.
            let mut target_reapplied = None;
            if job.holds_control {
                match running
                    .ride
                    .complete_reapply(job.reapply_target, result.reapply, at_now)
                {
                    Ok(written) => {
                        target_reapplied = written;
                        if let Some(target) = written {
                            running.last_written = Some(target);
                        }
                    }
                    Err(AppError::Port(error))
                        if matches!(
                            error,
                            PortError::Disconnected(_) | PortError::Unavailable(_)
                        ) =>
                    {
                        // The link dropped again during the re-apply: the
                        // attempt did not restore the ride, so the ladder
                        // schedules the next one and the device stays
                        // `reconnecting`.
                        let _ = devices.transition(
                            &job.device_id,
                            DeviceState::Reconnecting,
                            job.at_epoch_ms,
                        );
                        record_reconnect_failure(
                            running,
                            ReconnectFailure::from_error(
                                &job.device_id,
                                job.attempt_no,
                                at_now,
                                mono_now,
                                job.delay_ms,
                                &error,
                                control_reacquired,
                            ),
                        );
                        self.sync_connection_log(ports)?;
                        return Ok(());
                    }
                    // The link itself is up; a refused target write is the
                    // ERG-01 fault path's business (the attempt still
                    // connected), not a reason to re-run the ladder.
                    Err(_) => {}
                }
            }

            running.end_ladder(&job.device_id);
            if !job.holds_control {
                running.note_reconnected(&job.device_id, at_now);
            }
            running.reconnect_attempts.push(ReconnectAttempt {
                device: job.device_id,
                attempt: job.attempt_no,
                at: at_now,
                delay_ms: job.delay_ms,
                outcome: ReconnectOutcome::Connected,
                control_reacquired,
                target_reapplied,
            });
        }
        self.sync_connection_log(ports)?;
        Ok(())
    }

    /// The scale stepper (WKT-19, WKT-29): one step changes this ride's `d`
    /// only, recomputes the current block's percentage target and writes it.
    /// The stored start scale `n0` is untouched, future blocks resolve against
    /// the new scale when they start, and while paused the control is inert.
    ///
    /// Every step that changes the scale appends one
    /// `ScaleStep { step_count, effective_ftp_w }` intervention at the ride
    /// time and current block index (§8.9 Record: the step count `d` and the
    /// resulting effective FTP at every change); in SIM the display steps with
    /// no write and the row is still recorded (WKT-18). `delta == 0`, a step
    /// clamped at the 50–200 % bound, a refused step while paused and a refused
    /// target write change nothing and record nothing.
    pub fn step_scale_intent(
        &mut self,
        ports: &mut SessionPorts<'_>,
        delta: i16,
    ) -> Result<(SessionSnapshot, Option<TargetTicket>), AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "change the scale"));
        };
        if running.is_free_ride() {
            // A free ride has no plan, no target and no scale (WKT-29).
            return Err(AppError::FreeRideHasNoPlan("no scale to step"));
        }
        if running.ride.is_paused() {
            return Err(AppError::Domain(DomainError::RidePaused));
        }
        let mut changed = false;
        let mut ticket = None;
        if delta != 0 {
            let previous = running.scale;
            let change = running.scale.step(delta);
            if change.changed {
                let ride_time = running.ride.ride_time(ports.clock);
                let Some(block) = running
                    .plan
                    .as_ref()
                    .and_then(|plan| plan.block(running.block_index))
                else {
                    running.scale = previous;
                    return Err(DomainError::EmptyTemplate.into());
                };
                let elapsed =
                    block_elapsed_ms(block, running.block_started_at_ms, ride_time.as_millis());
                let target = match momentary_target(block, &running.scale, elapsed) {
                    Ok(target) => target,
                    Err(error) => {
                        running.scale = previous;
                        return Err(error.into());
                    }
                };
                if running.ride.mode() == ControlMode::Erg && running.ride.control_enabled() {
                    // Review #280, C1/C4: the scale is the driver's intent and
                    // is committed at once; the write goes out as a ticket and
                    // its refusal runs the ERG retry ladder instead of rolling
                    // the step back.
                    match running.ride.prepare_target_intent(target, ride_time) {
                        Ok(prepared) => ticket = prepared,
                        Err(error) => {
                            running.scale = previous;
                            return Err(error);
                        }
                    }
                }
                running.last_executed = Some(target);
                changed = true;
            }
        }
        if changed {
            let at = running.ride.ride_time(ports.clock);
            let kind = InterventionKind::ScaleStep {
                step_count: running.scale.steps(),
                effective_ftp_w: running.scale.effective_ftp(),
            };
            running.record_intervention(ports.log, at, kind)?;
        }
        let snapshot = self.snapshot(ports);
        self.sync_connection_log(ports)?;
        Ok((snapshot, ticket))
    }

    pub fn step_scale(
        &mut self,
        ports: &mut SessionPorts<'_>,
        delta: i16,
    ) -> Result<SessionSnapshot, AppError> {
        let (snapshot, ticket) = self.step_scale_intent(ports, delta)?;
        self.finish_target_intent(ports, snapshot, ticket)
    }

    /// `Next` in the block queue (WKT-12, forward only, refused on the last
    /// block). In SIM the block advances with no setpoint write (WKT-18).
    ///
    /// The skip appends one `NextBlock` intervention carrying the next
    /// block's index as its destination — ride time and block index of WKT-12,
    /// the same shape BE-05's summary reads its block windows from. A refused
    /// `Next` (paused, last block, refused target write) records nothing.
    pub fn next_block_intent(
        &mut self,
        ports: &mut SessionPorts<'_>,
    ) -> Result<(SessionSnapshot, Option<TargetTicket>), AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "skip to the next block"));
        };
        if running.ride.is_paused() {
            return Err(AppError::Domain(DomainError::RidePaused));
        }
        let next_index = running.block_index + 1;
        let Some(block) = running
            .plan
            .as_ref()
            .and_then(|plan| plan.block(next_index))
        else {
            return Err(AppError::NoNextBlock);
        };
        // ISSUE-274: the skipped block's remainder moves every later sample
        // onto the next block's plan time. Plan start of the destination block
        // minus the ride time the skip happens at is the new offset.
        let plan_start = running
            .plan
            .as_ref()
            .map_or(0, |plan| plan_start_ms(plan, next_index));
        // `Next` starts the next segment right now on the scale in force: an
        // FTP edit already re-based the scale at confirmation (operator rule
        // 2026-12-27). The write goes out as a ticket and its refusal runs the
        // retry ladder.
        let scale = running.scale;
        let target = scale.resolve_spec(&block.target)?.start();
        let ride_time = running.ride.ride_time(ports.clock);
        let mut ticket = None;
        if running.ride.mode() == ControlMode::Erg && running.ride.control_enabled() {
            ticket = running.ride.prepare_target_intent(target, ride_time)?;
        }
        running.block_index = next_index;
        running.scale = scale;
        // A manual skip starts the next interval at its beginning on the ride
        // clock and sounds no boundary beep for the interval left behind.
        running.block_started_at_ms = ride_time.as_millis();
        running.record_plan_offset(ride_time.as_millis(), plan_start - ride_time.as_millis());
        running.signal_tracker.skip_block();
        running.last_executed = Some(target);
        // #467: a new interval wants the trainer back now and its target on
        // the trainer; the reconnect's re-apply carries it when the control
        // link is still reconnecting.
        running.hurry_control_reconnect(Millis::from_millis(ports.clock.monotonic_millis() as i64));
        if running.control_reconnecting() {
            ticket = None;
        }
        // The row carries the destination block's index: `block_index` was
        // just moved to it.
        running.record_intervention(ports.log, ride_time, InterventionKind::NextBlock)?;
        let snapshot = self.snapshot(ports);
        self.sync_connection_log(ports)?;
        Ok((snapshot, ticket))
    }

    pub fn next_block(
        &mut self,
        ports: &mut SessionPorts<'_>,
    ) -> Result<SessionSnapshot, AppError> {
        let (snapshot, ticket) = self.next_block_intent(ports)?;
        self.finish_target_intent(ports, snapshot, ticket)
    }

    pub fn set_control_mode(
        &mut self,
        ports: &mut SessionPorts<'_>,
        mode: ControlMode,
    ) -> Result<SessionSnapshot, AppError> {
        let prep = self.prepare_control_mode(mode, ports.clock)?;
        let outcome = match prep.write {
            Some(ModeWrite::ReleaseThenGear { gear }) => Some(ModeOutcome::ReleaseThenGear(
                release_then_gear(ports.trainer, gear),
            )),
            Some(ModeWrite::EnterErg { ticket, .. }) => Some(ModeOutcome::EnterErg(
                ports.trainer.set_target(ticket.target),
            )),
            None => None,
        };
        self.complete_control_mode(prep, outcome, ports.log, ports.clock)
    }

    /// The decision half of a mid-workout mode switch (review #280, A5): the
    /// domain switch rule (`sb_domain::mode_switch::ModeSwitch`) decides what
    /// the switch does to setpoint, target, gear, the reconnect ladder and the
    /// record (WKT-18, §8.8; operator answers 2026-12-27), the in-memory state
    /// moves and the answer names the port write the command thread makes
    /// before [`Self::complete_control_mode`].
    ///
    /// A switch while the control device is reconnecting is accepted: the
    /// ride moves, and the port write waits for the reconnect (the domain
    /// effect's `deferred`; the reconnect's re-apply writes the ERG target).
    pub fn prepare_control_mode(
        &mut self,
        mode: ControlMode,
        clock: &dyn ClockPort,
    ) -> Result<ModePreparation, AppError> {
        let state = self.state;
        let simulation_supported = self.simulation_supported;
        let resistance_supported = self.resistance_supported;
        let control_channel = self.control_writes.accepts_writes();
        let gear_watts = self.gear_watts.clone();
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "switch the control mode"));
        };
        let at = running.ride.ride_time(clock);
        let from = running.ride.mode();
        let free_ride = running.is_free_ride();
        // The link the switch rule decides against (DEV-01, DEV-05, DEV-07):
        // no control channel or a read-only planned ride is a pure mode
        // change, a running control reconnect ladder remembers the intent.
        let record_only =
            !control_channel || (!free_ride && running.ride.read_only_reason().is_some());
        let link = if running.control_reconnecting() {
            SwitchLink::Reconnecting
        } else if record_only {
            SwitchLink::RecordOnly
        } else {
            SwitchLink::Live {
                simulation: simulation_supported,
                resistance: resistance_supported,
            }
        };
        // The free ride's manual ERG target (WKT-26, operator decision
        // 2026-12-20): the one last set or the effective FTP as the
        // first-switch default; kept across the round trip.
        let free = (mode == ControlMode::Erg && free_ride).then(|| {
            running
                .free_target
                .unwrap_or_else(|| FreeTarget::default_for(running.scale.effective_ftp()))
        });
        let target = match mode {
            // ERG → SIM: the gear is selected against the ERG target the ride
            // carries at the switch (plan momentary target, the free ride's
            // manual target, or the effective FTP without one).
            ControlMode::Sim => SwitchTarget::Manual(sim_gear_target(running, at)),
            ControlMode::Erg if free_ride => SwitchTarget::Manual(
                free.map_or_else(|| running.scale.effective_ftp(), FreeTarget::watts),
            ),
            // SIM → ERG: the plan's target at this moment against the
            // effective FTP in force (WKT-19), resolved by the domain rule.
            ControlMode::Erg => {
                let Some(block) = running
                    .plan
                    .as_ref()
                    .and_then(|plan| plan.block(running.block_index))
                else {
                    return Err(DomainError::EmptyTemplate.into());
                };
                let elapsed =
                    block_elapsed_ms(block, running.block_started_at_ms, running.plan_time_ms(at));
                SwitchTarget::Plan {
                    block,
                    scale: &running.scale,
                    elapsed_ms: elapsed,
                }
            }
        };
        let block_index = u32::try_from(running.block_index).unwrap_or(u32::MAX);
        let decision = {
            let request = ModeSwitch {
                from,
                to: mode,
                link,
                at,
                block_index,
                paused: running.ride.is_paused(),
                setpoint: running.ride.setpoint(),
                gear_watts: &gear_watts,
                remembered_gear: running.sim_gear.remembered(),
                target,
            };
            request.decide()?
        };
        let effect = match decision {
            ModeSwitchDecision::Noop => {
                return Ok(ModePreparation {
                    write: None,
                    noop: true,
                    at,
                    mode,
                    gear: None,
                    effect: None,
                });
            }
            ModeSwitchDecision::Refused(refusal) => {
                return Err(PortError::Unsupported(refusal.reason()).into());
            }
            ModeSwitchDecision::Applied(effect) => effect,
        };
        let mut write = None;
        match mode {
            ControlMode::Sim => {
                // WKT-26, operator decision 2026-12-23; both ride kinds since
                // #346: the remembered SIM gear returns; without one the
                // learned watt model picks the closest gear at or below the
                // current ERG target (unknown map → gear 2). The switch writes
                // the gear after the release when the trainer accepts it.
                if effect.release {
                    write = Some(ModeWrite::ReleaseThenGear {
                        gear: effect.gear_write,
                    });
                }
            }
            ControlMode::Erg => {
                let Some(target) = effect.target else {
                    return Err(DomainError::EmptyTemplate.into());
                };
                if let Some(free) = free {
                    running.free_target = Some(free);
                }
                running.last_executed = Some(target);
                if effect.enforcing && !effect.deferred {
                    // The domain rule already commanded the fresh target on
                    // the setpoint machine (write 1, fault stand and retry
                    // ladder reset); the write goes out as a ticket.
                    let (written, ticket) =
                        running
                            .ride
                            .prepare_enter_erg(target, at, effect.setpoint.clone())?;
                    write = Some(ModeWrite::EnterErg { written, ticket });
                } else {
                    // Record-only ERG (DEV-05 no device, DEV-01 read-only
                    // trainer; WKT-18, §8.8) and a switch taken while the link
                    // was reconnecting: the target stays visible and nothing is
                    // written now. The commit installs the effect; for the
                    // reconnect the target is on the setpoint machine, so the
                    // reconnect's re-apply writes it.
                    running.last_written = None;
                }
            }
        }
        Ok(ModePreparation {
            write,
            noop: false,
            at,
            mode,
            gear: effect.gear,
            effect: Some(effect),
        })
    }

    /// The commit half of a mode switch (review #280, A5): applies the write
    /// outcome and carries out the domain switch effect — the fresh setpoint
    /// machine, the mode, the one `ModeSwitch` row (ride time, block index)
    /// and the ladder step. A refused release leaves the ride in ERG with no
    /// row; a refused ERG target keeps the ride in ERG and hands the write to
    /// the §9.4 ladder. A switch taken while the control link was reconnecting
    /// (`deferred`) writes nothing now — the ride moves and the reconnect's
    /// re-apply writes its target.
    pub fn complete_control_mode(
        &mut self,
        prep: ModePreparation,
        outcome: Option<ModeOutcome>,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<SessionSnapshot, AppError> {
        if prep.noop {
            return Ok(self.snapshot_for(clock));
        }
        let state = self.state;
        {
            let Self {
                running,
                gear_watts,
                gear_watts_device,
                gear_watt_updates,
                ..
            } = self;
            let Some(running) = running.as_mut() else {
                return Err(wrong_state(state, "switch the control mode"));
            };
            let at_ms = running.ride.ride_time(clock).as_millis();
            let effect = prep.effect.as_ref();
            match (prep.write, outcome) {
                (
                    Some(ModeWrite::ReleaseThenGear { .. }),
                    Some(ModeOutcome::ReleaseThenGear(result)),
                ) => {
                    // Only both acknowledgements commit the mode switch
                    // (WKT-26, operator decision 2026-12-23): a refused
                    // release or gear write leaves the ride in ERG with no
                    // intervention row.
                    result?;
                    if let Some(effect) = effect {
                        running.ride.apply_mode_switch(
                            effect.mode,
                            effect.setpoint.clone(),
                            effect.intervention.at,
                        );
                    }
                    running.last_written = None;
                }
                (Some(ModeWrite::EnterErg { ticket, .. }), Some(ModeOutcome::EnterErg(result))) => {
                    let at = running.ride.ride_time(clock);
                    running.last_written = None;
                    running.complete_ticket(ticket, result, at);
                }
                (None, _) => {
                    // Record-only switches in either direction write nothing:
                    // the effect moves the mode and leaves the setpoint
                    // machine as the rule answered (idle in SIM).
                    if let Some(effect) = effect {
                        running.ride.apply_mode_switch(
                            effect.mode,
                            effect.setpoint.clone(),
                            effect.intervention.at,
                        );
                    }
                    running.last_written = None;
                }
                _ => {}
            }
            if prep.mode == ControlMode::Sim {
                if let Some(gear) = prep.gear {
                    // The switch selected the remembered or learned gear: it
                    // counts as the SIM choice from now on and restarts the
                    // learning settling window.
                    running.sim_gear.choose(gear);
                    running.gear_learn.reset_window(at_ms);
                }
            } else {
                // Leaving SIM for ERG: merge what the SIM phase learned.
                flush_gear_watt(
                    running,
                    gear_watts_device.as_ref(),
                    gear_watts,
                    gear_watt_updates,
                    None,
                );
            }
            if let Some(effect) = effect {
                // The domain answer carries the one row: ride time and block
                // index of the switch.
                log.append_intervention(running.ride.ride(), &effect.intervention)?;
                // Operator answer 2026-12-27: a switch is no block boundary,
                // so its ladder step is `Untouched` and the reconnect ladder
                // keeps its attempt count and its due time.
                if let Some(ladder) = running.control_ladder_mut() {
                    effect
                        .ladder
                        .apply(ladder, Millis::from_millis(clock.monotonic_millis() as i64));
                }
            }
        }
        let snapshot = self.snapshot_for(clock);
        self.sync_connection_log_with(log, clock)?;
        Ok(snapshot)
    }

    /// Confirm a new base FTP while the host lives (WKT-16, NFR-33; operator
    /// rule 2026-12-27).
    ///
    /// The durable write is the caller's (`SettingsPort` in the shell) and
    /// returns before this call: the value is stored the moment the athlete
    /// confirms it. This is the session half — what the edit does to the flow.
    /// It never opens a second ride:
    ///
    /// * **Idle**: the host remembers the new base; the next `choose` builds
    ///   the pre-ride check on it.
    /// * **Selected**: the selection is re-priced at once — `effectiveFtpW`
    ///   and the estimates (duration, total work kJ, WKT-09) recompute on the
    ///   new base with the stored `n0` unchanged (Q18 = a: there is no load
    ///   figure).
    /// * **Running**: the edit acts **at once** — the running target is
    ///   re-priced against the new effective FTP (operator rule 2026-12-27;
    ///   the domain's [`RunningSettings::apply_patch`] re-bases the scale with
    ///   `n = n0 + d` carried over) and the repriced target goes out through
    ///   the setpoint ladder. While paused the 20 % hold stands and resume
    ///   restores the repriced target; SIM and a read-only trainer write
    ///   nothing and show the repriced reference. A free ride has no target:
    ///   its scale follows the new base at once.
    ///
    /// An unconfirmed edit never reaches this call: an explicit cancel before
    /// confirmation discards it without a store write (WKT-16, UI-19).
    pub fn set_ftp(
        &mut self,
        ports: &mut SessionPorts<'_>,
        ftp: Watt,
    ) -> Result<SessionSnapshot, AppError> {
        let (snapshot, ticket) = self.set_ftp_intent(ports, ftp)?;
        self.finish_target_intent(ports, snapshot, ticket)
    }

    /// The decision half of [`Self::set_ftp`] (review #280, A5): updates the
    /// host's settings and running scale/target intent and answers the target
    /// ticket that sends the repriced target through the setpoint ladder — the
    /// shell submits the ticket to its I/O lane; the direct call path writes it
    /// synchronously in [`Self::set_ftp`].
    pub fn set_ftp_intent(
        &mut self,
        ports: &mut SessionPorts<'_>,
        ftp: Watt,
    ) -> Result<(SessionSnapshot, Option<TargetTicket>), AppError> {
        self.settings.ftp = ftp;
        let mut ticket = None;
        match self.state {
            SessionState::Idle => {}
            SessionState::Selected => {
                if let Some(selected) = self.selected.as_mut() {
                    selected.scale = selected.scale.with_base(ftp);
                }
            }
            SessionState::Running => {
                if let Some(running) = self.running.as_mut() {
                    ticket = running.reprice_for_ftp_change(ports.clock, ftp)?;
                }
            }
        }
        let snapshot = self.snapshot(ports);
        self.sync_connection_log(ports)?;
        Ok((snapshot, ticket))
    }

    /// Apply a stored max-HR change to a live host (ANA-12; operator rule
    /// 2026-12-27): while a ride runs the running ride's max HR and its source
    /// are replaced **at once** through the domain's running-settings rule, so
    /// the snapshot's five HR zones re-derive immediately; idle and selected
    /// hosts carry the stored value for the next snapshot and ride.
    pub fn set_max_hr(&mut self, max_hr: Option<MaxHr>) {
        self.settings.max_hr = max_hr;
        let Some(running) = self.running.as_mut() else {
            return;
        };
        if max_hr.is_none() {
            running.max_hr = None;
            return;
        }
        let patch = SettingsPatch {
            max_hr,
            ..SettingsPatch::default()
        };
        if let Ok(updated) = RunningSettings::new(running.scale, running.max_hr).apply_patch(&patch)
        {
            running.max_hr = updated.max_hr();
        }
    }

    /// The idle read of the device surface (Issue #238, E2, E3): drain the
    /// port's pending samples and stamp the newest value per (device, metric)
    /// into the readings cache — without a ride, without a log row, without a
    /// gap.
    ///
    /// * While a ride runs nothing is drained: the tick thread pumps and feeds
    ///   the same cache, and a second drain would steal the ride's samples
    ///   (DATA-01). `Ok(0)`, the port is not touched.
    /// * With no registry entry holding a live link nothing is drained either
    ///   (`Ok(0)`): no device, no polling (E3).
    /// * The drain runs until `Ok(None)`; only the newest value per
    ///   (device, metric) is kept, stamped with the drain's monotonic time —
    ///   an old backlog never reads as live. Past [`MAX_READINGS_PER_POLL`]
    ///   samples the guard trips: nothing is taken over, the next read drains
    ///   the rest.
    /// * A link error marks the registry's entries `lost` (the same sync a
    ///   ride pump runs, DEV-05) and answers `Ok(0)` — no ride, no reconnect
    ///   ladder, no error to the screen; any other port error is returned
    ///   after the same sync.
    ///
    /// Answers how many drained ticks carried a value into the cache.
    pub fn poll_readings(&mut self, ports: &mut SessionPorts<'_>) -> Result<usize, AppError> {
        if self.running.is_some() {
            return Ok(0);
        }
        if !self.devices.entries().iter().any(DeviceEntry::connected) {
            return Ok(0);
        }
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let mut drained = Vec::new();
        let mut drained_to_empty = false;
        for _ in 0..MAX_READINGS_PER_POLL {
            match ports.trainer.poll_sample(DEFAULT_POLL_WAIT) {
                Ok(Some(tick)) => drained.push(tick),
                Ok(None) => {
                    drained_to_empty = true;
                    break;
                }
                Err(error) => {
                    self.sync_control_state(ports.trainer.state(), at_epoch_ms);
                    self.sync_linked_devices(ports.trainer, at_epoch_ms);
                    if is_link_error(&error) {
                        return Ok(0);
                    }
                    return Err(error.into());
                }
            }
        }
        if !drained_to_empty {
            // The guard tripped: a thousand samples were pending, so the queue
            // is a backlog and none of it is a live value (E3). Nothing is
            // taken over; the next read drains the rest.
            return Ok(0);
        }
        let at_ms = i64::try_from(ports.clock.monotonic_millis()).unwrap_or(i64::MAX);
        let mut observed = 0usize;
        for tick in &drained {
            self.readings.observe_tick(tick, at_ms);
            observed += 1;
        }
        Ok(observed)
    }

    /// The shared half of [`Self::pump`] and [`Self::pump_detached`]: pump up
    /// to `max` samples through the ride, run fault detection, notices and
    /// gear learning on them, and feed the device surface's readings cache
    /// (issue #238, E2). `None` while no ride is running: the caller answers
    /// its own wrong-state error before any device work.
    fn pump_ride_samples(
        &mut self,
        ports: &mut SessionPorts<'_>,
        max: usize,
    ) -> Option<Result<usize, AppError>> {
        let policy = self.erg_policy;
        let learn_writable = self.control_writes.accepts_writes();
        let outcome = {
            let Self {
                running,
                devices,
                settings,
                gear_watts_device,
                ..
            } = self;
            let running = running.as_mut()?;
            let pumped = running
                .ride
                .pump(ports.trainer, ports.log, ports.clock, max);
            if let Ok(count) = pumped {
                if count > 0 {
                    // BE-104 (PLT-22, DEV-06, D-APK-12 (7)): a sample arriving
                    // again means the radio is back — the suspended stack
                    // resumes. The gaps opened while it was suspended keep
                    // their `os_suspended` cause and close with this sample;
                    // the standing `Radio suspended` notice resolves in the
                    // sync below and later gaps take their cause from the
                    // link again.
                    if running.ride.stack_suspended() {
                        running.ride.note_os_resumed();
                    }
                    // Detection runs on the pumped samples (ERG-02, ERG-03).
                    let ctx = FaultContext {
                        mode: running.ride.mode(),
                        paused: false,
                        device_ready: true,
                        source_stale: false,
                        cadence_window: policy.cadence_window,
                    };
                    running.ride.evaluate_faults(&ctx);
                }
                let now = running.ride.ride_time(ports.clock);
                let resolved = ResolvedSources::resolve(devices, &settings.source_priority);
                running.sync_notices(now, devices, &resolved);
                if count > 0 {
                    // WKT-26, operator decision 2026-12-23: learn the wattage
                    // of the settled SIM gear from the resolved power source.
                    let start = running.ride.samples().len().saturating_sub(count);
                    let power_source = resolved.get(Metric::Power).cloned();
                    running.observe_gear_learning(
                        start,
                        count,
                        power_source.as_ref(),
                        now.as_millis(),
                        learn_writable && gear_watts_device.is_some(),
                    );
                }
            }
            pumped
        };
        // Issue #238 (E2): the pumped samples also feed the device surface's
        // readings cache, stamped with the monotonic clock — the ride path and
        // the idle read share one store.
        if let Ok(count) = outcome
            && count > 0
        {
            let at_ms = i64::try_from(ports.clock.monotonic_millis()).unwrap_or(i64::MAX);
            if let Some(running) = self.running.as_ref() {
                let samples = running.ride.samples();
                let start = samples.len().saturating_sub(count);
                for sample in &samples[start..] {
                    self.readings.observe_sample(sample, at_ms);
                }
            }
        }
        Some(outcome)
    }

    pub fn pump(&mut self, ports: &mut SessionPorts<'_>, max: usize) -> Result<usize, AppError> {
        let state = self.state;
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let before = self.resolved_sources();
        let Some(outcome) = self.pump_ride_samples(ports, max) else {
            return Err(wrong_state(state, "record samples"));
        };
        // DEV-05: a link error leaves the registry's control device `lost`
        // and DEV-07 (BE-18) starts the reconnect ladder; the ride keeps its
        // id, its record and its clock while the device reconnects.
        self.sync_control_state(ports.trainer.state(), at_epoch_ms);
        // HR-Tracker #236 (B1): a sensor link that is gone reads `lost`; the
        // ride keeps recording the HR gap as before. The devices that just
        // lost their link arm their own reconnect ladder (DEV-07).
        let link_lost = self.sync_linked_devices(ports.trainer, at_epoch_ms);
        self.arm_reconnect_if_lost(ports, &link_lost);
        self.settle_recovered_sources(ports.clock);
        self.drive_reconnect(ports);
        self.record_source_changes(ports, &before)?;
        let synced = self.sync_connection_log(ports);
        if outcome.is_ok() {
            synced?;
        }
        outcome
    }

    pub fn notice_action(
        &mut self,
        ports: &mut SessionPorts<'_>,
        notice_id: &str,
        action: NoticeAction,
    ) -> Result<SessionSnapshot, AppError> {
        let prep = self.prepare_notice_action(ports.log, ports.clock, notice_id, action)?;
        let outcome = match prep.write {
            NoticeWrite::None => None,
            NoticeWrite::ReleaseThenGear { gear } => Some(NoticeOutcome::ReleaseThenGear(
                release_then_gear(ports.trainer, gear),
            )),
            NoticeWrite::Target(ticket) => Some(NoticeOutcome::Target(
                ports.trainer.set_target(ticket.target),
            )),
        };
        self.complete_notice_action(prep, outcome, ports.log, ports.clock)
    }

    /// The decision half of a notice action (review #280, A5/C2): validates
    /// the notice and its action slots, moves the pause or SIM state and
    /// returns the write the command thread makes.
    pub fn prepare_notice_action(
        &mut self,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
        notice_id: &str,
        action: NoticeAction,
    ) -> Result<NoticePreparation, AppError> {
        let state = self.state;
        let simulation_supported = self.simulation_supported;
        let control_channel = self.control_writes.accepts_writes();
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "act on a notice"));
        };
        let now = running.ride.ride_time(clock);
        let resolved = ResolvedSources::resolve(&self.devices, &self.settings.source_priority);
        running.sync_notices(now, &self.devices, &resolved);
        let offered = running
            .notice_book
            .open_notice_by_id(notice_id)
            .ok_or_else(|| AppError::NoticeNotFound(notice_id.to_owned()))?;
        // NTC-04: only the slots the notice offers in the ride's control mode
        // count — in SIM `Sim` is not one of them and is refused here.
        let actionable = offered
            .action_slots()
            .is_some_and(|slots| slots.contains(action));
        if !actionable {
            return Err(AppError::NoticeNotActionable(notice_id.to_owned()));
        }
        if action == NoticeAction::Sim && control_channel && !simulation_supported {
            // §8.8 rule 5: the notice's `Sim` slot makes the same switch and
            // meets the same capability check — with a control channel.
            return Err(PortError::Unsupported(SIM_UNSUPPORTED_REASON).into());
        }
        let mut write = NoticeWrite::None;
        let mut sim_intervention = false;
        let mut gear = None;
        match action {
            NoticeAction::Pause => {
                let was_paused = running.ride.is_paused();
                if !was_paused {
                    let (_applied, ticket) = running.ride.prepare_pause(clock)?;
                    if let Some(ticket) = ticket {
                        write = NoticeWrite::Target(ticket);
                    }
                    running.record_intervention(log, now, InterventionKind::Pause)?;
                }
            }
            NoticeAction::Sim => {
                if running.ride.mode() != ControlMode::Sim {
                    // WKT-26 / #346: the notice's `Sim` slot makes the same
                    // switch as the header control — on either ride kind it
                    // writes the selected SIM gear.
                    let target = sim_gear_target(running, now);
                    let chosen = running.sim_gear.selection(&self.gear_watts, target);
                    gear = Some(chosen);
                    if control_channel {
                        let gear_write = self.resistance_supported.then_some(chosen);
                        write = NoticeWrite::ReleaseThenGear { gear: gear_write };
                    } else {
                        running.ride.release_to_sim_without_control();
                        running.last_written = None;
                    }
                    sim_intervention = true;
                }
            }
        }
        Ok(NoticePreparation {
            write,
            notice_id: notice_id.to_owned(),
            at: now,
            sim_intervention,
            gear,
        })
    }

    /// The commit half of a notice action: applies the write outcome, records
    /// the SIM switch row once the release was taken and acknowledges the
    /// notice as the athlete's.
    pub fn complete_notice_action(
        &mut self,
        prep: NoticePreparation,
        outcome: Option<NoticeOutcome>,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<SessionSnapshot, AppError> {
        let state = self.state;
        {
            let Some(running) = self.running.as_mut() else {
                return Err(wrong_state(state, "act on a notice"));
            };
            match (prep.write, outcome) {
                (
                    NoticeWrite::ReleaseThenGear { .. },
                    Some(NoticeOutcome::ReleaseThenGear(result)),
                ) => {
                    result?;
                    running.ride.note_released_to_sim();
                    running.last_written = None;
                }
                (NoticeWrite::Target(ticket), Some(NoticeOutcome::Target(result))) => {
                    let at = running.ride.ride_time(clock);
                    running.complete_ticket(ticket, result, at);
                }
                _ => {}
            }
            if prep.sim_intervention {
                if let Some(gear) = prep.gear {
                    let at_ms = running.ride.ride_time(clock).as_millis();
                    running.sim_gear.choose(gear);
                    running.gear_learn.reset_window(at_ms);
                }
                let kind = InterventionKind::ModeSwitch {
                    to: ControlMode::Sim,
                };
                running.record_intervention(log, prep.at, kind)?;
            }
            running.notice_book.acknowledge(
                prep.at,
                &prep.notice_id,
                NoticeAcknowledgedBy::Athlete,
            );
        }
        let snapshot = self.snapshot_for(clock);
        self.sync_connection_log_with(log, clock)?;
        Ok(snapshot)
    }
    /// [`Self::pump`] with the blocking reconnect left out (review #280,
    /// A4/B4): the same drain, fault detection, registry sync and failover
    /// decisions, and a due reconnect is returned as a job for the shell's
    /// device lane.
    pub fn pump_detached(
        &mut self,
        ports: &mut SessionPorts<'_>,
        max: usize,
    ) -> (Result<usize, AppError>, Vec<ReconnectJob>) {
        let state = self.state;
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let before = self.resolved_sources();
        let Some(outcome) = self.pump_ride_samples(ports, max) else {
            return (Err(wrong_state(state, "record samples")), Vec::new());
        };
        // DEV-05: a link error leaves the registry's control device `lost`
        // and DEV-07 (BE-18) starts the reconnect ladder; a device that lost
        // its link or stopped sending arms its own ladder and the due attempt
        // is returned as a job instead of being run on the session owner.
        self.sync_control_state(ports.trainer.state(), at_epoch_ms);
        let link_lost = self.sync_linked_devices(ports.trainer, at_epoch_ms);
        self.arm_reconnect_if_lost(ports, &link_lost);
        self.settle_recovered_sources(ports.clock);
        let reconnect = self.prepare_reconnect(ports.clock);
        if let Err(error) = self.record_source_changes(ports, &before) {
            return (Err(error), reconnect);
        }
        let synced = self.sync_connection_log(ports);
        if outcome.is_ok()
            && let Err(error) = synced
        {
            return (Err(error), reconnect);
        }
        (outcome, reconnect)
    }

    /// The running ride's wall-clock duration from its start to `clock`'s now,
    /// pauses included (SYNC-18): the epoch difference against the instant
    /// this session opened the ride. `None` while no ride runs and on a ride
    /// continued after a crash (crash recovery never asks, SYNC-18).
    pub fn wall_clock_ms(&self, clock: &dyn ClockPort) -> Option<u64> {
        let running = self.running.as_ref()?;
        let started_at_epoch_ms = running.started_at_epoch_ms?;
        Some(sb_domain::wall_clock_ms(
            started_at_epoch_ms,
            clock.epoch_millis(),
        ))
    }

    /// The requirement of an explicit `End workout` on the running ride
    /// (SYNC-18): the domain rule over the wall clock. A ride continued after
    /// a crash, or no ride at all, requires no decision — the finish path
    /// answers as it always has.
    pub fn end_requirement(&self, clock: &dyn ClockPort) -> EndRequirement {
        match self.wall_clock_ms(clock) {
            Some(elapsed) => sb_domain::end_requirement(elapsed),
            None => EndRequirement::Finish,
        }
    }

    /// Discard the running ride (SYNC-18): the stored rows go in one step
    /// through the log port — no finalisation row, no tombstone — and the
    /// host forgets the ride, back at `Idle` with the per-ride connection log
    /// cleared. The next `go` or free ride mints a fresh ride id; a follow-up
    /// `finish` finds no running ride and is refused, so the discarded ride
    /// can never be resurrected. Refused when no ride runs.
    pub fn discard(&mut self, ports: &mut SessionPorts<'_>) -> Result<(), AppError> {
        let state = self.state;
        let Some(ride) = self
            .running
            .as_ref()
            .map(|running| running.ride.ride().clone())
        else {
            return Err(wrong_state(state, "discard the ride"));
        };
        ports.log.discard_ride(&ride)?;
        self.running = None;
        self.state = SessionState::Idle;
        self.connection_log.clear();
        self.connection_persisted = 0;
        self.connection_cursors =
            ConnectionCursors::at_ride_start(self.devices.transitions().len());
        Ok(())
    }

    pub fn finish(&mut self, ports: &mut SessionPorts<'_>) -> Result<Finalised, AppError> {
        let state = self.state;
        {
            let Some(running) = self.running.as_mut() else {
                return Err(wrong_state(state, "finish the ride"));
            };
            // DEV-06, NFR-06: a source that was silent when the ride ended has
            // its gap recorded with the ride end as `end`.
            let at = running.ride.ride_time(ports.clock);
            running.ride.close_gaps(ports.log, at)?;
        }
        // DEV-10, BE-20: the last state-machine events (e.g. the notice that
        // cleared with the ride end) go into the stored connection log before
        // the record is finalised.
        self.sync_connection_log(ports)?;
        {
            let Self {
                running,
                gear_watts,
                gear_watts_device,
                gear_watt_updates,
                ..
            } = self;
            if let Some(running) = running.as_mut() {
                // WKT-26, operator decision 2026-12-23; both ride kinds since
                // #346: merge what this ride learned per gear before the ride
                // is finalised.
                flush_gear_watt(
                    running,
                    gear_watts_device.as_ref(),
                    gear_watts,
                    gear_watt_updates,
                    None,
                );
            }
        }
        let running = self
            .running
            .as_mut()
            .expect("the ride is still running until finalised");
        let finalised = running.ride.finish(ports.log)?;
        // §9.2 rule 5: no notice outlives its ride; the standing state goes
        // with the ride (open notices stay in the transition log as unresolved).
        running.notice_book.end_ride();
        Ok(finalised)
    }

    /// The notice records of the running ride in raise order (NTC-01): the
    /// announcement, the standing state and the frozen fields of each notice.
    pub fn notices(&self) -> &[Notice] {
        self.running
            .as_ref()
            .map(|running| running.notice_book.notices())
            .unwrap_or(&[])
    }

    /// The notice transition log of the running ride, oldest first — the
    /// `cleared automatically` rows of NTC-01 included (BE-20 exports it).
    pub fn notice_log(&self) -> &[NoticeLogEntry] {
        self.running
            .as_ref()
            .map(|running| running.notice_book.log())
            .unwrap_or(&[])
    }

    /// Tapping the standing state reopens the announcement as a new occurrence
    /// with its own 8 s (NTC-01): the same record gets a fresh
    /// `raised_at`/`clears_at` pair in the returned snapshot. While the
    /// announcement is still visible the deadline is fixed and this is a
    /// no-op; an unknown or resolved notice is [`AppError::NoticeNotFound`].
    pub fn reopen_notice(
        &mut self,
        ports: &mut SessionPorts<'_>,
        notice_id: &str,
    ) -> Result<SessionSnapshot, AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "reopen a notice"));
        };
        let now = running.ride.ride_time(ports.clock);
        let resolved = ResolvedSources::resolve(&self.devices, &self.settings.source_priority);
        running.sync_notices(now, &self.devices, &resolved);
        let open = running.notice_book.open_notice_by_id(notice_id).is_some();
        if !open {
            return Err(AppError::NoticeNotFound(notice_id.to_owned()));
        }
        running.notice_book.reopen(now, notice_id);
        let snapshot = self.snapshot(ports);
        self.sync_connection_log(ports)?;
        Ok(snapshot)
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

struct ReconnectFailure<'a> {
    device: &'a DeviceId,
    attempt: u32,
    at: Millis,
    mono_at: Millis,
    delay_ms: i64,
    permanent: bool,
    control_reacquired: bool,
}

impl<'a> ReconnectFailure<'a> {
    /// One failed reconnect attempt of `device` at the attempt's backoff and
    /// ride/monotonic times, carrying the port error's permanence.
    fn from_error(
        device: &'a DeviceId,
        attempt: u32,
        at: Millis,
        mono_at: Millis,
        delay_ms: i64,
        error: &PortError,
        control_reacquired: bool,
    ) -> Self {
        Self {
            device,
            attempt,
            at,
            mono_at,
            delay_ms,
            permanent: error.is_permanent(),
            control_reacquired,
        }
    }
}

fn record_reconnect_failure(running: &mut RunningWorkout, failure: ReconnectFailure<'_>) {
    if let Some(ladder) = running.ladder_mut(failure.device) {
        ladder.failed(failure.mono_at);
    }
    running.reconnect_attempts.push(ReconnectAttempt {
        device: failure.device.clone(),
        attempt: failure.attempt,
        at: failure.at,
        delay_ms: failure.delay_ms,
        outcome: ReconnectOutcome::Failed {
            permanent: failure.permanent,
        },
        control_reacquired: failure.control_reacquired,
        target_reapplied: None,
    });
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
