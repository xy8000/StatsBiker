//! The running tick: pause and resume (LIVE-12), the resume lead-in, the
//! block executor and its target tickets (WKT-11, ERG-01), the sample pump
//! and the idle read of the device surface.
//!
//! Requirement ids in this module: ACT-02, APK-12, BE-10, BE-104, BE-18,
//! BE-27, DATA-01, DEV-04, DEV-05, DEV-06, DEV-07, ERG-01, ERG-02, ERG-03,
//! ISSUE-274, LIVE-12, PLT-22, WKT-11, WKT-12, WKT-16, WKT-18, WKT-21, WKT-26

use super::*;

/// The plan time at which `block_index` starts: the sum of the durations of
/// every block before it (ISSUE-274's plan-clock table).
pub(super) fn plan_start_ms(plan: &Plan, block_index: usize) -> i64 {
    plan.blocks
        .iter()
        .take(block_index.min(plan.len()))
        .map(|block| i64::from(block.duration_s) * 1_000)
        .sum()
}

impl RunningWorkout {
    /// The ride time whose plan position governs the display, execution and
    /// boundaries: the ride time normally, the `EndedBy` moment when the ride
    /// ended before the crash (BE-27 follow-up).
    pub(super) fn plan_time_ms(&self, ride_time: Millis) -> i64 {
        self.execution_ended_at_ms.unwrap_or(ride_time.as_millis())
    }

    /// Append one plan-clock offset entry for the live graph at the block
    /// change at `start_ride_ms` (ISSUE-274). Two entries for the same ride
    /// instant collapse into the later one, so the table stays strictly
    /// ordered by ride time.
    pub(super) fn record_plan_offset(&mut self, start_ride_ms: i64, offset_ms: i64) {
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
    pub(super) fn momentary_target_at(&self, ride_time: Millis) -> Option<Watt> {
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
    pub(super) fn notice_phase_now(&self) -> NoticePhase {
        match &self.plan {
            Some(plan) => notice_phase(plan, self.block_index),
            None => NoticePhase::Work,
        }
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
    pub(super) fn complete_ticket(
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
    pub(super) fn record_intervention(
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
}

impl SessionHost {
    /// Apply one prepared target ticket's port outcome in the synchronous path
    /// (direct use cases and tests): the port is called here, the outcome goes
    /// through the same completion the shell's I/O lane posts.
    pub(super) fn complete_target_write_now(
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

    /// Finish a synchronous intent: a prepared target ticket is written now
    /// and the answer is re-snapshotted carrying the signals the intent
    /// already observed (WKT-21); an intent with no ticket answers its own
    /// snapshot unchanged.
    pub(super) fn finish_target_intent(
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
}
