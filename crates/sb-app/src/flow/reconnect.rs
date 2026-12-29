//! The automatic reconnect ladder of a running ride: arming on a loss
//! (DEV-07, BE-18), the due attempt and its completion, the reconnect rows,
//! the gap marks (DEV-06) and the OS stack-suspension notes (PLT-22).
//!
//! Requirement ids in this module: ADR-0013, APK-12, BE-18, BE-19, BE-20,
//! DEV-05, DEV-06, DEV-07, DEV-10, ERG-01, ERG-03, LIVE-06, NFR-06, NTC-01,
//! PLT-22

use super::devices::{
    adopt_trainer_capabilities, note_connect_failure_in, note_connect_success_in,
};
use super::*;

pub(super) struct ReconnectFailure<'a> {
    device: &'a DeviceId,
    attempt: u32,
    at: Millis,
    mono_at: Millis,
    delay_ms: i64,
    permanent: bool,
    control_reacquired: bool,
}

pub(super) fn record_reconnect_failure(
    running: &mut RunningWorkout,
    failure: ReconnectFailure<'_>,
) {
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

impl RunningWorkout {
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
    pub(super) fn control_reconnecting(&self) -> bool {
        self.reconnects
            .iter()
            .any(|entry| entry.control && entry.ladder.is_active())
    }

    /// A new interval wants the trainer back: the block-boundary rule of the
    /// reconnect ladder (`LadderStep::Boundary`, #467, DEV-07) shortens the
    /// control ladder's wait so its next attempt is due immediately. A mode
    /// switch is no block boundary and never comes through here (operator
    /// answer 2026-12-27).
    pub(super) fn hurry_control_reconnect(&mut self, mono_now: Millis) {
        for entry in self.reconnects.iter_mut() {
            if entry.control {
                LadderStep::Boundary.apply(&mut entry.ladder, mono_now);
            }
        }
    }

    /// The reconnect ladder of the control device while one runs (DEV-07).
    pub(super) fn control_ladder_mut(&mut self) -> Option<&mut ReconnectLadder> {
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
}

impl SessionHost {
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
    pub(super) fn arm_reconnect_if_lost(
        &mut self,
        ports: &mut SessionPorts<'_>,
        link_lost: &[DeviceId],
    ) {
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
    pub(super) fn settle_recovered_sources(&mut self, clock: &dyn ClockPort) {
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
    pub(super) fn drive_reconnect(&mut self, ports: &mut SessionPorts<'_>) {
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
    pub(super) fn drive_reconnect_device(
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
