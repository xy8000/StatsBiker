//! The mid-ride controls: the FTP scale stepper (WKT-19, WKT-29), `Next` in
//! the block queue (WKT-12), the ERG/SIM control-mode switch (WKT-17, WKT-18)
//! and the confirmed FTP and max-HR edits (WKT-16, ANA-12).
//!
//! Requirement ids in this module: ANA-12, BE-05, DEV-01, DEV-05, DEV-07,
//! ISSUE-274, NFR-33, UI-19, WKT-09, WKT-12, WKT-16, WKT-18, WKT-19, WKT-26,
//! WKT-29

use super::free_ride::{flush_gear_watt, sim_gear_target};
use super::tick::plan_start_ms;
use super::*;

impl RunningWorkout {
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
}

impl SessionHost {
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
}
