//! The pre-start path: the workout library and the chooser preselection
//! (PLT-15), the pre-ride check (BE-06), recovery of an unfinished ride
//! (DATA-01, BE-27), `Resume` / `Start fresh` and the `GO` preparation and
//! commit.
//!
//! Requirement ids in this module: BE-06, BE-24, BE-25, BE-27, BE-29,
//! DATA-01, DATA-13, DEV-08, ISSUE-274, PLT-15, WKT-06, WKT-08, WKT-10,
//! WKT-11, WKT-17, WKT-20, WKT-26

use super::tick::plan_start_ms;
use super::*;

impl SessionHost {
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
        self.proxy_paths.clear();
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
        self.proxy_paths.clear();
        self.connection_cursors =
            ConnectionCursors::at_ride_start(self.devices.transitions().len());
        let snapshot = self.snapshot_for(clock);
        self.sync_connection_log_with(log, clock)?;
        Ok(snapshot)
    }
}
