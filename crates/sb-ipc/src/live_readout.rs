//! Live readout: metrics, plan progress, notices and signals (RC-02)

use crate::{DeviceLineDto, PlanDto, RepeatControlDto, device_entry_line, plan_dto, setpoint_name};
use sb_app::{LiveReadout, RideSignal, SessionSnapshot};
use sb_domain::{FREE_TARGET_MAX_W, FREE_TARGET_MIN_W, FREE_TARGET_STEP_W, Zone};
use serde::Serialize;
use ts_rs::TS;

/// The current interval's averages (LIVE-01's right-hand column): `null` per
/// metric when its source has no sample in the interval yet — `N.A.` on
/// screen, never a zero (LIVE-01, LIVE-06).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct IntervalAvgDto {
    pub power_w: Option<u16>,
    pub heart_rate_bpm: Option<u8>,
    pub cadence_rpm: Option<u8>,
}

/// One block of the plan's overview (LIVE-04, LIVE-11): the overview strip
/// and the zone progress bar are drawn from this list in plan order. `zone`
/// is the block's ANA-11 zone word (`z1` … `z7`, style guide §13; a 90 % FTP
/// block is `z3`), `heightPermille` its target as per-mille of FTP and
/// `targetW` the same target in watts against the ride's effective FTP; a
/// free ride has no plan and an empty overview.
///
/// A ramp carries its endpoints next to the mean: `fromPermille`/`toPermille`
/// are the declared heights and `fromW`/`toW` the resolved, half-up rounded
/// endpoint watts the runtime writes at block start and block end. A steady
/// block has `from == to == height`/`targetW` (ADR-0008, issue #324).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OverviewBlockDto {
    pub label: String,
    /// The segment kind word (`warmup`, `work`, `recovery`, `steady`, `cooldown`).
    pub kind: &'static str,
    pub duration_s: u32,
    /// The block's zone word, `z1` … `z7` (ANA-11).
    pub zone: &'static str,
    /// The block's target as per-mille of FTP (90 % FTP → 900); a ramp's mean.
    pub height_permille: u32,
    /// The target's start height as per-mille of the base FTP.
    pub from_permille: u32,
    /// The target's end height as per-mille of the base FTP.
    pub to_permille: u32,
    /// The block's target in watts against the ride's effective FTP; a ramp's
    /// target is the mean of its resolved endpoint watts.
    pub target_w: u16,
    /// The target's start in watts against the ride's effective FTP.
    pub from_w: u16,
    /// The target's end in watts against the ride's effective FTP.
    pub to_w: u16,
}

/// One sample of the live graph (LIVE-02, LIVE-03, LIVE-10): ride-relative
/// milliseconds and the two plotted channels. Cadence is a number in the live
/// stats strip, never a trace, so it is never part of this series; a metric
/// with no source at that moment is `null`, never a zero.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LiveSampleDto {
    /// Ride-clock time of the sample (the basis for freshness and gaps).
    pub t_ms: i64,
    /// Plan-clock time of the same sample (ISSUE-274): the core's plan clock
    /// at the moment the sample was recorded, `None` on a free ride. Every
    /// graph element plots this clock on a planned ride, so a skipped block
    /// (`Next`) moves trace, playhead, zone band and overview together.
    pub plan_t_ms: Option<i64>,
    pub power_w: Option<u16>,
    pub heart_rate_bpm: Option<u8>,
}

/// The live graph's sample series (LIVE-02, LIVE-03, LIVE-10): the core sends
/// every recorded sample carrying power and/or heart rate, stamped with the
/// plan clock (`planTMs`), so the screen plots the DTO instead of buffering
/// its own polls (a reload keeps the trace). The series is neither decimated
/// nor cut at the plan span: on a ride that continues past the plan end,
/// `planTMs` passes the plan's total and the graph's x axis grows with the
/// ridden time (ISSUE-332). A
/// metric with no source is `null` at that sample and a gap stays a hole,
/// never an interpolated value. A free ride (WKT-26, operator decision
/// 2026-12-20) draws the same series of the watts actually ridden, with no
/// plan band; it is filled from its own samples like a planned ride's.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LiveGraphDto {
    pub samples: Vec<LiveSampleDto>,
}

/// One Race Mode notice (NTC-01, NTC-02, NTC-04, §9.5).
///
/// `id` is stable and unique within the ride — a standing notice reopened by
/// a tap is a new occurrence with its own `id` and its own 8 s. `severity` is
/// `info`, `success`, `warning` or `danger`; `phase` is `warmup` or `work`,
/// frozen when the notice is raised; `tone` is true only for a warm-up notice
/// with audio enabled (NTC-03); `actionability` is `recoverable` (no action
/// group at all) or `actionable` (the slots `actions` carries: `pause` then
/// `sim` in ERG, `pause` alone in SIM — NTC-04, NFR-30); `raisedAtMs` and
/// `clearsAtMs` are ride-relative
/// milliseconds, `clearsAtMs = raisedAtMs + 8 000` fixed at raise time and
/// moved by no tap or dialog; `standing` says the condition still holds after
/// its announcement clears (the standing row, NTC-01); `state` is the §9.5
/// lifecycle word: `raised`, `escalated`, `acknowledged` or `resolved`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct NoticeDto {
    pub id: String,
    /// `info`, `success`, `warning` or `danger`.
    pub severity: &'static str,
    /// True only for a warm-up notice with audio enabled (NTC-03).
    pub tone: bool,
    /// `warmup` or `work`, frozen when the notice is raised.
    pub phase: &'static str,
    pub title: String,
    pub body: String,
    /// `recoverable` (no actions) or `actionable` (NTC-04, NFR-30).
    pub actionability: &'static str,
    /// The action slots the notice offers, in their fixed order, while it is
    /// actionable — `["pause", "sim"]` in ERG, `["pause"]` in SIM (NTC-04: a
    /// notice offers only actions that do something in the control mode; Sim
    /// in SIM would be the no-op) — else `null`.
    pub actions: Option<Vec<&'static str>>,
    /// Ride-relative milliseconds when the notice was raised.
    pub raised_at_ms: i64,
    /// Ride-relative milliseconds when the 8 s announcement ends.
    pub clears_at_ms: i64,
    /// The condition still holds: the standing row stays (NTC-01).
    pub standing: bool,
    /// `raised`, `escalated`, `acknowledged` or `resolved` (§9.5).
    pub state: &'static str,
}

/// One signal of a poll (WKT-21, NTC-03), consumed once per poll.
///
/// `id` is stable and unique within the ride (`<kind>-<counter>`), minted by
/// the core's signal tracker; the UI consumes each id once instead of deriving
/// an identity from the kind and block. `kind` is `countdownStart` (an interval
/// of 16 s or more about to end: four short beeps then the long boundary tone),
/// `shortCountdownStart` (an interval of 15 s or less: `bip, beeeep`),
/// `intervalBoundary` (the long beep exactly on the boundary), `workoutEnd`, or
/// `noticeTone` (a warm-up notice's tone, linked by `noticeId` — a `work`-phase
/// notice raises no tone signal). `blockIndex` is the block the signal belongs
/// to: the interval about to end for a countdown, the boundary's block for
/// `intervalBoundary`, the executing block for `noticeTone`, `null` for
/// `workoutEnd`. `noticeId` names the notice of a `noticeTone` and is `null`
/// for every other kind. `countdownMs` is the span from a countdown signal to
/// the interval boundary (4000 for `countdownStart`; the interval's full
/// duration for `shortCountdownStart`) and `null` for every other kind;
/// `beepIntervalMs` is the spacing between the four short beeps of a
/// `countdownStart` (1000) and `null` for every other kind. The UI therefore
/// owns neither the signal identity nor the 1 s beep spacing.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SignalDto {
    /// Stable and unique within the ride: `<kind>-<counter>`.
    pub id: String,
    /// `countdownStart`, `shortCountdownStart`, `intervalBoundary`, `workoutEnd` or `noticeTone`.
    pub kind: &'static str,
    /// The block the signal belongs to; `null` for `workoutEnd`.
    pub block_index: Option<usize>,
    /// The notice of a `noticeTone`; `null` for every other kind.
    pub notice_id: Option<String>,
    /// Milliseconds from a countdown signal to the boundary; `null` otherwise.
    pub countdown_ms: Option<u32>,
    /// Spacing of the four short beeps of a `countdownStart`; `null` otherwise.
    pub beep_interval_ms: Option<u32>,
}

impl From<&RideSignal> for SignalDto {
    fn from(signal: &RideSignal) -> Self {
        Self {
            id: signal.id.clone(),
            kind: signal.kind.as_str(),
            block_index: signal.block_index,
            notice_id: signal.notice_id.clone(),
            countdown_ms: signal.countdown_ms,
            beep_interval_ms: signal.beep_interval_ms,
        }
    }
}

/// The live read model while a session runs (LIVE-01, LIVE-04, LIVE-06,
/// LIVE-10, LIVE-11, LIVE-12, WKT-26): per-metric current value, resolved
/// source and age/stale flag; the current interval's averages; remaining
/// times; the target zone; the plan overview (with every block's target in
/// watts) and progress; the graph's bounded sample series; the free-ride
/// facts; the notices and the poll's signals.
///
/// A metric with no source is `null` in value, source and age and `stale` is
/// `false` — the screen shows `N.A.`, never a zero (LIVE-01, LIVE-06). The
/// `*Source` fields name the device the metric was resolved from (DEV-04);
/// the metric is the field they are named after. `*AgeMs` is the age of that
/// source's last sample at snapshot time (`null` with no source) and `*Stale`
/// is true once the age passed the staleness threshold (LIVE-06). `targetZone`
/// is the ANA-11 zone word of the current target (`z1` … `z7`, `null` on a
/// free ride or with no target); `toleranceW` is the ERG-02 tolerance band
/// half-width of that target in watts (`max(10 W, 5 % of target)`, the one
/// rule the D1 fault decision and the LIVE-01 gauge share, `null` on a free
/// ride or with no target); `progressPermille` runs 0…1000 through the
/// plan (0 on a free ride); `gearLevel` is the ride's SIM gear `0..=9`
/// while SIM is in force — on a planned ride and on a free ride alike
/// (the `RESISTANCE n / 9` stat, WKT-26, operator decision 2026-12-23;
/// planned rides included since issue 346) — and `null` otherwise: in ERG the
/// ride holds its ERG target (`SessionStateDto.targetW`) instead and the gear
/// stat is empty; `leadInRemainingMs` counts the 5 s resume
/// lead-in down to 0 (0 when no lead-in runs, LIVE-12); `blockRemainingMs` and
/// `workoutRemainingMs` are the plan's remaining times on the domain clock (0
/// on a free ride); `planElapsedMs` is the plan clock the ride has reached —
/// uncapped, so it passes the plan's total when the ride continues past the
/// plan end (ISSUE-332) and the live graph's x axis follows the ridden time
/// (`null` on a free ride).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LiveReadoutDto {
    pub power_w: Option<u16>,
    /// The resolved power source as `<device>:<metric>` (DEV-04, BE-16):
    /// the `SourceId::key()` of the device the priority resolved power from.
    pub power_source: Option<String>,
    /// Age of power's last sample at snapshot time.
    pub power_age_ms: Option<i64>,
    /// Power's source passed the staleness threshold (LIVE-06).
    pub power_stale: bool,
    pub cadence_rpm: Option<u8>,
    /// The resolved cadence source as `<device>:cadence` (DEV-04, BE-16).
    pub cadence_source: Option<String>,
    /// Age of cadence's last sample at snapshot time.
    pub cadence_age_ms: Option<i64>,
    /// Cadence's source passed the staleness threshold (LIVE-06).
    pub cadence_stale: bool,
    pub heart_rate_bpm: Option<u8>,
    /// The resolved heart-rate source as `<device>:hr` (DEV-04, BE-16).
    pub heart_rate_source: Option<String>,
    /// Age of heart rate's last sample at snapshot time.
    pub heart_rate_age_ms: Option<i64>,
    /// Heart rate's source passed the staleness threshold (LIVE-06).
    pub heart_rate_stale: bool,
    pub interval_avg: IntervalAvgDto,
    pub block_remaining_ms: i64,
    pub workout_remaining_ms: i64,
    /// The plan clock the ride has reached, uncapped by the plan length
    /// (ISSUE-332): it passes the plan's total when the ride continues past
    /// the plan end, so the live graph's x axis extends with the ridden time;
    /// `null` on a free ride.
    pub plan_elapsed_ms: Option<i64>,
    /// The current target's ANA-11 zone word, `z1` … `z7`; `null` on a free ride.
    pub target_zone: Option<&'static str>,
    /// The ERG tolerance band half-width in watts of the current target at
    /// the ride clock — for a ramp the momentary target, the same watts
    /// `SessionStateDto.targetW` carries: `max(10 W, 5 % of target)`, whole
    /// watts, rounded half-up (ERG-02, §9.3; LIVE-01). The D1 fault rule and
    /// the gauge's middle third read this one figure, so the gauge never
    /// computes the tolerance itself; `null` on a free ride or with no target.
    pub tolerance_w: Option<u16>,
    pub overview: Vec<OverviewBlockDto>,
    /// The graph's bounded series (LIVE-02, LIVE-10): actual power and heart
    /// rate; a free ride draws the watts actually ridden with no plan band.
    pub graph: LiveGraphDto,
    /// Progress through the plan, 0 … 1000 per-mille (0 on a free ride).
    pub progress_permille: u32,
    /// A session with no plan (WKT-26).
    pub free_ride: bool,
    /// The ride's SIM gear `0..=9` while SIM is in force (WKT-26, operator
    /// decision 2026-12-23; a planned ride too since issue 346): gear 0 = no
    /// resistance, gear 9 the highest step; `null` in ERG (the ERG target
    /// takes that place) and with no ride.
    pub gear_level: Option<u8>,
    /// The 5 s resume lead-in still running, 0 when none is (LIVE-12).
    pub lead_in_remaining_ms: i64,
    /// Which power the ERG loop regulates on, as `<device>:power` (DEV-04,
    /// BE-16): the control device's own power measurement. With no Power
    /// Match the displayed `powerSource` may differ; the screen states this
    /// one so the rider knows the trainer regulates on its own power. `null`
    /// when no control device with a power measurement is ready.
    pub erg_regulates_on: Option<String>,
    pub notices: Vec<NoticeDto>,
    pub signals: Vec<SignalDto>,
}

/// The live read model of a running session as the UI contract carries it
/// (RC-02, LIVE-01, LIVE-06, LIVE-10, LIVE-11, LIVE-12): BE-04's
/// [`LiveReadout`] mapped one-to-one.
///
/// A metric without a sample stays `null` in value, source and age with
/// `stale` false — never a zero; a stale metric keeps its last value and its
/// age. `notices` is BE-11's notice record mapped one-to-one, and `signals`
/// are the signals raised on the snapshot's poll.
pub fn live_readout_dto(live: &LiveReadout) -> LiveReadoutDto {
    fn resolved_source(
        device: &Option<sb_domain::DeviceId>,
        metric: sb_domain::Metric,
    ) -> Option<String> {
        device
            .as_ref()
            .map(|id| sb_domain::SourceId::new(id.clone(), metric).key())
    }
    LiveReadoutDto {
        power_w: live.power.value.map(|watts| watts.value()),
        power_source: resolved_source(&live.power.source, sb_domain::Metric::Power),
        power_age_ms: live.power.age_ms,
        power_stale: live.power.stale,
        cadence_rpm: live.cadence.value,
        cadence_source: resolved_source(&live.cadence.source, sb_domain::Metric::Cadence),
        cadence_age_ms: live.cadence.age_ms,
        cadence_stale: live.cadence.stale,
        heart_rate_bpm: live.heart_rate.value,
        heart_rate_source: resolved_source(&live.heart_rate.source, sb_domain::Metric::HeartRate),
        heart_rate_age_ms: live.heart_rate.age_ms,
        heart_rate_stale: live.heart_rate.stale,
        interval_avg: IntervalAvgDto {
            power_w: live.interval_avg.power_w.map(|watts| watts.value()),
            heart_rate_bpm: live.interval_avg.heart_rate_bpm,
            cadence_rpm: live.interval_avg.cadence_rpm,
        },
        block_remaining_ms: live.block_remaining_ms,
        workout_remaining_ms: live.workout_remaining_ms,
        plan_elapsed_ms: live.plan_elapsed_ms,
        target_zone: live.target_zone.map(Zone::word),
        tolerance_w: live.tolerance_w.map(|watts| watts.value()),
        overview: live
            .overview
            .iter()
            .map(|block| OverviewBlockDto {
                label: block.label.clone(),
                kind: block.kind,
                duration_s: block.duration_s,
                zone: block.zone.word(),
                height_permille: block.height_permille,
                from_permille: block.from_permille,
                to_permille: block.to_permille,
                target_w: block.target_w.value(),
                from_w: block.from_w.value(),
                to_w: block.to_w.value(),
            })
            .collect(),
        graph: LiveGraphDto {
            samples: live
                .graph
                .iter()
                .map(|sample| LiveSampleDto {
                    t_ms: sample.t_ms,
                    plan_t_ms: sample.plan_t_ms,
                    power_w: sample.power_w.map(|watts| watts.value()),
                    heart_rate_bpm: sample.heart_rate_bpm,
                })
                .collect(),
        },
        progress_permille: live.progress_permille,
        free_ride: live.free_ride,
        gear_level: live.gear_level,
        lead_in_remaining_ms: live.lead_in_remaining_ms,
        erg_regulates_on: resolved_source(&live.erg_regulates_on, sb_domain::Metric::Power),
        notices: live.notices.iter().map(notice_view_dto).collect(),
        signals: live.signals.iter().map(SignalDto::from).collect(),
    }
}

/// One notice of the live read model mapped onto the RC-02 contract (BE-11):
/// the record's frozen fields, the action slots the notice offers in the
/// control mode while actionable (`pause`, `sim` in ERG; `pause` in SIM) and
/// the body copy the core wrote (§9.5, NTC-01, NTC-04, NFR-30).
pub fn notice_view_dto(view: &sb_app::NoticeView) -> NoticeDto {
    let notice = &view.notice;
    NoticeDto {
        id: notice.id.clone(),
        severity: notice.severity.word(),
        tone: notice.tone,
        phase: notice.phase.word(),
        title: view.title.clone(),
        body: view.body.clone(),
        actionability: notice.actionability.word(),
        actions: notice
            .action_slots()
            .map(|slots| slots.iter().map(|action| action.word()).collect()),
        raised_at_ms: notice.raised_at.as_millis(),
        clears_at_ms: notice.expires_at.as_millis(),
        standing: notice.is_standing(),
        state: notice.state.word(),
    }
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
    /// A ramp's target is the momentary value at the ride clock — the start
    /// endpoint before its first tick (and on a selected but unstarted plan),
    /// the end endpoint at the block end. On a free ride (WKT-26, operator
    /// decision 2026-12-20) this is the manual ERG watt target while ERG is
    /// in force — and stays as the SIM reference after a switch back — `null`
    /// in the initial SIM ride.
    pub target_w: Option<u16>,
    /// The value last written to the trainer (20 % of the target while paused).
    pub written_target_w: Option<u16>,
    pub setpoint: &'static str,
    pub enforcing: bool,
    /// The control mode in force on the ride: `erg` or `sim` (WKT-18, §8.8); in
    /// SIM the target is a reference and no setpoint is written. A free ride
    /// switches between SIM (manual resistance) and ERG (manual watt target).
    pub control_mode: &'static str,
    pub samples: usize,
    pub ftp_w: u16,
    pub start_scale_percent: u16,
    pub scale_percent: u16,
    pub effective_ftp_w: u16,
    pub can_scale_up: bool,
    pub can_scale_down: bool,
    /// The free-ride target stepper's bounds and step in watts (WKT-26,
    /// operator decision 2026-12-20): the core's [`sb_domain::FreeTarget`]
    /// bounds, sent so the UI does no bound arithmetic of its own. Present for
    /// planned rides too — the values are the domain's fixed limits.
    pub free_target_min_w: u16,
    pub free_target_max_w: u16,
    pub free_target_step_w: u16,
    /// The live readout while a session runs (LIVE-01, LIVE-06); `null`
    /// before GO. BE-04's live read model fills it.
    pub live: Option<LiveReadoutDto>,
    /// The devices the registry holds and their DEV-05 state, one line each
    /// (BE-15): empty while no device is connected — a ride may start that
    /// way and still records.
    pub devices: Vec<DeviceLineDto>,
}

// --- Short-ride end decision (SYNC-18) --------------------------------------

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
        control_mode: snapshot.control_mode.as_str(),
        samples: snapshot.samples,
        ftp_w: snapshot.ftp.value(),
        start_scale_percent: snapshot.start_scale_percent,
        scale_percent: snapshot.scale_percent,
        effective_ftp_w: snapshot.effective_ftp.value(),
        can_scale_up: snapshot.can_scale_up,
        can_scale_down: snapshot.can_scale_down,
        free_target_min_w: FREE_TARGET_MIN_W,
        free_target_max_w: FREE_TARGET_MAX_W,
        free_target_step_w: FREE_TARGET_STEP_W,
        // The live read model of BE-04: `null` before GO, the readout while
        // the ride runs.
        live: snapshot.live.as_ref().map(live_readout_dto),
        // The device registry (BE-15): one line per device, state per device.
        devices: snapshot.devices.iter().map(device_entry_line).collect(),
    }
}

// --- History: the ride history read contract (RC-04) ------------------------
