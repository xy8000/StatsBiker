//! The ERG setpoint state machine (§9.2, ERG-01…ERG-03).
//!
//! Eight states, one target in flight, a bounded silent retry ladder. The
//! machine decides *when* a write is due and *what* the athlete is told; it
//! never performs the write — that is the trainer port, driven by the use case.
//! Keeping it here is what lets the ladder and the notice transitions be tested
//! with no trainer and no timer.

use std::time::Duration;

use crate::error::DomainError;
use crate::ride::Millis;
use crate::workout::Watt;

/// §9.2. `advisory` and `warned` are the same fault at two actionabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetpointState {
    Idle,
    Requested,
    Applied,
    Drift,
    Retrying,
    Advisory,
    Warned,
    Diverted,
    Resolved,
}

/// The two withdrawals a fault offers (§9.7). Neither ends the ride.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Diverted {
    Paused,
    Sim,
}

/// §9.3 fault codes, with the class that decides whether a retry is allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fault {
    Deviation,
    NoResponse,
    WriteTimeout,
    OperationFailed,
    LinkLost,
    Unsupported,
    InvalidParameter,
    NotPermitted,
    DeviceFault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaultClass {
    Transient,
    Permanent,
}

impl Fault {
    /// The fault code of the §9.3 table.
    pub fn as_str(self) -> &'static str {
        match self {
            Fault::Deviation => "deviation",
            Fault::NoResponse => "no_response",
            Fault::WriteTimeout => "write_timeout",
            Fault::OperationFailed => "operation_failed",
            Fault::LinkLost => "link_lost",
            Fault::Unsupported => "unsupported",
            Fault::InvalidParameter => "invalid_parameter",
            Fault::NotPermitted => "not_permitted",
            Fault::DeviceFault => "device_fault",
        }
    }

    /// §9.3 table. The class is a property of the fault, not of the moment.
    pub fn class(self) -> FaultClass {
        match self {
            Fault::Deviation
            | Fault::NoResponse
            | Fault::WriteTimeout
            | Fault::OperationFailed
            | Fault::LinkLost => FaultClass::Transient,
            Fault::Unsupported
            | Fault::InvalidParameter
            | Fault::NotPermitted
            | Fault::DeviceFault => FaultClass::Permanent,
        }
    }
}

/// The floor of the ERG tolerance band (ERG-02, §9.3): 10 W.
pub const ERG_TOLERANCE_FLOOR_W: u16 = 10;
/// The share of the target the ERG tolerance band covers (ERG-02, §9.3): 5 %.
pub const ERG_TOLERANCE_PERCENT: u32 = 5;

/// The ERG tolerance band half-width `B = max(10 W, 5 % of target)` of a
/// target in watts (ERG-02, §9.3, LIVE-01).
///
/// This is the one rule behind both the D1 steady-deviation fault decision and
/// the LIVE-01 gauge's success band, so the gauge and the notice cannot
/// disagree. The 5 % share is taken in whole watts, rounded half-up like every
/// other watt figure in the domain; the 10 W floor wins whenever the share is
/// below it (100 W → 10 W, 200 W → 10 W, 250 W → 13 W).
pub fn erg_tolerance(target: Watt) -> Watt {
    let share = (u32::from(target.value()) * ERG_TOLERANCE_PERCENT + 50) / 100;
    Watt::saturating(u16::try_from(share.max(u32::from(ERG_TOLERANCE_FLOOR_W))).unwrap_or(u16::MAX))
}

/// §9.4: six writes per target — the initial write plus five retries — doubling
/// from 0.5 s and capped at 15 s.
pub const MAX_WRITES_PER_TARGET: u8 = 6;
pub const INITIAL_BACKOFF: Duration = Duration::from_millis(500);
pub const BACKOFF_CAP: Duration = Duration::from_secs(15);

/// Delay before retry number `retry` (1-based, §9.4): 1 → 0.5 s, 2 → 1 s,
/// 3 → 2 s, 4 → 4 s, 5 → 8 s, and every further retry at the 15 s cap.
pub fn retry_delay(retry: u8) -> Duration {
    if retry == 0 {
        return Duration::ZERO;
    }
    if retry >= MAX_WRITES_PER_TARGET {
        return BACKOFF_CAP;
    }
    let doublings = u32::from(retry - 1);
    let delay = INITIAL_BACKOFF.saturating_mul(1u32 << doublings.min(4));
    delay.min(BACKOFF_CAP)
}

#[derive(Debug, Clone)]
pub struct SetpointMachine {
    state: SetpointState,
    target: Option<Watt>,
    /// Writes issued for the current target, initial write included.
    writes: u8,
    diverted: Option<Diverted>,
    /// Every write attempt of this ride, in order (ERG-01, ERG-04). The
    /// connection log of BE-20 serialises this list; it survives `close` so
    /// the ride's history is not lost when the machine goes idle.
    attempts: Vec<SetpointAttempt>,
}

/// The outcome of one setpoint write attempt (ERG-01, ERG-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptOutcome {
    /// The trainer acknowledged the write.
    Acknowledged,
    /// The write was refused or failed. `code` is the device's own error code
    /// when the trainer sent one (FTMS `0x01`…`0x04`); `permanent` is the
    /// ERG-01 classification (`PortError::is_permanent`) that decides whether
    /// the retry ladder runs.
    Refused { code: Option<u8>, permanent: bool },
}

/// One row of the setpoint log: when, which target, which write of the ladder
/// and how it ended (ERG-01, ERG-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetpointAttempt {
    /// Domain-clock time of the attempt (ride time, frozen while paused).
    pub at: Millis,
    pub target: Watt,
    /// 1 for the initial write of a target, 2..=6 for its retries (§9.4).
    pub write: u8,
    pub outcome: AttemptOutcome,
}

impl Default for SetpointMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl SetpointMachine {
    pub fn new() -> Self {
        Self {
            state: SetpointState::Idle,
            target: None,
            writes: 0,
            diverted: None,
            attempts: Vec::new(),
        }
    }

    /// The ride's write attempts, oldest first (ERG-01, ERG-04).
    pub fn attempts(&self) -> &[SetpointAttempt] {
        &self.attempts
    }

    /// Record one write attempt at `at` for `target`. Call it while `writes`
    /// still names the attempt being made (before `fault` advances the ladder
    /// or a successful retry resets it).
    pub fn record_attempt(&mut self, at: Millis, target: Watt, outcome: AttemptOutcome) {
        let write = self.writes.max(1);
        self.record_attempt_numbered(at, target, write, outcome);
    }

    /// Record one write attempt with the ladder number it was issued under.
    /// The two-phase write of the shell completes after the port call, when a
    /// newer target may already have reset `writes`; the ticket carries the
    /// number of the attempt that was actually made.
    pub fn record_attempt_numbered(
        &mut self,
        at: Millis,
        target: Watt,
        write: u8,
        outcome: AttemptOutcome,
    ) {
        self.attempts.push(SetpointAttempt {
            at,
            target,
            write: write.max(1),
            outcome,
        });
    }

    pub fn state(&self) -> SetpointState {
        self.state
    }

    pub fn target(&self) -> Option<Watt> {
        self.target
    }

    pub fn writes(&self) -> u8 {
        self.writes
    }

    pub fn diverted(&self) -> Option<Diverted> {
        self.diverted
    }

    /// A target change replaces any pending target and resets the ladder
    /// (§9.2 transition rule 1).
    pub fn command(&mut self, target: Watt) -> Result<(), DomainError> {
        if self.diverted == Some(Diverted::Paused) {
            return Err(DomainError::RidePaused);
        }
        self.target = Some(target);
        self.writes = 1;
        self.diverted = None;
        self.state = SetpointState::Requested;
        Ok(())
    }

    /// Acknowledgement alone is not application: `Applied` needs the band too.
    pub fn acknowledged(&mut self) {
        // One write in flight; nothing to change until the settling window ends.
    }

    /// The settling window has ended with measured power inside the band.
    pub fn settled_in_band(&mut self) {
        if matches!(
            self.state,
            SetpointState::Requested | SetpointState::Retrying
        ) {
            self.state = SetpointState::Applied;
            self.writes = 0;
        }
    }

    /// §9.3 fault decision on an applied target. Returns the delay until the
    /// next retry write is due, or `None` when the fault is permanent or the
    /// retry path is closed (§9.4).
    ///
    /// `recoverable` is C2 (§9.7): a transient fault that is recoverable runs
    /// the retry ladder; when C2 is false (device not ready, control lost)
    /// retries stop and the state is `warned` at once.
    pub fn fault(&mut self, fault: Fault, recoverable: bool) -> Option<Duration> {
        match fault.class() {
            FaultClass::Permanent => {
                self.state = SetpointState::Warned;
                None
            }
            FaultClass::Transient => {
                if self.state == SetpointState::Applied {
                    self.state = SetpointState::Drift;
                }
                if !recoverable {
                    self.state = SetpointState::Warned;
                    return None;
                }
                self.retry(true)
            }
        }
    }

    /// A retry write is due. Returns the delay to wait before issuing it:
    /// writes 2..=6 run the 0.5, 1, 2, 4, 8 s ladder; once the six-write
    /// budget is spent the state is `advisory` and every further write runs at
    /// the 15 s cap (§9.4). A non-recoverable fault stops the ladder.
    pub fn retry(&mut self, recoverable: bool) -> Option<Duration> {
        if !recoverable {
            self.state = SetpointState::Warned;
            return None;
        }
        if self.writes >= MAX_WRITES_PER_TARGET {
            self.state = SetpointState::Advisory;
            self.writes = self.writes.saturating_add(1);
            return Some(BACKOFF_CAP);
        }
        if self.writes == 0 {
            // The capped write had settled (or a retry had succeeded): the
            // next write is the first retry of a fresh ladder.
            self.writes = 2;
            self.state = SetpointState::Retrying;
            return Some(retry_delay(1));
        }
        self.writes += 1;
        self.state = SetpointState::Retrying;
        // `writes` counts the initial write, so the first retry is writes == 2.
        Some(retry_delay(self.writes - 1))
    }

    /// A retry write was acknowledged. On its own this is not application: the
    /// target is applied only when the band holds after settling. Used while a
    /// fault is open, so the ladder's write count is kept and the next failure
    /// can still exhaust the budget.
    pub fn retry_acknowledged(&mut self) {
        if matches!(
            self.state,
            SetpointState::Retrying | SetpointState::Advisory
        ) {
            self.state = SetpointState::Requested;
        }
    }

    /// A target re-applied after a reconnect was acknowledged (DEV-07, ERG-03
    /// §9.8 step 3, §9.2 rule 3): the machine re-enters `requested` from
    /// `warned` (or from a ladder state) as a **fresh attempt** — the retry
    /// count resets to the re-applied write (write 1, §9.4 "Reconnect —
    /// counter resets"), so the old ladder or fault stand does not run on. The
    /// target is applied only when the settling window ends inside the band.
    /// A paused or SIM diversion is left alone — reconnect never resumes a
    /// paused ride.
    pub fn reconnected_acknowledged(&mut self) {
        if matches!(
            self.state,
            SetpointState::Requested
                | SetpointState::Drift
                | SetpointState::Retrying
                | SetpointState::Advisory
                | SetpointState::Warned
        ) {
            self.state = SetpointState::Requested;
            self.writes = 1;
        }
    }

    /// A retry that was applied and held closes the notice silently (ERG-01).
    pub fn retry_succeeded(&mut self) {
        if matches!(
            self.state,
            SetpointState::Retrying | SetpointState::Advisory | SetpointState::Warned
        ) {
            self.state = SetpointState::Applied;
            self.writes = 0;
            self.diverted = None;
        }
    }

    /// ERG-03 / §9.8: close an open notice automatically. Never resumes a
    /// paused ride and never switches a diverted ride back to ERG: a paused or
    /// SIM diversion stays exactly as the athlete left it (the ride's own
    /// `paused` / `control_mode` state is untouched).
    pub fn auto_acknowledge(&mut self) -> bool {
        match self.state {
            SetpointState::Advisory | SetpointState::Warned => {
                self.state = SetpointState::Resolved;
                self.writes = 0;
                true
            }
            // Notice closes; the diversion itself is not undone.
            SetpointState::Diverted => true,
            _ => false,
        }
    }

    /// Pause freezes the machine and stops the retry clock (§9.2 rule 2).
    pub fn pause(&mut self) {
        if self.target.is_some() {
            self.diverted = Some(Diverted::Paused);
            self.state = SetpointState::Diverted;
        }
    }

    /// Resume re-enters `requested` with the restored target.
    pub fn resume(&mut self) -> Result<Watt, DomainError> {
        let target = self.target.ok_or(DomainError::NoActiveTarget)?;
        self.diverted = None;
        self.writes = 1;
        self.state = SetpointState::Requested;
        Ok(target)
    }

    /// `Sim` releases the setpoint; the machine goes idle and the target is a
    /// displayed reference only (WKT-18). The switch resets the retry ladder
    /// (operator answer 2026-12-27): the write count is cleared, so a return
    /// to ERG starts at write 1 and no old backoff carries over.
    pub fn release_to_sim(&mut self) {
        self.diverted = Some(Diverted::Sim);
        self.state = SetpointState::Idle;
        self.writes = 0;
    }

    pub fn resolve(&mut self) {
        if matches!(
            self.state,
            SetpointState::Advisory | SetpointState::Warned | SetpointState::Diverted
        ) {
            self.state = SetpointState::Resolved;
            self.diverted = None;
        }
    }

    /// Ride end closes the machine; no notice outlives its ride (§9.2 rule 5).
    pub fn close(&mut self) {
        self.state = SetpointState::Idle;
        self.target = None;
        self.writes = 0;
        self.diverted = None;
    }

    pub fn is_enforcing(&self) -> bool {
        matches!(
            self.state,
            SetpointState::Requested
                | SetpointState::Applied
                | SetpointState::Drift
                | SetpointState::Retrying
                | SetpointState::Advisory
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watts(v: u16) -> Watt {
        Watt::new(v).unwrap()
    }

    #[test]
    fn the_tolerance_band_is_the_10_w_floor_below_200_w_and_5_percent_above() {
        // ERG-02, §9.3: B = max(10 W, 5 % of target), whole watts, half-up.
        let cases: &[(u16, u16)] = &[
            (0, 10),
            (50, 10),
            (100, 10),
            (189, 10),
            (190, 10),
            (199, 10),
            (200, 10),
            (205, 10), // 10.25 W half-up
            (209, 10),
            (210, 11), // 10.5 W half-up
            (250, 13), // 12.5 W half-up
            (300, 15),
            (400, 20),
            (1_000, 50),
        ];
        for &(target, expected) in cases {
            assert_eq!(
                erg_tolerance(watts(target)).value(),
                expected,
                "tolerance of a {target} W target"
            );
        }
    }

    #[test]
    fn the_floor_holds_for_every_target_below_200_w_and_the_band_never_shrinks() {
        assert_eq!(ERG_TOLERANCE_FLOOR_W, 10);
        assert_eq!(ERG_TOLERANCE_PERCENT, 5);
        let mut previous = 0;
        for target in 0..=2_000u16 {
            let tolerance = erg_tolerance(watts(target)).value();
            assert!(tolerance >= ERG_TOLERANCE_FLOOR_W, "{target} W");
            if target < 200 {
                assert_eq!(tolerance, ERG_TOLERANCE_FLOOR_W, "{target} W is the floor");
            }
            assert!(tolerance >= previous, "{target} W is monotonic");
            previous = tolerance;
        }
    }

    #[test]
    fn a_target_is_applied_only_after_ack_and_band() {
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        assert_eq!(m.state(), SetpointState::Requested);
        m.acknowledged();
        assert_eq!(
            m.state(),
            SetpointState::Requested,
            "ack alone is not application"
        );
        m.settled_in_band();
        assert_eq!(m.state(), SetpointState::Applied);
    }

    #[test]
    fn the_ladder_is_six_writes_then_advisory_at_the_fifteen_second_cap() {
        assert_eq!(retry_delay(1).as_millis(), 500);
        assert_eq!(retry_delay(2).as_millis(), 1_000);
        assert_eq!(retry_delay(3).as_millis(), 2_000);
        assert_eq!(retry_delay(4).as_millis(), 4_000);
        assert_eq!(retry_delay(5).as_millis(), 8_000);
        assert_eq!(retry_delay(6).as_millis(), 15_000);
        assert_eq!(retry_delay(9).as_millis(), 15_000);

        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        // The first failure schedules retry 1 at 0.5 s.
        assert_eq!(m.fault(Fault::WriteTimeout, true).unwrap().as_millis(), 500);
        let mut delays = Vec::new();
        for expected in [1_000, 2_000, 4_000, 8_000] {
            assert_eq!(m.retry(true).unwrap().as_millis(), expected);
            delays.push(expected);
        }
        assert_eq!(delays, vec![1_000, 2_000, 4_000, 8_000]);
        // The sixth write (the 8 s retry) failed: advisory at the 15 s cap,
        // still retrying one write in flight (§9.4).
        assert_eq!(
            m.retry(true).unwrap().as_millis(),
            15_000,
            "advisory cadence is the 15 s cap"
        );
        assert_eq!(m.state(), SetpointState::Advisory);
        assert_eq!(m.writes(), 7);
        assert_eq!(m.retry(true).unwrap().as_millis(), 15_000);
        assert_eq!(m.state(), SetpointState::Advisory);
        // A retry that is applied and held closes the fault silently.
        m.retry_acknowledged();
        assert_eq!(m.state(), SetpointState::Requested);
        m.settled_in_band();
        assert_eq!(m.state(), SetpointState::Applied);
        assert_eq!(m.writes(), 0);
    }

    #[test]
    fn a_permanent_fault_warns_on_first_observation() {
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.fault(Fault::Unsupported, true);
        assert_eq!(
            m.state(),
            SetpointState::Warned,
            "recoverability cannot rescue a permanent fault"
        );
        assert_eq!(m.fault(Fault::Unsupported, true), None);
        assert_eq!(m.writes(), 1, "no retry is written for a permanent fault");

        // Transient, but C2 false (device not ready / control lost): the
        // notice is warned at once and the ladder does not run (§9.7).
        let mut lost = SetpointMachine::new();
        lost.command(watts(200)).unwrap();
        lost.settled_in_band();
        assert_eq!(lost.fault(Fault::LinkLost, false), None);
        assert_eq!(lost.state(), SetpointState::Warned);
        assert_eq!(lost.writes(), 0, "no retry write is scheduled");
    }

    #[test]
    fn automatic_acknowledgement_never_resumes_a_paused_ride() {
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.fault(Fault::Deviation, true);
        assert_eq!(m.state(), SetpointState::Retrying);
        m.pause();
        assert_eq!(m.state(), SetpointState::Diverted);
        assert_eq!(m.diverted(), Some(Diverted::Paused));

        assert!(m.auto_acknowledge(), "the notice closes automatically");
        assert_eq!(
            m.state(),
            SetpointState::Diverted,
            "the machine stays paused; only resume leaves Diverted"
        );
        assert_eq!(m.diverted(), Some(Diverted::Paused));
        assert_eq!(m.resume().unwrap(), watts(200));
        assert_eq!(m.state(), SetpointState::Requested);
    }

    #[test]
    fn automatic_acknowledgement_never_switches_a_diverted_ride_back_to_erg() {
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.fault(Fault::Deviation, true);
        m.release_to_sim();
        assert_eq!(m.state(), SetpointState::Idle);
        assert_eq!(m.diverted(), Some(Diverted::Sim));

        assert!(
            !m.auto_acknowledge(),
            "an idle SIM machine has no ERG notice to acknowledge"
        );
        assert_eq!(
            m.state(),
            SetpointState::Idle,
            "automatic resolution never re-enters ERG"
        );
        assert_eq!(m.diverted(), Some(Diverted::Sim));
        assert_eq!(m.command(watts(220)).unwrap(), ());
        assert_eq!(
            m.state(),
            SetpointState::Requested,
            "only a new target does"
        );
    }

    #[test]
    fn advisory_resolves_automatically_when_a_retry_is_applied_and_held() {
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.fault(Fault::Deviation, true);
        while !matches!(m.state(), SetpointState::Advisory) {
            m.retry(true);
        }
        assert!(m.auto_acknowledge());
        assert_eq!(m.state(), SetpointState::Resolved);
        assert_eq!(m.writes(), 0);
    }

    #[test]
    fn pause_diverts_and_resume_restores_the_same_target() {
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.pause();
        assert_eq!(m.state(), SetpointState::Diverted);
        assert!(
            m.command(watts(220)).is_err(),
            "no target change while paused"
        );
        assert_eq!(m.resume().unwrap(), watts(200));
        assert_eq!(m.state(), SetpointState::Requested);
    }

    #[test]
    fn sim_releases_the_setpoint_and_keeps_the_target_as_a_reference() {
        // ERG → SIM (§8.8): the machine leaves `applied` for `idle`, the
        // target stays as the displayed reference and nothing is enforced.
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.release_to_sim();
        assert_eq!(m.state(), SetpointState::Idle);
        assert_eq!(m.diverted(), Some(Diverted::Sim));
        assert_eq!(m.target(), Some(watts(200)), "the target is kept");
        assert!(!m.is_enforcing());

        // SIM → ERG re-enters `requested` with the current target (§8.8
        // rule 3): one command lifts the SIM diversion.
        m.command(watts(200)).unwrap();
        assert_eq!(m.state(), SetpointState::Requested);
        assert_eq!(m.diverted(), None);
        assert!(m.is_enforcing());
    }

    #[test]
    fn every_write_attempt_is_logged_with_its_ladder_number() {
        let mut m = SetpointMachine::new();
        let t = |ms| Millis::from_millis(ms);
        m.command(watts(200)).unwrap();
        m.record_attempt(
            t(1_000),
            watts(200),
            AttemptOutcome::Refused {
                code: Some(3),
                permanent: false,
            },
        );
        let delay = m.fault(Fault::OperationFailed, true).unwrap();
        assert_eq!(delay, Duration::from_millis(500));
        assert_eq!(m.writes(), 2);
        m.record_attempt(t(1_500), watts(200), AttemptOutcome::Acknowledged);
        m.retry_succeeded();
        assert_eq!(m.state(), SetpointState::Applied);
        assert_eq!(m.writes(), 0);

        let attempts = m.attempts();
        assert_eq!(attempts.len(), 2);
        assert_eq!(attempts[0].write, 1, "the initial write");
        assert_eq!(attempts[1].write, 2, "the first retry");
        assert_eq!(attempts[0].at, t(1_000));
        assert_eq!(attempts[1].at, t(1_500));
        assert_eq!(
            attempts[0].outcome,
            AttemptOutcome::Refused {
                code: Some(3),
                permanent: false
            }
        );
        assert_eq!(attempts[1].outcome, AttemptOutcome::Acknowledged);

        // A new target resets the ladder number, and the attempt log survives
        // the ride's end so BE-20 can export it.
        m.command(watts(250)).unwrap();
        m.record_attempt(t(2_000), watts(250), AttemptOutcome::Acknowledged);
        m.close();
        assert_eq!(m.attempts().len(), 3);
        assert_eq!(m.attempts()[2].write, 1);
        assert_eq!(m.attempts()[2].target, watts(250));
    }

    #[test]
    fn every_fault_code_carries_its_table_word_and_class() {
        // §9.3 table: the fault code and the class that decides the retry path.
        let cases: &[(Fault, &str, FaultClass)] = &[
            (Fault::Deviation, "deviation", FaultClass::Transient),
            (Fault::NoResponse, "no_response", FaultClass::Transient),
            (Fault::WriteTimeout, "write_timeout", FaultClass::Transient),
            (
                Fault::OperationFailed,
                "operation_failed",
                FaultClass::Transient,
            ),
            (Fault::LinkLost, "link_lost", FaultClass::Transient),
            (Fault::Unsupported, "unsupported", FaultClass::Permanent),
            (
                Fault::InvalidParameter,
                "invalid_parameter",
                FaultClass::Permanent,
            ),
            (Fault::NotPermitted, "not_permitted", FaultClass::Permanent),
            (Fault::DeviceFault, "device_fault", FaultClass::Permanent),
        ];
        for &(fault, word, class) in cases {
            assert_eq!(fault.as_str(), word);
            assert_eq!(fault.class(), class, "{word} class");
        }
    }

    #[test]
    fn the_default_machine_is_the_fresh_idle_machine() {
        let m = SetpointMachine::default();
        assert_eq!(m.state(), SetpointState::Idle);
        assert_eq!(m.target(), None);
        assert_eq!(m.writes(), 0);
        assert_eq!(m.diverted(), None);
        assert!(m.attempts().is_empty());
        assert!(!m.is_enforcing(), "an idle machine enforces nothing");
    }

    #[test]
    fn the_retry_delay_of_retry_zero_is_no_delay_and_the_cap_holds_above_six() {
        // §9.4: 0.5, 1, 2, 4, 8 s and the 15 s cap from write 6 on.
        assert_eq!(retry_delay(0), Duration::ZERO);
        assert_eq!(retry_delay(6), BACKOFF_CAP);
        assert_eq!(retry_delay(7), BACKOFF_CAP);
        assert_eq!(retry_delay(u8::MAX), BACKOFF_CAP);
    }

    #[test]
    fn a_target_is_applied_when_the_settling_window_of_a_retry_ends_in_the_band() {
        // §9.2: an acknowledged retry still needs the band after settling.
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        assert_eq!(m.writes(), 0, "an applied target has no ladder running");
        m.settled_in_band();
        assert_eq!(
            m.state(),
            SetpointState::Applied,
            "settling does not leave an applied machine"
        );

        // A second target fails once: the ladder runs, and a settling window
        // that ends inside the band applies it silently.
        m.command(watts(220)).unwrap();
        assert_eq!(m.fault(Fault::WriteTimeout, true).unwrap().as_millis(), 500);
        assert_eq!(m.state(), SetpointState::Retrying);
        assert_eq!(m.writes(), 2);
        m.retry_acknowledged();
        assert_eq!(m.state(), SetpointState::Requested);
        assert_eq!(m.writes(), 2, "the ack alone keeps the ladder number");
        m.settled_in_band();
        assert_eq!(m.state(), SetpointState::Applied);
        assert_eq!(m.writes(), 0);

        // An idle machine has nothing that could settle.
        let mut idle = SetpointMachine::new();
        idle.settled_in_band();
        assert_eq!(idle.state(), SetpointState::Idle);
    }

    #[test]
    fn a_retry_that_loses_recoverability_warns_at_once() {
        // §9.7: C2 false stops the ladder; only the two actions remain.
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.fault(Fault::Deviation, true);
        assert_eq!(m.state(), SetpointState::Retrying);
        assert_eq!(m.retry(false), None, "no further retry is scheduled");
        assert_eq!(m.state(), SetpointState::Warned);
    }

    #[test]
    fn retry_acknowledged_keeps_the_ladder_count_and_only_moves_a_running_ladder() {
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.fault(Fault::Deviation, true);
        assert_eq!(m.writes(), 2);
        m.retry_acknowledged();
        assert_eq!(m.state(), SetpointState::Requested);
        assert_eq!(m.writes(), 2, "used while a fault is open: count kept");
        // The acknowledgement of an applied target is not a retry ack.
        m.settled_in_band();
        m.retry_acknowledged();
        assert_eq!(m.state(), SetpointState::Applied);
    }

    #[test]
    fn retry_succeeded_on_a_warned_machine_closes_the_notice_silently() {
        // ERG-01: a retry applied and held closes the notice with no click,
        // even after the ladder escalated to `warned`.
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.fault(Fault::Unsupported, true);
        assert_eq!(m.state(), SetpointState::Warned);
        m.retry_succeeded();
        assert_eq!(m.state(), SetpointState::Applied);
        assert_eq!(m.writes(), 0);
        assert_eq!(m.diverted(), None);
        // A machine that is already applied is not moved by a late success.
        m.retry_succeeded();
        assert_eq!(m.state(), SetpointState::Applied);
        assert_eq!(m.writes(), 0);
    }

    #[test]
    fn pause_without_a_target_keeps_the_machine_idle() {
        let mut m = SetpointMachine::new();
        m.pause();
        assert_eq!(m.state(), SetpointState::Idle);
        assert_eq!(m.diverted(), None, "nothing to freeze before a target");
        // Pause of an applied target freezes it in `diverted`.
        m.command(watts(200)).unwrap();
        m.pause();
        assert_eq!(m.state(), SetpointState::Diverted);
        assert_eq!(m.diverted(), Some(Diverted::Paused));
    }

    #[test]
    fn resolve_closes_an_open_notice_and_clears_the_diversion() {
        // §9.2 table: `resolved` is entered from advisory, warned and diverted.
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.resolve();
        assert_eq!(m.state(), SetpointState::Applied, "nothing to resolve");

        m.fault(Fault::Deviation, true);
        while !matches!(m.state(), SetpointState::Advisory) {
            m.retry(true);
        }
        m.resolve();
        assert_eq!(m.state(), SetpointState::Resolved);
        assert_eq!(m.diverted(), None);
        assert!(!m.is_enforcing(), "a resolved machine enforces nothing");

        let mut warned = SetpointMachine::new();
        warned.command(watts(200)).unwrap();
        warned.fault(Fault::Unsupported, true);
        assert_eq!(warned.state(), SetpointState::Warned);
        warned.resolve();
        assert_eq!(warned.state(), SetpointState::Resolved);

        let mut paused = SetpointMachine::new();
        paused.command(watts(200)).unwrap();
        paused.pause();
        assert_eq!(paused.diverted(), Some(Diverted::Paused));
        paused.resolve();
        assert_eq!(paused.state(), SetpointState::Resolved);
        assert_eq!(
            paused.diverted(),
            None,
            "the diversion closes with the notice"
        );

        let mut idle = SetpointMachine::new();
        idle.resolve();
        assert_eq!(idle.state(), SetpointState::Idle);
    }

    #[test]
    fn a_reconnect_acknowledgement_is_a_fresh_attempt_not_the_old_ladder() {
        // DEV-07 / §9.2 rule 3 / §9.4: on `ready` the retry count resets and
        // the last target is re-applied through `requested` — a fresh attempt,
        // not a continuation of the old ladder or fault stand.
        let mut m = SetpointMachine::new();
        m.command(watts(200)).unwrap();
        m.settled_in_band();
        m.fault(Fault::Deviation, true);
        while !matches!(m.state(), SetpointState::Advisory) {
            m.retry(true);
        }
        assert!(
            m.writes() >= MAX_WRITES_PER_TARGET,
            "the ladder is spent before the reconnect"
        );

        m.reconnected_acknowledged();
        assert_eq!(
            m.state(),
            SetpointState::Requested,
            "the re-applied target waits for settling and the band"
        );
        assert_eq!(
            m.writes(),
            1,
            "the re-applied write is write 1 of a fresh ladder"
        );
        // The next failure asks for 0.5 s again, not the 15 s advisory cap.
        assert_eq!(
            m.fault(Fault::WriteTimeout, true).unwrap().as_millis(),
            500,
            "the fresh ladder starts at 0.5 s again"
        );
        assert_eq!(m.writes(), 2);

        // The same restart out of `warned`.
        let mut warned = SetpointMachine::new();
        warned.command(watts(200)).unwrap();
        warned.settled_in_band();
        warned.fault(Fault::Unsupported, true);
        assert_eq!(warned.state(), SetpointState::Warned);
        warned.reconnected_acknowledged();
        assert_eq!(warned.state(), SetpointState::Requested);
        assert_eq!(warned.writes(), 1);

        // And out of a half-walked ladder whose retry ack left the old count.
        let mut walking = SetpointMachine::new();
        walking.command(watts(200)).unwrap();
        walking.settled_in_band();
        walking.fault(Fault::Deviation, true);
        assert_eq!(walking.retry(true).unwrap().as_millis(), 1_000);
        assert_eq!(walking.writes(), 3);
        walking.retry_acknowledged();
        assert_eq!(walking.state(), SetpointState::Requested);
        walking.reconnected_acknowledged();
        assert_eq!(walking.state(), SetpointState::Requested);
        assert_eq!(
            walking.writes(),
            1,
            "reconnect never resumes the old ladder count"
        );
    }

    #[test]
    fn a_reconnect_never_resumes_a_paused_or_sim_diverted_ride() {
        let mut paused = SetpointMachine::new();
        paused.command(watts(200)).unwrap();
        paused.settled_in_band();
        paused.pause();
        paused.reconnected_acknowledged();
        assert_eq!(paused.state(), SetpointState::Diverted);
        assert_eq!(paused.diverted(), Some(Diverted::Paused));

        let mut sim = SetpointMachine::new();
        sim.command(watts(200)).unwrap();
        sim.settled_in_band();
        sim.release_to_sim();
        sim.reconnected_acknowledged();
        assert_eq!(sim.state(), SetpointState::Idle);
        assert_eq!(sim.diverted(), Some(Diverted::Sim));
    }
}
