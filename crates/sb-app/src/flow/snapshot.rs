//! The frame of the whole flow: the pre-ride and running snapshot, the live
//! read model (RC-02) and the current plan and block views (WKT-21).
//!
//! Requirement ids in this module: BE-04, BE-11, BE-27, DEV-10, ERG-02,
//! ERG-04, ISSUE-332, LIVE-01, RC-02, WKT-21, WKT-26

use super::*;

impl RunningWorkout {
    /// The live read model at `ride_time`: the newest sample per metric, the
    /// interval's averages, the plan's remaining times and progress, the
    /// target's zone, the plan's overview, the notices and their tone signals
    /// (RC-02, BE-04, BE-11).
    fn live_readout(
        &self,
        ride_time: Millis,
        lead_in_remaining_ms: i64,
        signals: Vec<RideSignal>,
        resolved: &ResolvedSources,
        erg_regulates_on: Option<DeviceId>,
    ) -> LiveReadout {
        let now_ms = ride_time.as_millis();
        let plan_now_ms = self.plan_time_ms(ride_time);
        let samples = self.ride.samples();
        let free_ride = self.is_free_ride();
        // A free ride has no plan: no remaining times, no progress and no
        // target zone or overview. Operator decision 2026-12-20: it does draw
        // the live graph of the watts actually ridden (WKT-26), so the series
        // is filled from the ride's own samples like a planned ride's.
        let (block_remaining_ms, workout_remaining_ms, progress_permille) = match self.plan.as_ref()
        {
            Some(plan) => {
                let clock = plan_clock(
                    plan,
                    self.block_index,
                    self.block_started_at_ms,
                    plan_now_ms,
                );
                (
                    clock.block_remaining_ms,
                    clock.workout_remaining_ms,
                    clock.progress_permille,
                )
            }
            None => (0, 0, 0),
        };
        LiveReadout {
            power: metric_reading(
                samples,
                now_ms,
                STALE_AFTER_MS,
                resolved.get(Metric::Power),
                |s| s.power,
            ),
            cadence: metric_reading(
                samples,
                now_ms,
                STALE_AFTER_MS,
                resolved.get(Metric::Cadence),
                |s| s.cadence_rpm,
            ),
            heart_rate: metric_reading(
                samples,
                now_ms,
                STALE_AFTER_MS,
                resolved.get(Metric::HeartRate),
                |s| s.heart_rate_bpm,
            ),
            // The AVG column of a free ride is the whole ride's mean — the
            // ride began at time 0 and has no intervals.
            interval_avg: interval_avg(samples, self.block_started_at_ms),
            block_remaining_ms,
            workout_remaining_ms,
            // ISSUE-332: the unclamped plan clock of this poll — the same
            // `plan_time_of` the graph samples are stamped with, so the
            // screen's playhead and the x axis follow the samples past the
            // plan end while the overview stays at 1000 per-mille.
            plan_elapsed_ms: (!free_ride).then(|| plan_time_of(&self.plan_offsets, plan_now_ms)),
            target_zone: if free_ride {
                None
            } else {
                self.momentary_target_at(ride_time)
                    .and_then(|target| target_zone_watts(target, &self.scale))
            },
            // The ERG-02 band of the same resolved target: the one rule the
            // D1 fault decision reads, so gauge and notice cannot disagree.
            // It follows the momentary target of the block at this instant
            // (issue #324 F2), so a ramp's middle third travels with its
            // centre dot instead of standing at the ramp's start.
            tolerance_w: if free_ride {
                // LIVE-01 / ERG-02 (issue #348): a free ride with a manual
                // watt target carries the same band as a planned block —
                // `max(10 W, 5 % of target)`, the one rule the D1 fault
                // decision reads, so the gauge and a notice cannot disagree.
                // Without a target (SIM before the first visit to ERG) the
                // band stays empty and the gauge renders greyed.
                self.free_target.map(|target| erg_tolerance(target.watts()))
            } else {
                self.plan.as_ref().and_then(|plan| {
                    let block = plan.block(self.block_index)?;
                    let elapsed = block_elapsed_ms(block, self.block_started_at_ms, plan_now_ms);
                    tolerance_w(block, &self.scale, elapsed)
                })
            },
            // The overview is the plan's profile: against the base FTP, so a
            // `% FTP` block keeps its height and zone while the scale steps;
            // the watts resolve against the ride's own scale (issue #324).
            overview: match self.plan.as_ref() {
                Some(plan) => overview(plan, self.scale.base(), &self.scale),
                None => Vec::new(),
            },
            graph: crate::live::live_graph(
                samples,
                (!free_ride).then_some(self.plan_offsets.as_slice()),
            ),
            progress_permille,
            free_ride,
            // The SIM gear is in force only while SIM governs the trainer
            // (WKT-26, operator decision 2026-12-23): in ERG the ride holds
            // its ERG target instead and the gear stat is empty — switching
            // back to SIM shows the same gear again. Both ride kinds carry a
            // gear in SIM since #346.
            gear_level: if self.ride.mode() == ControlMode::Sim {
                self.sim_gear.level().map(GearLevel::value)
            } else {
                None
            },
            lead_in_remaining_ms,
            erg_regulates_on,
            notices: self
                .notice_book
                .notices()
                .iter()
                .map(NoticeView::from_notice)
                .collect(),
            signals,
        }
    }
}

impl SessionHost {
    /// Issue 734: the running (or selected) ride's current scale percentage,
    /// `None` while no ride exists. The host reconciles a desired `scale`
    /// against this instead of the position it published last tick.
    pub fn scale_percent(&self) -> Option<u16> {
        match self.state {
            SessionState::Running => self.running.as_ref().map(|running| running.scale.percent()),
            SessionState::Selected => self
                .selected
                .as_ref()
                .map(|selected| selected.scale.percent()),
            _ => None,
        }
    }

    /// The whole flow in one frame, with the live read model while running.
    ///
    /// On a running ride this observes the executing interval at the current
    /// ride time, so the returned `live.signals` are the signals of **this**
    /// poll: each countdown, boundary and workout-end signal appears in
    /// exactly one snapshot (WKT-21).
    pub fn snapshot(&mut self, ports: &mut SessionPorts<'_>) -> SessionSnapshot {
        self.snapshot_for(ports.clock)
    }

    /// The whole flow in one frame from the clock alone (review #280, A5):
    /// the phase-completion half of the shell's commands holds no trainer
    /// port, and the snapshot never read one — only the clock and the store.
    pub fn snapshot_for(&mut self, clock: &dyn ClockPort) -> SessionSnapshot {
        let (stored_max_hr_bpm, stored_max_hr_source, stored_hr_zones) =
            max_hr_fields(self.settings.max_hr);
        let snapshot = match self.state {
            SessionState::Idle => {
                let scale = FtpScale::starting_at(self.settings.ftp, SCALE_DEFAULT_N);
                SessionSnapshot {
                    state: SessionState::Idle,
                    workout_id: None,
                    name: None,
                    description: None,
                    plan: None,
                    repeat: None,
                    total_work_kj: None,
                    ride_id: None,
                    elapsed_ms: 0,
                    paused: false,
                    in_lead_in: false,
                    target_w: None,
                    written_target_w: None,
                    block_index: None,
                    block_count: 0,
                    setpoint: SetpointState::Idle,
                    enforcing: false,
                    control_mode: self.settings.control_mode,
                    samples: 0,
                    ftp: scale.base(),
                    start_scale_percent: scale.start_percent(),
                    scale_percent: scale.percent(),
                    effective_ftp: scale.effective_ftp(),
                    max_hr_bpm: stored_max_hr_bpm,
                    max_hr_source: stored_max_hr_source,
                    hr_zones: stored_hr_zones,
                    can_scale_up: false,
                    can_scale_down: false,
                    live: None,
                    devices: self.devices.entries().to_vec(),
                }
            }
            SessionState::Selected => {
                let selected = self.selected.as_ref().expect("selected state has a plan");
                let target_w = selected
                    .plan
                    .block(0)
                    .and_then(|block| selected.scale.resolve_spec(&block.target).ok())
                    .map(|resolved| resolved.start());
                SessionSnapshot {
                    state: SessionState::Selected,
                    workout_id: Some(selected.template.id.clone()),
                    name: Some(selected.template.name.clone()),
                    description: Some(selected.template.description.clone()),
                    plan: Some(selected.plan.clone()),
                    repeat: selected
                        .template
                        .repeat_group()
                        .and(selected.plan.repeat_count)
                        .map(RepeatControl::new),
                    total_work_kj: selected.plan.total_work_kj(&selected.scale).ok(),
                    ride_id: None,
                    elapsed_ms: 0,
                    paused: false,
                    in_lead_in: false,
                    target_w,
                    written_target_w: None,
                    block_index: Some(0),
                    block_count: selected.plan.blocks.len(),
                    setpoint: SetpointState::Idle,
                    enforcing: false,
                    control_mode: self.settings.control_mode,
                    samples: 0,
                    ftp: selected.scale.base(),
                    start_scale_percent: selected.scale.start_percent(),
                    scale_percent: selected.scale.percent(),
                    effective_ftp: selected.scale.effective_ftp(),
                    max_hr_bpm: stored_max_hr_bpm,
                    max_hr_source: stored_max_hr_source,
                    hr_zones: stored_hr_zones,
                    can_scale_up: false,
                    can_scale_down: false,
                    live: None,
                    devices: self.devices.entries().to_vec(),
                }
            }
            SessionState::Running => {
                let resolved =
                    ResolvedSources::resolve(&self.devices, &self.settings.source_priority);
                let erg_regulates_on = self.erg_regulates_on();
                let running = self.running.as_mut().expect("running state has a ride");
                let ride_time = running.ride.ride_time(clock);
                running.sync_notices(ride_time, &self.devices, &resolved);
                let mut signals: Vec<RideSignal> = std::mem::take(&mut running.pending_signals);
                signals.extend(running.observe_signals(ride_time));
                let lead_in_remaining_ms = running.ride.lead_in_remaining_ms(clock);
                let live = running.live_readout(
                    ride_time,
                    lead_in_remaining_ms,
                    signals,
                    &resolved,
                    erg_regulates_on,
                );
                let target_w = if running.is_free_ride() {
                    // WKT-26, operator decision 2026-12-20: a free ride has
                    // no plan target; its manual ERG target is the snapshot's
                    // target while set, kept as the SIM reference after the
                    // round trip. `None` until the first switch to ERG.
                    running.free_target.map(FreeTarget::watts)
                } else {
                    running.momentary_target_at(ride_time)
                };
                // A plan in memory is what has blocks and a scale to step; a
                // free ride and a pre-migration resumed continuation (BE-27)
                // whose record carries no plan have none.
                let planned = running.plan.is_some();
                let (running_max_hr_bpm, running_max_hr_source, running_hr_zones) =
                    max_hr_fields(running.max_hr);
                SessionSnapshot {
                    state: SessionState::Running,
                    workout_id: running.workout_id.clone(),
                    name: running.name.clone(),
                    description: running.description.clone(),
                    plan: running.plan.clone(),
                    repeat: running.repeat,
                    total_work_kj: running
                        .plan
                        .as_ref()
                        .and_then(|plan| plan.total_work_kj(&running.scale).ok()),
                    ride_id: Some(running.ride.ride().clone()),
                    elapsed_ms: ride_time.as_millis(),
                    paused: running.ride.is_paused(),
                    in_lead_in: running.ride.in_lead_in(),
                    target_w,
                    written_target_w: running.last_written,
                    block_index: planned.then_some(running.block_index),
                    block_count: running.plan.as_ref().map_or(0, |plan| plan.blocks.len()),
                    setpoint: running.ride.setpoint().state(),
                    enforcing: running.ride.setpoint().is_enforcing(),
                    control_mode: running.ride.mode(),
                    samples: running.ride.samples().len(),
                    ftp: running.scale.base(),
                    start_scale_percent: running.scale.start_percent(),
                    scale_percent: running.scale.percent(),
                    effective_ftp: running.scale.effective_ftp(),
                    max_hr_bpm: running_max_hr_bpm,
                    max_hr_source: running_max_hr_source,
                    hr_zones: running_hr_zones,
                    can_scale_up: planned
                        && !running.ride.is_paused()
                        && running.scale.can_step_up(),
                    can_scale_down: planned
                        && !running.ride.is_paused()
                        && running.scale.can_step_down(),
                    live: Some(live),
                    devices: self.devices.entries().to_vec(),
                }
            }
        };
        // DEV-10, ERG-04: the snapshot's notice sync can add a notice
        // transition or fault decision; project it so `connection_log()` is
        // current at every observation. The store write follows on the next
        // state-changing call and at `finish`.
        if self.state == SessionState::Running {
            self.sync_connection_log_in_memory(clock);
        }
        snapshot
    }

    pub fn current_plan(&self) -> Option<&Plan> {
        self.running
            .as_ref()
            .and_then(|running| running.plan.as_ref())
            .or_else(|| self.selected.as_ref().map(|selected| &selected.plan))
    }

    pub fn current_block(&self) -> Option<&Block> {
        self.running
            .as_ref()
            .and_then(|running| {
                running
                    .plan
                    .as_ref()
                    .and_then(|plan| plan.block(running.block_index))
            })
            .or_else(|| {
                self.selected
                    .as_ref()
                    .and_then(|selected| selected.plan.block(0))
            })
    }

    /// Snapshot the ride after a synchronous write completion without losing
    /// the per-poll signals the intent's snapshot already observed (WKT-21:
    /// every signal appears in exactly one snapshot).
    pub(super) fn snapshot_carrying_signals(
        &mut self,
        ports: &mut SessionPorts<'_>,
        from: &SessionSnapshot,
    ) -> SessionSnapshot {
        let signals = from
            .live
            .as_ref()
            .map(|live| live.signals.clone())
            .unwrap_or_default();
        let mut snapshot = self.snapshot(ports);
        if let Some(live) = snapshot.live.as_mut() {
            live.signals = signals;
        }
        snapshot
    }
}
