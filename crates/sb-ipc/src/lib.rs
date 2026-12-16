//! The UI ↔ shell contract.
//!
//! The web UI is a view over commands; it never sees a domain type, a port or a
//! device. This crate is the one place where a ride becomes JSON, which is what
//! keeps `serde` out of `sb-domain` and `sb-ports` (ADR-0004) while still
//! giving the UI something to render.
//!
//! Field names are camelCase because that is what the TypeScript side reads;
//! the mapping is explicit rather than a global rename so a wire change is a
//! compile error here, not a silent one in the UI.

#![forbid(unsafe_code)]

use serde::Serialize;
use ts_rs::TS;

use sb_app::{
    LibraryListing, PreRideView, RepeatControl, SessionSnapshot, WorkoutLibrary, WorkoutRow,
};
use sb_domain::{Block, Plan, Target, TargetSpec, WorkoutId};

/// One row the live view plots (W2). Numeric fields are optional because a
/// missing strap is `N.A.` on screen, not a zero (LIVE-01).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SampleDto {
    pub seq: u64,
    pub t_ms: i64,
    pub power_w: Option<u16>,
    pub cadence_rpm: Option<u8>,
    pub heart_rate_bpm: Option<u8>,
}

impl From<&sb_domain::Sample> for SampleDto {
    fn from(s: &sb_domain::Sample) -> Self {
        Self {
            seq: s.seq,
            t_ms: s.at.as_millis(),
            power_w: s.power.map(|w| w.value()),
            cadence_rpm: s.cadence_rpm,
            heart_rate_bpm: s.heart_rate_bpm,
        }
    }
}

/// Everything the workout screen needs for one frame. Deliberately flat: the
/// UI composes, the core decides.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RideStateDto {
    pub ride_id: String,
    pub elapsed_ms: i64,
    pub target_w: Option<u16>,
    /// §9.2 state name, lower-case, as the UI's status strip shows it.
    pub setpoint: &'static str,
    pub paused: bool,
    pub enforcing: bool,
    pub samples: usize,
}

pub mod ts;

pub fn setpoint_name(state: sb_domain::SetpointState) -> &'static str {
    use sb_domain::SetpointState as S;
    match state {
        S::Idle => "idle",
        S::Requested => "requested",
        S::Applied => "applied",
        S::Drift => "drift",
        S::Retrying => "retrying",
        S::Advisory => "advisory",
        S::Warned => "warned",
        S::Diverted => "diverted",
        S::Resolved => "resolved",
    }
}

/// Map a live session to the view model.
pub fn ride_state(ride: &sb_app::RideSession<'_>) -> RideStateDto {
    let setpoint = ride.setpoint();
    RideStateDto {
        ride_id: ride.ride().as_str().to_owned(),
        elapsed_ms: ride.ride_time().as_millis(),
        target_w: setpoint.target().map(|w| w.value()),
        setpoint: setpoint_name(setpoint.state()),
        paused: ride.is_paused(),
        enforcing: setpoint.is_enforcing(),
        samples: ride.samples().len(),
    }
}

/// An error as the UI receives it. `retryable` is decided by the application
/// layer, so the UI never learns what a `PortError` is.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ErrorDto {
    pub message: String,
    pub retryable: bool,
}

impl From<&sb_app::AppError> for ErrorDto {
    fn from(e: &sb_app::AppError) -> Self {
        Self {
            message: e.to_string(),
            retryable: e.is_retryable(),
        }
    }
}

/// What this client can do (PLT-12: a property of the device in hand).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CapabilitiesDto {
    pub ble: bool,
    pub ant: bool,
    pub platform: String,
}

/// The result of pairing, as the pre-ride check renders it (PLT-15).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PairedDto {
    pub device_id: String,
    pub control: bool,
    pub power: bool,
    pub cadence: bool,
    pub elapsed_ms: u64,
}

// --- Workout library, plan and the three-tap flow (PLT-15, WKT-19) ----------

/// The repeat stepper state before Start (WKT-06, WKT-08): whole blocks only,
/// `1..=99`, with the bounds the UI disables at.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RepeatControlDto {
    pub count: u16,
    pub min: u16,
    pub max: u16,
}

/// One row of the workout library (WKT-03, WKT-27).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutSummaryDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub starter: bool,
    pub slot_minutes: Option<u16>,
    pub duration_s: u32,
    pub block_count: usize,
    pub repeat: Option<RepeatControlDto>,
}

/// One starter slot group; an empty list is still a group on screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LibrarySlotDto {
    pub slot_minutes: u16,
    pub workouts: Vec<WorkoutSummaryDto>,
}

/// The chooser list: `yourWorkouts` above the four slots (WKT-27), with the
/// PLT-15 pre-selected entry when the shell has one.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutLibraryDto {
    pub your_workouts: Vec<WorkoutSummaryDto>,
    pub slots: Vec<LibrarySlotDto>,
    pub preselected_id: Option<String>,
}

/// A target value: absolute watts or a percentage of FTP (WKT-02).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum TargetValueDto {
    Watts { watts: u16 },
    PercentFtp { percent: u16 },
}

/// A block target: steady power or a ramp between two values.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum TargetDto {
    Power {
        value: TargetValueDto,
    },
    Ramp {
        from: TargetValueDto,
        to: TargetValueDto,
    },
}

/// One block in the session plan's queue (WKT-10).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BlockDto {
    pub index: usize,
    pub label: String,
    pub kind: &'static str,
    pub duration_s: u32,
    pub target: TargetDto,
    pub cadence_rpm: Option<u8>,
}

/// The adjusted plan: the block queue the session executes, with the repeat
/// count applied and the derived duration/work estimates (WKT-07…WKT-10).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PlanDto {
    pub workout_id: String,
    pub name: String,
    pub repeat_count: Option<u16>,
    pub blocks: Vec<BlockDto>,
    pub total_duration_s: u32,
    pub total_work_kj: u32,
}

/// The pre-ride check after `Choose` (tap 2, PLT-15): the plan plus the FTP,
/// the stored start scale `n0` and the effective FTP at Start.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PreRideDto {
    pub workout_id: String,
    pub name: String,
    pub description: String,
    pub plan: PlanDto,
    pub repeat: Option<RepeatControlDto>,
    pub ftp_w: u16,
    pub start_scale_percent: u16,
    pub effective_ftp_w: u16,
    pub scale_min_percent: u16,
    pub scale_max_percent: u16,
}

/// Everything the live/workout screen needs from the flow, in any of the
/// three states `idle`, `selected`, `running` (PLT-15, WKT-19, LIVE-12).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SessionStateDto {
    pub state: &'static str,
    pub workout_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub plan: Option<PlanDto>,
    pub repeat: Option<RepeatControlDto>,
    pub ride_id: Option<String>,
    pub elapsed_ms: i64,
    pub paused: bool,
    pub in_lead_in: bool,
    pub block_index: Option<usize>,
    pub block_count: usize,
    /// The current block's full target; while paused, the value resume writes.
    pub target_w: Option<u16>,
    /// The value last written to the trainer (20 % of the target while paused).
    pub written_target_w: Option<u16>,
    pub setpoint: &'static str,
    pub enforcing: bool,
    pub samples: usize,
    pub ftp_w: u16,
    pub start_scale_percent: u16,
    pub scale_percent: u16,
    pub effective_ftp_w: u16,
    pub can_scale_up: bool,
    pub can_scale_down: bool,
}

impl From<&RepeatControl> for RepeatControlDto {
    fn from(control: &RepeatControl) -> Self {
        Self {
            count: control.count,
            min: control.min,
            max: control.max,
        }
    }
}

impl From<&WorkoutRow> for WorkoutSummaryDto {
    fn from(row: &WorkoutRow) -> Self {
        Self {
            id: row.id.as_str().to_owned(),
            name: row.name.clone(),
            description: row.description.clone(),
            starter: row.starter,
            slot_minutes: row.slot_minutes,
            duration_s: row.duration_s,
            block_count: row.block_count,
            repeat: row.repeat.as_ref().map(RepeatControlDto::from),
        }
    }
}

/// The chooser list (tap 1, PLT-15) with the pre-selected entry highlighted.
pub fn library_dto(library: &WorkoutLibrary, preselected: Option<&WorkoutId>) -> WorkoutLibraryDto {
    let listing: LibraryListing = library.list();
    WorkoutLibraryDto {
        your_workouts: listing
            .your_workouts
            .iter()
            .map(WorkoutSummaryDto::from)
            .collect(),
        slots: listing
            .slots
            .iter()
            .map(|slot| LibrarySlotDto {
                slot_minutes: slot.slot_minutes,
                workouts: slot.workouts.iter().map(WorkoutSummaryDto::from).collect(),
            })
            .collect(),
        preselected_id: preselected.map(|id| id.as_str().to_owned()),
    }
}

fn target_value_dto(target: Target) -> TargetValueDto {
    match target {
        Target::Absolute(watts) => TargetValueDto::Watts {
            watts: watts.value(),
        },
        Target::PercentFtp(percent) => TargetValueDto::PercentFtp { percent },
    }
}

fn target_dto(spec: &TargetSpec) -> TargetDto {
    match spec {
        TargetSpec::Power(target) => TargetDto::Power {
            value: target_value_dto(*target),
        },
        TargetSpec::Ramp { from, to } => TargetDto::Ramp {
            from: target_value_dto(*from),
            to: target_value_dto(*to),
        },
    }
}

fn block_dto(block: &Block) -> BlockDto {
    BlockDto {
        index: block.index,
        label: block.label.clone(),
        kind: block.kind.as_str(),
        duration_s: block.duration_s,
        target: target_dto(&block.target),
        cadence_rpm: block.cadence_rpm,
    }
}

fn plan_dto(plan: &Plan, total_work_kj: u32) -> PlanDto {
    PlanDto {
        workout_id: plan.workout_id.as_str().to_owned(),
        name: plan.name.clone(),
        repeat_count: plan.repeat_count,
        blocks: plan.blocks.iter().map(block_dto).collect(),
        total_duration_s: plan.total_duration_s,
        total_work_kj,
    }
}

/// The pre-ride check after `Choose` (tap 2, PLT-15).
pub fn pre_ride_dto(view: &PreRideView) -> PreRideDto {
    PreRideDto {
        workout_id: view.workout_id.as_str().to_owned(),
        name: view.name.clone(),
        description: view.description.clone(),
        plan: plan_dto(&view.plan, view.total_work_kj),
        repeat: view.repeat.as_ref().map(RepeatControlDto::from),
        ftp_w: view.ftp.value(),
        start_scale_percent: view.start_scale_percent,
        effective_ftp_w: view.effective_ftp.value(),
        scale_min_percent: view.scale_min_percent,
        scale_max_percent: view.scale_max_percent,
    }
}

/// The flow's state in any of `idle`, `selected`, `running`.
pub fn session_state(snapshot: &SessionSnapshot) -> SessionStateDto {
    SessionStateDto {
        state: snapshot.state.as_str(),
        workout_id: snapshot
            .workout_id
            .as_ref()
            .map(|id| id.as_str().to_owned()),
        name: snapshot.name.clone(),
        description: snapshot.description.clone(),
        plan: snapshot
            .plan
            .as_ref()
            .map(|plan| plan_dto(plan, snapshot.total_work_kj.unwrap_or(0))),
        repeat: snapshot.repeat.as_ref().map(RepeatControlDto::from),
        ride_id: snapshot
            .ride_id
            .as_ref()
            .map(|ride| ride.as_str().to_owned()),
        elapsed_ms: snapshot.elapsed_ms,
        paused: snapshot.paused,
        in_lead_in: snapshot.in_lead_in,
        block_index: snapshot.block_index,
        block_count: snapshot.block_count,
        target_w: snapshot.target_w.map(|watts| watts.value()),
        written_target_w: snapshot.written_target_w.map(|watts| watts.value()),
        setpoint: setpoint_name(snapshot.setpoint),
        enforcing: snapshot.enforcing,
        samples: snapshot.samples,
        ftp_w: snapshot.ftp.value(),
        start_scale_percent: snapshot.start_scale_percent,
        scale_percent: snapshot.scale_percent,
        effective_ftp_w: snapshot.effective_ftp.value(),
        can_scale_up: snapshot.can_scale_up,
        can_scale_down: snapshot.can_scale_down,
    }
}
