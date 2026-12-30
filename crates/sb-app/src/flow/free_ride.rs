//! The free ride (WKT-26, BE-22): its start, the SIM gear step, the manual
//! ERG watt target and the learned watt-per-gear model.
//!
//! Requirement ids in this module: BE-22, BE-27, BE-33, DATA-01, DEV-01,
//! DEV-04, DEV-05, DEV-07, WKT-17, WKT-26

use super::*;

/// The ERG target a ride's ERG → SIM switch selects its gear against (WKT-26,
/// #346): the free ride's manual watt target, or the planned ride's momentary
/// plan target at `at`; either falls back to the effective FTP when the ride
/// carries no target at all (a pre-migration recovery with no plan in memory,
/// [`sim_entry_target`]).
pub(super) fn sim_gear_target(running: &RunningWorkout, at: Millis) -> Watt {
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
pub(super) fn flush_gear_watt(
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

impl RunningWorkout {
    /// Whether this ride is a free ride (WKT-26, BE-22): no plan, SIM with
    /// manual resistance. Read from the field, not from `plan.is_none()`: a
    /// pre-migration ride resumed after a restart has no plan in memory (BE-27)
    /// but is not a free ride.
    pub(super) fn is_free_ride(&self) -> bool {
        self.free_ride
    }

    /// Feed the newly pumped samples into the SIM gear-watt learning of this
    /// ride (WKT-26, operator decision 2026-12-23; both ride kinds since
    /// #346): only in SIM, only for the settled gear (one
    /// [`sb_domain::GEAR_WATT_SETTLE_MS`] after the last gear/mode change),
    /// only power
    /// of the resolved source (DEV-04, the number the screen shows) with
    /// cadence > 0, fresh and > 0 W.
    pub(super) fn observe_gear_learning(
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
}

impl SessionHost {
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
        self.proxy_paths.clear();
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
}
