//! The three-tap workout flow (PLT-15, NFR-31): list → choose → GO.
//!
//! The state machine is deliberately small and lives here, in `sb-app`:
//!
//! ```text
//! Idle ──choose(id)──▶ Selected ──GO──▶ Running
//!          ▲                │
//!          └──choose(other)─┘
//! ```
//!
//! `choose` resolves the template into the session plan (the block queue) and
//! shows the pre-ride check; `GO` mints the ride, opens the log and writes the
//! first block's target at the stored start scale `n0` (`n = n0`, WKT-19).
//! Once running the flow delegates pause/resume/pump/finish to [`RideSession`]
//! and owns the scale stepper (WKT-19, WKT-29) on top of it: a step changes
//! only this ride's `d`, never the stored `n0`, and it is inert while paused
//! (LIVE-12).

use sb_domain::{
    Block, ControlMode, DomainError, FTP_DEFAULT_W, FTP_MAX_W, FTP_MIN_W, FtpScale, PauseEvent,
    Plan, RideHeader, RideId, SCALE_DEFAULT_N, SCALE_MAX_N, SCALE_MIN_N, SetpointState,
    StartModeSource, Watt, WorkoutId, WorkoutTemplate, build_plan, clamp_scale_n,
};
use sb_ports::{ClockPort, Finalised, RideLogPort, TrainerPort};

use crate::error::AppError;
use crate::library::{LibraryListing, RepeatControl, WorkoutLibrary};
use crate::session::RideSession;
use crate::signals::{RideSignal, SignalTick, SignalTracker};

/// The three states the three-tap path moves through (PLT-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Selected,
    Running,
}

impl SessionState {
    pub fn as_str(self) -> &'static str {
        match self {
            SessionState::Idle => "idle",
            SessionState::Selected => "selected",
            SessionState::Running => "running",
        }
    }
}

/// The athlete's pre-ride values (PLT-15, WKT-16, WKT-17, WKT-19). FTP
/// defaults to 200 W when unset; the stored start scale defaults to 100 %
/// (`n0 = 0`) and is bounded to 50–200 %; the control mode starts in ERG
/// (mode memory arrives with BE-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionSettings {
    pub ftp: Watt,
    pub start_scale_n: i16,
    /// The mode the ride starts in (WKT-17); the ride header records it and
    /// its source.
    pub control_mode: ControlMode,
}

impl SessionSettings {
    pub fn new(ftp: Watt, start_scale_n: i16) -> Self {
        Self {
            ftp,
            start_scale_n: clamp_scale_n(start_scale_n),
            control_mode: ControlMode::Erg,
        }
    }

    /// Start the next ride in `mode` (used by the pre-start override of
    /// WKT-17 and by tests of the ride header).
    pub fn with_control_mode(mut self, mode: ControlMode) -> Self {
        self.control_mode = mode;
        self
    }

    pub fn start_scale_percent(&self) -> u16 {
        (100 + self.start_scale_n) as u16
    }

    pub fn effective_ftp(&self) -> Watt {
        FtpScale::starting_at(self.ftp, self.start_scale_n).effective_ftp()
    }
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self::new(Watt::saturating(FTP_DEFAULT_W), SCALE_DEFAULT_N)
    }
}

/// The pre-ride check (PLT-15): what the chosen workout will execute.
///
/// The template travels with the view (NFR-31, WKT-04): the profile's repeat
/// bracket is a property of the template, not of the expanded plan queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreRideView {
    pub workout_id: WorkoutId,
    pub name: String,
    pub description: String,
    pub template: WorkoutTemplate,
    pub plan: Plan,
    pub repeat: Option<RepeatControl>,
    pub ftp: Watt,
    pub ftp_min_w: u16,
    pub ftp_max_w: u16,
    pub start_scale_percent: u16,
    pub effective_ftp: Watt,
    pub total_work_kj: u32,
    pub scale_min_percent: u16,
    pub scale_max_percent: u16,
}

/// Everything the UI renders for the flow in one frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub state: SessionState,
    pub workout_id: Option<WorkoutId>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub plan: Option<Plan>,
    pub repeat: Option<RepeatControl>,
    pub total_work_kj: Option<u32>,
    pub ride_id: Option<RideId>,
    pub elapsed_ms: i64,
    pub paused: bool,
    pub in_lead_in: bool,
    /// The full target of the current block; while paused this is still the
    /// value resume will restore (LIVE-12).
    pub target_w: Option<Watt>,
    /// The value last written to the trainer: 20 % of the target while paused.
    pub written_target_w: Option<Watt>,
    pub block_index: Option<usize>,
    pub block_count: usize,
    pub setpoint: SetpointState,
    pub enforcing: bool,
    pub samples: usize,
    pub ftp: Watt,
    pub start_scale_percent: u16,
    pub scale_percent: u16,
    pub effective_ftp: Watt,
    pub can_scale_up: bool,
    pub can_scale_down: bool,
}

struct SelectedWorkout {
    template: WorkoutTemplate,
    plan: Plan,
    scale: FtpScale,
}

struct RunningWorkout<'a> {
    ride: RideSession<'a>,
    plan: Plan,
    scale: FtpScale,
    block_index: usize,
    block_started_at_ms: i64,
    signal_tracker: SignalTracker,
    last_written: Option<Watt>,
    workout_id: WorkoutId,
    name: String,
    description: String,
    repeat: Option<RepeatControl>,
}

/// The three-tap flow over one trainer, one log and one clock.
pub struct WorkoutFlow<'a> {
    trainer: Option<&'a mut dyn TrainerPort>,
    log: Option<&'a mut dyn RideLogPort>,
    clock: &'a dyn ClockPort,
    library: WorkoutLibrary,
    settings: SessionSettings,
    preselection: Option<WorkoutId>,
    state: SessionState,
    selected: Option<SelectedWorkout>,
    running: Option<RunningWorkout<'a>>,
}

impl<'a> WorkoutFlow<'a> {
    pub fn new(
        trainer: &'a mut dyn TrainerPort,
        log: &'a mut dyn RideLogPort,
        clock: &'a dyn ClockPort,
        library: WorkoutLibrary,
        settings: SessionSettings,
    ) -> Self {
        Self {
            trainer: Some(trainer),
            log: Some(log),
            clock,
            library,
            settings,
            preselection: None,
            state: SessionState::Idle,
            selected: None,
            running: None,
        }
    }

    /// The planned-today entry or last ridden workout PLT-15 highlights in the
    /// chooser. Until the planned list exists the caller passes what it has;
    /// an id not in the library falls back to the first template.
    pub fn with_preselection(mut self, id: Option<WorkoutId>) -> Self {
        self.preselection = id;
        self
    }

    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn settings(&self) -> SessionSettings {
        self.settings
    }

    pub fn library(&self) -> &WorkoutLibrary {
        &self.library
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
        let scale = FtpScale::starting_at(self.settings.ftp, self.settings.start_scale_n);
        let view = view_for(&template, &plan, &scale)?;
        self.selected = Some(SelectedWorkout {
            template,
            plan,
            scale,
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
        selected.plan = plan;
        Ok(view)
    }

    /// Use case 3 — `GO` on the pre-ride check. Writes the first block's
    /// target and only then enters `Running`; if the trainer refuses the write
    /// the flow stays `Selected` and the ports are handed back.
    pub fn go(&mut self) -> Result<SessionSnapshot, AppError> {
        let state = self.state;
        if state != SessionState::Selected {
            return Err(wrong_state(state, "start the workout"));
        }
        let Some(selected) = self.selected.take() else {
            return Err(wrong_state(state, "start the workout"));
        };
        let Some(block) = selected.plan.block(0) else {
            self.selected = Some(selected);
            return Err(DomainError::EmptyTemplate.into());
        };
        let first_target = match selected.scale.resolve_spec(&block.target) {
            Ok(resolved) => resolved.start(),
            Err(error) => {
                self.selected = Some(selected);
                return Err(error.into());
            }
        };
        let ride_id = match RideId::new(format!("ride-{}", self.clock.epoch_millis())) {
            Ok(ride_id) => ride_id,
            Err(error) => {
                self.selected = Some(selected);
                return Err(error.into());
            }
        };
        let (Some(trainer), Some(log)) = (self.trainer.take(), self.log.take()) else {
            self.selected = Some(selected);
            return Err(wrong_state(state, "start the workout"));
        };

        let mut ride = RideSession::open(trainer, log, self.clock, ride_id);
        match ride.write_target(first_target) {
            Ok(_) => {
                // The ride really starts here: the first target was
                // acknowledged, so the immutable header row is written now. A
                // refused first write above leaves no ride record behind.
                let header = RideHeader::at_start(
                    ride.ride().clone(),
                    self.clock.epoch_millis(),
                    selected.scale.base(),
                    selected.scale.start_n(),
                    self.settings.control_mode,
                    StartModeSource::Carried,
                );
                if let Err(error) = ride.open_record(&header) {
                    let (trainer, log) = ride.into_parts();
                    self.trainer = Some(trainer);
                    self.log = Some(log);
                    self.selected = Some(selected);
                    return Err(error);
                }
                let repeat = selected
                    .template
                    .repeat_group()
                    .and(selected.plan.repeat_count)
                    .map(RepeatControl::new);
                let block_started_at_ms = ride.ride_time().as_millis();
                self.running = Some(RunningWorkout {
                    ride,
                    plan: selected.plan,
                    scale: selected.scale,
                    block_index: 0,
                    block_started_at_ms,
                    signal_tracker: SignalTracker::new(),
                    last_written: Some(first_target),
                    workout_id: selected.template.id,
                    name: selected.template.name,
                    description: selected.template.description,
                    repeat,
                });
                self.state = SessionState::Running;
                Ok(self.snapshot())
            }
            Err(error) => {
                let (trainer, log) = ride.into_parts();
                self.trainer = Some(trainer);
                self.log = Some(log);
                self.selected = Some(selected);
                Err(error)
            }
        }
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        match self.state {
            SessionState::Idle => {
                let scale = FtpScale::starting_at(self.settings.ftp, self.settings.start_scale_n);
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
                    samples: 0,
                    ftp: scale.base(),
                    start_scale_percent: scale.start_percent(),
                    scale_percent: scale.percent(),
                    effective_ftp: scale.effective_ftp(),
                    can_scale_up: false,
                    can_scale_down: false,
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
                    samples: 0,
                    ftp: selected.scale.base(),
                    start_scale_percent: selected.scale.start_percent(),
                    scale_percent: selected.scale.percent(),
                    effective_ftp: selected.scale.effective_ftp(),
                    can_scale_up: false,
                    can_scale_down: false,
                }
            }
            SessionState::Running => {
                let running = self.running.as_ref().expect("running state has a ride");
                let block = running.plan.block(running.block_index);
                let target_w = block
                    .and_then(|block| running.scale.resolve_spec(&block.target).ok())
                    .map(|resolved| resolved.start());
                SessionSnapshot {
                    state: SessionState::Running,
                    workout_id: Some(running.workout_id.clone()),
                    name: Some(running.name.clone()),
                    description: Some(running.description.clone()),
                    plan: Some(running.plan.clone()),
                    repeat: running.repeat,
                    total_work_kj: running.plan.total_work_kj(&running.scale).ok(),
                    ride_id: Some(running.ride.ride().clone()),
                    elapsed_ms: running.ride.ride_time().as_millis(),
                    paused: running.ride.is_paused(),
                    in_lead_in: running.ride.in_lead_in(),
                    target_w,
                    written_target_w: running.last_written,
                    block_index: Some(running.block_index),
                    block_count: running.plan.blocks.len(),
                    setpoint: running.ride.setpoint().state(),
                    enforcing: running.ride.setpoint().is_enforcing(),
                    samples: running.ride.samples().len(),
                    ftp: running.scale.base(),
                    start_scale_percent: running.scale.start_percent(),
                    scale_percent: running.scale.percent(),
                    effective_ftp: running.scale.effective_ftp(),
                    can_scale_up: !running.ride.is_paused() && running.scale.can_step_up(),
                    can_scale_down: !running.ride.is_paused() && running.scale.can_step_down(),
                }
            }
        }
    }

    pub fn current_plan(&self) -> Option<&Plan> {
        self.running
            .as_ref()
            .map(|running| &running.plan)
            .or_else(|| self.selected.as_ref().map(|selected| &selected.plan))
    }

    pub fn current_block(&self) -> Option<&Block> {
        self.running
            .as_ref()
            .and_then(|running| running.plan.block(running.block_index))
            .or_else(|| {
                self.selected
                    .as_ref()
                    .and_then(|selected| selected.plan.block(0))
            })
    }

    /// Pause (LIVE-12): 20 % of the current target, the clock frozen, prompts
    /// suppressed. The flow stays `Running`; the state is the DTO's `paused`.
    pub fn pause(&mut self) -> Result<SessionSnapshot, AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "pause"));
        };
        let applied = running.ride.pause()?;
        running.last_written = Some(applied);
        Ok(self.snapshot())
    }

    /// Resume (LIVE-12): the full target immediately and the 5 s lead-in,
    /// which is not workout time.
    pub fn resume(&mut self) -> Result<SessionSnapshot, AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "resume"));
        };
        let resumed = running.ride.resume()?;
        running.last_written = Some(resumed.target);
        Ok(self.snapshot())
    }

    /// Advance the lead-in; the shell calls this on its tick.
    pub fn tick(&mut self) -> Result<Option<PauseEvent>, AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "tick"));
        };
        Ok(running.ride.tick())
    }

    /// The scale stepper (WKT-19, WKT-29): one step changes this ride's `d`
    /// only, recomputes the current block's percentage target and writes it.
    /// The stored start scale `n0` is untouched, future blocks resolve against
    /// the new scale when they start, and while paused the control is inert.
    pub fn step_scale(&mut self, delta: i16) -> Result<SessionSnapshot, AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "change the scale"));
        };
        if running.ride.is_paused() {
            return Err(AppError::Domain(DomainError::RidePaused));
        }
        if delta != 0 {
            let previous = running.scale;
            let change = running.scale.step(delta);
            if change.changed {
                let Some(block) = running.plan.block(running.block_index) else {
                    running.scale = previous;
                    return Err(DomainError::EmptyTemplate.into());
                };
                let target = match running.scale.resolve_spec(&block.target) {
                    Ok(resolved) => resolved.start(),
                    Err(error) => {
                        running.scale = previous;
                        return Err(error.into());
                    }
                };
                if let Err(error) = running.ride.write_target(target) {
                    running.scale = previous;
                    return Err(error);
                }
                running.last_written = Some(target);
            }
        }
        Ok(self.snapshot())
    }

    /// `Next` in the block queue (WKT-12, forward only).
    pub fn next_block(&mut self) -> Result<SessionSnapshot, AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "skip to the next block"));
        };
        if running.ride.is_paused() {
            return Err(AppError::Domain(DomainError::RidePaused));
        }
        let next_index = running.block_index + 1;
        let Some(block) = running.plan.block(next_index) else {
            return Err(AppError::NoNextBlock);
        };
        let target = running.scale.resolve_spec(&block.target)?.start();
        running.ride.write_target(target)?;
        running.block_index = next_index;
        // A manual skip starts the next interval at its beginning on the ride
        // clock and sounds no boundary beep for the interval left behind.
        running.block_started_at_ms = running.ride.ride_time().as_millis();
        running.signal_tracker.skip_block();
        running.last_written = Some(target);
        Ok(self.snapshot())
    }

    /// The interval signals due at the current ride time (WKT-21), drained
    /// once per poll. BE-04's live read model attaches this list to the
    /// snapshot; the signals carry the stable id and the countdown timing the
    /// UI consumes instead of deriving either.
    pub fn poll_signals(&mut self) -> Vec<RideSignal> {
        let Some(running) = self.running.as_mut() else {
            return Vec::new();
        };
        let Some(block) = running.plan.block(running.block_index) else {
            return Vec::new();
        };
        let block_index = running.block_index;
        let duration_s = block.duration_s;
        let is_last_block = block_index + 1 >= running.plan.len();
        let elapsed_in_block = running
            .ride
            .ride_time()
            .as_millis()
            .saturating_sub(running.block_started_at_ms);
        let remaining_ms = (i64::from(duration_s) * 1_000).saturating_sub(elapsed_in_block);
        let suppressed = running.ride.suppresses_prompts();
        running.signal_tracker.observe(SignalTick {
            block_index,
            duration_s,
            remaining_ms,
            is_last_block,
            suppressed,
        })
    }

    pub fn pump(&mut self, max: usize) -> Result<usize, AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "record samples"));
        };
        running.ride.pump(max)
    }

    pub fn finish(&mut self) -> Result<Finalised, AppError> {
        let state = self.state;
        let Some(running) = self.running.as_mut() else {
            return Err(wrong_state(state, "finish the ride"));
        };
        running.ride.finish()
    }
}

fn wrong_state(state: SessionState, action: &'static str) -> AppError {
    AppError::WrongSessionState {
        state: state.as_str(),
        action,
    }
}

fn view_for(
    template: &WorkoutTemplate,
    plan: &Plan,
    scale: &FtpScale,
) -> Result<PreRideView, AppError> {
    let total_work_kj = plan.total_work_kj(scale)?;
    Ok(PreRideView {
        workout_id: template.id.clone(),
        name: template.name.clone(),
        description: template.description.clone(),
        template: template.clone(),
        plan: plan.clone(),
        repeat: template
            .repeat_group()
            .and(plan.repeat_count)
            .map(RepeatControl::new),
        ftp: scale.base(),
        ftp_min_w: FTP_MIN_W,
        ftp_max_w: FTP_MAX_W,
        start_scale_percent: scale.start_percent(),
        effective_ftp: scale.effective_ftp(),
        total_work_kj,
        scale_min_percent: (100 + SCALE_MIN_N) as u16,
        scale_max_percent: (100 + SCALE_MAX_N) as u16,
    })
}
