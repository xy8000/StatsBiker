//! Home: planned entries and remembered device lines (RC-01)

use crate::{
    AthleteSettingsDto, RepeatControlDto, WorkoutProfileDto, device_state_name, profile_dto,
};
use sb_app::{Capabilities, PlannedRow, PreRideView, READ_ONLY_TRAINER_REASON, WorkoutLibrary};
use sb_domain::{Block, DeviceRole, Plan, Target, TargetSpec, Watt};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One planned workout entry (WKT-20): a template scheduled on a date, with
/// the thumbnail profile its row draws (WKT-03, WKT-05).
///
/// `available` is `false` when the entry's template is no longer in the
/// library (the file was deleted, WKT-01): the entry is **listed, never
/// dropped** (WKT-20) — with `name` set to its workout id, `durationS` and
/// `blockCount` zero and an empty `profile` — and it is not choosable (the
/// UI renders it inert). Every other field describes the template.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PlannedEntryDto {
    pub workout_id: String,
    pub name: String,
    /// The local calendar date of the planned session, `YYYY-MM-DD`.
    pub date: String,
    /// Whether the entry's template is in the library; `false` keeps the
    /// entry listed as unavailable, not dropped.
    pub available: bool,
    pub duration_s: u32,
    pub block_count: usize,
    pub profile: WorkoutProfileDto,
}

/// One device line of the home screen's remembered-devices status and of the
/// pre-ride check (DEV-04, DEV-05, DEV-11, PLT-15).
///
/// `state` is a DEV-05 word (`idle`, `scanning`, `connecting`, `ready`,
/// One of the device lines the home screen and the pre-ride check show
/// (BE-14, PLT-12: the capabilities are a property of the device in hand).
///
/// `state` is the DEV-05 state word (`idle`, `scanning`, `connecting`,
/// `ready`, `degraded`, `reconnecting`, `lost`, `closed`); `role` is the
/// DEV-04 role the device holds (`control`, `power`, `cadence`, `heartRate`,
/// `speed`); `control`/`simulation`/`resistance`/`power`/`cadence`/
/// `heartRate`/`speed` say what the device can do at all. A trainer without
/// Control Point is `control: false`, with `missingCharacteristics` naming
/// `controlPoint` and `readOnlyReason` carrying the labelled reason the
/// disabled ERG and resistance controls show (DEV-01); recording stays
/// allowed. `ready` is the one-word answer the home line needs — connected
/// and usable for the ride (DEV-11).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceLineDto {
    pub id: String,
    pub name: String,
    pub role: &'static str,
    pub state: &'static str,
    pub control: bool,
    pub simulation: bool,
    pub resistance: bool,
    pub power: bool,
    pub cadence: bool,
    pub heart_rate: bool,
    pub speed: bool,
    /// The FTMS characteristics/features the device lacks (DEV-01), as the
    /// words the pre-ride check names (`controlPoint`, `feature`, …).
    pub missing_characteristics: Vec<String>,
    /// The labelled reason the trainer is read-only (DEV-01), when it is.
    pub read_only_reason: Option<String>,
    /// A Bluetooth contention note for this device (issue 286): `busy` (the
    /// adapter reported an OS busy/permission/authentication refusal) or
    /// `noAnswer` (a device that worked before failed repeatedly) — the UI
    /// says another program **may** be using it, never that one is.
    pub contention: Option<&'static str>,
    /// The adapter's connection limit, as the sentence the device line prints
    /// (DEV-14, device report F4): present after a connect the adapter refused
    /// because it cannot hold another link, with the links observed at that
    /// moment (and the maximum when the stack reported one). Absent on every
    /// other line; it never blames another program.
    pub connection_limit: Option<String>,
    pub ready: bool,
}

/// The one note a device line may carry: the Bluetooth contention suspicion
/// (#286) and the adapter's connection-limit sentence (DEV-14, F4). Both are
/// empty on a plain line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceNote {
    /// The contention word (`busy`, `noAnswer`), when the adapter saw one.
    pub contention: Option<&'static str>,
    /// The adapter's connection-limit sentence, when the adapter refused the
    /// link for want of a slot.
    pub connection_limit: Option<String>,
}

/// Fill one [`DeviceLineDto`] from the capabilities a device reported at
/// connect (DEV-01, PLT-12, BE-14). The shell's home and pre-ride lines come
/// through here, so the read-only label, its reason and the missing
/// characteristics cannot disagree with the capabilities.
pub fn device_line(
    id: &str,
    name: &str,
    role: &'static str,
    state: &'static str,
    capabilities: &Capabilities,
    ready: bool,
    note: DeviceNote,
) -> DeviceLineDto {
    let read_only_reason = if capabilities.control {
        None
    } else {
        capabilities
            .read_only_reason()
            // A trainer that reports no control without naming a missing
            // characteristic is still labelled read-only; a sensor carries
            // no read-only reason (its metrics are its own).
            .or_else(|| (role == "control").then_some(READ_ONLY_TRAINER_REASON))
            .map(str::to_owned)
    };
    DeviceLineDto {
        id: id.to_owned(),
        name: name.to_owned(),
        role,
        state,
        control: capabilities.control,
        simulation: capabilities.simulation,
        resistance: capabilities.resistance,
        power: capabilities.power,
        cadence: capabilities.cadence,
        heart_rate: capabilities.heart_rate,
        speed: capabilities.speed,
        missing_characteristics: capabilities
            .missing
            .items()
            .map(|missing| missing.word().to_owned())
            .collect(),
        read_only_reason,
        contention: note.contention,
        connection_limit: note.connection_limit,
        ready,
    }
}

/// Fill one [`DeviceLineDto`] from one entry of the device registry (DEV-05,
/// BE-15): the entry's role, its state word from the domain's single state
/// machine and the capabilities it reported at connect (DEV-01). The home
/// screen, the pre-ride check and the session snapshot all come through here,
/// so the read-only label, its reason, the missing characteristics and the
/// per-device state cannot disagree with the registry.
pub fn device_entry_line(entry: &sb_app::DeviceEntry) -> DeviceLineDto {
    device_line(
        entry.id.as_str(),
        &entry.name,
        device_role_word(entry.role),
        device_state_name(entry.state),
        &entry.capabilities,
        entry.ready(),
        DeviceNote {
            contention: entry.contention.map(sb_app::BleContention::word),
            connection_limit: entry
                .connection_limit
                .as_ref()
                .map(sb_domain::ConnectionLimit::sentence),
        },
    )
}

/// The home screen's one read (PLT-15, §8.6, WKT-20, WKT-26, DEV-11).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HomeDto {
    /// The workout the chooser highlights as the default choice: today's
    /// first planned entry, else the last workout ridden, else the first
    /// template in the library (§8.6).
    pub preselected_id: Option<String>,
    /// Planned workouts dated today (WKT-20), taken from the today-forward
    /// planned list and ordered by date with a stable order inside the day;
    /// the first is the planned entry the home screen offers. An entry whose
    /// template is missing stays listed with `available: false`.
    pub planned_today: Vec<PlannedEntryDto>,
    /// The remembered devices (DEV-11), one line each; they are `ready`
    /// before the first tap when the three-tap path holds.
    pub devices: Vec<DeviceLineDto>,
    /// The ride a crash or power cut left unfinished (DATA-01); `Some` shows
    /// `Resume` / `Start fresh`.
    pub unfinished_ride_id: Option<String>,
    /// Whether the `Free ride` entry is offered (WKT-26).
    pub can_free_ride: bool,
    /// Whether the FTP in force is the 200 W default rather than a value the
    /// athlete entered (WKT-16).
    pub ftp_is_default: bool,
}

/// A target value: absolute watts or a percentage of FTP (WKT-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum TargetValueDto {
    Watts { watts: u16 },
    PercentFtp { percent: u16 },
}

/// A block target: steady power or a ramp between two values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BlockDto {
    pub index: usize,
    pub label: String,
    pub kind: String,
    pub duration_s: u32,
    pub target: TargetDto,
    pub cadence_rpm: Option<u8>,
}

/// The adjusted plan: the block queue the session executes, with the repeat
/// count applied and the derived duration/work estimates (WKT-07…WKT-10).
/// `checksum` is the deterministic digest of the adjusted plan (WKT-10,
/// BE-25): the value the pre-ride check shows is the one Start compares the
/// executed plan against and the one the ride header records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PlanDto {
    pub workout_id: String,
    pub name: String,
    pub repeat_count: Option<u16>,
    pub blocks: Vec<BlockDto>,
    pub total_duration_s: u32,
    pub total_work_kj: u32,
    pub checksum: String,
}

/// The pre-ride check after `Choose` (tap 2, PLT-15): the plan plus its
/// render-ready profile (WKT-03, WKT-04, WKT-06, WKT-10 — rebuilt by
/// `set_repeats` with the adjusted repeat span), the FTP, the start scale
/// `n0` and the effective FTP at Start, the control mode carried into
/// the ride (WKT-17), one device line per device (DEV-05, DEV-11) and the
/// metrics no ready device supplies (§8.6 "3 + 1"). It is also the answer of
/// `save_settings` (the rebuilt check after the stored values changed). No
/// `maxHrBpm` in v0.1 (Q19 = a — it arrives with ANA-12 in v0.4) and no load
/// figure (Q18 = a).
///
/// Since the operator rule of 2026-12-20 every new ride starts at 100 % of
/// the base FTP: `startScalePercent` is always `100` and `effectiveFtpW` the
/// base FTP (kept on the wire so old clients and fixtures still parse).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PreRideDto {
    pub workout_id: String,
    pub name: String,
    pub description: String,
    pub plan: PlanDto,
    pub profile: WorkoutProfileDto,
    pub repeat: Option<RepeatControlDto>,
    pub ftp_w: u16,
    pub ftp_min_w: u16,
    pub ftp_max_w: u16,
    pub start_scale_percent: u16,
    pub effective_ftp_w: u16,
    pub scale_min_percent: u16,
    pub scale_max_percent: u16,
    /// The control mode carried into the ride: `erg` or `sim` (WKT-17).
    pub control_mode: &'static str,
    /// One line per device with its state (DEV-05, DEV-11, PLT-15).
    pub devices: Vec<DeviceLineDto>,
    /// The §8.6 "3 + 1" line: metrics no ready device supplies; GO still starts.
    pub missing_metrics: Vec<&'static str>,
    /// Whether the FTP in force is the 200 W default (WKT-16).
    pub ftp_is_default: bool,
}

/// The request patch of `save_settings` (UI-19, PLT-15, WKT-16): the one
/// athlete value the laptop L02 check edits, a partial write with at least
/// one field set. `ftpW` is the base FTP in whole watts, bounded by the
/// rebuilt [`PreRideDto`]'s `ftpMinW`/`ftpMaxW` (150–400 W, WKT-16).
///
/// There is **no start-scale field** (operator rule 2026-12-20): every new
/// ride starts at 100 % of the base FTP, so a persisted start scale is not a
/// setting the wire may write. The command answers with the
/// [`SaveSettingsAnswerDto`]: the rebuilt athlete settings read and — while a
/// workout is selected — the rebuilt pre-ride check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase", optional_fields)]
pub struct SaveSettingsDto {
    /// The base FTP in whole watts; omitted leaves the stored value untouched.
    pub ftp_w: Option<u16>,
}

/// The answer of `save_settings` (UI-19, PLT-15, WKT-16, issue #461): the FTP
/// write needs no selected workout — the Setup screen and the Settings FTP
/// dialog save while the host holds no selection — so the answer carries the
/// two reads the write changes, both rebuilt after the commit so the callers
/// render the core's figures and compute nothing themselves (ADR-0006).
///
/// `settings` is the `athlete_settings` read model ([`AthleteSettingsDto`])
/// in every session state: the stored FTP, its default flag, the effective
/// FTP, the start scale and the seven power zones' watt ranges at the new FTP.
/// `pre_ride` is the rebuilt pre-ride check ([`PreRideDto`]) while a workout
/// is selected — a `Selected` plan is re-priced by the rebuild — and `null`
/// when no workout is selected (the idle host on Setup and Settings) or a ride
/// runs: there the running ride's base changes only through `set_ftp`
/// (ADR-0020) and the pre-ride stepper is not on screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SaveSettingsAnswerDto {
    /// The `athlete_settings` read model rebuilt from the stored values.
    pub settings: AthleteSettingsDto,
    /// The rebuilt pre-ride check while a workout is selected; `null` otherwise.
    pub pre_ride: Option<PreRideDto>,
}

// --- Live readout: metrics, plan progress, notices and signals (RC-02) -----

/// The DEV-04 role word of the wire contract (`heartRate`, not the storage
/// word `heart_rate`).
pub(crate) fn device_role_word(role: DeviceRole) -> &'static str {
    match role {
        DeviceRole::Control => "control",
        DeviceRole::Power => "power",
        DeviceRole::Cadence => "cadence",
        DeviceRole::HeartRate => "heartRate",
        DeviceRole::Speed => "speed",
    }
}

// --- Ride detail and export contract (RC-05, DATA-05, DATA-13) --------------

/// One planned entry from the list (WKT-20) with the profile its row draws
/// (WKT-03, WKT-05). The template is resolved against `library`: when it is
/// missing the entry is still rendered — `available: false`, its workout id as
/// the name, zero duration/blocks and an empty profile — so a deleted template
/// stays listed as unavailable instead of disappearing.
pub fn planned_entry_dto(row: &PlannedRow, library: &WorkoutLibrary, ftp: Watt) -> PlannedEntryDto {
    match row.template(library) {
        Some(template) => {
            let plan = template
                .default_plan()
                .expect("a validated template builds its default plan");
            PlannedEntryDto {
                workout_id: row.workout_id.as_str().to_owned(),
                name: template.name.clone(),
                date: row.date.to_string(),
                available: true,
                duration_s: plan.total_duration_s,
                block_count: plan.blocks.len(),
                profile: profile_dto(&plan, template, ftp),
            }
        }
        None => PlannedEntryDto {
            workout_id: row.workout_id.as_str().to_owned(),
            name: row.workout_id.as_str().to_owned(),
            date: row.date.to_string(),
            available: false,
            duration_s: 0,
            block_count: 0,
            profile: WorkoutProfileDto {
                blocks: Vec::new(),
                repeat: None,
                ftp_w: ftp.value(),
            },
        },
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
        kind: block.kind.as_str().to_string(),
        duration_s: block.duration_s,
        target: target_dto(&block.target),
        cadence_rpm: block.cadence_rpm,
    }
}

/// The adjusted plan as the JSON string the replicated session document
/// carries (issue 695): the [`PlanDto`] shape, parsed back by the contract on
/// every member.
pub fn plan_to_json(plan: &Plan, total_work_kj: u32) -> String {
    serde_json::to_string(&plan_dto(plan, total_work_kj)).unwrap_or_default()
}

pub fn plan_dto(plan: &Plan, total_work_kj: u32) -> PlanDto {
    PlanDto {
        workout_id: plan.workout_id.as_str().to_owned(),
        name: plan.name.clone(),
        repeat_count: plan.repeat_count,
        blocks: plan.blocks.iter().map(block_dto).collect(),
        total_duration_s: plan.total_duration_s,
        total_work_kj,
        checksum: plan.checksum().to_string(),
    }
}

/// What the shell knows beside the chosen plan when it fills the pre-ride
/// check (PLT-15, §8.6, WKT-16, WKT-17, DEV-11): the control mode carried
/// into the ride, the device lines the check shows and whether the FTP in
/// force is the 200 W default. `missingMetrics` is derived from `devices` by
/// [`missing_metrics`], so the §8.6 line and the device rows cannot disagree.
#[derive(Debug, Clone, PartialEq)]
pub struct PreRideContext {
    /// The control mode carried into the ride: `erg` or `sim` (WKT-17).
    pub control_mode: &'static str,
    /// One line per device, as the check and the home screen show it.
    pub devices: Vec<DeviceLineDto>,
    /// Whether the FTP in force is the 200 W default (WKT-16).
    pub ftp_is_default: bool,
}

/// The metrics no ready device line supplies (§8.6 "3 + 1"), in the fixed
/// order `control`, `power`, `cadence`, `heartRate`.
///
/// A capability counts as supplied only by a device line that is `ready`
/// (connected and usable for the ride); an empty list is the primary path,
/// and a named metric is the one extra step the check screen states — GO
/// still starts the ride, so a missing metric is named rather than hidden.
pub fn missing_metrics(devices: &[DeviceLineDto]) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if !supplied(devices, |line| line.control) {
        missing.push("control");
    }
    if !supplied(devices, |line| line.power) {
        missing.push("power");
    }
    if !supplied(devices, |line| line.cadence) {
        missing.push("cadence");
    }
    if !supplied(devices, |line| line.heart_rate) {
        missing.push("heartRate");
    }
    missing
}

fn supplied(devices: &[DeviceLineDto], can: impl Fn(&DeviceLineDto) -> bool) -> bool {
    devices.iter().any(|line| line.ready && can(line))
}

/// The pre-ride check after `Choose` (tap 2, PLT-15).
pub fn pre_ride_dto(view: &PreRideView, context: PreRideContext) -> PreRideDto {
    let missing_metrics = missing_metrics(&context.devices);
    PreRideDto {
        workout_id: view.workout_id.as_str().to_owned(),
        name: view.name.clone(),
        description: view.description.clone(),
        plan: plan_dto(&view.plan, view.total_work_kj),
        profile: profile_dto(&view.plan, &view.template, view.ftp),
        repeat: view.repeat.as_ref().map(RepeatControlDto::from),
        ftp_w: view.ftp.value(),
        ftp_min_w: view.ftp_min_w,
        ftp_max_w: view.ftp_max_w,
        start_scale_percent: view.start_scale_percent,
        effective_ftp_w: view.effective_ftp.value(),
        scale_min_percent: view.scale_min_percent,
        scale_max_percent: view.scale_max_percent,
        control_mode: context.control_mode,
        devices: context.devices,
        missing_metrics,
        ftp_is_default: context.ftp_is_default,
    }
}
