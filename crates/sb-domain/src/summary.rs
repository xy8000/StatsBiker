//! The post-ride summary, computed from the stored ride (BE-05, WKT-23,
//! DATA-06, DATA-13, DATA-14, ANA-10, ANA-11).
//!
//! Everything here is a pure function of the ride record of BE-03 — the
//! header's athlete snapshot, the interventions and the raw samples — plus the
//! executed plan the ride carries (`record.plan`, BE-29; `None` on a free ride
//! and on a plan-less record, Q31 = a). A caller may still pass the plan it
//! holds in memory (the shell does until BE-33 migrates it): the stored
//! snapshot wins, and the argument is only consulted when the record carries
//! none. No derived figure is stored anywhere: every number is recomputed from
//! the raw log on demand (DATA-06), and every zone figure is classified against
//! the ride's own FTP snapshot and scale (DATA-13, ANA-10), never against the
//! athlete's current settings.
//!
//! # Conventions this module fixes
//!
//! * **Time.** A ride starts at ride-relative time 0 at
//!   `header.started_at_epoch_ms`. Its duration (and end) is the ride-relative
//!   time of its `EndedBy` intervention (WKT-22), falling back to the last
//!   sample when no end marker was recorded. `ended_at_epoch_ms =
//!   started_at_epoch_ms + duration_ms`, so the summary's `durationMs` is
//!   always `endedAtEpochMs − startedAtEpochMs`.
//! * **A quantity over time.** A sample carrying a metric covers the ride time
//!   up to the next sample of that metric (the last one up to the ride's end):
//!   `work = Σ power × Δt`, zone seconds and Sweet Spot seconds are sums of
//!   those `Δt` spans, so for a ride whose power covers every second the zone
//!   seconds sum to the ride duration. Samples with the same timestamp give the
//!   earlier one a zero span; the later one carries the interval.
//! * **Averages** are the half-up mean of the samples that carried the metric
//!   (the same rule as the live read model of BE-04); a metric with no sample
//!   is `None`, never zero (`N.A.` on screen).
//! * **FTP.** The scale in force at ride time `t` is the header snapshot (base
//!   FTP, stored start scale `n0`, step count `d`) with every `ScaleStep`
//!   intervention at or before `t` applied (WKT-19, DATA-13). Zone
//!   classification, the Sweet Spot band and the interval `targetW` all read
//!   that scale; a later FTP in the athlete's settings cannot change them.
//! * **Intervals.** A plan block `i` covers `[start_i, start_{i+1})` on the
//!   plan's own durations, with a `NextBlock` intervention (its `block_index`
//!   is the destination block) moving that block's start, and every later
//!   block following from there. The last block's window runs to the ride's
//!   end.
//! * **Free ride.** The ride header's `free_ride` flag (WKT-26, BE-22) marks a
//!   session with no plan: its summary carries the stats, the graph and the
//!   devices, and **no zone distribution, no Sweet Spot line and no interval
//!   rows** — the header says so even when the plan is not passed.
//! * **Graph.** One point per distinct ride-relative sample time carrying power
//!   and/or heart rate (cadence is never plotted, LIVE-10). Over
//!   [`GRAPH_MAX_POINTS`] points the series is decimated into
//!   [`GRAPH_BUCKETS`] index buckets, each keeping up to four points — the
//!   lowest and highest power and heart rate of that bucket — so the cap holds
//!   and the observed extremes survive. Axis ranges are the extremes of the
//!   emitted points.
//! * **Power curve.** The single-ride best-effort (mean-max) curve (DATA-15)
//!   comes from [`crate::power_curve::power_curve`] over the raw power
//!   samples — never over the decimated graph, which is too coarse for the
//!   short efforts. Empty when the ride recorded no power.
//! * **No load, no NP/IF/TSS, no gap list** (Q18 = a, DATA-14, WKT-23): this
//!   module computes only the short statistic list of WKT-23.

use std::collections::BTreeMap;

use crate::hr_zone::MaxHrSource;
use crate::plan::{Plan, PlanChecksum};
use crate::plan_snapshot::RidePlanSnapshot;
use crate::power_curve::{PowerCurvePoint, power_curve};
use crate::record::{InterventionKind, RideDevice, RideHeader, RideIntervention, RideRecord};
use crate::ride::{RideId, Sample};
use crate::scale::FtpScale;
use crate::workout::Watt;
use crate::zone::{Zone, in_sweet_spot_permille, zone_of_permille};

/// The most points the summary's ride graph may carry (RC-03, WKT-23).
pub const GRAPH_MAX_POINTS: usize = 1_200;
/// Number of index buckets of the min/max decimation: at most four points per
/// bucket (`4 × 300 = 1 200`).
const GRAPH_BUCKETS: usize = 300;

/// One zone of the ride's zone distribution (WKT-23, ANA-11): the time the
/// ride spent in that zone and the two per-zone averages the L04 table prints.
///
/// The averages are means over the ride's own samples taken inside the zone: a
/// source the ride was missing leaves its average `None`, never zero, and a
/// zone the ride never entered holds no samples and is `None` on both even when
/// power and a strap were present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneSummary {
    pub zone: Zone,
    pub seconds: u32,
    /// Share of the ride's zoned time, per-mille 0 … 1000.
    pub share_permille: u32,
    pub avg_power_w: Option<Watt>,
    pub avg_heart_rate_bpm: Option<u16>,
}

/// The Sweet Spot "of which" line (WKT-23, ANA-11): `None` when the ride has
/// no power data to zone, `Some` with zero seconds when the ride was zoned and
/// never entered the 88–94 % band.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweetSpotSummary {
    pub seconds: u32,
    pub share_permille: u32,
}

/// One row of the summary's interval table (WKT-23): Block, duration, target W
/// as ridden, and the interval's averages — no deviation column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalSummary {
    pub index: usize,
    pub label: String,
    pub duration_s: u32,
    pub target_w: Watt,
    pub avg_power_w: Option<Watt>,
    pub avg_cadence_rpm: Option<u8>,
    pub avg_heart_rate_bpm: Option<u8>,
}

/// One point of the summary's ride graph: ride-relative time and the power and
/// heart-rate sample at that time (`None` for a channel the ride was missing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphPoint {
    pub t_ms: i64,
    pub power_w: Option<Watt>,
    pub heart_rate_bpm: Option<u8>,
}

/// The ride's power and heart-rate traces at min/max compression and the axis
/// ranges the graph prints (WKT-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideGraph {
    pub points: Vec<GraphPoint>,
    pub min_power_w: Option<Watt>,
    pub max_power_w: Option<Watt>,
    pub min_heart_rate_bpm: Option<u8>,
    pub max_heart_rate_bpm: Option<u8>,
}

/// The read model `sb-ipc` maps one-to-one onto `SummaryDto` (RC-03).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideSummary {
    pub ride_id: RideId,
    pub started_at_epoch_ms: u64,
    pub ended_at_epoch_ms: u64,
    pub duration_ms: i64,
    pub finalised: bool,
    /// The ride was a free ride (WKT-26, BE-22): no zones, no Sweet Spot line
    /// and no interval rows, whatever plan the caller passes.
    pub free_ride: bool,
    pub avg_power_w: Option<Watt>,
    pub max_power_w: Option<Watt>,
    pub work_kj: Option<u32>,
    pub avg_cadence_rpm: Option<u8>,
    pub avg_heart_rate_bpm: Option<u8>,
    pub zones: Vec<ZoneSummary>,
    pub sweet_spot: Option<SweetSpotSummary>,
    pub intervals: Vec<IntervalSummary>,
    pub graph: RideGraph,
    /// The ride's single-ride power curve (DATA-15): best-effort average
    /// power over the standard durations, from the raw power samples — not
    /// from the decimated graph. Empty when the ride recorded no power.
    pub power_curve: Vec<PowerCurvePoint>,
    pub devices: Vec<RideDevice>,
    /// The executed plan's display name (WKT-10, RC-05); `None` on a free
    /// ride and on a plan-less ride (Q31 = a) — UI-27 prints `—`.
    pub workout_name: Option<String>,
    /// The ride's own athlete snapshot (DATA-13, DATA-14, ANA-10): every
    /// value below comes from the ride's immutable header, never from the
    /// athlete's current settings, so a later FTP or max-HR change cannot
    /// rewrite a finished ride. UI-27 renders them in the snapshot line.
    pub base_ftp_w: Watt,
    /// The stored start scale `n0` in 1 % steps (100 % + n0 is the percent).
    pub start_scale_n: i16,
    /// The steps `d` taken by this ride at the header snapshot.
    pub step_count: i16,
    /// `base_ftp_w` scaled by `n0 + d` (WKT-19, DATA-13).
    pub effective_ftp_w: Watt,
    /// The max HR in force for the ride's HR zones; `None` when unset.
    pub max_hr_bpm: Option<u8>,
    /// Where the ride's `max_hr_bpm` came from (`measured` / `estimated`,
    /// ANA-12, BE-40); `None` when unset or on a legacy header written before
    /// the source column existed.
    pub max_hr_source: Option<MaxHrSource>,
    /// The power zone model applied for this ride (ANA-11, DATA-13).
    pub zone_model: String,
    /// The executed plan's checksum (WKT-10, BE-25); `None` on a free ride
    /// and on a plan-less record.
    pub plan_checksum: Option<PlanChecksum>,
}

/// Compute the summary of a stored ride from its raw record (DATA-06).
///
/// The executed plan comes from the record's own snapshot (`record.plan`,
/// BE-29): its blocks give the interval table and its `workout_name` the
/// ride's name. `plan` is the legacy caller-supplied plan of the pre-BE-33
/// API: it is consulted **only when the record carries no snapshot**, and a
/// record that carries one always summarises from it — the shell passes
/// `None` (BE-33), the stored record is the source. A free ride passes no
/// plan and has no snapshot; the header's own
/// `free_ride` flag (WKT-26, BE-22) marks the session: it has **no zone
/// distribution, no Sweet Spot line and no interval table**, so even a
/// summary recomputed without the plan cannot invent zones for it. A record
/// with `plan: None` (pre-v0.2, Q31 = a) yields no interval rows and no
/// workout name and does not fail.
/// `finalised` is the ride's DATA-02 state, which gates `Done` and `Quit` on
/// screen and changes nothing about the figures (PLT-16).
pub fn summarize_ride(record: &RideRecord, plan: Option<&Plan>, finalised: bool) -> RideSummary {
    let header = &record.header;
    let free_ride = header.free_ride;
    let duration_ms = ride_duration_ms(record);
    let started_at_epoch_ms = header.started_at_epoch_ms;
    let ended_at_epoch_ms =
        started_at_epoch_ms.saturating_add(u64::try_from(duration_ms.max(0)).unwrap_or(0));
    let timeline = ScaleTimeline::new(record);
    // The stored snapshot is the source of truth (BE-29); the caller's plan
    // is only a fallback for a record that carries none (until BE-33).
    let caller_snapshot = plan.map(RidePlanSnapshot::from_plan);
    let snapshot: Option<&RidePlanSnapshot> = record.plan.as_ref().or(caller_snapshot.as_ref());

    let power = readings(&record.samples, |sample| sample.power);
    let cadence = readings(&record.samples, |sample| sample.cadence_rpm);
    let heart_rate = readings(&record.samples, |sample| sample.heart_rate_bpm);

    let avg_power_w = mean(&power, |watts| u32::from(watts.value())).map(as_watt);
    let max_power_w = power.iter().map(|reading| reading.value).max();
    let work_kj = work_kj(&power, duration_ms);
    let avg_cadence_rpm = mean(&cadence, u32::from).map(as_u8);
    let avg_heart_rate_bpm = mean(&heart_rate, u32::from).map(as_u8);

    let (zones, sweet_spot) = if free_ride || !header.carries_ftp_snapshot() {
        // A free ride has no zone distribution (WKT-26) and neither has a ride
        // with no FTP snapshot — an imported ride (BE-82, ANA-10): a zone is a
        // share of FTP, and a table of zero-second zones computed from a
        // made-up FTP would be a fabricated figure.
        (Vec::new(), None)
    } else {
        zones_and_sweet_spot(record, &power, &heart_rate, &timeline)
    };
    let intervals = if free_ride {
        Vec::new()
    } else {
        snapshot
            .map(|snapshot| interval_rows(record, snapshot, &timeline, duration_ms))
            .unwrap_or_default()
    };
    let graph = graph_of(&record.samples);
    // DATA-15: the single-ride power curve reads the raw stored power series,
    // never the decimated graph (too coarse for the short best efforts).
    let curve = power_curve(&record.samples, duration_ms);
    let workout_name = if free_ride {
        None
    } else {
        snapshot.map(|snapshot| snapshot.workout_name.clone())
    };

    RideSummary {
        ride_id: header.ride_id.clone(),
        started_at_epoch_ms,
        ended_at_epoch_ms,
        duration_ms,
        finalised,
        free_ride,
        avg_power_w,
        max_power_w,
        work_kj,
        avg_cadence_rpm,
        avg_heart_rate_bpm,
        zones,
        sweet_spot,
        intervals,
        graph,
        power_curve: curve,
        devices: header.devices.clone(),
        workout_name,
        base_ftp_w: header.base_ftp_w,
        start_scale_n: header.start_scale_n,
        step_count: header.step_count,
        effective_ftp_w: header.effective_ftp_w,
        max_hr_bpm: header.max_hr_bpm,
        max_hr_source: header.max_hr_source,
        zone_model: header.zone_model.clone(),
        plan_checksum: header.plan_checksum,
    }
}

/// One recorded value at a ride-relative time.
#[derive(Debug, Clone, Copy)]
struct Reading<T> {
    t_ms: i64,
    value: T,
}

fn readings<T: Copy>(samples: &[Sample], pick: impl Fn(&Sample) -> Option<T>) -> Vec<Reading<T>> {
    let mut out: Vec<Reading<T>> = samples
        .iter()
        .filter_map(|sample| {
            pick(sample).map(|value| Reading {
                t_ms: sample.at.as_millis(),
                value,
            })
        })
        .collect();
    out.sort_by_key(|reading| reading.t_ms);
    out
}

/// The ride's duration in milliseconds: the ride-relative time of its end
/// marker, or of its last sample when no `EndedBy` intervention was stored.
/// Shared with the export model (BE-31), so a ride's last lap ends where the
/// summary's last interval row ends.
pub(crate) fn ride_duration_ms(record: &RideRecord) -> i64 {
    record
        .interventions
        .iter()
        .rev()
        .find_map(|intervention| match intervention.kind {
            InterventionKind::EndedBy(_) => Some(intervention.at.as_millis().max(0)),
            _ => None,
        })
        .or_else(|| {
            record
                .samples
                .iter()
                .map(|sample| sample.at.as_millis().max(0))
                .max()
        })
        .unwrap_or(0)
}

/// The ride time each reading covers: up to the next reading of the same
/// metric, the last one up to the ride's end.
fn spans_ms<T: Copy>(readings: &[Reading<T>], duration_ms: i64) -> Vec<i64> {
    let mut spans = Vec::with_capacity(readings.len());
    for (index, reading) in readings.iter().enumerate() {
        let next_ms = if index + 1 < readings.len() {
            readings[index + 1].t_ms
        } else {
            duration_ms
        };
        spans.push((next_ms - reading.t_ms).max(0));
    }
    spans
}

/// Round half-up integer mean of the readings; `None` when there are none.
fn mean<T: Copy>(readings: &[Reading<T>], value: impl Fn(T) -> u32) -> Option<u32> {
    mean_of(
        readings
            .iter()
            .map(|reading| u64::from(value(reading.value))),
    )
}

/// Round half-up mean of a sequence of values; `None` when the sequence is
/// empty.
fn mean_of(values: impl Iterator<Item = u64>) -> Option<u32> {
    let mut sum: u64 = 0;
    let mut count: u64 = 0;
    for value in values {
        sum += value;
        count += 1;
    }
    mean_pair(sum, count)
}

/// Round half-up mean of a (sum, count) pair; `None` at count zero.
fn mean_pair(sum: u64, count: u64) -> Option<u32> {
    if count == 0 {
        return None;
    }
    Some(u32::try_from((sum + count / 2) / count).unwrap_or(u32::MAX))
}

fn as_watt(value: u32) -> Watt {
    Watt::saturating(u16::try_from(value).unwrap_or(u16::MAX))
}

fn as_u8(value: u32) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

/// Work over the whole ride in kJ: `Σ power × Δt`, rounded half-up; `None`
/// when the ride recorded no power at all.
fn work_kj(power: &[Reading<Watt>], duration_ms: i64) -> Option<u32> {
    if power.is_empty() {
        return None;
    }
    let spans = spans_ms(power, duration_ms);
    let mut watt_ms: u128 = 0;
    for (reading, span) in power.iter().zip(spans) {
        watt_ms += u128::from(reading.value.value()) * u128::from(span.unsigned_abs());
    }
    // 1 J = 1 W·s = 1 000 W·ms; 1 kJ = 1 000 000 W·ms.
    let kj = (watt_ms + 500_000) / 1_000_000;
    Some(u32::try_from(kj).unwrap_or(u32::MAX))
}

/// The ride's own FTP scale over ride time: the header snapshot plus every
/// `ScaleStep` intervention at or before the queried time (DATA-13).
///
/// Shared with the export model (BE-31), so the interval table and the export
/// laps resolve a target against the same scale timeline.
pub(crate) struct ScaleTimeline<'a> {
    header: &'a RideHeader,
    steps: Vec<(i64, i16)>,
}

impl<'a> ScaleTimeline<'a> {
    pub(crate) fn new(record: &'a RideRecord) -> Self {
        let mut steps: Vec<(i64, i16)> = record
            .interventions
            .iter()
            .filter_map(|intervention| match intervention.kind {
                InterventionKind::ScaleStep { step_count, .. } => {
                    Some((intervention.at.as_millis(), step_count))
                }
                _ => None,
            })
            .collect();
        steps.sort_by_key(|(at_ms, _)| *at_ms);
        Self {
            header: &record.header,
            steps,
        }
    }

    pub(crate) fn at(&self, t_ms: i64) -> FtpScale {
        let mut scale = FtpScale::starting_at(self.header.base_ftp_w, self.header.start_scale_n);
        if self.header.step_count != 0 {
            scale.step(self.header.step_count);
        }
        for &(at_ms, step_count) in &self.steps {
            if at_ms > t_ms {
                break;
            }
            let delta = step_count.saturating_sub(scale.steps());
            scale.step(delta);
        }
        scale
    }
}

fn zone_index(zone: Zone) -> usize {
    Zone::ALL
        .iter()
        .position(|candidate| *candidate == zone)
        .unwrap_or(0)
}

/// A power in per-mille of the FTP in force: half-up, `None` for a zero FTP
/// (which cannot express a relative height).
fn power_permille(power: Watt, ftp: Watt) -> Option<u32> {
    let ftp_w = u32::from(ftp.value());
    if ftp_w == 0 {
        return None;
    }
    let watts = u32::from(power.value());
    Some((watts * 1_000 + ftp_w / 2) / ftp_w)
}

#[derive(Debug, Clone, Copy, Default)]
struct ZoneAcc {
    ms: u64,
    power_sum: u64,
    power_count: u64,
    heart_rate_sum: u64,
    heart_rate_count: u64,
}

fn zones_and_sweet_spot(
    record: &RideRecord,
    power: &[Reading<Watt>],
    heart_rate: &[Reading<u8>],
    timeline: &ScaleTimeline<'_>,
) -> (Vec<ZoneSummary>, Option<SweetSpotSummary>) {
    let mut acc = [ZoneAcc::default(); 7];
    let mut zoned_ms: u64 = 0;
    let mut sweet_spot_ms: u64 = 0;
    let spans = spans_ms(power, ride_duration_ms(record));
    let mut power_zones: Vec<Option<Zone>> = Vec::with_capacity(power.len());

    for (reading, span) in power.iter().zip(&spans) {
        let ftp = timeline.at(reading.t_ms).effective_ftp();
        let classified = power_permille(reading.value, ftp)
            .map(|permille| (zone_of_permille(permille), permille));
        let Some((zone, permille)) = classified else {
            power_zones.push(None);
            continue;
        };
        let span_ms = span.unsigned_abs();
        let slot = &mut acc[zone_index(zone)];
        slot.ms += span_ms;
        slot.power_sum += u64::from(reading.value.value());
        slot.power_count += 1;
        zoned_ms += span_ms;
        if in_sweet_spot_permille(permille) {
            sweet_spot_ms += span_ms;
        }
        power_zones.push(Some(zone));
    }

    // A heart-rate sample belongs to the zone of the power span it falls in:
    // the latest power sample at or before it (before the first power sample
    // there is no classified time).
    for reading in heart_rate {
        let after = power.partition_point(|candidate| candidate.t_ms <= reading.t_ms);
        if after == 0 {
            continue;
        }
        let Some(Some(zone)) = power_zones.get(after - 1) else {
            continue;
        };
        let slot = &mut acc[zone_index(*zone)];
        slot.heart_rate_sum += u64::from(reading.value);
        slot.heart_rate_count += 1;
    }

    let shares = shares_permille(&acc.map(|slot| slot.ms), zoned_ms);
    let zones = Zone::ALL
        .iter()
        .enumerate()
        .map(|(index, &zone)| {
            let slot = acc[index];
            ZoneSummary {
                zone,
                seconds: round_ms_to_s(slot.ms),
                share_permille: shares[index],
                avg_power_w: mean_pair(slot.power_sum, slot.power_count).map(as_watt),
                avg_heart_rate_bpm: mean_pair(slot.heart_rate_sum, slot.heart_rate_count)
                    .map(|value| u16::try_from(value).unwrap_or(u16::MAX)),
            }
        })
        .collect();

    let sweet_spot = if zoned_ms == 0 {
        None
    } else {
        Some(SweetSpotSummary {
            seconds: round_ms_to_s(sweet_spot_ms),
            share_permille: ratio_permille(sweet_spot_ms, zoned_ms),
        })
    };
    (zones, sweet_spot)
}

fn round_ms_to_s(ms: u64) -> u32 {
    u32::try_from((ms + 500) / 1_000).unwrap_or(u32::MAX)
}

/// `part / whole` in per-mille, rounded half-up; 0 for an empty whole.
fn ratio_permille(part: u64, whole: u64) -> u32 {
    if whole == 0 {
        return 0;
    }
    u32::try_from((part * 1_000 + whole / 2) / whole)
        .unwrap_or(1_000)
        .min(1_000)
}

/// Per-mille shares of a distribution over `N` slots, using the
/// largest-remainder method so a non-empty distribution always adds up to
/// exactly 1 000 and an empty total gives `N` zeros (never a division by
/// zero). Shared by the seven power zones (Z1→Z7) and the five heart-rate
/// bands of the ride detail's HR-zone block (Q35 = b, `crate::hr_zone`).
pub(crate) fn shares_permille<const N: usize>(weights: &[u64; N], total: u64) -> [u32; N] {
    let mut shares = [0u32; N];
    if total == 0 {
        return shares;
    }
    let mut remainders = [0u64; N];
    let mut assigned: u32 = 0;
    for (index, &weight) in weights.iter().enumerate() {
        let numerator = weight * 1_000;
        shares[index] = u32::try_from(numerator / total).unwrap_or(1_000);
        remainders[index] = numerator % total;
        assigned += shares[index];
    }
    let mut order: Vec<usize> = (0..N).collect();
    order.sort_by(|&a, &b| remainders[b].cmp(&remainders[a]).then_with(|| a.cmp(&b)));
    let mut left = 1_000u32.saturating_sub(assigned);
    for index in order {
        if left == 0 {
            break;
        }
        shares[index] += 1;
        left -= 1;
    }
    shares
}

/// The plan block windows on the ride clock: the snapshot's own durations,
/// with a `NextBlock` intervention (its `block_index` is the destination)
/// moving that block's start and every following block shifting with it.
/// Shared with the export model (BE-31), so the laps are the interval rows'
/// windows.
pub(crate) fn block_starts(
    plan: &RidePlanSnapshot,
    interventions: &[RideIntervention],
) -> Vec<i64> {
    let mut starts = Vec::with_capacity(plan.blocks.len());
    let mut cursor = 0i64;
    for block in &plan.blocks {
        starts.push(cursor);
        cursor = cursor.saturating_add(i64::from(block.duration_s) * 1_000);
    }
    let mut next_blocks: Vec<(i64, usize)> = interventions
        .iter()
        .filter_map(|intervention| match intervention.kind {
            InterventionKind::NextBlock => Some((
                intervention.at.as_millis().max(0),
                intervention.block_index as usize,
            )),
            _ => None,
        })
        .collect();
    next_blocks.sort_by_key(|(at_ms, _)| *at_ms);
    for (at_ms, destination) in next_blocks {
        if destination >= starts.len() {
            continue;
        }
        let mut cursor = at_ms;
        starts[destination] = cursor;
        for index in (destination + 1)..starts.len() {
            cursor = cursor.saturating_add(i64::from(plan.blocks[index - 1].duration_s) * 1_000);
            starts[index] = cursor;
        }
    }
    starts
}

fn interval_rows(
    record: &RideRecord,
    plan: &RidePlanSnapshot,
    timeline: &ScaleTimeline<'_>,
    duration_ms: i64,
) -> Vec<IntervalSummary> {
    let starts = block_starts(plan, &record.interventions);
    let count = plan.blocks.len();
    let mut rows = Vec::with_capacity(count);
    for (index, block) in plan.blocks.iter().enumerate() {
        let start = starts.get(index).copied().unwrap_or(0);
        let last = index + 1 == count;
        let end = if last {
            duration_ms.max(start)
        } else {
            starts[index + 1]
        };
        let mut power_sum = 0u64;
        let mut power_count = 0u64;
        let mut cadence_sum = 0u64;
        let mut cadence_count = 0u64;
        let mut heart_rate_sum = 0u64;
        let mut heart_rate_count = 0u64;
        for sample in &record.samples {
            let at_ms = sample.at.as_millis();
            let inside = if last {
                at_ms >= start && at_ms <= end
            } else {
                at_ms >= start && at_ms < end
            };
            if !inside {
                continue;
            }
            if let Some(watts) = sample.power {
                power_sum += u64::from(watts.value());
                power_count += 1;
            }
            if let Some(rpm) = sample.cadence_rpm {
                cadence_sum += u64::from(rpm);
                cadence_count += 1;
            }
            if let Some(bpm) = sample.heart_rate_bpm {
                heart_rate_sum += u64::from(bpm);
                heart_rate_count += 1;
            }
        }
        let target_w = timeline
            .at(start)
            .resolve_spec(&block.target)
            .map(|resolved| resolved.average())
            .unwrap_or(Watt::ZERO);
        rows.push(IntervalSummary {
            index: usize::try_from(block.ordinal).unwrap_or(0),
            label: block.label.clone(),
            duration_s: block.duration_s,
            target_w,
            avg_power_w: mean_pair(power_sum, power_count).map(as_watt),
            avg_cadence_rpm: mean_pair(cadence_sum, cadence_count).map(as_u8),
            avg_heart_rate_bpm: mean_pair(heart_rate_sum, heart_rate_count).map(as_u8),
        });
    }
    rows
}

/// The longest gap inside one channel that the graph bridges linearly: two
/// seconds, twice the 1 Hz sample period (the same freshness horizon the live
/// graph uses). A longer silence stays a real hole in that channel only.
const GRAPH_FILL_MAX_GAP_MS: i64 = 2_000;

/// Fill one channel across the points between that channel's own samples when
/// consecutive own samples are at most [`GRAPH_FILL_MAX_GAP_MS`] apart.
///
/// Distinct 1 Hz sources (trainer power, strap heart rate) arrive at offset
/// timestamps, so the merged point list carries a value for one channel at a
/// time and null holes for the other. uPlot's `spanGaps` is false: isolated
/// single points draw no line at all. The channel's own samples stay
/// untouched; between neighbors within the gap window the value is linearly
/// interpolated; beyond it the hole is intentional.
fn fill_channel(points: &mut [GraphPoint], heart_rate: bool) {
    let own: Vec<(usize, i64, i64)> = points
        .iter()
        .enumerate()
        .filter_map(|(index, point)| {
            let value = if heart_rate {
                point.heart_rate_bpm.map(i64::from)
            } else {
                point.power_w.map(|watts| i64::from(watts.value()))
            }?;
            Some((index, point.t_ms, value))
        })
        .collect();
    for window in own.windows(2) {
        let (start, t1, v1) = window[0];
        let (end, t2, v2) = window[1];
        let span = t2 - t1;
        if span > GRAPH_FILL_MAX_GAP_MS {
            continue;
        }
        for point in &mut points[start + 1..end] {
            let elapsed = point.t_ms - t1;
            let numerator = v1 * (span - elapsed) + v2 * elapsed;
            let value = (numerator + span / 2) / span;
            if heart_rate {
                point.heart_rate_bpm = Some(value as u8);
            } else {
                point.power_w = Watt::new(value as u16).ok();
            }
        }
    }
}

/// The ride graph: one point per distinct sample time carrying power and/or
/// heart rate. Each channel is filled linearly across the other channel's
/// points when its own neighbors are at most [`GRAPH_FILL_MAX_GAP_MS`] apart
/// (a staggered 1 Hz pair becomes two continuous traces; a real silence stays
/// a hole in that channel). The points are decimated to at most
/// [`GRAPH_MAX_POINTS`] points with the observed extremes kept.
fn graph_of(samples: &[Sample]) -> RideGraph {
    let mut by_time: BTreeMap<i64, GraphPoint> = BTreeMap::new();
    for sample in samples {
        if sample.power.is_none() && sample.heart_rate_bpm.is_none() {
            continue;
        }
        let t_ms = sample.at.as_millis();
        let point = by_time.entry(t_ms).or_insert(GraphPoint {
            t_ms,
            power_w: None,
            heart_rate_bpm: None,
        });
        if sample.power.is_some() {
            point.power_w = sample.power;
        }
        if sample.heart_rate_bpm.is_some() {
            point.heart_rate_bpm = sample.heart_rate_bpm;
        }
    }
    let mut points: Vec<GraphPoint> = by_time.into_values().collect();
    fill_channel(&mut points, false);
    fill_channel(&mut points, true);
    let points = decimate(points);
    RideGraph {
        min_power_w: points.iter().filter_map(|point| point.power_w).min(),
        max_power_w: points.iter().filter_map(|point| point.power_w).max(),
        min_heart_rate_bpm: points.iter().filter_map(|point| point.heart_rate_bpm).min(),
        max_heart_rate_bpm: points.iter().filter_map(|point| point.heart_rate_bpm).max(),
        points,
    }
}

fn decimate(points: Vec<GraphPoint>) -> Vec<GraphPoint> {
    if points.len() <= GRAPH_MAX_POINTS {
        return points;
    }
    let bucket_size = points.len().div_ceil(GRAPH_BUCKETS);
    let mut out = Vec::with_capacity(GRAPH_MAX_POINTS);
    for bucket in points.chunks(bucket_size) {
        let mut picks: Vec<usize> = Vec::with_capacity(4);
        for (min, channel) in [(true, 0u8), (false, 0), (true, 1), (false, 1)] {
            if let Some(index) = pick(bucket, channel, min) {
                picks.push(index);
            }
        }
        picks.sort_unstable();
        picks.dedup();
        for index in picks {
            out.push(bucket[index].clone());
        }
    }
    out
}

/// The index of the lowest (`min`) or highest value of one channel in a
/// bucket; `None` when the bucket has no value for that channel.
fn pick(bucket: &[GraphPoint], channel: u8, min: bool) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    for (index, point) in bucket.iter().enumerate() {
        let value = match channel {
            0 => point.power_w.map(|watts| u32::from(watts.value())),
            _ => point.heart_rate_bpm.map(u32::from),
        };
        let Some(value) = value else {
            continue;
        };
        let better = match best {
            None => true,
            Some((_, current)) => {
                if min {
                    value < current
                } else {
                    value > current
                }
            }
        };
        if better {
            best = Some((index, value));
        }
    }
    best.map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{DeviceId, Metric, SourceId};
    use crate::mode::ControlMode;
    use crate::plan::{
        Segment, SegmentKind, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate, build_plan,
    };
    use crate::record::{DeviceRole, EndedBy, RideDevice, StartModeSource};
    use crate::ride::{Millis, RideId};
    use crate::workout::Target;

    const START_EPOCH_MS: u64 = 1_700_000_000_000;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn header(base_ftp: u16, start_scale_n: i16) -> RideHeader {
        RideHeader::at_start(
            RideId::new("ride-7f3a").unwrap(),
            START_EPOCH_MS,
            watts(base_ftp),
            start_scale_n,
            ControlMode::Erg,
            StartModeSource::Carried,
        )
        .with_devices(vec![
            RideDevice::new(
                DeviceId::new("ble:kickr"),
                "Wahoo Kickr",
                [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
            ),
            RideDevice::new(
                DeviceId::new("ble:strap"),
                "Polar H10",
                [DeviceRole::HeartRate],
            ),
        ])
    }

    fn ended_by(at_ms: i64) -> RideIntervention {
        RideIntervention::new(
            Millis::from_millis(at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::WorkoutComplete),
        )
    }

    fn sample(
        seq: u64,
        at_ms: i64,
        power: Option<u16>,
        cadence: Option<u8>,
        heart_rate: Option<u8>,
    ) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(at_ms),
            source: SourceId::new(DeviceId::new("ble:kickr"), Metric::Power),
            power: power.map(watts),
            cadence_rpm: cadence,
            heart_rate_bpm: heart_rate,
            speed_kmh: None,
        }
    }

    fn record(
        header: RideHeader,
        samples: Vec<Sample>,
        interventions: Vec<RideIntervention>,
    ) -> RideRecord {
        RideRecord {
            header,
            interventions,
            samples,
            gaps: Vec::new(),
            connection_log: Vec::new(),
            plan: None,
        }
    }

    /// A one-Hz ride at constant power/cadence/heart rate for `seconds`, ended
    /// by the marker at the end.
    fn steady_ride(
        header: RideHeader,
        seconds: u32,
        power: u16,
        cadence: u8,
        heart_rate: Option<u8>,
    ) -> RideRecord {
        let samples = (0..seconds)
            .map(|index| {
                sample(
                    u64::from(index) + 1,
                    i64::from(index) * 1_000,
                    Some(power),
                    Some(cadence),
                    heart_rate,
                )
            })
            .collect();
        let end_ms = i64::from(seconds) * 1_000;
        record(header, samples, vec![ended_by(end_ms)])
    }

    fn three_block_plan() -> Plan {
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-summary").unwrap(),
            "Three blocks",
            "Warm-up, work, cool-down.",
            false,
            None,
            vec![
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Warmup,
                    label: "Warm-up".into(),
                    duration_s: 60,
                    target: TargetSpec::Power(Target::PercentFtp(50)),
                    cadence_rpm: None,
                }),
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Sweet Spot 1".into(),
                    duration_s: 120,
                    target: TargetSpec::Power(Target::PercentFtp(90)),
                    cadence_rpm: None,
                }),
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Cooldown,
                    label: "Cool-down".into(),
                    duration_s: 60,
                    target: TargetSpec::Power(Target::PercentFtp(50)),
                    cadence_rpm: None,
                }),
            ],
        )
        .unwrap();
        build_plan(&template, None).unwrap()
    }

    #[test]
    fn whole_ride_averages_and_max_power_use_the_samples_that_carried_the_metric() {
        let samples = vec![
            sample(1, 0, Some(150), Some(80), Some(120)),
            sample(2, 1_000, Some(201), Some(90), Some(140)),
            sample(3, 2_000, Some(202), Some(90), Some(141)),
            sample(4, 3_000, None, None, Some(139)),
        ];
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(4_000)]),
            None,
            true,
        );
        // (150 + 201 + 202) / 3 = 184.33 → 184; cadence 260 / 3 = 86.67 → 87.
        assert_eq!(summary.avg_power_w, Some(watts(184)));
        assert_eq!(summary.max_power_w, Some(watts(202)));
        assert_eq!(summary.avg_cadence_rpm, Some(87));
        assert_eq!(summary.avg_heart_rate_bpm, Some(135));
    }

    /// A speed reading is stored raw (ADR-0009) but no v0.1 summary figure
    /// uses it: it moves no average, no zone, no graph point and no duration
    /// (DATA-02, DATA-04, DATA-14).
    #[test]
    fn a_speed_sample_changes_no_summary_figure() {
        let mut samples = vec![
            sample(1, 0, Some(200), Some(90), Some(140)),
            sample(2, 1_000, Some(200), Some(90), Some(140)),
        ];
        let without = summarize_ride(
            &record(header(200, 0), samples.clone(), vec![ended_by(2_000)]),
            None,
            true,
        );
        samples.push(Sample {
            seq: 3,
            at: Millis::from_millis(2_000),
            source: SourceId::new(DeviceId::new("ble:csc"), Metric::Speed),
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: Some(34),
        });
        let with = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(2_000)]),
            None,
            true,
        );
        assert_eq!(
            with, without,
            "a speed sample is stored, and the summary reads none of it"
        );
    }

    #[test]
    fn work_kj_integrates_the_power_samples_over_the_whole_ride() {
        // Ten samples at 1 Hz, 200 W each, a 10 s ride: 200 W × 10 s = 2 kJ.
        let summary = summarize_ride(
            &steady_ride(header(200, 0), 10, 200, 90, Some(140)),
            None,
            true,
        );
        assert_eq!(summary.duration_ms, 10_000);
        assert_eq!(summary.work_kj, Some(2));
        // Full power coverage: the zone seconds sum to the ride duration.
        let seconds: u32 = summary.zones.iter().map(|zone| zone.seconds).sum();
        assert_eq!(seconds, 10);
        assert_eq!(
            summary.zones[3].zone,
            Zone::Z4,
            "200 W of 200 W is 100 % FTP"
        );
        assert_eq!(summary.zones[3].seconds, 10);
        assert_eq!(summary.zones[3].share_permille, 1_000);
    }

    #[test]
    fn zone_seconds_sum_to_the_ride_duration_and_shares_to_one_thousand() {
        // 20-minute ride: 60 s Z1, 300 s Z2, 540 s Z3, 240 s Z4, 60 s Z5.
        let mut samples = Vec::new();
        let segments = [
            (60u32, 100u16),
            (300, 140),
            (540, 170),
            (240, 200),
            (60, 220),
        ];
        let mut seq = 1u64;
        let mut at = 0i64;
        for (seconds, power) in segments {
            for _ in 0..seconds {
                samples.push(sample(seq, at, Some(power), Some(90), Some(140)));
                seq += 1;
                at += 1_000;
            }
        }
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(1_200_000)]),
            None,
            true,
        );
        let seconds: u32 = summary.zones.iter().map(|zone| zone.seconds).sum();
        assert_eq!(seconds, 1_200);
        assert_eq!(u64::from(seconds) * 1_000, summary.duration_ms as u64);
        let shares: u32 = summary.zones.iter().map(|zone| zone.share_permille).sum();
        assert_eq!(shares, 1_000);
        let expected = [60u32, 300, 540, 240, 60, 0, 0];
        for (zone, want) in summary.zones.iter().zip(expected) {
            assert_eq!(zone.seconds, want, "{:?}", zone.zone);
        }
        assert_eq!(summary.zones[5].avg_power_w, None);
        assert_eq!(summary.zones[5].avg_heart_rate_bpm, None);
        assert_eq!(summary.zones[6].avg_power_w, None);
    }

    #[test]
    fn zone_classification_reads_the_ride_s_own_ftp_snapshot_and_scale() {
        // Base 200 W at a stored start scale of 110 % is 220 W effective:
        // 200 W of 220 W is 909 per-mille — Z3, while 200 W of the base 200 W
        // would have been Z4.
        let summary = summarize_ride(&steady_ride(header(200, 10), 30, 200, 90, None), None, true);
        assert_eq!(summary.zones[2].zone, Zone::Z3);
        assert_eq!(summary.zones[2].seconds, 30);
        assert_eq!(summary.zones[3].seconds, 0);
    }

    #[test]
    fn a_scale_step_intervention_moves_the_zone_in_force_from_that_time() {
        // 10 s at 200 W of 200 W (100 %, Z4), then the scale steps to 110 %
        // (220 W effective): 10 s at 200 W is 909 per-mille, Z3.
        let samples = (0..20u32)
            .map(|index| {
                sample(
                    u64::from(index) + 1,
                    i64::from(index) * 1_000,
                    Some(200),
                    Some(90),
                    None,
                )
            })
            .collect();
        let interventions = vec![
            RideIntervention::new(
                Millis::from_millis(10_000),
                0,
                InterventionKind::ScaleStep {
                    step_count: 10,
                    effective_ftp_w: watts(220),
                },
            ),
            ended_by(20_000),
        ];
        let summary = summarize_ride(&record(header(200, 0), samples, interventions), None, true);
        assert_eq!(summary.zones[3].seconds, 10, "before the step: Z4");
        assert_eq!(summary.zones[2].seconds, 10, "after the step: Z3");
        assert_eq!(summary.zones[3].avg_power_w, Some(watts(200)));
    }

    #[test]
    fn a_ride_with_no_heart_rate_keeps_its_heart_rate_stats_null_never_zero() {
        let plan = three_block_plan();
        let summary = summarize_ride(
            &steady_ride(header(200, 0), 240, 150, 90, None),
            Some(&plan),
            true,
        );
        assert_eq!(summary.avg_heart_rate_bpm, None);
        assert_eq!(summary.graph.min_heart_rate_bpm, None);
        assert_eq!(summary.graph.max_heart_rate_bpm, None);
        assert!(
            summary
                .graph
                .points
                .iter()
                .all(|point| point.heart_rate_bpm.is_none())
        );
        assert!(
            summary
                .graph
                .points
                .iter()
                .all(|point| point.power_w.is_some())
        );
        for row in &summary.intervals {
            assert_eq!(row.avg_heart_rate_bpm, None);
            assert!(row.avg_power_w.is_some());
        }
        for zone in &summary.zones {
            assert_eq!(zone.avg_heart_rate_bpm, None);
        }
    }

    #[test]
    fn sweet_spot_is_the_time_in_the_88_to_94_percent_band() {
        // 10 s at 180 W (90 %, in the band), 10 s at 190 W (95 %, outside),
        // 10 s at 176 W (88 %, the inclusive lower edge).
        let mut samples = Vec::new();
        let mut seq = 1u64;
        for (seconds, power) in [(10u32, 180u16), (10, 190), (10, 176)] {
            for _ in 0..seconds {
                samples.push(sample(
                    seq,
                    (seq as i64 - 1) * 1_000,
                    Some(power),
                    None,
                    None,
                ));
                seq += 1;
            }
        }
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(30_000)]),
            None,
            true,
        );
        let sweet_spot = summary
            .sweet_spot
            .as_ref()
            .expect("a zoned ride has an SS line");
        assert_eq!(sweet_spot.seconds, 20);
        assert_eq!(sweet_spot.share_permille, 667, "20 / 30 = 666.7 → 667");
        // SS is a band on top of the seven zones, never an eighth zone.
        assert_eq!(summary.zones.len(), 7);
        assert!(summary.sweet_spot.is_some());
    }

    #[test]
    fn a_zoned_ride_that_never_enters_the_band_reads_zero_not_null() {
        let summary = summarize_ride(&steady_ride(header(200, 0), 10, 200, 90, None), None, true);
        assert_eq!(
            summary.sweet_spot,
            Some(SweetSpotSummary {
                seconds: 0,
                share_permille: 0,
            }),
            "100 % FTP is outside the 88–94 % band"
        );
    }

    #[test]
    fn a_ride_without_power_keeps_the_seven_zones_empty_and_sweet_spot_null() {
        let samples = (0..10u32)
            .map(|index| {
                sample(
                    u64::from(index) + 1,
                    i64::from(index) * 1_000,
                    None,
                    None,
                    Some(130),
                )
            })
            .collect();
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(10_000)]),
            None,
            true,
        );
        assert_eq!(summary.avg_power_w, None);
        assert_eq!(summary.max_power_w, None);
        assert_eq!(summary.work_kj, None);
        assert_eq!(summary.zones.len(), 7);
        for zone in &summary.zones {
            assert_eq!(zone.seconds, 0);
            assert_eq!(zone.share_permille, 0);
            assert_eq!(zone.avg_power_w, None);
            assert_eq!(zone.avg_heart_rate_bpm, None);
        }
        assert_eq!(summary.sweet_spot, None);
        assert_eq!(summary.avg_heart_rate_bpm, Some(130));
        assert_eq!(summary.graph.min_power_w, None);
        assert_eq!(summary.graph.max_power_w, None);
        assert_eq!(summary.graph.min_heart_rate_bpm, Some(130));
        assert!(
            summary
                .graph
                .points
                .iter()
                .all(|point| point.power_w.is_none() && point.heart_rate_bpm.is_some())
        );
    }

    #[test]
    fn each_zone_carries_its_own_mean_power_and_heart_rate() {
        // 20 s at 100 W (50 % → Z1) with a strap ramping 110→112 bpm, then
        // 20 s at 200 W (100 % → Z4) at 150→152 bpm.
        let mut samples = Vec::new();
        let mut seq = 1u64;
        for index in 0..20 {
            let hr = if index < 10 { 110 } else { 112 };
            samples.push(sample(seq, index as i64 * 1_000, Some(100), None, Some(hr)));
            seq += 1;
        }
        for index in 0..20 {
            let hr = if index < 10 { 150 } else { 152 };
            samples.push(sample(
                seq,
                (20 + index as i64) * 1_000,
                Some(200),
                None,
                Some(hr),
            ));
            seq += 1;
        }
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(40_000)]),
            None,
            true,
        );
        assert_eq!(summary.zones[0].zone, Zone::Z1);
        assert_eq!(summary.zones[0].avg_power_w, Some(watts(100)));
        assert_eq!(summary.zones[0].avg_heart_rate_bpm, Some(111));
        assert_eq!(summary.zones[3].zone, Zone::Z4);
        assert_eq!(summary.zones[3].avg_power_w, Some(watts(200)));
        assert_eq!(summary.zones[3].avg_heart_rate_bpm, Some(151));
        for zone in &summary.zones[1..3] {
            assert_eq!(zone.avg_power_w, None, "a zone the ride never entered");
            assert_eq!(zone.avg_heart_rate_bpm, None);
        }
    }

    #[test]
    fn interval_rows_match_the_blocks_and_average_their_own_time_window() {
        let plan = three_block_plan();
        let mut samples = Vec::new();
        for (second, seq) in (0..240u32).zip(1u64..) {
            let (power, cadence, hr) = if second < 60 {
                (100u16, 84u8, 118u8)
            } else if second < 180 {
                (180, 90, 148)
            } else {
                (100, 82, 121)
            };
            samples.push(sample(
                seq,
                i64::from(second) * 1_000,
                Some(power),
                Some(cadence),
                Some(hr),
            ));
        }
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(240_000)]),
            Some(&plan),
            true,
        );
        assert_eq!(summary.intervals.len(), 3);
        let rows = &summary.intervals;
        assert_eq!(rows[0].index, 0);
        assert_eq!(rows[0].label, "Warm-up");
        assert_eq!(rows[0].duration_s, 60);
        assert_eq!(rows[0].target_w, watts(100));
        assert_eq!(rows[0].avg_power_w, Some(watts(100)));
        assert_eq!(rows[0].avg_cadence_rpm, Some(84));
        assert_eq!(rows[0].avg_heart_rate_bpm, Some(118));
        assert_eq!(rows[1].index, 1);
        assert_eq!(rows[1].label, "Sweet Spot 1");
        assert_eq!(rows[1].duration_s, 120);
        assert_eq!(rows[1].target_w, watts(180));
        assert_eq!(rows[1].avg_power_w, Some(watts(180)));
        assert_eq!(rows[1].avg_cadence_rpm, Some(90));
        assert_eq!(rows[1].avg_heart_rate_bpm, Some(148));
        assert_eq!(rows[2].label, "Cool-down");
        assert_eq!(rows[2].target_w, watts(100));
        assert_eq!(rows[2].avg_power_w, Some(watts(100)));
        assert_eq!(rows[2].avg_cadence_rpm, Some(82));
        assert_eq!(rows[2].avg_heart_rate_bpm, Some(121));
    }

    #[test]
    fn interval_target_w_is_the_ridden_target_including_ramps_and_scale_steps() {
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-ramp").unwrap(),
            "Ramp",
            "A ramp and a percentage block.",
            false,
            None,
            vec![
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Warmup,
                    label: "Ramp".into(),
                    duration_s: 60,
                    target: TargetSpec::Ramp {
                        from: Target::PercentFtp(50),
                        to: Target::PercentFtp(75),
                    },
                    cadence_rpm: None,
                }),
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Steady".into(),
                    duration_s: 60,
                    target: TargetSpec::Power(Target::PercentFtp(90)),
                    cadence_rpm: None,
                }),
            ],
        )
        .unwrap();
        let plan = build_plan(&template, None).unwrap();
        let interventions = vec![
            // The ride steps the scale +10 % before the second block starts.
            RideIntervention::new(
                Millis::from_millis(60_000),
                1,
                InterventionKind::ScaleStep {
                    step_count: 10,
                    effective_ftp_w: watts(220),
                },
            ),
            ended_by(120_000),
        ];
        let summary = summarize_ride(
            &record(header(200, 0), Vec::new(), interventions),
            Some(&plan),
            true,
        );
        // Ramp at 200 W FTP: 100 W and 150 W → mean 125 W.
        assert_eq!(summary.intervals[0].target_w, watts(125));
        // Steady 90 % at the stepped effective FTP 220 W → 198 W.
        assert_eq!(summary.intervals[1].target_w, watts(198));
        // No samples: the averages stay null, never zero.
        assert_eq!(summary.intervals[0].avg_power_w, None);
        assert_eq!(summary.intervals[0].avg_cadence_rpm, None);
        assert_eq!(summary.intervals[0].avg_heart_rate_bpm, None);
    }

    #[test]
    fn a_free_ride_has_no_interval_rows_and_no_zone_distribution() {
        let record = steady_ride(header(200, 0).with_free_ride(), 30, 150, 90, Some(130));
        let summary = summarize_ride(&record, None, false);
        assert!(summary.free_ride);
        assert!(summary.intervals.is_empty());
        assert!(
            summary.zones.is_empty(),
            "a free ride has no zone distribution (WKT-26)"
        );
        assert_eq!(summary.sweet_spot, None, "no zones, no Sweet Spot line");
        assert!(!summary.finalised);
        // The stats and the graph are still computed from the raw log.
        assert_eq!(summary.avg_power_w, Some(watts(150)));
        assert!(!summary.graph.points.is_empty());

        // The same samples on a planned ride are zoned as usual: the flag in
        // the header is what makes the ride a free ride, not the missing plan.
        let planned = steady_ride(header(200, 0), 30, 150, 90, Some(130));
        let zoned = summarize_ride(&planned, None, true);
        assert!(!zoned.free_ride);
        assert_eq!(zoned.zones.len(), 7);
        assert_eq!(
            zoned.zones.iter().map(|zone| zone.seconds).sum::<u32>(),
            30,
            "the whole planned ride is zoned"
        );
    }

    #[test]
    fn decimation_never_exceeds_the_cap_and_preserves_both_channels_extremes() {
        let count = 5_000u32;
        let samples: Vec<Sample> = (0..count)
            .map(|index| {
                let power = if index == 1_234 {
                    50
                } else if index == 4_321 {
                    600
                } else {
                    200
                };
                let hr = if index == 10 {
                    90
                } else if index == 4_999 {
                    190
                } else {
                    140
                };
                sample(
                    u64::from(index) + 1,
                    i64::from(index) * 1_000,
                    Some(power),
                    None,
                    Some(hr),
                )
            })
            .collect();
        let summary = summarize_ride(
            &record(
                header(200, 0),
                samples,
                vec![ended_by(i64::from(count) * 1_000)],
            ),
            None,
            true,
        );
        let graph = &summary.graph;
        assert!(graph.points.len() <= GRAPH_MAX_POINTS);
        assert!(!graph.points.is_empty());
        assert_eq!(graph.min_power_w, Some(watts(50)));
        assert_eq!(graph.max_power_w, Some(watts(600)));
        assert_eq!(graph.min_heart_rate_bpm, Some(90));
        assert_eq!(graph.max_heart_rate_bpm, Some(190));
        // The extremes survive in the emitted points, not only in the ranges.
        assert!(
            graph
                .points
                .iter()
                .any(|point| point.power_w == Some(watts(50)))
        );
        assert!(
            graph
                .points
                .iter()
                .any(|point| point.power_w == Some(watts(600)))
        );
        assert!(
            graph
                .points
                .iter()
                .any(|point| point.heart_rate_bpm == Some(90))
        );
        assert!(
            graph
                .points
                .iter()
                .any(|point| point.heart_rate_bpm == Some(190))
        );
        assert!(
            graph
                .points
                .windows(2)
                .all(|pair| pair[0].t_ms < pair[1].t_ms),
            "points stay in ride-time order with no duplicates"
        );
    }

    #[test]
    fn a_short_graph_is_kept_point_for_point_with_power_and_heart_rate_merged_per_time() {
        let samples = vec![
            // One timestamp in two samples: trainer power and strap heart rate.
            sample(1, 0, Some(150), Some(90), None),
            sample(2, 0, None, None, Some(120)),
            sample(3, 1_000, Some(160), Some(92), Some(124)),
            // A cadence-only sample makes no graph point.
            sample(4, 2_000, None, Some(95), None),
        ];
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(3_000)]),
            None,
            true,
        );
        assert_eq!(summary.graph.points.len(), 2);
        assert_eq!(summary.graph.points[0].t_ms, 0);
        assert_eq!(summary.graph.points[0].power_w, Some(watts(150)));
        assert_eq!(summary.graph.points[0].heart_rate_bpm, Some(120));
        assert_eq!(summary.graph.points[1].t_ms, 1_000);
        assert_eq!(summary.graph.min_power_w, Some(watts(150)));
        assert_eq!(summary.graph.max_power_w, Some(watts(160)));
        assert_eq!(summary.graph.min_heart_rate_bpm, Some(120));
        assert_eq!(summary.graph.max_heart_rate_bpm, Some(124));
    }

    #[test]
    fn staggered_power_and_heart_rate_fill_each_channel_between_its_own_samples() {
        let samples = vec![
            sample(1, 0, Some(100), None, None),
            sample(2, 1_000, None, None, Some(140)),
            sample(3, 2_000, Some(200), None, None),
            sample(4, 3_000, None, None, Some(150)),
            sample(5, 4_000, Some(300), None, None),
            sample(6, 5_000, None, None, Some(160)),
            sample(7, 6_000, Some(400), None, None),
            sample(8, 7_000, None, None, Some(170)),
        ];
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(7_000)]),
            None,
            true,
        );
        let points = &summary.graph.points;
        assert_eq!(
            points.iter().map(|point| point.t_ms).collect::<Vec<_>>(),
            vec![0, 1_000, 2_000, 3_000, 4_000, 5_000, 6_000, 7_000]
        );
        assert_eq!(
            points
                .iter()
                .map(|point| point.power_w.map(|watts| watts.value()))
                .collect::<Vec<_>>(),
            vec![
                Some(100),
                Some(150),
                Some(200),
                Some(250),
                Some(300),
                Some(350),
                Some(400),
                None
            ],
            "power is linear between its own samples and null only before/after them"
        );
        assert_eq!(
            points
                .iter()
                .map(|point| point.heart_rate_bpm)
                .collect::<Vec<_>>(),
            vec![
                None,
                Some(140),
                Some(145),
                Some(150),
                Some(155),
                Some(160),
                Some(165),
                Some(170)
            ],
            "heart rate is linear between its own samples"
        );
        assert_eq!(summary.graph.min_heart_rate_bpm, Some(140));
        assert_eq!(summary.graph.max_heart_rate_bpm, Some(170));
        assert_eq!(summary.graph.min_power_w, Some(watts(100)));
        assert_eq!(summary.graph.max_power_w, Some(watts(400)));
    }

    #[test]
    fn a_heart_rate_gap_past_two_seconds_stays_null_at_the_power_points() {
        let samples = vec![
            sample(1, 0, Some(150), None, Some(120)),
            sample(2, 1_000, Some(160), None, None),
            sample(3, 2_000, Some(170), None, None),
            sample(4, 3_000, Some(180), None, None),
            sample(5, 4_000, Some(190), None, Some(130)),
        ];
        let summary = summarize_ride(
            &record(header(200, 0), samples, vec![ended_by(4_000)]),
            None,
            true,
        );
        let heart_rate: Vec<Option<u8>> = summary
            .graph
            .points
            .iter()
            .map(|point| point.heart_rate_bpm)
            .collect();
        assert_eq!(heart_rate, vec![Some(120), None, None, None, Some(130)]);
        assert_eq!(
            summary
                .graph
                .points
                .iter()
                .filter_map(|point| point.power_w)
                .count(),
            5,
            "power keeps its own five samples"
        );
    }

    #[test]
    fn duration_is_end_minus_start_and_the_ride_identity_and_devices_carry_over() {
        let summary = summarize_ride(
            &steady_ride(header(250, 5), 20, 200, 90, Some(140)),
            None,
            true,
        );
        assert_eq!(summary.ride_id.as_str(), "ride-7f3a");
        assert_eq!(summary.started_at_epoch_ms, START_EPOCH_MS);
        assert_eq!(summary.duration_ms, 20_000);
        assert_eq!(summary.ended_at_epoch_ms, START_EPOCH_MS + 20_000);
        assert_eq!(
            summary.ended_at_epoch_ms as i64 - summary.started_at_epoch_ms as i64,
            summary.duration_ms
        );
        assert_eq!(summary.devices.len(), 2);
        assert_eq!(summary.devices[0].name, "Wahoo Kickr");
        assert_eq!(
            summary.devices[0].roles,
            vec![DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence]
        );
        assert_eq!(summary.devices[1].roles, vec![DeviceRole::HeartRate]);
    }

    #[test]
    fn without_an_end_marker_the_last_sample_ends_the_ride() {
        let samples = vec![
            sample(1, 0, Some(200), Some(90), None),
            sample(2, 5_000, Some(200), Some(90), None),
        ];
        let summary = summarize_ride(&record(header(200, 0), samples, Vec::new()), None, true);
        assert_eq!(summary.duration_ms, 5_000);
        assert_eq!(summary.ended_at_epoch_ms, START_EPOCH_MS + 5_000);
    }

    #[test]
    fn the_summary_is_a_pure_recomputation_from_the_raw_record() {
        let record = steady_ride(header(200, 0), 10, 200, 90, Some(140));
        let first = summarize_ride(&record, None, true);
        let second = summarize_ride(&record, None, true);
        assert_eq!(first, second, "same record, same summary, nothing cached");

        // Changing one raw sample changes the recomputed figures.
        let mut changed = record.clone();
        changed.samples[0].power = Some(watts(100));
        let recomputed = summarize_ride(&changed, None, true);
        assert_ne!(recomputed.avg_power_w, first.avg_power_w);
    }

    /// The record's own snapshot is what the summary is computed from
    /// (BE-29): a plan → snapshot → summary gives exactly the interval rows
    /// and workout name the in-memory plan did.
    #[test]
    fn a_stored_plan_snapshot_summarises_the_same_as_the_plan_in_memory() {
        let plan = three_block_plan();
        let mut samples = Vec::new();
        for (second, seq) in (0..240u32).zip(1u64..) {
            let (power, cadence, hr) = if second < 60 {
                (100u16, 84u8, 118u8)
            } else if second < 180 {
                (180, 90, 148)
            } else {
                (100, 82, 121)
            };
            samples.push(sample(
                seq,
                i64::from(second) * 1_000,
                Some(power),
                Some(cadence),
                Some(hr),
            ));
        }
        let without = record(
            header(200, 0).with_plan_checksum(plan.checksum()),
            samples,
            vec![ended_by(240_000)],
        );
        let snapshot = RidePlanSnapshot::from_plan(&plan);
        assert_eq!(snapshot.validate(), Ok(()));
        let mut stored = without.clone();
        stored.plan = Some(snapshot);

        // No plan passed in at all: everything comes from the record.
        let from_record = summarize_ride(&stored, None, true);
        let from_memory = summarize_ride(&without, Some(&plan), true);
        assert_eq!(from_record, from_memory);
        assert_eq!(from_record.workout_name.as_deref(), Some("Three blocks"));
        assert_eq!(from_record.intervals.len(), 3);
        assert_eq!(from_record.intervals[0].label, "Warm-up");
        assert_eq!(from_record.intervals[0].duration_s, 60);
        assert_eq!(from_record.intervals[0].target_w, watts(100));
        assert_eq!(from_record.intervals[0].avg_power_w, Some(watts(100)));
        assert_eq!(from_record.intervals[0].avg_cadence_rpm, Some(84));
        assert_eq!(from_record.intervals[0].avg_heart_rate_bpm, Some(118));
        assert_eq!(from_record.intervals[1].index, 1);
        assert_eq!(from_record.intervals[1].label, "Sweet Spot 1");
        assert_eq!(from_record.intervals[1].duration_s, 120);
        assert_eq!(from_record.intervals[1].target_w, watts(180));
        assert_eq!(from_record.intervals[1].avg_power_w, Some(watts(180)));
        assert_eq!(from_record.intervals[2].label, "Cool-down");
        assert_eq!(from_record.intervals[2].target_w, watts(100));
        assert_eq!(from_record.plan_checksum, Some(plan.checksum()));
    }

    #[test]
    fn the_stored_plan_snapshot_wins_over_a_caller_supplied_plan() {
        let stored_plan = three_block_plan();
        let other = build_plan(
            &WorkoutTemplate::new(
                WorkoutId::new("caller-plan").unwrap(),
                "Caller plan",
                "The plan the caller still holds in memory.",
                false,
                None,
                vec![TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Caller block".into(),
                    duration_s: 30,
                    target: TargetSpec::Power(Target::PercentFtp(70)),
                    cadence_rpm: None,
                })],
            )
            .unwrap(),
            None,
        )
        .unwrap();
        let mut record = steady_ride(
            header(200, 0).with_plan_checksum(stored_plan.checksum()),
            240,
            150,
            90,
            None,
        );
        record.plan = Some(RidePlanSnapshot::from_plan(&stored_plan));

        let summary = summarize_ride(&record, Some(&other), true);
        assert_eq!(
            summary.workout_name.as_deref(),
            Some("Three blocks"),
            "the record's snapshot names the ride, not the caller's argument"
        );
        assert_eq!(summary.intervals.len(), 3);
        assert_eq!(summary.intervals[1].label, "Sweet Spot 1");
        assert_eq!(summary.plan_checksum, Some(stored_plan.checksum()));
    }

    #[test]
    fn a_plan_less_record_has_no_interval_rows_and_no_workout_name() {
        // A pre-v0.2 ride (Q31 = a): no stored plan, no caller plan either.
        let record = steady_ride(header(200, 0), 30, 150, 90, Some(130));
        let summary = summarize_ride(&record, None, true);
        assert!(summary.intervals.is_empty());
        assert_eq!(summary.workout_name, None);
        assert_eq!(summary.plan_checksum, None);
        // The stats and zones are still computed from the raw log.
        assert_eq!(summary.avg_power_w, Some(watts(150)));
        assert_eq!(summary.zones.len(), 7);
        assert_eq!(
            summary.zones.iter().map(|zone| zone.seconds).sum::<u32>(),
            30
        );
    }

    #[test]
    fn a_free_ride_has_no_plan_snapshot_and_no_intervals() {
        let mut record = steady_ride(header(200, 0).with_free_ride(), 30, 150, 90, None);
        assert_eq!(record.plan, None);
        let summary = summarize_ride(&record, None, true);
        assert!(summary.free_ride);
        assert!(summary.intervals.is_empty());
        assert_eq!(summary.workout_name, None);
        // Even a snapshot handed to the summary on a free ride stays unused.
        record.plan = Some(RidePlanSnapshot::from_plan(&three_block_plan()));
        let summary = summarize_ride(&record, None, true);
        assert!(summary.intervals.is_empty());
        assert_eq!(summary.workout_name, None);
    }

    #[test]
    fn the_stored_snapshot_keeps_the_scale_step_targets_and_next_block_windows() {
        // Ramp + steady blocks stored as the snapshot; the ride steps the
        // scale +10 % before block 1: the target in force is the ridden one.
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-ramp").unwrap(),
            "Ramp",
            "A ramp and a percentage block.",
            false,
            None,
            vec![
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Warmup,
                    label: "Ramp".into(),
                    duration_s: 60,
                    target: TargetSpec::Ramp {
                        from: Target::PercentFtp(50),
                        to: Target::PercentFtp(75),
                    },
                    cadence_rpm: None,
                }),
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Steady".into(),
                    duration_s: 60,
                    target: TargetSpec::Power(Target::PercentFtp(90)),
                    cadence_rpm: None,
                }),
            ],
        )
        .unwrap();
        let plan = build_plan(&template, None).unwrap();
        let interventions = vec![
            RideIntervention::new(
                Millis::from_millis(60_000),
                1,
                InterventionKind::ScaleStep {
                    step_count: 10,
                    effective_ftp_w: watts(220),
                },
            ),
            ended_by(120_000),
        ];
        let mut stepped = record(header(200, 0), Vec::new(), interventions);
        stepped.plan = Some(RidePlanSnapshot::from_plan(&plan));
        let summary = summarize_ride(&stepped, None, true);
        assert_eq!(summary.intervals[0].target_w, watts(125));
        assert_eq!(
            summary.intervals[1].target_w,
            watts(198),
            "the stepped effective FTP 220 W applies to block 1"
        );

        // A NextBlock at 30 s moves block 1 forward: its window is
        // [30 s, 150 s), block 2 follows at 150 s.
        let next_block = vec![
            RideIntervention::new(Millis::from_millis(30_000), 1, InterventionKind::NextBlock),
            ended_by(180_000),
        ];
        let samples: Vec<Sample> = (0..180u32)
            .map(|second| {
                let power = if second < 30 {
                    100
                } else if second < 150 {
                    180
                } else {
                    100
                };
                sample(
                    u64::from(second) + 1,
                    i64::from(second) * 1_000,
                    Some(power),
                    None,
                    None,
                )
            })
            .collect();
        let mut shortened = record(header(200, 0), samples, next_block);
        shortened.plan = Some(RidePlanSnapshot::from_plan(&three_block_plan()));
        let summary = summarize_ride(&shortened, None, true);
        assert_eq!(summary.intervals.len(), 3);
        // Warm-up cut to 30 s: samples 0..29 s.
        assert_eq!(summary.intervals[0].avg_power_w, Some(watts(100)));
        // Block 1 runs 30 s..149 s (120 samples at 180 W).
        assert_eq!(summary.intervals[1].avg_power_w, Some(watts(180)));
        // Cool-down from 150 s to the ride's end: 30 samples at 100 W.
        assert_eq!(summary.intervals[2].avg_power_w, Some(watts(100)));
        let mut plain = shortened.clone();
        plain.interventions = vec![ended_by(180_000)];
        let without_next = summarize_ride(&plain, None, true);
        assert_ne!(
            without_next.intervals[1].avg_power_w, summary.intervals[1].avg_power_w,
            "without the NextBlock block 1 runs 60 s..179 s and mixes both powers"
        );
    }
}
