//! The ride session: one ride, one trainer, one log.
//!
//! This is the W1 vertical slice, and it is deliberately the whole shape of
//! the product compressed into four calls: pair (in `pairing`), start, target,
//! pump. W2's live view, W3's plans and W4's export add *callers* of this
//! object and *readers* of its log; none of them needs a new port.

use std::time::Duration;

use sb_domain::{
    Millis, Pause, PauseEvent, RideHeader, RideId, RideLog, Sample, SetpointMachine, SetpointState,
    Target, Watt,
};
use sb_ports::{ClockPort, RideLogPort, TrainerPort};

use crate::error::AppError;

/// How long `pump` waits for one sample before returning "nothing arrived".
/// Zero, because the caller already owns its cadence (a 1 Hz tick in the
/// shell); blocking here would make the use case a scheduler.
pub const DEFAULT_POLL_WAIT: Duration = Duration::ZERO;

pub struct RideSession<'a> {
    trainer: &'a mut dyn TrainerPort,
    log: &'a mut dyn RideLogPort,
    clock: &'a dyn ClockPort,
    ride: RideLog,
    setpoint: SetpointMachine,
    pause: Pause,
    started_at_mono: u64,
    /// Set while paused and through the 5 s resume lead-in: the ride clock
    /// stands still (LIVE-12). Holds the ride time it stopped at and the
    /// monotonic reading the pause started at, so the clear can shift the
    /// origin by the whole paused span (pause start → lead-in clear) and give
    /// the athlete back exactly the time that was left.
    frozen_at: Option<(Millis, u64)>,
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
            trainer,
            log,
            clock,
            ride: RideLog::open(ride),
            setpoint: SetpointMachine::new(),
            pause: Pause::new(),
            started_at_mono: clock.monotonic_millis(),
            frozen_at: None,
        }
    }

    pub fn ride(&self) -> &RideId {
        self.ride.ride()
    }

    /// Write the ride's immutable header row once the ride is actually
    /// starting (after the first target was acknowledged — a refused first
    /// write leaves no ride record behind). The header carries the athlete
    /// snapshot, start mode and device list of BE-03.
    pub fn open_record(&mut self, header: &RideHeader) -> Result<(), AppError> {
        if header.ride_id.as_str() != self.ride.ride().as_str() {
            return Err(sb_domain::DomainError::RideHeaderMismatch {
                expected: self.ride.ride().as_str().to_owned(),
                got: header.ride_id.as_str().to_owned(),
            }
            .into());
        }
        self.log.open_ride(header)?;
        Ok(())
    }

    /// Ride-relative time, frozen while paused (LIVE-12: pause freezes every
    /// remaining time). Uses only the monotonic clock, so an NTP step mid-ride
    /// cannot reorder samples.
    pub fn ride_time(&self) -> Millis {
        if let Some((frozen, _)) = self.frozen_at {
            return frozen;
        }
        let elapsed = self
            .clock
            .monotonic_millis()
            .saturating_sub(self.started_at_mono);
        Millis::from_millis(elapsed as i64)
    }

    pub fn setpoint(&self) -> &SetpointMachine {
        &self.setpoint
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

    /// Hand the ports back when a caller decides not to keep the session;
    /// used when `GO` cannot write its first target.
    pub fn into_parts(self) -> (&'a mut dyn TrainerPort, &'a mut dyn RideLogPort) {
        let Self { trainer, log, .. } = self;
        (trainer, log)
    }

    pub fn samples(&self) -> &[Sample] {
        self.ride.samples()
    }

    /// Resolve a plan target against the effective FTP and write it (WKT-19).
    pub fn apply_target(
        &mut self,
        target: Target,
        effective_ftp: Watt,
    ) -> Result<SetpointState, AppError> {
        let watts = target.resolve(effective_ftp)?;
        self.write_target(watts)
    }

    /// Write an absolute target. The state machine decides what a refusal
    /// means; the port only reports it.
    pub fn write_target(&mut self, watts: Watt) -> Result<SetpointState, AppError> {
        self.setpoint.command(watts)?;
        // An acknowledged write is not an application (§9.2); `settled_in_band`
        // is fed by the detection loop once the settling window has passed.
        self.trainer.set_target(watts)?;
        self.setpoint.acknowledged();
        Ok(self.setpoint.state())
    }

    /// Pause: step the target to 20 %, freeze the clock, suppress prompts.
    /// Returns the value actually written, which is what the UI shows.
    pub fn pause(&mut self) -> Result<Watt, AppError> {
        let current = self
            .setpoint
            .target()
            .ok_or(sb_domain::DomainError::NoActiveTarget)?;
        let paused = self.pause.on_pause(current);
        if self.frozen_at.is_none() {
            let frozen = self.ride_time();
            self.frozen_at = Some((frozen, self.clock.monotonic_millis()));
        }
        self.setpoint.pause();
        self.trainer.set_target(paused.applied)?;
        Ok(paused.applied)
    }

    /// Resume: restore the full target immediately, record the resume at
    /// `Continue` and start the 5 s lead-in on the monotonic clock.
    ///
    /// The lead-in is not workout time (LIVE-12, 2026-12-13): the ride clock
    /// stays frozen at the value the pause stopped it at, so the resumed
    /// interval keeps the time the pause froze and no block boundary moves.
    /// The origin is shifted only when [`Self::tick`] reports
    /// [`PauseEvent::LeadInComplete`].
    pub fn resume(&mut self) -> Result<sb_domain::Resume, AppError> {
        let now = self.clock.monotonic_millis();
        let resume = self.pause.on_resume(Millis::from_millis(now as i64))?;
        self.setpoint.resume()?;
        self.trainer.set_target(resume.target)?;
        Ok(resume)
    }

    /// Advance the lead-in on the monotonic clock; returns the event so the
    /// shell can re-enable tones.
    ///
    /// `Pause::tick` never sees ride time: that is frozen until the clear. On
    /// the clear the origin moves by the paused span (pause start → clear),
    /// which includes the lead-in and writes it as part of the paused span.
    pub fn tick(&mut self) -> Option<PauseEvent> {
        let now = self.clock.monotonic_millis();
        let event = self.pause.tick(Millis::from_millis(now as i64));
        if event == Some(PauseEvent::LeadInComplete) {
            if let Some((_, paused_at_mono)) = self.frozen_at.take() {
                self.started_at_mono = self
                    .started_at_mono
                    .saturating_add(now.saturating_sub(paused_at_mono));
            }
        }
        event
    }

    /// Drain up to `max` readings and commit them as **one** durable batch.
    ///
    /// This is the unit-of-work boundary in practice: the caller ticks at 1 Hz
    /// and every tick that produced samples is exactly one transaction, so
    /// NFR-02's "at most one second lost" holds by construction.
    pub fn pump(&mut self, max: usize) -> Result<usize, AppError> {
        let mut batch = Vec::new();
        for _ in 0..max {
            let Some(tick) = self.trainer.poll_sample(DEFAULT_POLL_WAIT)? else {
                break;
            };
            let seq = self.ride.last_seq() + batch.len() as u64 + 1;
            // The port delivers the reading before the ride assigns its
            // ride-relative time; that time is the possibly frozen clock, so
            // samples after a lead-in start at the clear, not at the tap.
            let at = self.ride_time();
            batch.push(Sample {
                seq,
                at,
                source: tick.source,
                power: tick.power,
                cadence_rpm: tick.cadence_rpm,
                heart_rate_bpm: tick.heart_rate_bpm,
            });
        }
        if batch.is_empty() {
            return Ok(0);
        }
        self.log.append(self.ride.ride(), &batch)?;
        for sample in &batch {
            self.ride.append(sample.clone())?;
        }
        Ok(batch.len())
    }

    /// End the ride: finalise once, close the setpoint machine, leave the
    /// trainer at the resistance it ended in (WKT-22 — no release, no cooldown).
    pub fn finish(&mut self) -> Result<sb_ports::Finalised, AppError> {
        self.setpoint.close();
        self.ride.finalise()?;
        Ok(self.log.finalise(self.ride.ride())?)
    }
}
