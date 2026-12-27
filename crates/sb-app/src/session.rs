//! The ride session: one ride, one trainer, one log.
//!
//! This is the W1 vertical slice, and it is deliberately the whole shape of
//! the product compressed into four calls: pair (in `pairing`), start, target,
//! pump. W2's live view, W3's plans and W4's export add *callers* of this
//! object and *readers* of its log; none of them needs a new port.
//!
//! The state lives in [`RideCore`], which owns everything except the ports.
//! [`RideSession`] is the borrowed wrapper around it — one core plus the three
//! ports for a single scope, which is what the slice tests and the one-shot
//! flow use. The session host ([`crate::SessionHost`], BE-04) holds a
//! `RideCore` between calls and passes the ports per call, because a shell
//! that keeps the session across commands has nowhere to borrow them from.

use std::time::Duration;

use sb_domain::{
    AttemptOutcome, ControlMode, DeviceId, Fault, FaultClass, FaultContext, FaultEvent,
    FaultMonitor, FaultUpdate, GapTracker, GearLevel, Millis, Pause, PauseEvent, PowerSample,
    Resume, RideGap, RideHeader, RideId, RideLog, Sample, SetpointMachine, SetpointState, Target,
    Watt, stepped_down,
};
use sb_ports::{Ack, ClockPort, PortError, RideLogPort, TrainerPort};

use crate::error::AppError;

/// How long `pump` waits for one sample before returning "nothing arrived".
/// Zero, because the caller already owns its cadence (a 1 Hz tick in the
/// shell); blocking here would make the use case a scheduler.
pub const DEFAULT_POLL_WAIT: Duration = Duration::ZERO;

/// What one setpoint write did to the machine (WKT-11, ERG-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetWriteOutcome {
    /// The trainer acknowledged the write.
    Acknowledged,
    /// A transient refusal: the identical target is re-written at
    /// `next_retry_at` on the domain clock (§9.4 ladder).
    Retrying { next_retry_at: Millis },
    /// A permanent refusal or an exhausted ladder: the ladder does not run
    /// and the previous target stays in force (WKT-11, ERG-01).
    Refused,
}

/// One prepared setpoint write (review #280, B4/C1–C3): the intent is already
/// in the setpoint machine, the port call is made outside the session owner
/// and its outcome comes back with [`RideCore::complete_target_write`].
///
/// `id` is the core's monotonic intent number: a newer intent makes an older
/// in-flight ticket *superseded*, whose completion is still recorded in the
/// attempt log but no longer drives the ladder state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetTicket {
    /// Monotonic intent number of the core that issued the ticket.
    pub id: u64,
    /// The watt target to write.
    pub target: Watt,
    /// Ride time the intent was prepared at.
    pub at: Millis,
    /// The ladder number the attempt is logged with (1 = initial write).
    pub write: u8,
    /// True for a ladder retry: an acknowledgement re-enters the ladder's own
    /// outcome instead of the initial write's.
    pub is_retry: bool,
    /// True for the 20 % pause hold: the retry clock stands still while paused
    /// (§9.2 rule 2) and the resume writes the full target instead.
    pub hold: bool,
}

/// Map a port error onto §9.3's fault vocabulary so the setpoint machine can
/// classify it (permanent never retries; transient runs the ladder).
fn fault_for(error: &PortError) -> Fault {
    match error {
        PortError::Timeout(_) => Fault::WriteTimeout,
        PortError::Disconnected(_) => Fault::LinkLost,
        PortError::Rejected { code, permanent } => {
            if *permanent {
                match code {
                    1 => Fault::Unsupported,
                    2 => Fault::InvalidParameter,
                    4 => Fault::NotPermitted,
                    _ => Fault::DeviceFault,
                }
            } else {
                Fault::OperationFailed
            }
        }
        PortError::Unsupported(_) => Fault::Unsupported,
        PortError::Unavailable(_) | PortError::NotFound(_) | PortError::Store(_) => {
            Fault::DeviceFault
        }
        _ => Fault::OperationFailed,
    }
}

/// The attempt-log row for a failed write (ERG-01, ERG-04): the device's own
/// code when it sent one, and the permanent/transient classification.
fn refusal_outcome(error: &PortError) -> AttemptOutcome {
    let code = match error {
        PortError::Rejected { code, .. } => Some(*code),
        _ => None,
    };
    AttemptOutcome::Refused {
        code,
        permanent: error.is_permanent(),
    }
}

/// A link-level error clears the device half of C2 (§9.7): the trainer is no
/// longer answering, so retries stop and the fault is `warned`. Also the
/// predicate the idle readings read uses to mark a device `lost` instead of
/// failing the screen (Issue #238, E3).
pub(crate) fn is_link_error(error: &PortError) -> bool {
    matches!(
        error,
        PortError::Disconnected(_) | PortError::Unavailable(_)
    )
}

/// The state of one running ride — the domain model, the setpoint machine and
/// the pause rule — without the ports.
///
/// Every method takes the port it talks to as an argument, so the core can be
/// owned by a host that outlives any single borrow of a trainer, a log or a
/// clock. [`RideSession`] adds the ports back for callers that hold them for
/// the lifetime of the ride.
pub struct RideCore {
    ride: RideLog,
    setpoint: SetpointMachine,
    pause: Pause,
    started_at_mono: u64,
    /// Ride-relative time at which this session's clock starts (0 for a fresh
    /// ride). A ride resumed after a restart (BE-27) continues at the ride
    /// time the app came back, so the ride clock never restarts at zero and
    /// its samples keep following the last committed one.
    time_base_ms: i64,
    /// Set while paused and through the 5 s resume lead-in: the ride clock
    /// stands still (LIVE-12). Holds the ride time it stopped at and the
    /// monotonic reading the pause started at, so the clear can shift the
    /// origin by the whole paused span (pause start → lead-in clear) and give
    /// the athlete back exactly the time that was left.
    frozen_at: Option<(Millis, u64)>,
    /// The control mode in force for this ride (WKT-18, §8.8): ERG enforces
    /// the target; SIM holds no setpoint, and the target stays a reference.
    mode: ControlMode,
    /// When the next retry write of the pending target is due on the domain
    /// (ride) clock (ERG-01, §9.4). Cleared by a new target, a successful
    /// retry, a permanent refusal, resume and ride end; the ride clock freezes
    /// while paused, which stops the retry clock with it (§9.2 rule 2).
    retry_due: Option<Millis>,
    /// ERG-02/ERG-03 detection and automatic resolution (BE-10): fed by the
    /// pumped samples and every acknowledged target write.
    monitor: FaultMonitor,
    /// Whether the trainer is answering control writes (C2's device half).
    /// Set by every acknowledged write, cleared by a link error.
    control_ready: bool,
    /// Why the trainer accepts no control writes (DEV-01, PLT-12): `Some`
    /// for a read-only trainer (no Control Point), whose ride still opens and
    /// records while every setpoint write is refused with this labelled
    /// reason. `None` on a controllable trainer.
    read_only_reason: Option<&'static str>,
    /// Sample-gap detection (DEV-06, NFR-06, BE-19): per source, declared
    /// after twice the expected period and stored with start, end and cause —
    /// never filled by interpolation.
    gaps: GapTracker,
    /// Every gap mark this ride has closed and stored, oldest first.
    gap_records: Vec<RideGap>,
    /// Monotonic ticket counter and the id of the newest target intent
    /// (review #280: one intent in flight, a newer one supersedes the rest).
    next_ticket: u64,
    current_ticket: u64,
}

impl RideCore {
    /// Open a ride. The id is minted by the caller from a device id and the
    /// clock port, because minting one is not a domain concern. Opens in ERG.
    pub fn open(clock: &dyn ClockPort, ride: RideId) -> Self {
        Self::open_with_mode(clock, ride, ControlMode::Erg)
    }

    /// Open a ride in `mode`: the start mode of WKT-17 (carried or overridden
    /// on the pre-ride check), which the ride header records.
    pub fn open_with_mode(clock: &dyn ClockPort, ride: RideId, mode: ControlMode) -> Self {
        Self {
            ride: RideLog::open(ride),
            setpoint: SetpointMachine::new(),
            pause: Pause::new(),
            started_at_mono: clock.monotonic_millis(),
            time_base_ms: 0,
            frozen_at: None,
            mode,
            retry_due: None,
            monitor: FaultMonitor::new(),
            control_ready: false,
            read_only_reason: None,
            gaps: GapTracker::new(),
            gap_records: Vec::new(),
            next_ticket: 0,
            current_ticket: 0,
        }
    }

    /// Continue a stored ride after a restart (DATA-01, BE-27): the recovered
    /// samples rebuild the in-memory log so the next append follows the last
    /// committed sequence and timestamp, `gaps` are the gap marks already on
    /// record (the restart gap included) and `ride_time` is the ride-relative
    /// time the app came back — the clock starts there, not at zero, and never
    /// goes backwards behind the last committed sample.
    ///
    /// The gap tracker starts fresh: the silence between the last sample and
    /// the restart is already on record as an `app_restart` gap, so the first
    /// resumed sample must not close a second one.
    pub fn continue_after(
        clock: &dyn ClockPort,
        ride: RideId,
        mode: ControlMode,
        samples: &[Sample],
        stored_gaps: &[RideGap],
        ride_time: Millis,
    ) -> Result<Self, AppError> {
        let log = RideLog::restore(ride, samples)?;
        Ok(Self {
            ride: log,
            setpoint: SetpointMachine::new(),
            pause: Pause::new(),
            started_at_mono: clock.monotonic_millis(),
            time_base_ms: ride_time.as_millis().max(0),
            frozen_at: None,
            mode,
            retry_due: None,
            monitor: FaultMonitor::new(),
            control_ready: false,
            read_only_reason: None,
            gaps: GapTracker::new(),
            gap_records: stored_gaps.to_vec(),
            next_ticket: 0,
            current_ticket: 0,
        })
    }

    /// Make this a record-only ride (DEV-01, BE-14): the trainer is read-only,
    /// so the clock and the record run while no setpoint is written and every
    /// control write is refused with `reason` without reaching the port.
    pub fn read_only(mut self, reason: &'static str) -> Self {
        self.read_only_reason = Some(reason);
        self
    }

    /// Whether the trainer accepts control writes; `false` for a read-only
    /// trainer (DEV-01).
    pub fn control_enabled(&self) -> bool {
        self.read_only_reason.is_none()
    }

    /// The labelled reason control writes are refused with, when read-only.
    pub fn read_only_reason(&self) -> Option<&'static str> {
        self.read_only_reason
    }

    pub fn ride(&self) -> &RideId {
        self.ride.ride()
    }

    /// The control mode in force: ERG or SIM (WKT-18). Never the remembered
    /// start mode of a later ride — the switch changes this ride only.
    pub fn mode(&self) -> ControlMode {
        self.mode
    }

    /// Mark a free ride started in SIM after the port accepted the release
    /// (the caller performed `release` outside the session owner): control is
    /// held, no setpoint is written and the machine stays idle.
    pub fn note_released(&mut self) {
        self.retry_due = None;
        self.control_ready = true;
        self.mode = ControlMode::Sim;
    }

    /// Mark a SIM start after the port accepted the release, with the first
    /// target kept as the displayed reference (the `start_in_sim` state
    /// without the port call).
    pub fn note_started_in_sim(&mut self, first_target: Watt) -> Result<(), AppError> {
        self.setpoint.command(first_target)?;
        self.setpoint.release_to_sim();
        self.retry_due = None;
        self.control_ready = true;
        self.mode = ControlMode::Sim;
        Ok(())
    }

    /// Mark the ERG → SIM release acknowledged by the port (the `enter_sim`
    /// state without the port call).
    pub fn note_released_to_sim(&mut self) {
        self.enter_sim();
    }

    /// Mark the first ERG target acknowledged by the port (the `write_target`
    /// success state without the port call).
    pub fn note_initial_target_acknowledged(
        &mut self,
        watts: Watt,
        at: Millis,
    ) -> Result<(), AppError> {
        self.setpoint.command(watts)?;
        self.monitor.on_target_command(at, watts);
        self.setpoint
            .record_attempt(at, watts, AttemptOutcome::Acknowledged);
        self.setpoint.acknowledged();
        self.retry_due = None;
        self.control_ready = true;
        self.monitor.on_target_acknowledged(at, watts);
        Ok(())
    }

    /// Prepare a SIM → ERG switch (WKT-18, §8.8): the mode and the setpoint
    /// machine move to ERG at once — `machine` is the fresh one the domain
    /// switch rule answered (the new target at write 1, the fault stand and
    /// the retry ladder reset; operator answer 2026-12-27) — and the write goes
    /// out as a ticket. Answers the value the machine holds (the 20 % hold
    /// while paused) and its ticket; the outcome completes through
    /// [`Self::complete_target_write`].
    pub fn prepare_enter_erg(
        &mut self,
        target: Watt,
        at: Millis,
        machine: SetpointMachine,
    ) -> Result<(Watt, TargetTicket), AppError> {
        self.setpoint = machine;
        self.retry_due = None;
        self.mode = ControlMode::Erg;
        self.monitor.on_mode_switch(at);
        let written = if self.pause.is_paused() {
            stepped_down(target)
        } else {
            target
        };
        let write = self.setpoint.writes().max(1);
        let ticket = self.issue_ticket(written, at, write, false, false);
        Ok((written, ticket))
    }

    /// Install the mode and the fresh setpoint machine a mode switch leaves in
    /// force (WKT-18, §8.8; domain [`sb_domain::ModeSwitchEffect`]): the mode
    /// moves (ERG → SIM once the release is acknowledged, or a record-only
    /// switch in either direction), the machine is replaced and no pending
    /// retry time stands. A switch resets the setpoint fault and its backoff
    /// (operator answer 2026-12-27): the fault of the previous target is
    /// closed at `at`.
    pub fn apply_mode_switch(&mut self, mode: ControlMode, machine: SetpointMachine, at: Millis) {
        self.mode = mode;
        self.setpoint = machine;
        self.retry_due = None;
        self.monitor.on_mode_switch(at);
    }

    /// Start the ride in SIM (WKT-17, WKT-18): one release instead of a first
    /// ERG target; the first block's target stays on the machine as the
    /// displayed reference and nothing is enforced. A refused release leaves
    /// the setpoint machine untouched.
    pub fn start_in_sim(
        &mut self,
        trainer: &mut dyn TrainerPort,
        first_target: Watt,
    ) -> Result<(), AppError> {
        let mut next = self.setpoint.clone();
        next.command(first_target)?;
        next.release_to_sim();
        trainer.release()?;
        self.setpoint = next;
        self.retry_due = None;
        // The trainer answered the release: control permission is held and
        // the device answers (C2, §9.7), so a later refusal classifies
        // recoverable and runs the ladder.
        self.control_ready = true;
        self.mode = ControlMode::Sim;
        Ok(())
    }

    /// Start a free ride in SIM (WKT-26, BE-22; extended by the operator
    /// decision 2026-12-20): no plan and no target at start — one release
    /// makes the trainer follow simulation with a manual resistance instead of
    /// an ERG setpoint. The setpoint machine stays idle, so no `set_target` is
    /// made until the athlete switches the free ride to ERG and sets a manual
    /// watt target.
    pub fn start_free_sim(&mut self, trainer: &mut dyn TrainerPort) -> Result<(), AppError> {
        trainer.release()?;
        self.retry_due = None;
        self.control_ready = true;
        self.mode = ControlMode::Sim;
        Ok(())
    }

    /// Write the SIM gear (WKT-26, operator decision 2026-12-23) through the
    /// port. A read-only trainer refuses with its labelled reason before the
    /// port is called. The accepted value is the caller's to keep as the
    /// ride's displayed gear stat.
    pub fn set_gear(
        &mut self,
        trainer: &mut dyn TrainerPort,
        gear: GearLevel,
    ) -> Result<(), AppError> {
        if let Some(reason) = self.read_only_reason {
            return Err(PortError::Unsupported(reason).into());
        }
        trainer.set_gear(gear)?;
        self.control_ready = true;
        Ok(())
    }

    /// ERG → SIM (WKT-18, DEV-08, §8.8) with a control channel in force: one
    /// explicit release, the setpoint machine leaves `applied` for `idle`,
    /// the target is kept as the displayed reference and no further setpoint
    /// is written. The clock and the record are untouched. A failed release
    /// write on the connected trainer is an error and leaves the ride in ERG.
    pub fn release_to_sim(&mut self, trainer: &mut dyn TrainerPort) -> Result<(), AppError> {
        if self.mode == ControlMode::Sim {
            return Ok(());
        }
        trainer.release()?;
        self.enter_sim();
        Ok(())
    }

    /// ERG → SIM with **no control channel** (WKT-18, DEV-08, §8.8; DEV-01
    /// read-only trainer, DEV-05 no device): nothing on a trainer holds a
    /// setpoint, so there is nothing to release — the switch writes nothing
    /// to the port and is a pure mode change. The setpoint machine still
    /// leaves for `idle`, the target stays the displayed reference and the
    /// clock and the record are untouched. The caller decides this from the
    /// control channel in force ([`crate::SessionHost::set_control_mode`]);
    /// a connected control channel always goes through
    /// [`Self::release_to_sim`] so a real write fault is never swallowed.
    pub fn release_to_sim_without_control(&mut self) {
        if self.mode == ControlMode::Sim {
            return;
        }
        self.enter_sim();
    }

    fn enter_sim(&mut self) {
        self.setpoint.release_to_sim();
        self.retry_due = None;
        self.mode = ControlMode::Sim;
    }

    /// SIM → ERG on a record-only ride — a free ride (WKT-26, operator
    /// decision 2026-12-20) or a planned ride (WKT-18, §8.8; DEV-05 no device,
    /// DEV-01 read-only trainer): nothing can carry a setpoint, so the switch
    /// is a pure mode change that writes nothing to the port. The displayed
    /// target (the manual free-ride target or the plan's momentary target)
    /// lives on the host's session state (the snapshot's `target_w`), the
    /// setpoint machine stays `idle` and `enforcing` stays false — the same
    /// shape a record-only ERG ride has when it starts. The clock and the
    /// record are untouched.
    pub fn enter_erg_without_control(&mut self, _target: Watt) {
        if self.mode == ControlMode::Erg {
            return;
        }
        self.retry_due = None;
        self.mode = ControlMode::Erg;
    }

    /// SIM → ERG (WKT-18, §8.8): the target the plan calls for at this moment
    /// (resolved against the effective FTP in force, WKT-19) is written and
    /// held; the machine re-enters `requested` with it. On a free ride the
    /// target is its manual free-ride target instead (WKT-26, operator
    /// decision 2026-12-20) — the caller passes the watt value; this method
    /// does not care where it came from. While paused the ERG hold is the 20 %
    /// step-down and the full target returns on resume (LIVE-12). Returns the
    /// value written and what the write did.
    ///
    /// The switch itself is never retried as a mode change (§8.8): the ride
    /// is in ERG once this returns. A write that was not taken runs the
    /// ordinary §9.4 retry policy — the refusal lands in the attempt log, a
    /// transient refusal schedules the identical retry on `retry_due` and a
    /// permanent (or unrecoverable) refusal leaves the machine `warned` so
    /// the §9.7 notice follows on the next sync. A read-only or absent
    /// trainer never reaches this method: the caller takes the record-only
    /// switch instead ([`Self::enter_erg_without_control`], WKT-18, §8.8).
    pub fn enter_erg(
        &mut self,
        trainer: &mut dyn TrainerPort,
        target: Watt,
        at: Millis,
    ) -> Result<(Watt, TargetWriteOutcome), AppError> {
        let written = if self.pause.is_paused() {
            // `command` lifts the SIM diversion and sets the target; the
            // pause machinery then keeps the machine diverted until resume.
            // The diversion is committed before the attempt so the refusal
            // runs through the same fault path as any ERG write.
            let mut next = self.setpoint.clone();
            next.command(target)?;
            next.pause();
            self.setpoint = next;
            stepped_down(target)
        } else {
            self.setpoint.command(target)?;
            self.monitor.on_target_command(at, target);
            self.retry_due = None;
            target
        };
        self.mode = ControlMode::Erg;
        let outcome = self.attempt(trainer, written, at, false);
        Ok((written, outcome))
    }

    /// Write the ride's immutable header row once the ride is actually
    /// starting (after the first target was acknowledged — a refused first
    /// write leaves no ride record behind). The header carries the athlete
    /// snapshot, start mode and device list of BE-03.
    pub fn open_record(
        &mut self,
        log: &mut dyn RideLogPort,
        header: &RideHeader,
    ) -> Result<(), AppError> {
        if header.ride_id.as_str() != self.ride.ride().as_str() {
            return Err(sb_domain::DomainError::RideHeaderMismatch {
                expected: self.ride.ride().as_str().to_owned(),
                got: header.ride_id.as_str().to_owned(),
            }
            .into());
        }
        log.open_ride(header)?;
        Ok(())
    }

    /// Write the immutable header row **and** the executed plan snapshot of a
    /// planned ride in one transaction (BE-27 follow-up, BE-33, DATA-01,
    /// WKT-10): the stored record carries the snapshot whose checksum the
    /// header names, so a resumed ride can rebuild the executor and the
    /// summary reads its interval table from the record. The ride id must
    /// match this session's ride, like [`Self::open_record`].
    pub fn open_planned_record(
        &mut self,
        log: &mut dyn RideLogPort,
        header: &RideHeader,
        plan: &sb_domain::RidePlanSnapshot,
    ) -> Result<(), AppError> {
        if header.ride_id.as_str() != self.ride.ride().as_str() {
            return Err(sb_domain::DomainError::RideHeaderMismatch {
                expected: self.ride.ride().as_str().to_owned(),
                got: header.ride_id.as_str().to_owned(),
            }
            .into());
        }
        log.open_planned_ride(header, plan)?;
        Ok(())
    }

    /// Ride-relative time, frozen while paused (LIVE-12: pause freezes every
    /// remaining time). Uses only the monotonic clock, so an NTP step mid-ride
    /// cannot reorder samples.
    pub fn ride_time(&self, clock: &dyn ClockPort) -> Millis {
        if let Some((frozen, _)) = self.frozen_at {
            return frozen;
        }
        let elapsed = clock
            .monotonic_millis()
            .saturating_sub(self.started_at_mono);
        Millis::from_millis(
            self.time_base_ms
                .saturating_add(i64::try_from(elapsed).unwrap_or(i64::MAX)),
        )
    }

    pub fn setpoint(&self) -> &SetpointMachine {
        &self.setpoint
    }

    /// Whether the trainer is still answering control writes — C2's device
    /// half (§9.7), used to re-evaluate a notice's actionability.
    pub fn control_ready(&self) -> bool {
        self.control_ready
    }

    /// Every fault detection, clearing and automatic resolution of the ride,
    /// oldest first (ERG-02, ERG-03, ERG-04).
    pub fn fault_events(&self) -> &[FaultEvent] {
        self.monitor.events()
    }

    /// The fault whose condition is still open, if any.
    pub fn open_fault(&self) -> Option<Fault> {
        self.monitor.open_fault()
    }

    pub fn is_paused(&self) -> bool {
        self.pause.is_paused()
    }

    /// True through the 5 s resume lead-in, which is not workout time
    /// (LIVE-12): prompts stay suppressed until [`Self::tick`] clears it.
    pub fn in_lead_in(&self) -> bool {
        self.pause.in_lead_in()
    }

    /// Prompts (interval signals, notice tones) are suppressed while paused
    /// and through the lead-in.
    pub fn suppresses_prompts(&self) -> bool {
        self.pause.suppresses_prompts()
    }

    /// Milliseconds left in the resume lead-in on the monotonic clock, 0 when
    /// none runs (LIVE-12) — the live read model's `leadInRemainingMs`.
    pub fn lead_in_remaining_ms(&self, clock: &dyn ClockPort) -> i64 {
        self.pause
            .lead_in_remaining(Millis::from_millis(clock.monotonic_millis() as i64))
    }

    pub fn samples(&self) -> &[Sample] {
        self.ride.samples()
    }

    /// Every gap mark this ride has closed and stored, oldest first (BE-19,
    /// DEV-06, NFR-06). Empty while no source has been silent past twice its
    /// expected period.
    pub fn gaps(&self) -> &[RideGap] {
        &self.gap_records
    }

    /// True while the OS is reported to have suspended the stack (PLT-22,
    /// DEV-06): the gap marks being written carry `os_suspended` and the
    /// caller can state the suspended stack instead of showing stale values
    /// as live.
    pub fn stack_suspended(&self) -> bool {
        self.gaps.is_suspended()
    }

    /// The link of `device` was lost (DEV-07): its sources' gaps read
    /// `link_lost` until a sample of that device arrives again.
    pub fn note_link_lost(&mut self, device: &DeviceId) {
        self.gaps.note_link_lost(device);
    }

    /// The OS suspended the app or the BLE stack mid-ride (PLT-22, DEV-06):
    /// every source that has delivered is from now on in a gap caused by the
    /// suspended stack — `os_suspended`, until a sample arrives again.
    pub fn note_os_suspended(&mut self) {
        self.gaps.note_os_suspended();
    }

    /// The app is back in the foreground (PLT-22, DEV-06): later gaps take
    /// their cause from the link again; gaps opened while suspended keep
    /// their `os_suspended` cause until a sample closes them.
    pub fn note_os_resumed(&mut self) {
        self.gaps.note_os_resumed();
    }

    /// Close every gap still open at `at` (the ride end) and store it: a
    /// source that was silent when the ride finished has its gap recorded
    /// with the ride end as `end` (DEV-06, NFR-06).
    pub fn close_gaps(&mut self, log: &mut dyn RideLogPort, at: Millis) -> Result<(), AppError> {
        for gap in self.gaps.close_all(at) {
            log.append_gap(self.ride.ride(), &gap)?;
            self.gap_records.push(gap);
        }
        Ok(())
    }

    /// Resolve a plan target against the effective FTP and write it (WKT-19).
    pub fn apply_target(
        &mut self,
        trainer: &mut dyn TrainerPort,
        target: Target,
        effective_ftp: Watt,
        at: Millis,
    ) -> Result<SetpointState, AppError> {
        let watts = target.resolve(effective_ftp)?;
        self.write_target(trainer, watts, at)
    }

    /// Write an absolute target. The state machine decides what a refusal
    /// means; the port only reports it. Every attempt is recorded through the
    /// setpoint machine (ERG-01, ERG-04).
    ///
    /// The `requested` transition is computed on a candidate machine and
    /// committed only after the trainer acknowledged the write: a refused
    /// write leaves the previous target and state in place, so nothing is
    /// `requested` that the trainer never received. The refusal still lands in
    /// the attempt log for BE-20.
    pub fn write_target(
        &mut self,
        trainer: &mut dyn TrainerPort,
        watts: Watt,
        at: Millis,
    ) -> Result<SetpointState, AppError> {
        if let Some(reason) = self.read_only_reason {
            // DEV-01, PLT-12: the device in hand said it is read-only at
            // connect. Refuse with the labelled reason before any write.
            return Err(PortError::Unsupported(reason).into());
        }
        let mut next = self.setpoint.clone();
        next.command(watts)?;
        self.monitor.on_target_command(at, watts);
        // An acknowledged write is not an application (§9.2); `settled_in_band`
        // is fed by the detection loop once the settling window has passed.
        match trainer.set_target(watts) {
            Ok(_) => {
                next.record_attempt(at, watts, AttemptOutcome::Acknowledged);
                next.acknowledged();
                self.setpoint = next;
                self.retry_due = None;
                self.control_ready = true;
                self.monitor.on_target_acknowledged(at, watts);
                Ok(self.setpoint.state())
            }
            Err(error) => {
                self.setpoint
                    .record_attempt(at, watts, refusal_outcome(&error));
                if is_link_error(&error) {
                    self.control_ready = false;
                }
                Err(error.into())
            }
        }
    }

    /// Prepare a new target intent (review #280, B4/C1): the target is the
    /// driver's intent, recorded in the setpoint machine at once (state
    /// `requested`, ladder reset, monitor told) and the port call is made
    /// outside the session owner. The answer carries the ticket the outcome is
    /// completed with; `None` on a read-only trainer (no write is made).
    pub fn prepare_target_intent(
        &mut self,
        watts: Watt,
        at: Millis,
    ) -> Result<Option<TargetTicket>, AppError> {
        if self.read_only_reason.is_some() {
            return Ok(None);
        }
        self.setpoint.command(watts)?;
        self.monitor.on_target_command(at, watts);
        self.retry_due = None;
        let write = self.setpoint.writes().max(1);
        Ok(Some(self.issue_ticket(watts, at, write, false, false)))
    }

    /// Prepare the 20 % pause hold as a ticket (review #280, C2): the pause
    /// state, the frozen clock and the setpoint diversion are committed at
    /// once, the step-down write goes out as a ticket. A frozen pause (or a
    /// ride with no target in force) answers no ticket.
    pub fn prepare_pause(
        &mut self,
        clock: &dyn ClockPort,
    ) -> Result<(Watt, Option<TargetTicket>), AppError> {
        if self.read_only_reason.is_some() {
            let paused = self.pause.on_pause(Watt::saturating(0));
            if self.frozen_at.is_none() {
                let frozen = self.ride_time(clock);
                self.frozen_at = Some((frozen, clock.monotonic_millis()));
            }
            return Ok((paused.applied, None));
        }
        let Some(current) = self.setpoint.target() else {
            let paused = self.pause.on_pause(Watt::saturating(0));
            if self.frozen_at.is_none() {
                let frozen = self.ride_time(clock);
                self.frozen_at = Some((frozen, clock.monotonic_millis()));
            }
            return Ok((paused.applied, None));
        };
        let mut pause = self.pause.clone();
        let paused = pause.on_pause(current);
        let mut ticket = None;
        if self.mode == ControlMode::Erg {
            let mut setpoint = self.setpoint.clone();
            setpoint.pause();
            let at = self.ride_time(clock);
            let write = setpoint.writes().max(1);
            self.setpoint = setpoint;
            ticket = Some(self.issue_ticket(paused.applied, at, write, false, true));
        }
        if self.frozen_at.is_none() {
            let frozen = self.ride_time(clock);
            self.frozen_at = Some((frozen, clock.monotonic_millis()));
        }
        self.pause = pause;
        Ok((paused.applied, ticket))
    }

    /// Prepare the resume as a ticket (review #280, C2): the pause ends and
    /// the 5 s lead-in starts at once, the full target goes out as a ticket.
    /// No ticket on a read-only trainer, in SIM or with no target in force.
    pub fn prepare_resume(
        &mut self,
        clock: &dyn ClockPort,
    ) -> Result<(Resume, Option<TargetTicket>), AppError> {
        let now = clock.monotonic_millis();
        let mut pause = self.pause.clone();
        let resume = pause.on_resume(Millis::from_millis(now as i64))?;
        if self.read_only_reason.is_some()
            || self.mode != ControlMode::Erg
            || self.setpoint.target().is_none()
        {
            self.pause = pause;
            return Ok((resume, None));
        }
        self.setpoint.resume()?;
        let at = self.ride_time(clock);
        self.monitor.on_target_command(at, resume.target);
        self.retry_due = None;
        let write = self.setpoint.writes().max(1);
        let ticket = self.issue_ticket(resume.target, at, write, false, false);
        self.pause = pause;
        Ok((resume, Some(ticket)))
    }

    /// Re-price the paused ride's resume target (WKT-16, operator rule
    /// 2026-12-27): the trainer keeps the 20 % hold, resume restores the new
    /// full target.
    pub fn reprice_pause_target(&mut self, target: Watt) {
        self.pause.reprice_resume_target(target);
    }

    /// Prepare the ladder's next retry write as a ticket (review #280, B4):
    /// `None` while no retry is due or the machine is not retrying. The retry
    /// target is written identically (§9.4) and the ladder number of the
    /// attempt is carried on the ticket.
    pub fn prepare_retry(&mut self, at: Millis) -> Option<TargetTicket> {
        if self.read_only_reason.is_some() {
            return None;
        }
        let due = self.retry_due?;
        if at < due {
            return None;
        }
        if !matches!(
            self.setpoint.state(),
            SetpointState::Retrying | SetpointState::Advisory
        ) {
            self.retry_due = None;
            return None;
        }
        let target = self.setpoint.target()?;
        self.retry_due = None;
        let write = self.setpoint.writes().max(1);
        Some(self.issue_ticket(target, at, write, true, false))
    }

    /// Apply the outcome of a ticket to the setpoint machine (review #280,
    /// C1–C3): the single place a write outcome — acknowledgement, transient
    /// refusal (ladder + backoff) or permanent refusal (`warned`) — reaches
    /// the state. A ticket superseded by a newer intent is still logged but
    /// no longer drives the current target's state.
    pub fn complete_target_write(
        &mut self,
        ticket: TargetTicket,
        outcome: Result<Ack, PortError>,
        at: Millis,
    ) -> TargetWriteOutcome {
        let current = ticket.id == self.current_ticket;
        let write = ticket.write.max(1);
        if ticket.hold {
            // The pause hold: a refusal is logged and the retry clock stands
            // still while paused (§9.2 rule 2) — the resume writes the full
            // target, never a retry of the hold.
            return match outcome {
                Ok(_) => {
                    self.setpoint.record_attempt_numbered(
                        at,
                        ticket.target,
                        write,
                        AttemptOutcome::Acknowledged,
                    );
                    self.control_ready = true;
                    self.monitor.on_target_acknowledged(at, ticket.target);
                    TargetWriteOutcome::Acknowledged
                }
                Err(error) => {
                    self.setpoint.record_attempt_numbered(
                        at,
                        ticket.target,
                        write,
                        refusal_outcome(&error),
                    );
                    if is_link_error(&error) {
                        self.control_ready = false;
                    }
                    TargetWriteOutcome::Refused
                }
            };
        }
        match outcome {
            Ok(_) => {
                self.setpoint.record_attempt_numbered(
                    at,
                    ticket.target,
                    write,
                    AttemptOutcome::Acknowledged,
                );
                self.control_ready = true;
                self.monitor.on_target_acknowledged(at, ticket.target);
                if !current {
                    return TargetWriteOutcome::Acknowledged;
                }
                if ticket.is_retry {
                    if self.monitor.open_fault().is_some() {
                        self.setpoint.retry_acknowledged();
                    } else {
                        self.setpoint.retry_succeeded();
                    }
                } else {
                    self.setpoint.acknowledged();
                }
                TargetWriteOutcome::Acknowledged
            }
            Err(error) => {
                self.setpoint.record_attempt_numbered(
                    at,
                    ticket.target,
                    write,
                    refusal_outcome(&error),
                );
                if is_link_error(&error) {
                    self.control_ready = false;
                }
                if !current {
                    // A newer intent was prepared while this write was in
                    // flight: its own outcome owns the ladder.
                    return TargetWriteOutcome::Refused;
                }
                let fault = fault_for(&error);
                let recoverable = self.control_ready && fault.class() == FaultClass::Transient;
                let delay = self.setpoint.fault(fault, recoverable);
                if matches!(
                    self.setpoint.state(),
                    SetpointState::Advisory | SetpointState::Warned
                ) {
                    self.monitor
                        .note_fault(at, fault, ticket.target, None, self.control_ready);
                }
                if let Some(delay) = delay {
                    let next_retry_at = at.saturating_add(delay.as_millis() as i64);
                    self.retry_due = Some(next_retry_at);
                    TargetWriteOutcome::Retrying { next_retry_at }
                } else {
                    self.retry_due = None;
                    TargetWriteOutcome::Refused
                }
            }
        }
    }

    /// The target the reconnect re-applies after control is back (DEV-07,
    /// ERG-03 §9.8 step 3): the setpoint target in ERG (the 20 % hold while
    /// paused), `None` in SIM, on a read-only trainer or with no target.
    pub fn reconnect_reapply_target(&self) -> Option<Watt> {
        if self.read_only_reason.is_some() || self.mode != ControlMode::Erg {
            return None;
        }
        let target = self.setpoint.target()?;
        Some(if self.pause.is_paused() {
            stepped_down(target)
        } else {
            target
        })
    }

    /// Record the outcome of the reconnect's target re-application (DEV-07,
    /// ERG-03): the same effects `reapply_after_reconnect` applies once the
    /// port write is made outside the session owner.
    pub fn complete_reapply(
        &mut self,
        write: Option<Watt>,
        outcome: Option<Result<Ack, PortError>>,
        at: Millis,
    ) -> Result<Option<Watt>, AppError> {
        if self.read_only_reason.is_some() {
            return Ok(None);
        }
        if self.mode != ControlMode::Erg {
            // SIM holds no setpoint; a reconnected trainer only streams again.
            self.control_ready = true;
            return Ok(None);
        }
        let Some(target) = write else {
            return Ok(None);
        };
        match outcome {
            Some(Ok(_)) => {
                self.setpoint
                    .record_attempt(at, target, AttemptOutcome::Acknowledged);
                self.setpoint.reconnected_acknowledged();
                self.control_ready = true;
                self.retry_due = None;
                self.monitor.on_target_acknowledged(at, target);
                Ok(Some(target))
            }
            Some(Err(error)) => {
                self.setpoint
                    .record_attempt(at, target, refusal_outcome(&error));
                if is_link_error(&error) {
                    self.control_ready = false;
                }
                Err(error.into())
            }
            // No write was made (e.g. the link answered but control was not
            // reacquired): keep the machine as it is.
            None => Ok(None),
        }
    }

    fn issue_ticket(
        &mut self,
        target: Watt,
        at: Millis,
        write: u8,
        is_retry: bool,
        hold: bool,
    ) -> TargetTicket {
        self.next_ticket += 1;
        self.current_ticket = self.next_ticket;
        TargetTicket {
            id: self.next_ticket,
            target,
            at,
            write,
            is_retry,
            hold,
        }
    }

    /// Mark the port as answering control writes (a resistance write accepted
    /// outside the session owner).
    pub fn note_control_ready(&mut self) {
        self.control_ready = true;
    }

    /// Cancel a pending retry and put `previous` back as the target in force.
    /// Used when a direct command (a scale step or `Next`) was refused and the
    /// caller reverted its change: the refusal stays in the attempt log, but
    /// the failed target is no longer pending.
    pub fn restore_target_after_refusal(&mut self, previous: Watt) {
        self.retry_due = None;
        let _ = self.setpoint.command(previous);
    }

    /// When the next retry write of the pending target is due on the domain
    /// (ride) clock, if a transient refusal is waiting for its backoff.
    pub fn retry_due(&self) -> Option<Millis> {
        self.retry_due
    }

    /// The target the setpoint machine is enforcing or trying to enforce;
    /// after a transient refusal this is the pending target the retry
    /// re-writes identically (§9.4).
    pub fn pending_target(&self) -> Option<Watt> {
        self.setpoint.target()
    }

    /// Attempt one resolved target on the executor's behalf (WKT-11, ERG-01).
    ///
    /// Unlike [`Self::write_target`] a refusal is not an error of the ride:
    /// the failed write is recorded in the setpoint log, the previous target
    /// stays in force and the retry ladder owns the next attempt. Returns what
    /// the machine did so the caller can keep its `last_written` honest.
    pub fn execute_target(
        &mut self,
        trainer: &mut dyn TrainerPort,
        watts: Watt,
        at: Millis,
    ) -> TargetWriteOutcome {
        if self.read_only_reason.is_some() {
            return TargetWriteOutcome::Refused;
        }
        if self.setpoint.command(watts).is_err() {
            return TargetWriteOutcome::Refused;
        }
        self.retry_due = None;
        self.monitor.on_target_command(at, watts);
        self.attempt(trainer, watts, at, false)
    }

    /// Re-write the pending target when its backoff has elapsed (ERG-01,
    /// §9.4). `None` when no retry is due yet or the machine is not retrying.
    pub fn retry_if_due(
        &mut self,
        trainer: &mut dyn TrainerPort,
        at: Millis,
    ) -> Option<TargetWriteOutcome> {
        if self.read_only_reason.is_some() {
            return None;
        }
        let due = self.retry_due?;
        if at < due {
            return None;
        }
        if !matches!(
            self.setpoint.state(),
            SetpointState::Retrying | SetpointState::Advisory
        ) {
            self.retry_due = None;
            return None;
        }
        let target = self.setpoint.target()?;
        self.retry_due = None;
        Some(self.attempt(trainer, target, at, true))
    }

    /// Re-apply the last target after a reconnect (DEV-07, ERG-03 §9.8 step
    /// 3): called once FTMS control was re-acquired on the reconnected link.
    ///
    /// In ERG the target the setpoint machine holds is written again — the 20 %
    /// pause hold while paused, never resuming the ride — and acknowledged on
    /// the fault monitor as the system re-application, so the open `link_lost`
    /// fault resolves after 5 s in the band. In SIM the target is a displayed
    /// reference only (no write); a read-only trainer takes no setpoint. The
    /// attempt is recorded in the setpoint log for BE-20 like every write.
    pub fn reapply_after_reconnect(
        &mut self,
        trainer: &mut dyn TrainerPort,
        at: Millis,
    ) -> Result<Option<Watt>, AppError> {
        if self.read_only_reason.is_some() {
            return Ok(None);
        }
        let Some(target) = self.setpoint.target() else {
            return Ok(None);
        };
        if self.mode != ControlMode::Erg {
            // SIM holds no setpoint; a reconnected trainer only streams again.
            self.control_ready = true;
            return Ok(None);
        }
        let write = if self.pause.is_paused() {
            stepped_down(target)
        } else {
            target
        };
        match trainer.set_target(write) {
            Ok(_) => {
                self.setpoint
                    .record_attempt(at, write, AttemptOutcome::Acknowledged);
                self.setpoint.reconnected_acknowledged();
                self.control_ready = true;
                self.retry_due = None;
                self.monitor.on_target_acknowledged(at, write);
                Ok(Some(write))
            }
            Err(error) => {
                self.setpoint
                    .record_attempt(at, write, refusal_outcome(&error));
                if is_link_error(&error) {
                    self.control_ready = false;
                }
                Err(error.into())
            }
        }
    }

    /// One write attempt through the port, recorded through the setpoint
    /// machine. The attempt is logged before the machine advances so its
    /// `write` number is the attempt that was actually made (1 = initial).
    fn attempt(
        &mut self,
        trainer: &mut dyn TrainerPort,
        target: Watt,
        at: Millis,
        is_retry: bool,
    ) -> TargetWriteOutcome {
        match trainer.set_target(target) {
            Ok(_) => {
                self.setpoint
                    .record_attempt(at, target, AttemptOutcome::Acknowledged);
                if is_retry {
                    // While a detection fault is open, an acknowledged retry is
                    // only a re-application waiting for the band; otherwise the
                    // write refusal was the fault and a retry repairs silently
                    // (ERG-01).
                    if self.monitor.open_fault().is_some() {
                        self.setpoint.retry_acknowledged();
                    } else {
                        self.setpoint.retry_succeeded();
                    }
                } else {
                    self.setpoint.acknowledged();
                }
                self.control_ready = true;
                self.monitor.on_target_acknowledged(at, target);
                TargetWriteOutcome::Acknowledged
            }
            Err(error) => {
                self.setpoint
                    .record_attempt(at, target, refusal_outcome(&error));
                if is_link_error(&error) {
                    self.control_ready = false;
                }
                let fault = fault_for(&error);
                let recoverable = self.control_ready && fault.class() == FaultClass::Transient;
                let delay = self.setpoint.fault(fault, recoverable);
                if matches!(
                    self.setpoint.state(),
                    SetpointState::Advisory | SetpointState::Warned
                ) {
                    self.monitor
                        .note_fault(at, fault, target, None, self.control_ready);
                }
                if let Some(delay) = delay {
                    let next_retry_at = at.saturating_add(delay.as_millis() as i64);
                    self.retry_due = Some(next_retry_at);
                    TargetWriteOutcome::Retrying { next_retry_at }
                } else {
                    self.retry_due = None;
                    TargetWriteOutcome::Refused
                }
            }
        }
    }

    /// Pause: step the target to 20 %, freeze the clock, suppress prompts.
    /// Returns the value actually written, which is what the UI shows.
    ///
    /// In SIM no setpoint is written (WKT-18, §8.8): the clock freezes and
    /// prompts are suppressed, the trainer keeps following simulated
    /// resistance. The returned figure is the ERG step-down the ride would
    /// apply, not a write.
    ///
    /// The pause state, the frozen clock and the setpoint diversion are
    /// committed only once the trainer took the step-down: a refused write
    /// leaves the ride running, unfrozen and un-diverted.
    pub fn pause(
        &mut self,
        trainer: &mut dyn TrainerPort,
        clock: &dyn ClockPort,
    ) -> Result<Watt, AppError> {
        if self.read_only_reason.is_some() {
            // Record-only ride (DEV-01): the clock freezes and prompts are
            // suppressed, but no setpoint is written.
            let paused = self.pause.on_pause(Watt::saturating(0));
            if self.frozen_at.is_none() {
                let frozen = self.ride_time(clock);
                self.frozen_at = Some((frozen, clock.monotonic_millis()));
            }
            return Ok(paused.applied);
        }
        let Some(current) = self.setpoint.target() else {
            // No target in force at all — a free ride in SIM (WKT-26) or a
            // resumed recording continuation after a restart (BE-27): the
            // clock freezes and prompts are suppressed with nothing to step
            // down and nothing to write.
            let paused = self.pause.on_pause(Watt::saturating(0));
            if self.frozen_at.is_none() {
                let frozen = self.ride_time(clock);
                self.frozen_at = Some((frozen, clock.monotonic_millis()));
            }
            return Ok(paused.applied);
        };
        let mut pause = self.pause.clone();
        let paused = pause.on_pause(current);
        let mut setpoint = self.setpoint.clone();
        if self.mode == ControlMode::Erg {
            setpoint.pause();
            let at = self.ride_time(clock);
            match trainer.set_target(paused.applied) {
                Ok(_) => {
                    setpoint.record_attempt(at, paused.applied, AttemptOutcome::Acknowledged);
                    self.control_ready = true;
                    self.monitor.on_target_acknowledged(at, paused.applied);
                }
                Err(error) => {
                    self.setpoint
                        .record_attempt(at, paused.applied, refusal_outcome(&error));
                    if is_link_error(&error) {
                        self.control_ready = false;
                    }
                    return Err(error.into());
                }
            }
        }
        if self.frozen_at.is_none() {
            let frozen = self.ride_time(clock);
            self.frozen_at = Some((frozen, clock.monotonic_millis()));
        }
        self.setpoint = setpoint;
        self.pause = pause;
        Ok(paused.applied)
    }

    /// Resume: restore the full target immediately, record the resume at
    /// `Continue` and start the 5 s lead-in on the monotonic clock.
    ///
    /// The lead-in is not workout time (LIVE-12, 2026-12-13): the ride clock
    /// stays frozen at the value the pause stopped it at, so the resumed
    /// interval keeps the time the pause froze and no block boundary moves.
    /// The origin is shifted only when [`Self::tick`] reports
    /// [`PauseEvent::LeadInComplete`]. In SIM the lead-in runs with no write.
    ///
    /// The lead-in and the setpoint resume are committed only once the
    /// trainer took the full target: a refused write leaves the ride paused
    /// with no lead-in running.
    pub fn resume(
        &mut self,
        trainer: &mut dyn TrainerPort,
        clock: &dyn ClockPort,
    ) -> Result<Resume, AppError> {
        let now = clock.monotonic_millis();
        let mut pause = self.pause.clone();
        let resume = pause.on_resume(Millis::from_millis(now as i64))?;
        if self.read_only_reason.is_some()
            || self.mode != ControlMode::Erg
            || self.setpoint.target().is_none()
        {
            // Record-only, SIM or a resumed continuation with no target in
            // force (BE-27): the lead-in starts on the monotonic clock and no
            // setpoint is written.
            self.pause = pause;
            return Ok(resume);
        }
        let mut setpoint = self.setpoint.clone();
        setpoint.resume()?;
        let at = self.ride_time(clock);
        self.monitor.on_target_command(at, resume.target);
        match trainer.set_target(resume.target) {
            Ok(_) => {
                setpoint.record_attempt(at, resume.target, AttemptOutcome::Acknowledged);
                self.control_ready = true;
                self.monitor.on_target_acknowledged(at, resume.target);
            }
            Err(error) => {
                self.setpoint
                    .record_attempt(at, resume.target, refusal_outcome(&error));
                if is_link_error(&error) {
                    self.control_ready = false;
                }
                return Err(error.into());
            }
        }
        self.setpoint = setpoint;
        self.pause = pause;
        self.retry_due = None;
        Ok(resume)
    }

    /// Advance the lead-in on the monotonic clock; returns the event so the
    /// shell can re-enable tones.
    ///
    /// `Pause::tick` never sees ride time: that is frozen until the clear. On
    /// the clear the origin moves by the paused span (pause start → clear),
    /// which includes the lead-in and writes it as part of the paused span.
    pub fn tick(&mut self, clock: &dyn ClockPort) -> Option<PauseEvent> {
        let now = clock.monotonic_millis();
        let event = self.pause.tick(Millis::from_millis(now as i64));
        if event == Some(PauseEvent::LeadInComplete)
            && let Some((_, paused_at_mono)) = self.frozen_at.take()
        {
            self.started_at_mono = self
                .started_at_mono
                .saturating_add(now.saturating_sub(paused_at_mono));
        }
        // DEV-06, NFR-06: a source that has delivered nothing for twice its
        // expected period is in a declared gap from its last sample on. The
        // gap is recorded when a sample closes it (pump) or the ride ends.
        let ride_now = self.ride_time(clock);
        self.gaps.advance(ride_now);
        event
    }

    /// Drain up to `max` readings and commit them as **one** durable batch.
    ///
    /// This is the unit-of-work boundary in practice: the caller ticks at 1 Hz
    /// and every tick that produced samples is exactly one transaction, so
    /// NFR-02's "at most one second lost" holds by construction.
    pub fn pump(
        &mut self,
        trainer: &mut dyn TrainerPort,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
        max: usize,
    ) -> Result<usize, AppError> {
        let mut batch = Vec::new();
        let mut closed_gaps: Vec<RideGap> = Vec::new();
        for _ in 0..max {
            let tick = match trainer.poll_sample(DEFAULT_POLL_WAIT) {
                Ok(Some(tick)) => tick,
                Ok(None) => break,
                Err(error) => {
                    let at = self.ride_time(clock);
                    if is_link_error(&error) {
                        self.control_ready = false;
                    }
                    let fault = fault_for(&error);
                    let target = self
                        .setpoint
                        .target()
                        .unwrap_or_else(|| Watt::saturating(0));
                    if self
                        .monitor
                        .note_fault(at, fault, target, None, self.control_ready)
                        .is_some()
                    {
                        let recoverable =
                            self.control_ready && fault.class() == FaultClass::Transient;
                        self.setpoint.fault(fault, recoverable);
                        self.retry_due = None;
                    }
                    return Err(error.into());
                }
            };
            let seq = self.ride.last_seq() + batch.len() as u64 + 1;
            // The port delivers the reading before the ride assigns its
            // ride-relative time; that time is the possibly frozen clock, so
            // samples after a lead-in start at the clear, not at the tap.
            let at = self.ride_time(clock);
            // DEV-06, NFR-06: a sample that ends a silence past twice the
            // source's expected period closes its gap — a mark beside the
            // samples, never an interpolated row between them.
            if let Some(gap) = self.gaps.observe(&tick.source, at) {
                closed_gaps.push(gap);
            }
            batch.push(Sample {
                seq,
                at,
                source: tick.source,
                power: tick.power,
                cadence_rpm: tick.cadence_rpm,
                heart_rate_bpm: tick.heart_rate_bpm,
                // A speed sensor's reading is a sample like any other; the
                // port already labels it `SourceId(device, Metric::Speed)`
                // (DEV-02, DATA-01, ADR-0009).
                speed_kmh: tick.speed_kmh,
            });
        }
        if batch.is_empty() {
            return Ok(0);
        }
        log.append(self.ride.ride(), &batch)?;
        for sample in &batch {
            self.ride.append(sample.clone())?;
            if let Some(power) = sample.power {
                self.monitor.observe_sample(PowerSample {
                    at: sample.at,
                    power,
                    cadence_rpm: sample.cadence_rpm,
                });
            }
        }
        for gap in closed_gaps {
            log.append_gap(self.ride.ride(), &gap)?;
            self.gap_records.push(gap);
        }
        Ok(batch.len())
    }

    /// Run the ERG-02 detection rules and the ERG-03 resolution tracker at the
    /// newest pumped sample (BE-10). A fired rule drives the setpoint machine's
    /// ladder (transient) or warning state (permanent / C2 false); a resolved
    /// fault closes the notice automatically without touching pause or mode.
    pub(crate) fn evaluate_faults(&mut self, ctx: &FaultContext) -> FaultUpdate {
        let ctx = FaultContext {
            device_ready: self.control_ready,
            paused: self.is_paused(),
            ..*ctx
        };
        let update = self.monitor.evaluate(&ctx);
        if update.settled_in_band && self.setpoint.state() == SetpointState::Requested {
            self.setpoint.settled_in_band();
        }
        if let Some(detection) = update.fault {
            let recoverable = ctx.device_ready && detection.class == FaultClass::Transient;
            match self.setpoint.fault(detection.fault, recoverable) {
                Some(delay) => {
                    self.retry_due = Some(detection.at.saturating_add(delay.as_millis() as i64));
                }
                None => self.retry_due = None,
            }
        }
        if update.resolved.is_some() {
            self.setpoint.auto_acknowledge();
            self.retry_due = None;
        }
        update
    }

    /// End the ride: finalise once, close the setpoint machine, leave the
    /// trainer at the resistance it ended in (WKT-22 — no release, no cooldown).
    pub fn finish(&mut self, log: &mut dyn RideLogPort) -> Result<sb_ports::Finalised, AppError> {
        self.retry_due = None;
        self.setpoint.close();
        self.ride.finalise()?;
        Ok(log.finalise(self.ride.ride())?)
    }
}

/// One ride with its ports borrowed for a scope: [`RideCore`] plus the trainer,
/// the log and the clock. This is the W1 slice object the slice tests and the
/// borrowed flow call; the session host keeps the core and borrows the ports
/// per call.
pub struct RideSession<'a> {
    core: RideCore,
    trainer: &'a mut dyn TrainerPort,
    log: &'a mut dyn RideLogPort,
    clock: &'a dyn ClockPort,
}

impl<'a> RideSession<'a> {
    /// Open a ride. The id is minted by the caller from a device id and the
    /// clock port, because minting one is not a domain concern.
    pub fn open(
        trainer: &'a mut dyn TrainerPort,
        log: &'a mut dyn RideLogPort,
        clock: &'a dyn ClockPort,
        ride: RideId,
    ) -> Self {
        Self {
            core: RideCore::open(clock, ride),
            trainer,
            log,
            clock,
        }
    }

    pub fn ride(&self) -> &RideId {
        self.core.ride()
    }

    /// Write the ride's immutable header row (see [`RideCore::open_record`]).
    pub fn open_record(&mut self, header: &RideHeader) -> Result<(), AppError> {
        self.core.open_record(self.log, header)
    }

    /// Write the ride's immutable header row and its executed plan snapshot in
    /// one transaction (see [`RideCore::open_planned_record`]).
    pub fn open_planned_record(
        &mut self,
        header: &RideHeader,
        plan: &sb_domain::RidePlanSnapshot,
    ) -> Result<(), AppError> {
        self.core.open_planned_record(self.log, header, plan)
    }

    /// Ride-relative time, frozen while paused (LIVE-12).
    pub fn ride_time(&self) -> Millis {
        self.core.ride_time(self.clock)
    }

    pub fn setpoint(&self) -> &SetpointMachine {
        self.core.setpoint()
    }

    pub fn is_paused(&self) -> bool {
        self.core.is_paused()
    }

    /// True through the 5 s resume lead-in (LIVE-12).
    pub fn in_lead_in(&self) -> bool {
        self.core.in_lead_in()
    }

    /// Prompts are suppressed while paused and through the lead-in.
    pub fn suppresses_prompts(&self) -> bool {
        self.core.suppresses_prompts()
    }

    pub fn samples(&self) -> &[Sample] {
        self.core.samples()
    }

    /// Every gap mark of this ride, oldest first (see [`RideCore::gaps`]).
    pub fn gaps(&self) -> &[RideGap] {
        self.core.gaps()
    }

    /// Resolve a plan target against the effective FTP and write it (WKT-19).
    pub fn apply_target(
        &mut self,
        target: Target,
        effective_ftp: Watt,
    ) -> Result<SetpointState, AppError> {
        let at = self.ride_time();
        self.core
            .apply_target(self.trainer, target, effective_ftp, at)
    }

    /// Write an absolute target (see [`RideCore::write_target`]).
    pub fn write_target(&mut self, watts: Watt) -> Result<SetpointState, AppError> {
        let at = self.ride_time();
        self.core.write_target(self.trainer, watts, at)
    }

    /// Pause: 20 % of the current target, the clock frozen (LIVE-12).
    pub fn pause(&mut self) -> Result<Watt, AppError> {
        self.core.pause(self.trainer, self.clock)
    }

    /// Resume: the full target immediately and the 5 s lead-in (LIVE-12).
    pub fn resume(&mut self) -> Result<Resume, AppError> {
        self.core.resume(self.trainer, self.clock)
    }

    /// Advance the lead-in on the monotonic clock.
    pub fn tick(&mut self) -> Option<PauseEvent> {
        self.core.tick(self.clock)
    }

    /// Drain up to `max` readings into one durable batch (NFR-02).
    pub fn pump(&mut self, max: usize) -> Result<usize, AppError> {
        self.core.pump(self.trainer, self.log, self.clock, max)
    }

    /// End the ride: close any gap still open at the ride end, then finalise
    /// once (DATA-02, WKT-22).
    pub fn finish(&mut self) -> Result<sb_ports::Finalised, AppError> {
        let at = self.ride_time();
        self.core.close_gaps(self.log, at)?;
        self.core.finish(self.log)
    }
}
