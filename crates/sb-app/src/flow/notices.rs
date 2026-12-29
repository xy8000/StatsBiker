//! The notice book of the running ride: the notice actions, the fault and
//! stale-source notices, the OS-suspension notice, the notice history and the
//! ride signals raised on a poll (NTC-01, NTC-03, NTC-04, WKT-21).
//!
//! Requirement ids in this module: APK-12, BE-10, BE-104, BE-11, BE-20,
//! DEV-06, LIVE-06, NTC-01, NTC-03, NTC-04, PLT-22, WKT-21, WKT-26

use super::free_ride::sim_gear_target;
use super::*;

impl RunningWorkout {
    /// Raise the standing `Radio suspended` notice (BE-104, PLT-22, DEV-06,
    /// D-APK-12 (7)) when the OS reports the stack suspended and no record is
    /// open yet: one standing-only notice — no announcement, no cooldown, no
    /// action slots — stamped with the ride time of the last sync. A second
    /// suspension signal while it stands raises nothing.
    pub(super) fn raise_suspended_radio_notice(&mut self) {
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
    pub(super) fn resolve_suspended_radio_notice(&mut self) {
        self.notice_book.resolve_stack_suspended(self.last_sync_at);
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
    pub(super) fn sync_notices(
        &mut self,
        now: Millis,
        devices: &DeviceRegistry,
        resolved: &ResolvedSources,
    ) {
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

    /// Observe the executing interval at `ride_time` and return the signals
    /// that became due on this poll (WKT-21). Every signal is raised once per
    /// interval: the tracker's once-only flags, not the caller, decide it.
    pub(super) fn observe_signals(&mut self, ride_time: Millis) -> Vec<RideSignal> {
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

impl SessionHost {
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
