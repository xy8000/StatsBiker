//! Ending the running ride: the end requirement and wall clock of the SYNC-18
//! end decision, `Discard` and `Finish`.
//!
//! Requirement ids in this module: BE-20, DEV-06, DEV-10, NFR-06, SYNC-18,
//! WKT-26

use super::free_ride::flush_gear_watt;
use super::*;

impl SessionHost {
    /// The running ride's wall-clock duration from its start to `clock`'s now,
    /// pauses included (SYNC-18): the epoch difference against the instant
    /// this session opened the ride. `None` while no ride runs and on a ride
    /// continued after a crash (crash recovery never asks, SYNC-18).
    pub fn wall_clock_ms(&self, clock: &dyn ClockPort) -> Option<u64> {
        let started_at_epoch_ms = self.ride_started_at_epoch_ms()?;
        Some(sb_domain::wall_clock_ms(
            started_at_epoch_ms,
            clock.epoch_millis(),
        ))
    }

    /// The running ride's start instant (epoch milliseconds), `None` while no
    /// ride runs and on a ride continued after a crash (SYNC-18).
    pub fn ride_started_at_epoch_ms(&self) -> Option<u64> {
        self.running.as_ref()?.started_at_epoch_ms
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
        self.proxy_paths.clear();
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
}
