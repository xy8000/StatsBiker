//! The live read model of a running ride (BE-04, RC-02): per-metric
//! freshness, the current interval's averages, the plan's remaining times and
//! progress, the target's zone and the plan's overview.
//!
//! Everything here is pure arithmetic over the samples the ride has already
//! recorded and the domain clock reading the caller passes in — no port, no
//! adapter, no wall clock. [`crate::SessionHost`] assembles the readout on
//! every snapshot and `sb-ipc` maps it one-to-one onto `LiveReadoutDto`.
//!
//! A metric that has no sample is `None` in value, source and age and is not
//! stale — the screen shows `N.A.`, never a zero (LIVE-01, LIVE-06). Each
//! metric carries its own age and stale flag, so one silent source never
//! hides the others (LIVE-06, LIVE-10).

use std::collections::BTreeMap;

use sb_domain::{
    Block, DeviceId, FtpScale, Metric, Millis, Plan, Sample, Watt, Zone, erg_tolerance,
    momentary_target, zone_of_permille,
};

use crate::devices::ResolvedSources;
use crate::notices::NoticeView;
use crate::signals::RideSignal;

/// A source is stale once the age of its last sample reaches 2 000 ms.
///
/// Two seconds is twice the 1 Hz sample period — the same "twice the expected
/// period" that opens a gap (DEV-06) — so a source that missed its sample is
/// marked stale by the time the second one is due, which is the "visible stale
/// indicator within 2 s of a dropout" of LIVE-06 (NFR-04).
pub const STALE_AFTER_MS: i64 = 2_000;

/// One metric's current reading from the ride's samples: the newest sample
/// that carried it, the device it came from and the age of that sample at
/// snapshot time (LIVE-01, LIVE-06, LIVE-10, DEV-04).
///
/// When the registry resolved a source for the metric (BE-16), only samples
/// of that device count: the resolved source decides what the metric shows,
/// never whichever device happened to report last. With no resolved source
/// (no ready candidate in the registry) the newest sample carrying the metric
/// is used, so a ride whose registry was never populated still reads its log.
///
/// Age is ride-relative like the samples it is measured from, so a pause
/// freezes it with the clock (LIVE-12). `stale` is true once `age_ms` reaches
/// [`STALE_AFTER_MS`]; a metric with no sample at all is `None`/`None`/`None`
/// and never stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricReading<T> {
    pub value: Option<T>,
    /// The device the metric is resolved from (DEV-04): the source the
    /// registry resolved, or the device of the newest sample when no source
    /// was resolved.
    pub source: Option<DeviceId>,
    /// Age of that sample at snapshot time.
    pub age_ms: Option<i64>,
    /// The source passed the staleness threshold.
    pub stale: bool,
}

impl<T> MetricReading<T> {
    fn absent() -> Self {
        Self {
            value: None,
            source: None,
            age_ms: None,
            stale: false,
        }
    }
}

/// The current interval's averages (LIVE-01's right-hand column): the mean of
/// the samples of each metric inside the executing block, `None` per metric
/// when no sample in the interval carried it — `N.A.` on screen, never a zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalAvg {
    pub power_w: Option<Watt>,
    pub heart_rate_bpm: Option<u8>,
    pub cadence_rpm: Option<u8>,
}

/// One block of the plan's overview (LIVE-04, LIVE-11): the overview strip
/// and the zone progress bar are drawn from this list in plan order. `zone` is
/// the block's ANA-11 zone and `height_permille` its target as per-mille of
/// FTP — the same height the pre-ride profile draws, so the strip and the
/// profile cannot disagree.
///
/// A ramp keeps both endpoints next to its mean: `from_permille`/`to_permille`
/// are the declared heights and `from_w`/`to_w` the resolved, half-up rounded
/// endpoint watts the runtime writes at block start and block end
/// (`momentary_target`), so the profile, the graph's plan fill and the ride
/// screen can draw the slope. A steady block carries the same value on both
/// sides (`from == to == height`/`target_w`); `height_permille` and
/// `target_w` remain the mean for zone, strip and progress bar (ADR-0008).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewBlock {
    pub label: String,
    /// The segment kind word (`warmup`, `work`, `recovery`, `steady`, `cooldown`).
    pub kind: &'static str,
    pub duration_s: u32,
    /// The block's zone from its profile height (ANA-11).
    pub zone: Zone,
    /// The block's target as per-mille of FTP (90 % FTP → 900); a ramp's mean.
    pub height_permille: u32,
    /// The target's start height as per-mille of the base FTP.
    pub from_permille: u32,
    /// The target's end height as per-mille of the base FTP.
    pub to_permille: u32,
    /// The block's target in watts against the ride's effective FTP; a ramp's
    /// target is the mean of its resolved endpoint watts.
    pub target_w: Watt,
    /// The target's start in watts against the ride's effective FTP — a
    /// steady block's wattage, a ramp's first endpoint.
    pub from_w: Watt,
    /// The target's end in watts against the ride's effective FTP.
    pub to_w: Watt,
}

/// One point of the live graph series (LIVE-02, LIVE-10): the ride's
/// ride-relative time, the plan-clock time of the same sample and the two
/// plotted channels. Cadence is not a trace.
///
/// `t_ms` stays the ride clock (the basis for freshness and gaps);
/// `plan_t_ms` is the plan clock at the moment the sample was recorded —
/// `None` on a free ride, which has no plan. Every graph element (trace,
/// playhead, zone band, overview cursor, axis window) plots the plan clock on
/// a planned ride, so a skipped block (`Next`) moves all of them together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveSample {
    pub t_ms: i64,
    pub plan_t_ms: Option<i64>,
    pub power_w: Option<Watt>,
    pub heart_rate_bpm: Option<u8>,
}

/// The plan time of a ride-clock instant: the last offset entry whose ride
/// start is at or before `ride_ms` applies; before any entry the offset is 0.
///
/// `plan_offsets` is the ride's table of `(start_ride_ms, offset_ms)` entries,
/// appended at every block change (a natural boundary keeps the offset, a
/// manual `Next` adds the skipped remainder). `plan_t = ride_t + offset`.
pub fn plan_time_of(plan_offsets: &[(i64, i64)], ride_ms: i64) -> i64 {
    let mut offset = 0i64;
    for &(start_ride_ms, offset_ms) in plan_offsets {
        if start_ride_ms > ride_ms {
            break;
        }
        offset = offset_ms;
    }
    ride_ms.saturating_add(offset)
}

/// The live read model while a session runs (LIVE-01, LIVE-04, LIVE-06,
/// LIVE-10, LIVE-11, LIVE-12): per-metric current value, source and age/stale
/// flag; the interval's averages; the plan's remaining times, progress and
/// overview; the target zone; the lead-in and the poll's signals.
///
/// The fields that only a free ride fills (`free_ride`, `gear_level`)
/// are carried from RC-02 on; a planned ride has `free_ride = false` and no
/// gear level. `notices` is the notice book's record (BE-11, NTC-01):
/// one entry per notice of the ride in raise order, a resolved record
/// included (the UI treats it as inactive).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveReadout {
    pub power: MetricReading<Watt>,
    pub cadence: MetricReading<u8>,
    pub heart_rate: MetricReading<u8>,
    pub interval_avg: IntervalAvg,
    /// Remaining time in the executing block, on the domain clock.
    pub block_remaining_ms: i64,
    /// Remaining time in the whole plan, on the domain clock.
    pub workout_remaining_ms: i64,
    /// The plan clock the ride has reached at this poll (ISSUE-332):
    /// `plan_time_of(plan_offsets, now)`, the very clock `graph[].plan_t_ms`
    /// stamps on the samples, and **uncapped by the plan length** — a ride
    /// that continues past the plan end keeps counting, so the live graph's
    /// x axis extends with the ridden time instead of stopping at the plan
    /// end. `None` on a free ride, which has no plan. The remaining times and
    /// `progress_permille` stay clamped to the plan (they are the overview's
    /// 0 … 1000 progress, not the graph's clock).
    pub plan_elapsed_ms: Option<i64>,
    /// The current target's ANA-11 zone; `None` with no target.
    pub target_zone: Option<Zone>,
    /// The ERG tolerance band half-width of the current target in watts
    /// (`max(10 W, 5 % of target)`, ERG-02, §9.3) — the same figure the D1
    /// fault rule reads, so the LIVE-01 gauge cannot disagree with it; `None`
    /// with no target.
    pub tolerance_w: Option<Watt>,
    pub overview: Vec<OverviewBlock>,
    /// The graph's bounded series (LIVE-02, LIVE-10): actual power and heart
    /// rate; a free ride draws the watts actually ridden with no plan band
    /// (WKT-26, operator decision 2026-12-20).
    pub graph: Vec<LiveSample>,
    /// Progress through the plan, 0 … 1000 per-mille.
    pub progress_permille: u32,
    /// A session with no plan (WKT-26; starts with BE-22).
    pub free_ride: bool,
    /// The free ride's SIM gear `0..=9` while SIM is in force (WKT-26,
    /// operator decision 2026-12-23); `None` in ERG, where the free ride holds
    /// its manual watt target instead.
    pub gear_level: Option<u8>,
    /// The 5 s resume lead-in still running, 0 when none is (LIVE-12).
    pub lead_in_remaining_ms: i64,
    /// The device whose power the ERG loop regulates on (DEV-04, BE-16): the
    /// control device's own power measurement. `None` when no control device
    /// is ready or it measures no power. With no Power Match this is where
    /// the ERG loop reads its feedback, even while the displayed power comes
    /// from another source.
    pub erg_regulates_on: Option<DeviceId>,
    /// The notice records of the ride with the UI copy (NTC-01, NTC-04).
    pub notices: Vec<NoticeView>,
    /// Signals raised on this poll, consumed once (WKT-21).
    pub signals: Vec<RideSignal>,
}

/// The ride-time window of a sample: whole ride-time seconds, so every
/// reading inside `[start_ms, start_ms + 1 000)` belongs to one workout/graph
/// update window (LIVE-01, LIVE-02, issue #678).
fn window_of(at_ms: i64) -> (i64, i64) {
    let start_ms = at_ms.div_euclid(1_000) * 1_000;
    (start_ms, start_ms.saturating_add(1_000))
}

/// A sampled metric value the live read model can average: the whole watts of
/// power and the `u8` cadence/heart-rate counts.
pub trait SampleValue: Copy {
    fn to_u32(self) -> u32;
    fn from_u32(value: u32) -> Self;
}

impl SampleValue for Watt {
    fn to_u32(self) -> u32 {
        u32::from(self.value())
    }

    fn from_u32(value: u32) -> Self {
        Watt::saturating(u16::try_from(value).unwrap_or(u16::MAX))
    }
}

impl SampleValue for u8 {
    fn to_u32(self) -> u32 {
        u32::from(self)
    }

    fn from_u32(value: u32) -> Self {
        u8::try_from(value).unwrap_or(u8::MAX)
    }
}

/// The half-up mean of `sum` over `count` values (LIVE-01, #678).
fn half_up_mean(sum: u64, count: u64) -> u32 {
    u32::try_from((sum + count / 2) / count).unwrap_or(u32::MAX)
}

/// The newest sample that carried one metric, with its value averaged over the
/// 1 s ride-time window of that sample: source device, age at `now_ms`, and
/// whether that age reached `stale_after_ms` (LIVE-01, LIVE-06, #678).
///
/// `resolved` is the device the registry resolved for this metric (DEV-04,
/// BE-16): when set, only samples whose `source.device` is that device count.
/// When `None`, the newest sample carrying the metric is used.
///
/// A sensor that delivers faster than the 1 s workout/graph update (a 4 Hz
/// batch stamped with one ride time) contributes every measurement of the
/// metric from the same source inside the window aligned to whole ride-time
/// seconds: the value is their half-up mean, never the last reading. A 1 Hz
/// source has one sample per window, so it reads its sample unchanged. The
/// source, `age_ms` and `stale` stay those of the newest sample.
pub fn metric_reading<T: SampleValue>(
    samples: &[Sample],
    now_ms: i64,
    stale_after_ms: i64,
    resolved: Option<&DeviceId>,
    pick: impl Fn(&Sample) -> Option<T>,
) -> MetricReading<T> {
    let Some(newest) = samples.iter().rev().find(|sample| {
        !resolved.is_some_and(|device| &sample.source.device != device) && pick(sample).is_some()
    }) else {
        return MetricReading::absent();
    };
    let device = &newest.source.device;
    let at_ms = newest.at.as_millis();
    let (start_ms, end_ms) = window_of(at_ms);
    let mut sum: u64 = 0;
    let mut count: u64 = 0;
    for sample in samples {
        if &sample.source.device != device {
            continue;
        }
        let sample_ms = sample.at.as_millis();
        if sample_ms < start_ms || sample_ms >= end_ms {
            continue;
        }
        if let Some(value) = pick(sample) {
            sum += u64::from(value.to_u32());
            count += 1;
        }
    }
    let age = now_ms.saturating_sub(at_ms).max(0);
    MetricReading {
        value: Some(T::from_u32(half_up_mean(sum, count))),
        source: Some(device.clone()),
        age_ms: Some(age),
        stale: age >= stale_after_ms,
    }
}

/// The sources whose displayed readings are stale right now (NTC-01, LIVE-06):
/// one entry per device with its stale metrics in the fixed DEV-04 order
/// (power, cadence, heart rate), computed from the very same
/// [`metric_reading`] rule the LIVE-06 labels read — so the stale notice and
/// the stale label can never disagree.
///
/// A metric whose resolved source is fresh, or which has no reading at all,
/// adds nothing: a failover to another ready source keeps the display fresh
/// and therefore raises no notice. Speed is not a displayed metric in v0.1
/// (ADR-0009) and never opens a notice.
pub fn stale_source_metrics(
    samples: &[Sample],
    now_ms: i64,
    resolved: &ResolvedSources,
) -> Vec<(DeviceId, Vec<Metric>)> {
    let power = metric_reading(
        samples,
        now_ms,
        STALE_AFTER_MS,
        resolved.get(Metric::Power),
        |sample| sample.power,
    );
    let cadence = metric_reading(
        samples,
        now_ms,
        STALE_AFTER_MS,
        resolved.get(Metric::Cadence),
        |sample| sample.cadence_rpm,
    );
    let heart_rate = metric_reading(
        samples,
        now_ms,
        STALE_AFTER_MS,
        resolved.get(Metric::HeartRate),
        |sample| sample.heart_rate_bpm,
    );
    let readings = [
        (Metric::Power, power.source, power.stale),
        (Metric::Cadence, cadence.source, cadence.stale),
        (Metric::HeartRate, heart_rate.source, heart_rate.stale),
    ];
    let mut stale: Vec<(DeviceId, Vec<Metric>)> = Vec::new();
    for (metric, source, is_stale) in readings {
        if !is_stale {
            continue;
        }
        let Some(device) = source else {
            continue;
        };
        match stale.iter_mut().find(|(known, _)| known == &device) {
            Some((_, metrics)) => metrics.push(metric),
            None => stale.push((device, vec![metric])),
        }
    }
    stale
}

/// Whether `device` delivered a sample inside the stale window at `now_ms`:
/// its own newest sample is younger than twice the expected period. This is
/// the condition that takes a standing source notice back and ends that
/// device's reconnect ladder (NTC-01, DEV-07) — the same threshold
/// [`metric_reading`] applies.
pub fn source_is_fresh(samples: &[Sample], now_ms: i64, device: &DeviceId) -> bool {
    samples.iter().rev().any(|sample| {
        &sample.source.device == device
            && now_ms.saturating_sub(sample.at.as_millis()) < STALE_AFTER_MS
    })
}

/// The ride time of `device`'s newest sample, `None` when it never delivered
/// one. With [`source_is_fresh`] this says whether the device is delivering
/// again after a loss edge (NTC-01, DEV-07).
pub fn latest_sample_at(samples: &[Sample], device: &DeviceId) -> Option<Millis> {
    samples
        .iter()
        .rev()
        .find(|sample| &sample.source.device == device)
        .map(|sample| sample.at)
}

/// The mean of the samples of one metric recorded from `since_ms` (the start
/// of the executing block) on, rounded half-up; `None` when none of them
/// carried the metric.
fn average(
    samples: &[Sample],
    since_ms: i64,
    pick: impl Fn(&Sample) -> Option<u32>,
) -> Option<u16> {
    let mut sum: u64 = 0;
    let mut count: u64 = 0;
    for sample in samples {
        if sample.at.as_millis() < since_ms {
            continue;
        }
        if let Some(value) = pick(sample) {
            sum += u64::from(value);
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    Some(u16::try_from((sum + count / 2) / count).unwrap_or(u16::MAX))
}

/// The current interval's averages from the samples recorded since the block
/// started (a manual `Next` moves that start, so a skipped block's samples
/// belong to no interval).
pub fn interval_avg(samples: &[Sample], since_ms: i64) -> IntervalAvg {
    IntervalAvg {
        power_w: average(samples, since_ms, |s| s.power.map(|w| u32::from(w.value())))
            .map(Watt::saturating),
        heart_rate_bpm: average(samples, since_ms, |s| s.heart_rate_bpm.map(u32::from))
            .map(|v| u8::try_from(v).unwrap_or(u8::MAX)),
        cadence_rpm: average(samples, since_ms, |s| s.cadence_rpm.map(u32::from))
            .map(|v| u8::try_from(v).unwrap_or(u8::MAX)),
    }
}

/// Where the athlete is in the plan on the domain clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanClock {
    pub block_remaining_ms: i64,
    pub workout_remaining_ms: i64,
    pub progress_permille: u32,
}

/// The plan's remaining times and progress from the ride clock.
///
/// `ride_time_ms` is the ride's elapsed time (frozen while paused, LIVE-12)
/// and `block_started_at_ms` the ride time the executing block began — the
/// ride start for block 0, the time of the manual `Next` otherwise (WKT-12).
/// Time past the block's end counts as the block finished: the remaining
/// times never go negative, so until the block advances (BE-09) they hold at
/// the boundary instead of running below zero. `workout_remaining_ms` and
/// `progress_permille` are derived from the same completed time, so they
/// always sum to the plan.
pub fn plan_clock(
    plan: &Plan,
    block_index: usize,
    block_started_at_ms: i64,
    ride_time_ms: i64,
) -> PlanClock {
    let block_duration_ms = plan
        .block(block_index)
        .map_or(0, |block| i64::from(block.duration_s) * 1_000);
    let elapsed_in_block = ride_time_ms
        .saturating_sub(block_started_at_ms)
        .clamp(0, block_duration_ms);
    let completed_before_ms: i64 = plan
        .blocks
        .iter()
        .take(block_index.min(plan.len()))
        .map(|block| i64::from(block.duration_s) * 1_000)
        .sum();
    let total_ms: i64 = plan
        .blocks
        .iter()
        .map(|block| i64::from(block.duration_s) * 1_000)
        .sum();
    let completed_ms = completed_before_ms + elapsed_in_block;
    let progress_permille = if total_ms <= 0 {
        0
    } else {
        ((completed_ms * 1_000 + total_ms / 2) / total_ms).clamp(0, 1_000) as u32
    };
    PlanClock {
        block_remaining_ms: block_duration_ms - elapsed_in_block,
        workout_remaining_ms: (total_ms - completed_ms).max(0),
        progress_permille,
    }
}

/// The ANA-11 zone of a target in watts: the watts read as `% FTP` of the
/// effective FTP. Used with the momentary target at ride time (BE-09, LIVE-01)
/// so the zone follows a ramp instead of standing at its start.
pub fn target_zone_watts(watts: Watt, scale: &FtpScale) -> Option<Zone> {
    let effective = u32::from(scale.effective_ftp().value());
    if effective == 0 {
        return None;
    }
    let permille = (u32::from(watts.value()) * 1_000 + effective / 2) / effective;
    Some(zone_of_permille(permille))
}

/// The ERG tolerance band half-width of the block's target at `elapsed_ms`
/// into the block: [`erg_tolerance`] of the block's momentary target at the
/// ride's scale (ERG-02, §9.3, LIVE-01). The target is the same watts
/// `SessionSnapshot::target_w` and the gauge's centre dot carry — for a ramp
/// its momentary value, so the gauge's middle third travels with the target
/// instead of standing at the ramp's start. `None` when there is no
/// resolvable target.
pub fn tolerance_w(block: &Block, scale: &FtpScale, elapsed_ms: i64) -> Option<Watt> {
    let target = momentary_target(block, scale, elapsed_ms).ok()?;
    Some(erg_tolerance(target))
}

/// The ANA-11 zone of the block's target at the ride's scale — the block's
/// resolved start target (kept for callers that want the block as declared;
/// a running ride uses [`target_zone_watts`] with the momentary target).
pub fn target_zone(block: &Block, scale: &FtpScale) -> Option<Zone> {
    let resolved = scale.resolve_spec(&block.target).ok()?;
    target_zone_watts(resolved.start(), scale)
}

/// The plan's blocks as the overview strip and the zone progress bar draw
/// them (LIVE-04, LIVE-11), against the base FTP — the same heights and zones
/// the pre-ride profile drew, so a `% FTP` block keeps its zone and height
/// while the scale steps (only the watts it resolves to move).
///
/// The watts come from the ride's own [`FtpScale`] — the same `resolve_spec`
/// the runtime's `momentary_target` uses — so a block's endpoint and mean
/// watts never drift from the target the trainer receives by the whole-watt
/// rounding of `effective_ftp` (issue #324, F1).
pub fn overview(plan: &Plan, base_ftp: Watt, scale: &FtpScale) -> Vec<OverviewBlock> {
    plan.blocks
        .iter()
        .map(|block| {
            let height_permille = block.target.permille_of(base_ftp);
            let (from_permille, to_permille) = block.target.permille_range_of(base_ftp);
            let resolved = scale.resolve_spec(&block.target).ok();
            let from_w = resolved.map_or_else(|| Watt::saturating(0), |r| r.start());
            let to_w = resolved.map_or_else(|| Watt::saturating(0), |r| r.to);
            let target_w = resolved.map_or_else(|| Watt::saturating(0), |r| r.average());
            OverviewBlock {
                label: block.label.clone(),
                kind: block.kind.as_str(),
                duration_s: block.duration_s,
                zone: zone_of_permille(height_permille),
                height_permille,
                from_permille,
                to_permille,
                target_w,
                from_w,
                to_w,
            }
        })
        .collect()
}

/// The live graph series from the ride's recorded samples (LIVE-02, LIVE-10):
/// one point per 1 s ride-time window carrying power and/or heart rate,
/// cadence excluded (#678).
///
/// Power and heart rate are each averaged (half-up) over the samples of that
/// window that carried the channel; `t_ms` is the newest sample's timestamp in
/// the window, so a 1 Hz source keeps its exact timestamps. `plan_offsets` is
/// the ride's plan-clock table (`None` on a free ride, where every point
/// carries `plan_t_ms = None`).
pub fn live_graph(samples: &[Sample], plan_offsets: Option<&[(i64, i64)]>) -> Vec<LiveSample> {
    struct Window {
        t_ms: i64,
        power_sum: u64,
        power_count: u64,
        heart_sum: u64,
        heart_count: u64,
    }
    let mut windows: BTreeMap<i64, Window> = BTreeMap::new();
    for sample in samples {
        if sample.power.is_none() && sample.heart_rate_bpm.is_none() {
            continue;
        }
        let t_ms = sample.at.as_millis();
        let window = windows.entry(t_ms.div_euclid(1_000)).or_insert(Window {
            t_ms,
            power_sum: 0,
            power_count: 0,
            heart_sum: 0,
            heart_count: 0,
        });
        if t_ms > window.t_ms {
            window.t_ms = t_ms;
        }
        if let Some(power) = sample.power {
            window.power_sum += u64::from(power.value());
            window.power_count += 1;
        }
        if let Some(heart_rate) = sample.heart_rate_bpm {
            window.heart_sum += u64::from(heart_rate);
            window.heart_count += 1;
        }
    }
    windows
        .into_values()
        .map(|window| {
            let t_ms = window.t_ms;
            LiveSample {
                t_ms,
                plan_t_ms: plan_offsets.map(|offsets| plan_time_of(offsets, t_ms)),
                power_w: (window.power_count > 0)
                    .then(|| Watt::from_u32(half_up_mean(window.power_sum, window.power_count))),
                heart_rate_bpm: (window.heart_count > 0)
                    .then(|| u8::from_u32(half_up_mean(window.heart_sum, window.heart_count))),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{
        DeviceId, Millis, Segment, SegmentKind, SourceId, Target, TargetSpec, TemplatePart,
        WorkoutId, WorkoutTemplate, build_plan,
    };

    fn watts(v: u16) -> Watt {
        Watt::new(v).unwrap()
    }

    fn source(device: &str) -> SourceId {
        SourceId::new(DeviceId::new(device), sb_domain::Metric::Power)
    }

    fn sample(seq: u64, at_ms: i64, device: &str, power: Option<u16>) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(at_ms),
            source: source(device),
            power: power.map(watts),
            cadence_rpm: Some(90),
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    fn plan_of(blocks: &[(SegmentKind, &str, u32, u16)]) -> Plan {
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-plan-clock").unwrap(),
            "Plan clock",
            "Blocks for the read model arithmetic.",
            false,
            None,
            blocks
                .iter()
                .map(|(kind, label, duration_s, percent)| {
                    TemplatePart::Segment(Segment {
                        kind: *kind,
                        label: (*label).to_owned(),
                        duration_s: *duration_s,
                        target: TargetSpec::Power(Target::PercentFtp(*percent)),
                        cadence_rpm: None,
                    })
                })
                .collect(),
        )
        .unwrap();
        build_plan(&template, None).unwrap()
    }

    #[test]
    fn a_missing_metric_is_none_everywhere_and_never_stale() {
        let samples = [sample(1, 1_000, "kickr", Some(200))];
        let reading = metric_reading(&samples, 10_000, STALE_AFTER_MS, None, |s| s.heart_rate_bpm);
        assert_eq!(reading.value, None);
        assert_eq!(reading.source, None);
        assert_eq!(reading.age_ms, None);
        assert!(!reading.stale);
    }

    #[test]
    fn the_newest_sample_wins_and_the_age_crosses_stale_at_two_seconds() {
        let samples = [
            sample(1, 1_000, "old-meter", Some(180)),
            sample(2, 8_000, "kickr", Some(200)),
        ];
        let fresh = metric_reading(&samples, 9_999, STALE_AFTER_MS, None, |s| s.power);
        assert_eq!(fresh.value, Some(watts(200)));
        assert_eq!(fresh.source, Some(DeviceId::new("kickr")));
        assert_eq!(fresh.age_ms, Some(1_999));
        assert!(!fresh.stale, "one millisecond short of the threshold");

        let stale = metric_reading(&samples, 10_000, STALE_AFTER_MS, None, |s| s.power);
        assert_eq!(stale.value, Some(watts(200)), "the last value is kept");
        assert_eq!(stale.age_ms, Some(2_000));
        assert!(stale.stale, "2 000 ms old is stale (LIVE-06)");
    }

    #[test]
    fn a_metric_whose_source_stopped_ages_while_the_other_keeps_updating() {
        // The first sample had heart rate, the newer ones only power.
        let mut samples = vec![Sample {
            seq: 1,
            at: Millis::from_millis(1_000),
            source: source("kickr"),
            power: Some(watts(200)),
            cadence_rpm: Some(90),
            heart_rate_bpm: Some(140),
            speed_kmh: None,
        }];
        samples.push(sample(2, 3_000, "kickr", Some(205)));
        samples.push(sample(3, 4_000, "kickr", Some(210)));

        let heart = metric_reading(&samples, 4_000, STALE_AFTER_MS, None, |s| s.heart_rate_bpm);
        assert_eq!(heart.value, Some(140));
        assert_eq!(heart.age_ms, Some(3_000));
        assert!(heart.stale, "heart rate went stale");

        let power = metric_reading(&samples, 4_000, STALE_AFTER_MS, None, |s| s.power);
        assert_eq!(power.value, Some(watts(210)));
        assert_eq!(power.age_ms, Some(0));
        assert!(!power.stale, "power kept updating");
    }

    #[test]
    fn the_interval_average_takes_only_samples_since_the_block_start_and_rounds_half_up() {
        let samples = [
            sample(1, 1_000, "kickr", Some(400)),
            sample(2, 201_000, "kickr", Some(200)),
            sample(3, 202_000, "kickr", Some(200)),
            sample(4, 203_000, "kickr", Some(201)),
        ];
        let avg = interval_avg(&samples, 200_000);
        assert_eq!(
            avg.power_w,
            Some(watts(200)),
            "201 + 200 + 200 = 601 / 3 = 200.33 → 200"
        );
        assert_eq!(avg.cadence_rpm, Some(90));
        assert_eq!(avg.heart_rate_bpm, None, "no heart rate in the interval");

        // Mean 201.5 rounds half-up to 202.
        let samples = [
            sample(1, 201_000, "kickr", Some(201)),
            sample(2, 202_000, "kickr", Some(202)),
        ];
        assert_eq!(interval_avg(&samples, 200_000).power_w, Some(watts(202)));
        assert_eq!(
            interval_avg(&samples, 300_000),
            IntervalAvg {
                power_w: None,
                heart_rate_bpm: None,
                cadence_rpm: None,
            },
            "no sample after the block start"
        );
    }

    #[test]
    fn remaining_times_and_progress_are_plan_math_on_the_clock() {
        let plan = plan_of(&[
            (SegmentKind::Warmup, "Warm-up", 300, 50),
            (SegmentKind::Work, "Work", 120, 100),
            (SegmentKind::Cooldown, "Cool-down", 60, 50),
        ]);
        // 480 s in total: 300 + 120 + 60.
        let start = plan_clock(&plan, 0, 0, 0);
        assert_eq!(start.block_remaining_ms, 300_000);
        assert_eq!(start.workout_remaining_ms, 480_000);
        assert_eq!(start.progress_permille, 0);

        let mid = plan_clock(&plan, 0, 0, 150_000);
        assert_eq!(mid.block_remaining_ms, 150_000);
        assert_eq!(mid.workout_remaining_ms, 330_000);
        assert_eq!(
            mid.progress_permille, 313,
            "150 / 480 = 312.5 → 313 half-up"
        );

        // In block 1 (the work block started at 300 s), 60 s in.
        let block_one = plan_clock(&plan, 1, 300_000, 360_000);
        assert_eq!(block_one.block_remaining_ms, 60_000);
        assert_eq!(block_one.workout_remaining_ms, 120_000);
        assert_eq!(block_one.progress_permille, 750, "360 / 480 = 750");

        // Past the block's end the remaining time holds at zero until the
        // block advances; the workout keeps its later blocks.
        let overdue = plan_clock(&plan, 1, 300_000, 999_000);
        assert_eq!(overdue.block_remaining_ms, 0);
        assert_eq!(
            overdue.workout_remaining_ms, 60_000,
            "only the cool-down left"
        );
        assert_eq!(overdue.progress_permille, 875, "420 / 480 = 875");

        // The last block done: nothing left, 1000 per-mille.
        let done = plan_clock(&plan, 2, 420_000, 480_000);
        assert_eq!(done.block_remaining_ms, 0);
        assert_eq!(done.workout_remaining_ms, 0);
        assert_eq!(done.progress_permille, 1_000);
    }

    #[test]
    fn a_manual_next_restarts_the_block_clock_where_the_athlete_skipped() {
        let plan = plan_of(&[
            (SegmentKind::Warmup, "Warm-up", 300, 50),
            (SegmentKind::Work, "Work", 120, 100),
        ]);
        // Skipped to block 1 at 10 s of ride time; 30 s into the new block.
        let after_skip = plan_clock(&plan, 1, 10_000, 40_000);
        assert_eq!(after_skip.block_remaining_ms, 90_000);
        assert_eq!(after_skip.workout_remaining_ms, 90_000);
        assert_eq!(
            after_skip.progress_permille, 786,
            "300 s of the warm-up counts as done: 330 of 420 s = 785.7 → 786"
        );
    }

    #[test]
    fn the_target_zone_is_the_resolved_target_against_the_effective_ftp() {
        let plan = plan_of(&[
            (SegmentKind::Warmup, "Warm-up", 300, 50),
            (SegmentKind::Work, "Work", 120, 90),
            (SegmentKind::Work, "Threshold", 120, 100),
            (SegmentKind::Work, "VO2", 120, 115),
        ]);
        let scale = FtpScale::starting_at(watts(200), 0);
        assert_eq!(
            target_zone(plan.block(0).unwrap(), &scale),
            Some(Zone::Z1),
            "50 % FTP is Z1"
        );
        assert_eq!(
            target_zone(plan.block(1).unwrap(), &scale),
            Some(Zone::Z3),
            "90 % FTP is Z3"
        );
        assert_eq!(
            target_zone(plan.block(2).unwrap(), &scale),
            Some(Zone::Z4),
            "100 % FTP is Z4"
        );
        assert_eq!(
            target_zone(plan.block(3).unwrap(), &scale),
            Some(Zone::Z5),
            "115 % FTP is Z5"
        );

        // A 1 % step moves the effective FTP and with it the % the absolute
        // watts stand for; a % FTP target keeps its zone at any scale.
        let scaled = FtpScale::starting_at(watts(200), 10);
        assert_eq!(
            target_zone(plan.block(1).unwrap(), &scaled),
            Some(Zone::Z3),
            "90 % of 220 W is still 90 % FTP"
        );

        // An absolute target is read against the effective FTP in force.
        let absolute = Block {
            index: 0,
            label: "Absolute".into(),
            kind: SegmentKind::Steady,
            duration_s: 60,
            target: TargetSpec::Power(Target::Absolute(watts(220))),
            cadence_rpm: None,
        };
        assert_eq!(
            target_zone(&absolute, &scaled),
            Some(Zone::Z4),
            "220 of 220 W"
        );
        assert_eq!(
            target_zone(&absolute, &scale),
            Some(Zone::Z5),
            "220 of 200 W"
        );
        assert_eq!(
            target_zone(&absolute, &FtpScale::starting_at(Watt::ZERO, 0)),
            None,
            "a zero FTP cannot name a zone"
        );
    }

    #[test]
    fn the_tolerance_is_the_erg_rule_on_the_resolved_target_not_the_ftp() {
        let plan = plan_of(&[
            (SegmentKind::Warmup, "Floor", 60, 50),
            (SegmentKind::Work, "Mid", 60, 125),
            (SegmentKind::Work, "High", 60, 200),
        ]);
        let scale = FtpScale::starting_at(watts(200), 0);
        // 50 % of 200 W = 100 W -> the 10 W floor; 125 % = 250 W -> 12.5 W
        // half-up 13 W; 200 % = 400 W -> 20 W. A steady block is the same
        // target at every instant of the block.
        let at = 30_000;
        assert_eq!(
            tolerance_w(plan.block(0).unwrap(), &scale, at),
            Some(watts(10))
        );
        assert_eq!(
            tolerance_w(plan.block(1).unwrap(), &scale, at),
            Some(watts(13))
        );
        assert_eq!(
            tolerance_w(plan.block(2).unwrap(), &scale, at),
            Some(watts(20))
        );

        // The band follows the resolved target, so a scale step moves it: at
        // 105 % the 200 W base becomes 210 W and the band 10.5 W -> 11 W.
        let scaled = FtpScale::starting_at(watts(200), 5);
        assert_eq!(
            tolerance_w(plan.block(0).unwrap(), &scaled, at),
            Some(watts(10))
        );
        assert_eq!(
            tolerance_w(plan.block(1).unwrap(), &scaled, at),
            Some(watts(13)),
            "125 % of 210 W is 262.5 -> 263 W -> 13.15 W -> 13 W"
        );
        assert_eq!(
            tolerance_w(plan.block(2).unwrap(), &scaled, at),
            Some(watts(21)),
            "200 % of 210 W is 420 W -> 21 W"
        );

        // An absolute target is banded at its own watts, never the FTP.
        let absolute = Block {
            index: 0,
            label: "Absolute".into(),
            kind: SegmentKind::Steady,
            duration_s: 60,
            target: TargetSpec::Power(Target::Absolute(watts(210))),
            cadence_rpm: None,
        };
        assert_eq!(
            tolerance_w(&absolute, &scale, at),
            Some(watts(11)),
            "210 W -> 10.5 W half-up 11 W"
        );
    }

    #[test]
    fn a_ramps_tolerance_follows_its_momentary_target_never_its_start() {
        // Issue #324 F2: at FTP 350 a 55 → 70 % ramp is 193 → 245 W. The
        // start's band is 10 W (5 % = 9.65 W, the floor wins) and the end's is
        // 12 W (12.25 W → 12 W); the band must move with the gauge's target.
        let ramp = Block {
            index: 0,
            label: "Warm-up".into(),
            kind: SegmentKind::Warmup,
            duration_s: 600,
            target: TargetSpec::Ramp {
                from: Target::PercentFtp(55),
                to: Target::PercentFtp(70),
            },
            cadence_rpm: None,
        };
        let scale = FtpScale::starting_at(watts(350), 0);
        assert_eq!(
            tolerance_w(&ramp, &scale, 0),
            Some(watts(10)),
            "193 W at the block start -> 10 W floor"
        );
        assert_eq!(
            tolerance_w(&ramp, &scale, 300_000),
            Some(watts(11)),
            "219 W at mid-block -> 11 W"
        );
        assert_eq!(
            tolerance_w(&ramp, &scale, 600_000),
            Some(watts(12)),
            "245 W at the block end -> 12 W, not the 10 W of the start"
        );
    }

    #[test]
    fn the_plan_time_is_the_ride_time_until_a_next_and_carries_the_skipped_remainder() {
        // A 300 s warm-up skipped at 120 s: the offset table holds one entry
        // that adds the 180 s left in block 0 from the skip on.
        let offsets = [(0i64, 0i64), (120_000, 180_000)];
        assert_eq!(plan_time_of(&offsets, 10_000), 10_000);
        assert_eq!(plan_time_of(&offsets, 119_999), 119_999);
        assert_eq!(plan_time_of(&offsets, 120_000), 300_000);
        assert_eq!(plan_time_of(&offsets, 130_000), 310_000);
        assert_eq!(
            plan_time_of(&[], 42_000),
            42_000,
            "no entries: the plan clock is the ride clock"
        );
        assert_eq!(
            plan_time_of(&[(5_000, 2_000), (10_000, 9_000)], 9_999),
            11_999,
            "the last entry at or before the instant wins"
        );

        // live_graph: None = free ride (no plan time), Some = the table applied.
        let samples = [
            sample(1, 10_000, "kickr", Some(200)),
            sample(2, 120_000, "kickr", Some(210)),
            sample(3, 130_000, "kickr", Some(205)),
        ];
        let free = live_graph(&samples, None);
        assert_eq!(free.len(), 3);
        assert!(
            free.iter().all(|point| point.plan_t_ms.is_none()),
            "a free ride carries no plan clock"
        );
        let planned = live_graph(&samples, Some(&offsets));
        assert_eq!(
            planned
                .iter()
                .map(|point| point.plan_t_ms)
                .collect::<Vec<_>>(),
            vec![Some(10_000), Some(300_000), Some(310_000)]
        );
        assert_eq!(planned[1].t_ms, 120_000, "the ride clock stays untouched");
        let no_skip = live_graph(&samples, Some(&[(0, 0)]));
        assert_eq!(
            no_skip[1].plan_t_ms,
            Some(120_000),
            "without a skip the plan clock equals the ride clock"
        );
    }

    #[test]
    fn the_overview_carries_the_profile_heights_and_zones_of_every_block() {
        let plan = plan_of(&[
            (SegmentKind::Warmup, "Warm-up", 300, 50),
            (SegmentKind::Work, "Sweet Spot", 1_200, 90),
        ]);
        let scale = FtpScale::starting_at(watts(200), 0);
        let blocks = overview(&plan, watts(200), &scale);
        assert_eq!(blocks.len(), 2);
        assert_eq!(
            blocks[0],
            OverviewBlock {
                label: "Warm-up".into(),
                kind: "warmup",
                duration_s: 300,
                zone: Zone::Z1,
                height_permille: 500,
                from_permille: 500,
                to_permille: 500,
                target_w: watts(100),
                from_w: watts(100),
                to_w: watts(100),
            }
        );
        assert_eq!(blocks[1].target_w, watts(180));
        assert_eq!(blocks[1].from_w, watts(180));
        assert_eq!(blocks[1].to_w, watts(180));
        assert_eq!(blocks[1].from_permille, 900);
        assert_eq!(blocks[1].to_permille, 900);
        assert_eq!(blocks[1].kind, "work");
        assert_eq!(blocks[1].zone, Zone::Z3);
        assert_eq!(blocks[1].height_permille, 900);
    }

    #[test]
    fn the_overview_keeps_a_ramps_endpoints_next_to_its_mean() {
        // Issue #324: the Over-Under warm-up is a 55 → 70 % ramp over 600 s.
        // At FTP 225 that is 124 → 158 W; the mean 141 W stays `target_w` and
        // the mean height 625 ‰ stays the zone/strip height.
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-ramp-overview").unwrap(),
            "Ramp overview",
            "A ramp block for the overview endpoints.",
            false,
            None,
            vec![
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Warmup,
                    label: "Warm-up".to_owned(),
                    duration_s: 600,
                    target: TargetSpec::Ramp {
                        from: Target::PercentFtp(55),
                        to: Target::PercentFtp(70),
                    },
                    cadence_rpm: None,
                }),
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Over".to_owned(),
                    duration_s: 60,
                    target: TargetSpec::Power(Target::PercentFtp(105)),
                    cadence_rpm: None,
                }),
            ],
        )
        .unwrap();
        let plan = template.default_plan().unwrap();
        let scale = FtpScale::starting_at(watts(225), 0);
        let blocks = overview(&plan, watts(225), &scale);
        assert_eq!(blocks[0].height_permille, 625, "the mean stays the height");
        assert_eq!(blocks[0].from_permille, 550);
        assert_eq!(blocks[0].to_permille, 700);
        assert_eq!(blocks[0].from_w, watts(124));
        assert_eq!(blocks[0].to_w, watts(158));
        assert_eq!(blocks[0].target_w, watts(141), "the mean stays target_w");
        assert_eq!(blocks[0].zone, Zone::Z2);

        // A steady block carries its wattage on both endpoints.
        assert_eq!(blocks[1].from_w, watts(236), "105 % of 225 W is 236.25");
        assert_eq!(blocks[1].to_w, watts(236));
        assert_eq!(blocks[1].target_w, watts(236));
        assert_eq!(blocks[1].from_permille, 1_050);
        assert_eq!(blocks[1].to_permille, 1_050);
    }

    #[test]
    fn the_overview_watts_resolve_against_the_ride_scale_like_the_runtime() {
        // Issue #324 F1: at FTP 225 with a +10 % ride scale the effective FTP
        // is 247.5 W (displayed 248 W). The runtime resolves 70 % to 173 W
        // (`FtpScale::resolve`), so the overview must say 173 W too — the old
        // overview resolved against the rounded 248 W and said 174 W.
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-ramp-scale").unwrap(),
            "Ramp scale",
            "A ramp and a steady block under a ride scale.",
            false,
            None,
            vec![
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Warmup,
                    label: "Warm-up".to_owned(),
                    duration_s: 600,
                    target: TargetSpec::Ramp {
                        from: Target::PercentFtp(55),
                        to: Target::PercentFtp(70),
                    },
                    cadence_rpm: None,
                }),
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Seventy".to_owned(),
                    duration_s: 60,
                    target: TargetSpec::Power(Target::PercentFtp(70)),
                    cadence_rpm: None,
                }),
            ],
        )
        .unwrap();
        let plan = template.default_plan().unwrap();
        let scale = FtpScale::starting_at(watts(225), 10);
        assert_eq!(scale.effective_ftp(), watts(248), "247.5 W displays 248 W");
        let blocks = overview(&plan, watts(225), &scale);
        // 55 % of 247.5 W is 136.125 -> 136 W; 70 % is 173.25 -> 173 W.
        assert_eq!(blocks[0].from_w, watts(136));
        assert_eq!(blocks[0].to_w, watts(173));
        assert_eq!(blocks[0].target_w, watts(155), "(136 + 173) / 2 half-up");
        assert_eq!(blocks[1].target_w, watts(173), "70 % is 173 W, not 174 W");
        assert_eq!(blocks[1].from_w, watts(173));
        assert_eq!(blocks[1].to_w, watts(173));
        // The heights stay against the base FTP: a % FTP block does not move.
        assert_eq!(blocks[0].from_permille, 550);
        assert_eq!(blocks[0].to_permille, 700);
        assert_eq!(blocks[1].height_permille, 700);

        // A +5 % scale at 65 %: 225 × 1.05 = 236.25 W; 65 % = 153.5625 → 154 W
        // (against the rounded 236 W it would be 153.4 → 153 W).
        let scaled = FtpScale::starting_at(watts(225), 5);
        let plan = plan_of(&[(SegmentKind::Work, "Sixty-five", 60, 65)]);
        let blocks = overview(&plan, watts(225), &scaled);
        assert_eq!(blocks[0].target_w, watts(154));
    }

    #[test]
    fn the_overview_stands_an_unresolvable_block_at_zero_watts() {
        // A target beyond the domain's % FTP range cannot resolve against
        // any scale (templates validate it away, so this is defensive): the
        // read stands the block at 0 W rather than failing. Its heights are
        // still the declared percentage × 10.
        let plan = Plan {
            workout_id: WorkoutId::new("test-unresolvable").unwrap(),
            name: "Unresolvable".into(),
            repeat_count: None,
            blocks: vec![Block {
                index: 0,
                label: "Too hard".into(),
                kind: SegmentKind::Work,
                duration_s: 60,
                target: TargetSpec::Power(Target::PercentFtp(300)),
                cadence_rpm: None,
            }],
            total_duration_s: 60,
        };
        let blocks = overview(&plan, watts(200), &FtpScale::starting_at(watts(200), 0));
        assert_eq!(blocks[0].from_w, watts(0));
        assert_eq!(blocks[0].to_w, watts(0));
        assert_eq!(blocks[0].target_w, watts(0));
        assert_eq!(blocks[0].height_permille, 3_000);
        assert_eq!(blocks[0].from_permille, 3_000);
        assert_eq!(blocks[0].to_permille, 3_000);
    }

    fn full_sample(
        seq: u64,
        at_ms: i64,
        device: &str,
        power: Option<u16>,
        cadence: Option<u8>,
        heart_rate: Option<u8>,
    ) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(at_ms),
            source: source(device),
            power: power.map(watts),
            cadence_rpm: cadence,
            heart_rate_bpm: heart_rate,
            speed_kmh: None,
        }
    }

    #[test]
    fn live01_four_hz_power_reads_the_mean_of_the_one_second_window() {
        // LIVE-01: a 4 Hz sensor delivers 200/210/220/230 W inside one 1 s
        // update window; the readout shows their mean, never the last reading.
        let samples = [
            sample(1, 1_000, "kickr", Some(200)),
            sample(2, 1_000, "kickr", Some(210)),
            sample(3, 1_000, "kickr", Some(220)),
            sample(4, 1_000, "kickr", Some(230)),
        ];
        let reading = metric_reading(&samples, 2_000, STALE_AFTER_MS, None, |s| s.power);
        assert_eq!(reading.value, Some(watts(215)), "860 / 4 = 215 W");
        assert_eq!(reading.source, Some(DeviceId::new("kickr")));
        assert_eq!(
            reading.age_ms,
            Some(1_000),
            "age stays from the newest sample"
        );
        assert!(!reading.stale);

        // Half-up: 201.5 rounds to 202, and the window is aligned to whole
        // ride-time seconds (3 500 ms still belongs to the 3 000 … 4 000 ms
        // window of the newest sample).
        let odd = [
            sample(1, 3_000, "kickr", Some(201)),
            sample(2, 3_500, "kickr", Some(202)),
        ];
        assert_eq!(
            metric_reading(&odd, 4_000, STALE_AFTER_MS, None, |s| s.power).value,
            Some(watts(202))
        );
    }

    #[test]
    fn live01_one_hz_source_reads_its_single_sample_unchanged() {
        let samples = [
            sample(1, 1_000, "kickr", Some(200)),
            sample(2, 2_000, "kickr", Some(210)),
            sample(3, 3_000, "kickr", Some(220)),
        ];
        let reading = metric_reading(&samples, 3_000, STALE_AFTER_MS, None, |s| s.power);
        assert_eq!(reading.value, Some(watts(220)), "one sample per window");
        assert_eq!(reading.source, Some(DeviceId::new("kickr")));
        assert_eq!(reading.age_ms, Some(0));
        assert!(!reading.stale);
    }

    #[test]
    fn live01_resolved_source_filter_excludes_other_devices_from_the_mean() {
        // LIVE-01 with DEV-04: a second meter in the same window never pulls
        // the resolved source's mean.
        let samples = [
            sample(1, 1_000, "kickr", Some(200)),
            sample(2, 1_000, "other-meter", Some(400)),
            sample(3, 1_000, "kickr", Some(210)),
            sample(4, 1_000, "other-meter", Some(500)),
        ];
        let kickr = DeviceId::new("kickr");
        let reading = metric_reading(&samples, 2_000, STALE_AFTER_MS, Some(&kickr), |s| s.power);
        assert_eq!(reading.value, Some(watts(205)), "only kickr's 200 + 210 W");
        assert_eq!(reading.source, Some(kickr));
        assert_eq!(reading.age_ms, Some(1_000));
    }

    #[test]
    fn live01_cadence_and_heart_rate_average_the_same_window() {
        let samples = [
            full_sample(1, 5_000, "kickr", None, Some(80), Some(140)),
            full_sample(2, 5_250, "kickr", None, Some(90), Some(150)),
            full_sample(3, 5_500, "kickr", None, Some(100), None),
            full_sample(4, 5_750, "kickr", None, Some(90), None),
        ];
        let cadence = metric_reading(&samples, 6_000, STALE_AFTER_MS, None, |s| s.cadence_rpm);
        assert_eq!(cadence.value, Some(90), "80 + 90 + 100 + 90 = 360 / 4");
        let heart = metric_reading(&samples, 6_000, STALE_AFTER_MS, None, |s| s.heart_rate_bpm);
        assert_eq!(
            heart.value,
            Some(145),
            "140 + 150 = 290 / 2, averaged over the samples carrying heart rate"
        );
        assert_eq!(heart.source, Some(DeviceId::new("kickr")));
    }

    #[test]
    fn live02_live_graph_emits_one_averaged_point_per_update_window() {
        // LIVE-02: one graph point per 1 s window, each channel averaged over
        // the samples of the window that carried it, stamped with the newest
        // sample's ride time.
        let samples = [
            full_sample(1, 1_000, "kickr", Some(200), None, Some(140)),
            full_sample(2, 1_250, "kickr", Some(210), None, None),
            full_sample(3, 1_500, "kickr", Some(220), None, Some(150)),
            full_sample(4, 1_750, "kickr", Some(230), None, None),
            full_sample(5, 2_000, "kickr", Some(300), None, Some(160)),
        ];
        let graph = live_graph(&samples, None);
        assert_eq!(graph.len(), 2, "one point per window, not one per sample");
        assert_eq!(
            graph[0],
            LiveSample {
                t_ms: 1_750,
                plan_t_ms: None,
                power_w: Some(watts(215)),
                heart_rate_bpm: Some(145),
            }
        );
        assert_eq!(
            graph[1],
            LiveSample {
                t_ms: 2_000,
                plan_t_ms: None,
                power_w: Some(watts(300)),
                heart_rate_bpm: Some(160),
            }
        );
    }

    #[test]
    fn live02_one_hz_samples_keep_their_exact_timestamp_and_plan_time() {
        let offsets = [(0i64, 0i64), (2_000, 118_000)];
        let samples = [
            sample(1, 1_000, "kickr", Some(200)),
            sample(2, 2_000, "kickr", Some(210)),
            sample(3, 3_000, "kickr", Some(220)),
        ];
        let free = live_graph(&samples, None);
        assert_eq!(
            free.iter().map(|point| point.t_ms).collect::<Vec<_>>(),
            vec![1_000, 2_000, 3_000],
            "a 1 Hz source keeps its exact timestamps"
        );
        assert!(free.iter().all(|point| point.plan_t_ms.is_none()));
        let planned = live_graph(&samples, Some(&offsets));
        assert_eq!(
            planned
                .iter()
                .map(|point| (point.t_ms, point.plan_t_ms))
                .collect::<Vec<_>>(),
            vec![
                (1_000, Some(1_000)),
                (2_000, Some(120_000)),
                (3_000, Some(121_000))
            ],
            "plan time stays derived from the newest sample's ride time"
        );
        assert_eq!(planned[0].power_w, Some(watts(200)));
        assert_eq!(planned[2].power_w, Some(watts(220)));
    }
}
