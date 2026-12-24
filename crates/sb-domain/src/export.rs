//! The ride export model (BE-31, DATA-05, DATA-13, ANA-10): one resolved
//! series per metric, the recorded gaps, the source-switch marks, the laps
//! from the ride's own plan and the ride's snapshot.
//!
//! Every export format of DATA-05 (FIT, TCX, CSV) is written from this one
//! model, so the three files cannot disagree about a timestamp or a value.
//! The model is derived from the stored [`RideRecord`] alone — no I/O, no
//! clock, no serialiser, and the record is read by shared reference and never
//! touched.
//!
//! **One resolved series per metric.** The log keeps every source (both
//! straps, both power meters); the export carries only the source that was
//! resolved at each moment (DATA-05):
//!
//! * the ride header's device list and role assignment (DEV-04, DATA-14)
//!   seeds the resolved source of each metric — the first device in header
//!   (registration) order that holds the metric's role ([`DeviceRole`]);
//! * every `SourceSwitch` intervention moves the resolved source of its
//!   metric from the recorded time on (`at <= sample time` resolves to the
//!   new device, so the switch takes effect at its own timestamp);
//! * a sample enters metric *m*'s series only when its `source.device` is the
//!   source resolved for *m* at that timestamp **and** the sample carries *m*'s
//!   channel ([`Sample`]). A second power meter's rows never interleave the
//!   resolved power series, and cadence carried on a trainer's FTMS row
//!   enters the cadence series of that trainer when the trainer is the
//!   resolved cadence source (the channel, not the row's `SourceId.metric`,
//!   decides what the sample measures).
//! * a metric with no resolved source (no device holding its role in the
//!   header, or a switch to `None`) has an **empty** series. No value is
//!   invented for a missing metric, nothing is resampled and nothing is
//!   interpolated (DATA-01, ADR-0013): the series hold exactly the stored
//!   readings of the resolved source, in stored order.
//!
//! **Rows.** [`ExportModel::rows`] joins the four resolved series by
//! timestamp into the rows the writers emit (`t_ms,power_w,cadence_rpm,
//! heart_rate_bpm,speed_kmh`), one row per timestamp any resolved series
//! carries, with `None` for a metric absent at that timestamp. When one
//! metric carries two stored readings at the same timestamp, the later one
//! wins (the summary's zero-span rule). [`ExportModel::sample_count`] is the
//! number of those rows — the **resolved** series length, never the raw
//! multi-source row count (BE-31, RC-05, UI-29's contents line).
//!
//! **Gaps** are the record's own [`RideGap`] marks, carried unchanged: a gap
//! stays a gap mark beside the series with no synthetic sample in it (DEV-06,
//! NFR-06, DATA-05). **Source changes** are the `SourceSwitch` interventions
//! in time order, each naming the metric and both devices. **Laps** are the
//! blocks of the ride's stored plan ([`RidePlanSnapshot`], BE-29) with the
//! `NextBlock` windows the summary's interval table uses (a `NextBlock`
//! shortens the preceding lap and moves every later block's start) and the
//! block's target watts resolved through the ride's own scale timeline at the
//! lap's start (DATA-13, ANA-10). A free ride and a plan-less legacy ride
//! (Q31 = a) have no laps.
//!
//! **Snapshot.** The ride's own header values (base FTP, start scale, step
//! count, effective FTP, max HR and its source word, zone model) and the
//! executed plan's workout name travel with the model, so a later change to
//! the athlete's settings cannot rewrite an exported ride (DATA-13, ANA-10).

use std::collections::BTreeMap;
use std::fmt;

use crate::date::CalendarDate;
use crate::device::{DeviceId, Metric};
use crate::error::DomainError;
use crate::gap::RideGap;
use crate::hr_zone::MaxHrSource;
use crate::record::{InterventionKind, RideHeader, RideRecord};
use crate::ride::{RideId, Sample};
use crate::summary::{ScaleTimeline, block_starts, ride_duration_ms};
use crate::workout::Watt;

/// The fixed order of the four resolved metric series: power, cadence, heart
/// rate, speed (`Metric::ALL`).
const SERIES_METRICS: [Metric; 4] = Metric::ALL;

/// The three export formats of DATA-05 (BE-36, BE-37, BE-38): FIT (primary),
/// TCX and CSV. One vocabulary for the writers, the export use case and the
/// wire contract, so the format word cannot drift between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    Fit,
    Tcx,
    Csv,
}

impl ExportFormat {
    /// Parse the lower-case wire word (`fit`, `tcx`, `csv`). Any other word is
    /// outside the contract and refused.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "fit" => Some(Self::Fit),
            "tcx" => Some(Self::Tcx),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }

    /// The lower-case word of the wire contract (RC-05 `ExportFormatDto`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Fit => "fit",
            Self::Tcx => "tcx",
            Self::Csv => "csv",
        }
    }

    /// The file extension of the format, the one dot of a suggested export
    /// file name (Q32 = c): `fit`, `tcx` or `csv`.
    pub fn extension(self) -> &'static str {
        self.word()
    }
}

/// The local start stamp of a ride for the suggested export file name
/// (Q32 = c, BE-38): the local calendar date and wall-clock minute of the
/// ride's `started_at_epoch_ms`. The domain reads no clock — the shell edge
/// formats the wall-clock instant into its local zone and passes the stamp
/// in. Displays as `YYYY-MM-DD_HHMM`, the date-and-time prefix of
/// `suggestedFileName`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExportStamp {
    pub date: CalendarDate,
    pub hour: u8,
    pub minute: u8,
    /// The wall-clock second (`0..=59`) for the file names that carry seconds
    /// (the backup name, DATA-10, BE-73). The export names keep the minute
    /// display (`YYYY-MM-DD_HHMM`); `new` sets this to `0`.
    pub second: u8,
}

impl ExportStamp {
    /// Build a stamp from a local date and wall-clock time; an hour outside
    /// `0..=23` or a minute outside `0..=59` is refused.
    pub fn new(date: CalendarDate, hour: u8, minute: u8) -> Result<Self, DomainError> {
        Self::with_second(date, hour, minute, 0)
    }

    /// Build a stamp with the wall-clock second (BE-73, DATA-10): an hour
    /// outside `0..=23`, a minute outside `0..=59` or a second outside
    /// `0..=59` is refused.
    pub fn with_second(
        date: CalendarDate,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> Result<Self, DomainError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(DomainError::InvalidExportStamp(format!(
                "{date} {hour:02}:{minute:02}:{second:02}"
            )));
        }
        Ok(Self {
            date,
            hour,
            minute,
            second,
        })
    }
}

impl fmt::Display for ExportStamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}_{:02}{:02}", self.date, self.hour, self.minute)
    }
}

/// One resolved reading of a metric series: ride-relative time and the value
/// in the metric's own unit — watts for `power_w`, rpm for `cadence_rpm`, bpm
/// for `heart_rate_bpm`, km/h for `speed_kmh`. Stored integers are copied
/// as recorded; the model never rescales or rounds a reading (DATA-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportPoint {
    pub t_ms: i64,
    pub value: u32,
}

/// One resolved export row: the four metric values present at one timestamp,
/// `None` for a metric the ride carried nothing for at that time (the CSV's
/// empty cell; the FIT/TCX element omitted — never an invented zero).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportRow {
    pub t_ms: i64,
    pub power_w: Option<u32>,
    pub cadence_rpm: Option<u32>,
    pub heart_rate_bpm: Option<u32>,
    pub speed_kmh: Option<u32>,
}

impl ExportRow {
    fn empty(t_ms: i64) -> Self {
        Self {
            t_ms,
            power_w: None,
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    /// The row's value for `metric`, if the ride carried it at this time.
    pub fn value(&self, metric: Metric) -> Option<u32> {
        match metric {
            Metric::Power => self.power_w,
            Metric::Cadence => self.cadence_rpm,
            Metric::HeartRate => self.heart_rate_bpm,
            Metric::Speed => self.speed_kmh,
        }
    }

    fn set(&mut self, metric: Metric, value: u32) {
        match metric {
            Metric::Power => self.power_w = Some(value),
            Metric::Cadence => self.cadence_rpm = Some(value),
            Metric::HeartRate => self.heart_rate_bpm = Some(value),
            Metric::Speed => self.speed_kmh = Some(value),
        }
    }
}

/// One recorded change of a metric's resolved source (DATA-05): the ride time
/// of the `SourceSwitch` intervention, the metric and the old and new device.
/// `from` is `None` when no source was resolved before and `to` is `None`
/// when the metric was left without a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceChange {
    pub t_ms: i64,
    pub metric: Metric,
    pub from_device: Option<DeviceId>,
    pub to_device: Option<DeviceId>,
}

/// One exported lap: a block of the ride's stored plan with its ride-relative
/// window and the target watts as ridden through the ride's own scale
/// timeline at the lap's start (DATA-05, DATA-13, ANA-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportLap {
    /// The block's zero-based ordinal in the executed plan.
    pub ordinal: u32,
    pub label: String,
    /// Ride-relative start of the lap, milliseconds.
    pub start_ms: i64,
    /// Ride-relative end of the lap, milliseconds: the next lap's start, or
    /// the ride's end for the last lap.
    pub end_ms: i64,
    /// The block's target in watts at the scale in force at the lap's start;
    /// a ramp's target is the mean of its two resolved endpoints.
    pub target_w: Watt,
}

/// The ride's own snapshot carried into the export (DATA-13, ANA-10): every
/// value comes from the ride's immutable header (and its stored plan), never
/// from the athlete's current settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSnapshot {
    pub base_ftp_w: Watt,
    pub start_scale_n: i16,
    pub step_count: i16,
    pub effective_ftp_w: Watt,
    pub max_hr_bpm: Option<u8>,
    /// The stored word's type of `max_hr_bpm` (`measured` / `estimated`);
    /// `None` when the ride carried no max HR.
    pub max_hr_source: Option<MaxHrSource>,
    pub zone_model: String,
    /// The executed plan's display name; `None` on a free ride and on a
    /// plan-less legacy ride (Q31 = a).
    pub workout_name: Option<String>,
}

/// The export model of one ride (BE-31, DATA-05): the resolved series per
/// metric, the gap marks, the source changes, the laps and the snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportModel {
    pub ride_id: RideId,
    pub started_at_epoch_ms: u64,
    /// The ride's duration in milliseconds (its `EndedBy` mark, or its last
    /// sample when no end mark was stored), as the summary reads it.
    pub duration_ms: i64,
    pub power_w: Vec<ExportPoint>,
    pub cadence_rpm: Vec<ExportPoint>,
    pub heart_rate_bpm: Vec<ExportPoint>,
    pub speed_kmh: Vec<ExportPoint>,
    /// The record's stored gap marks, unchanged.
    pub gaps: Vec<RideGap>,
    /// The source-switch interventions in time order.
    pub source_changes: Vec<SourceChange>,
    /// The plan blocks as laps; empty on a free ride and on a plan-less
    /// legacy ride (Q31 = a).
    pub laps: Vec<ExportLap>,
    pub snapshot: ExportSnapshot,
    /// The resolved series length — the number of [`Self::rows`] rows, never
    /// the raw multi-source sample count (BE-31, RC-05).
    pub sample_count: usize,
}

impl ExportModel {
    /// The resolved series of `metric`, in stored order (non-decreasing
    /// time).
    pub fn series(&self, metric: Metric) -> &[ExportPoint] {
        match metric {
            Metric::Power => &self.power_w,
            Metric::Cadence => &self.cadence_rpm,
            Metric::HeartRate => &self.heart_rate_bpm,
            Metric::Speed => &self.speed_kmh,
        }
    }

    /// The number of laps the export carries (0 on a free ride and on a
    /// plan-less ride).
    pub fn lap_count(&self) -> usize {
        self.laps.len()
    }

    /// The resolved export rows: one row per timestamp any resolved series
    /// carries, in time order, with the value of every metric present at that
    /// timestamp and `None` where the ride carried nothing (the CSV row set of
    /// BE-36, the `record`/trackpoint set of FIT and TCX).
    pub fn rows(&self) -> Vec<ExportRow> {
        let mut by_time: BTreeMap<i64, ExportRow> = BTreeMap::new();
        for metric in SERIES_METRICS {
            for point in self.series(metric) {
                let row = by_time
                    .entry(point.t_ms)
                    .or_insert_with(|| ExportRow::empty(point.t_ms));
                // The later stored reading of one metric at one timestamp
                // wins, matching the summary's zero-span convention.
                row.set(metric, point.value);
            }
        }
        by_time.into_values().collect()
    }
}

/// Build the export model of a stored ride (BE-31, DATA-05).
///
/// Pure and infallible: reads the record by reference, derives the resolved
/// source timeline from the header's roles and the `SourceSwitch`
/// interventions, keeps only the resolved source's readings per metric, and
/// carries the record's gaps, the source changes, the plan's laps through the
/// ride's scale timeline and the ride's snapshot. The raw record is untouched.
pub fn ride_export(record: &RideRecord) -> ExportModel {
    let header = &record.header;
    let duration_ms = ride_duration_ms(record);
    let initial = initial_sources(header);

    let mut source_changes: Vec<SourceChange> = record
        .interventions
        .iter()
        .filter_map(|intervention| match &intervention.kind {
            InterventionKind::SourceSwitch { metric, from, to } => Some(SourceChange {
                t_ms: intervention.at.as_millis(),
                metric: *metric,
                from_device: from.clone(),
                to_device: to.clone(),
            }),
            _ => None,
        })
        .collect();
    source_changes.sort_by_key(|change| change.t_ms);

    let mut series: [Vec<ExportPoint>; 4] = std::array::from_fn(|_| Vec::new());

    for sample in &record.samples {
        let t_ms = sample.at.as_millis();
        for (slot, &metric) in SERIES_METRICS.iter().enumerate() {
            let Some(value) = channel_value(sample, metric) else {
                continue;
            };
            if is_resolved_source(
                initial[slot].as_ref(),
                &source_changes,
                metric,
                &sample.source.device,
                t_ms,
            ) {
                series[slot].push(ExportPoint { t_ms, value });
            }
        }
    }

    let mut model = ExportModel {
        ride_id: header.ride_id.clone(),
        started_at_epoch_ms: header.started_at_epoch_ms,
        duration_ms,
        power_w: std::mem::take(&mut series[0]),
        cadence_rpm: std::mem::take(&mut series[1]),
        heart_rate_bpm: std::mem::take(&mut series[2]),
        speed_kmh: std::mem::take(&mut series[3]),
        gaps: record.gaps.clone(),
        source_changes,
        laps: laps_of(record, duration_ms),
        snapshot: snapshot_of(record),
        sample_count: 0,
    };
    model.sample_count = model.rows().len();
    model
}

/// The value `sample` carries for `metric`, in the metric's own unit; `None`
/// when the channel is absent (no value is invented).
fn channel_value(sample: &Sample, metric: Metric) -> Option<u32> {
    match metric {
        Metric::Power => sample.power.map(|watts| u32::from(watts.value())),
        Metric::Cadence => sample.cadence_rpm.map(u32::from),
        Metric::HeartRate => sample.heart_rate_bpm.map(u32::from),
        Metric::Speed => sample.speed_kmh.map(u32::from),
    }
}

/// The source resolved for each metric at the start of the ride: the first
/// device in header (registration) order whose role list holds the metric's
/// role (DEV-04, DATA-14). `None` when no device recorded that role.
fn initial_sources(header: &RideHeader) -> [Option<DeviceId>; 4] {
    let mut initial: [Option<DeviceId>; 4] = std::array::from_fn(|_| None);
    for device in &header.devices {
        for role in &device.roles {
            let Some(metric) = role.metric() else {
                continue;
            };
            let slot = metric_slot(metric);
            if initial[slot].is_none() {
                initial[slot] = Some(device.device.clone());
            }
        }
    }
    initial
}

fn metric_slot(metric: Metric) -> usize {
    SERIES_METRICS
        .iter()
        .position(|candidate| *candidate == metric)
        .unwrap_or(0)
}

/// Whether `device` is the source resolved for `metric` at `t_ms`: the
/// initial header source, overridden by every `SourceSwitch` of that metric
/// with `t_ms <= sample time` in time order.
fn is_resolved_source(
    initial: Option<&DeviceId>,
    source_changes: &[SourceChange],
    metric: Metric,
    device: &DeviceId,
    t_ms: i64,
) -> bool {
    let mut resolved = initial;
    for change in source_changes {
        if change.metric != metric {
            continue;
        }
        if change.t_ms > t_ms {
            break;
        }
        resolved = change.to_device.as_ref();
    }
    resolved == Some(device)
}

/// The ride's laps from its stored plan (BE-29): the plan's blocks with the
/// summary's `NextBlock` windows and the target resolved through the ride's
/// scale timeline at the lap's start. Empty on a free ride and on a plan-less
/// legacy ride (Q31 = a).
fn laps_of(record: &RideRecord, duration_ms: i64) -> Vec<ExportLap> {
    if record.header.free_ride {
        return Vec::new();
    }
    let Some(plan) = record.plan.as_ref() else {
        return Vec::new();
    };
    let starts = block_starts(plan, &record.interventions);
    let timeline = ScaleTimeline::new(record);
    let count = plan.blocks.len();
    plan.blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let start_ms = starts.get(index).copied().unwrap_or(0);
            let end_ms = if index + 1 == count {
                duration_ms.max(start_ms)
            } else {
                starts
                    .get(index + 1)
                    .copied()
                    .unwrap_or(start_ms)
                    .max(start_ms)
            };
            let target_w = timeline
                .at(start_ms)
                .resolve_spec(&block.target)
                .map(|resolved| resolved.average())
                .unwrap_or(Watt::ZERO);
            ExportLap {
                ordinal: block.ordinal,
                label: block.label.clone(),
                start_ms,
                end_ms,
                target_w,
            }
        })
        .collect()
}

/// The ride's immutable snapshot for the export (DATA-13, ANA-10).
fn snapshot_of(record: &RideRecord) -> ExportSnapshot {
    let header = &record.header;
    let workout_name = if header.free_ride {
        None
    } else {
        record.plan.as_ref().map(|plan| plan.workout_name.clone())
    };
    ExportSnapshot {
        base_ftp_w: header.base_ftp_w,
        start_scale_n: header.start_scale_n,
        step_count: header.step_count,
        effective_ftp_w: header.effective_ftp_w,
        max_hr_bpm: header.max_hr_bpm,
        max_hr_source: header.max_hr_bpm.and(header.max_hr_source),
        zone_model: header.zone_model.clone(),
        workout_name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::SourceId;
    use crate::gap::GapCause;
    use crate::hr_zone::MaxHr;
    use crate::mode::ControlMode;
    use crate::plan::{Block, Plan, SegmentKind, TargetSpec, WorkoutId};
    use crate::plan_snapshot::RidePlanSnapshot;
    use crate::record::{DeviceRole, EndedBy, RideDevice, RideIntervention, StartModeSource};
    use crate::ride::Millis;
    use crate::workout::Target;
    use crate::zone::ZONE_MODEL;

    const START_EPOCH_MS: u64 = 1_700_000_000_000;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn device(id: &str) -> DeviceId {
        DeviceId::new(id)
    }

    fn header(devices: Vec<RideDevice>) -> RideHeader {
        RideHeader::at_start(
            RideId::new("ride-31").unwrap(),
            START_EPOCH_MS,
            watts(200),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        )
        .with_devices(devices)
    }

    fn record(
        header: RideHeader,
        samples: Vec<Sample>,
        interventions: Vec<RideIntervention>,
        gaps: Vec<RideGap>,
        plan: Option<RidePlanSnapshot>,
    ) -> RideRecord {
        RideRecord {
            header,
            interventions,
            samples,
            gaps,
            connection_log: Vec::new(),
            plan,
        }
    }

    fn tick(seq: u64, at_ms: i64, dev: &str, metric: Metric) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(at_ms),
            source: SourceId::new(device(dev), metric),
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    fn power_tick(seq: u64, at_ms: i64, dev: &str, value: u16) -> Sample {
        let mut sample = tick(seq, at_ms, dev, Metric::Power);
        sample.power = Some(watts(value));
        sample
    }

    fn hr_tick(seq: u64, at_ms: i64, dev: &str, bpm: u8) -> Sample {
        let mut sample = tick(seq, at_ms, dev, Metric::HeartRate);
        sample.heart_rate_bpm = Some(bpm);
        sample
    }

    fn block(
        index: usize,
        label: &str,
        kind: SegmentKind,
        duration_s: u32,
        target: TargetSpec,
    ) -> Block {
        Block {
            index,
            label: label.into(),
            kind,
            duration_s,
            target,
            cadence_rpm: None,
        }
    }

    fn percent_block(index: usize, label: &str, duration_s: u32, percent: u16) -> Block {
        block(
            index,
            label,
            SegmentKind::Work,
            duration_s,
            TargetSpec::Power(Target::PercentFtp(percent)),
        )
    }

    fn plan(blocks: Vec<Block>) -> RidePlanSnapshot {
        let total_duration_s = blocks.iter().map(|b| b.duration_s).sum();
        let plan = Plan {
            workout_id: WorkoutId::new("be-31-set").unwrap(),
            name: "BE-31 set".into(),
            repeat_count: Some(2),
            blocks,
            total_duration_s,
        };
        RidePlanSnapshot::from_plan(&plan)
    }

    fn ended(at_ms: i64) -> RideIntervention {
        RideIntervention::new(
            Millis::from_millis(at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        )
    }

    fn source_switch(
        at_ms: i64,
        block_index: u32,
        metric: Metric,
        from: Option<&str>,
        to: Option<&str>,
    ) -> RideIntervention {
        RideIntervention::new(
            Millis::from_millis(at_ms),
            block_index,
            InterventionKind::SourceSwitch {
                metric,
                from: from.map(device),
                to: to.map(device),
            },
        )
    }

    fn points(values: &[(i64, u32)]) -> Vec<ExportPoint> {
        values
            .iter()
            .map(|&(t_ms, value)| ExportPoint { t_ms, value })
            .collect()
    }

    #[test]
    fn a_two_power_meter_ride_resolves_exactly_one_series_and_never_interleaves_the_second() {
        let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
        let kickr = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
        );
        let hdr = header(vec![assioma, kickr.clone()]);
        // Both meters report interleaved at the same timestamps.
        let samples = vec![
            power_tick(1, 0, "assioma", 200),
            power_tick(2, 0, "kickr", 260),
            power_tick(3, 1_000, "assioma", 205),
            power_tick(4, 1_000, "kickr", 265),
            power_tick(5, 2_000, "assioma", 210),
            power_tick(6, 2_000, "kickr", 270),
        ];
        let rec = record(hdr, samples, vec![ended(3_000)], Vec::new(), None);
        let raw = rec.clone();
        let model = ride_export(&rec);

        assert_eq!(
            model.power_w,
            points(&[(0, 200), (1_000, 205), (2_000, 210)]),
            "only the resolved (first role-holding) meter enters the power series"
        );
        assert_eq!(model.cadence_rpm, Vec::new());
        assert_eq!(model.sample_count, 3, "not the six raw rows");
        assert_eq!(model.series(Metric::Power), &model.power_w[..]);
        assert_eq!(rec, raw, "the raw record is untouched");
    }

    #[test]
    fn a_source_switch_midway_switches_at_the_recorded_time_and_emits_one_source_change() {
        let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
        let kickr = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        );
        let hdr = header(vec![assioma, kickr]);
        let mut samples = Vec::new();
        for step in 0..6u64 {
            let at = step as i64 * 1_000;
            samples.push(power_tick(step * 2 + 1, at, "assioma", 200 + step as u16));
            samples.push(power_tick(step * 2 + 2, at, "kickr", 300 + step as u16));
        }
        let rec = record(
            hdr,
            samples,
            vec![
                source_switch(3_000, 0, Metric::Power, Some("assioma"), Some("kickr")),
                ended(6_000),
            ],
            Vec::new(),
            None,
        );
        let model = ride_export(&rec);

        assert_eq!(
            model.power_w,
            points(&[
                (0, 200),
                (1_000, 201),
                (2_000, 202),
                (3_000, 303),
                (4_000, 304),
                (5_000, 305),
            ]),
            "samples before the switch come from the old meter, samples at/after it from the new one"
        );
        assert_eq!(
            model.source_changes,
            vec![SourceChange {
                t_ms: 3_000,
                metric: Metric::Power,
                from_device: Some(device("assioma")),
                to_device: Some(device("kickr")),
            }],
            "one source change naming both devices at the recorded time"
        );
        assert_eq!(model.sample_count, 6);
    }

    #[test]
    fn a_switch_to_none_stops_the_series_and_a_switch_back_resumes_it() {
        let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
        let kickr = RideDevice::new(device("kickr"), "Kickr", [DeviceRole::Power]);
        let hdr = header(vec![assioma, kickr]);
        let mut samples = Vec::new();
        for step in 0..6u64 {
            let at = step as i64 * 1_000;
            samples.push(power_tick(step * 2 + 1, at, "assioma", 100 + step as u16));
            samples.push(power_tick(step * 2 + 2, at, "kickr", 400 + step as u16));
        }
        let rec = record(
            hdr,
            samples,
            vec![
                source_switch(2_000, 0, Metric::Power, Some("assioma"), None),
                source_switch(4_000, 0, Metric::Power, None, Some("kickr")),
                ended(6_000),
            ],
            Vec::new(),
            None,
        );
        let model = ride_export(&rec);

        assert_eq!(
            model.power_w,
            points(&[(0, 100), (1_000, 101), (4_000, 404), (5_000, 405),]),
            "no resolved source means no readings; the switch back resumes the series"
        );
        assert_eq!(model.source_changes.len(), 2);
        assert_eq!(model.source_changes[0].to_device, None);
        assert_eq!(model.source_changes[1].from_device, None);
        assert_eq!(model.source_changes[1].to_device, Some(device("kickr")));
    }

    #[test]
    fn a_gap_stays_a_gap_mark_with_no_sample_in_the_series() {
        let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
        let hdr = header(vec![assioma]);
        let gap = RideGap::new(
            SourceId::new(device("assioma"), Metric::Power),
            Millis::from_millis(1_000),
            Millis::from_millis(6_000),
            GapCause::NoSample,
            1_000,
        );
        let samples = vec![
            power_tick(1, 0, "assioma", 200),
            power_tick(2, 1_000, "assioma", 205),
            power_tick(3, 6_000, "assioma", 210),
            power_tick(4, 7_000, "assioma", 212),
        ];
        let rec = record(hdr, samples, vec![ended(8_000)], vec![gap.clone()], None);
        let model = ride_export(&rec);

        assert_eq!(model.gaps, vec![gap.clone()]);
        assert_eq!(model.gaps[0].missed_count(), 4);
        assert_eq!(
            model.power_w,
            points(&[(0, 200), (1_000, 205), (6_000, 210), (7_000, 212)]),
            "the hole stays empty: no synthetic sample is inserted"
        );
        assert_eq!(model.rows().len(), 4);
        assert_eq!(model.sample_count, 4);
    }

    #[test]
    fn a_ride_without_hr_strap_has_an_empty_heart_rate_series() {
        let trainer = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
        );
        let hdr = header(vec![trainer]);
        // The simulator's trainer row carries a heart-rate field although the
        // trainer holds no heart-rate role: it is not a resolved HR source.
        let mut row = power_tick(1, 0, "kickr", 200);
        row.cadence_rpm = Some(90);
        row.heart_rate_bpm = Some(140);
        let mut row2 = power_tick(2, 1_000, "kickr", 205);
        row2.heart_rate_bpm = Some(142);
        let rec = record(hdr, vec![row, row2], vec![ended(2_000)], Vec::new(), None);
        let model = ride_export(&rec);

        assert!(
            model.heart_rate_bpm.is_empty(),
            "no resolved HR role → no HR series, no invented value"
        );
        assert_eq!(model.power_w, points(&[(0, 200), (1_000, 205)]));
        assert_eq!(
            model.cadence_rpm,
            points(&[(0, 90)]),
            "the trainer row's cadence channel feeds the resolved cadence source"
        );
        let rows = model.rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].heart_rate_bpm, None);
        assert_eq!(rows[0].power_w, Some(200));
        assert_eq!(rows[0].cadence_rpm, Some(90));
        assert_eq!(model.sample_count, 2);
    }

    #[test]
    fn speed_and_cadence_series_resolve_to_their_own_sources() {
        let csc = RideDevice::new(
            device("csc"),
            "Speed/Cadence",
            [DeviceRole::Cadence, DeviceRole::Speed],
        );
        let kickr = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
        );
        let hdr = header(vec![csc, kickr]);
        let mut cadence = tick(1, 0, "csc", Metric::Cadence);
        cadence.cadence_rpm = Some(88);
        let mut speed = tick(2, 1_000, "csc", Metric::Speed);
        speed.speed_kmh = Some(34);
        let mut trainer_cadence = power_tick(3, 1_000, "kickr", 230);
        trainer_cadence.cadence_rpm = Some(91);
        let rec = record(
            hdr,
            vec![cadence, speed, trainer_cadence],
            vec![ended(2_000)],
            Vec::new(),
            None,
        );
        let model = ride_export(&rec);

        assert_eq!(
            model.cadence_rpm,
            points(&[(0, 88)]),
            "the csc device resolves cadence"
        );
        assert_eq!(model.speed_kmh, points(&[(1_000, 34)]));
        assert_eq!(model.power_w, points(&[(1_000, 230)]));
        let rows = model.rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].t_ms, 0);
        assert_eq!(rows[0].cadence_rpm, Some(88));
        assert_eq!(rows[0].speed_kmh, None);
        assert_eq!(rows[1].t_ms, 1_000);
        assert_eq!(rows[1].speed_kmh, Some(34));
        assert_eq!(rows[1].power_w, Some(230));
        assert_eq!(
            rows[1].cadence_rpm, None,
            "trainer cadence is not the resolved source"
        );
    }

    #[test]
    fn laps_equal_the_plan_blocks_with_targets_through_the_scale_timeline() {
        let trainer = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        );
        let hdr = header(vec![trainer]).with_plan_checksum(
            plan(vec![
                block(
                    0,
                    "Warm-up",
                    SegmentKind::Warmup,
                    300,
                    TargetSpec::Ramp {
                        from: Target::PercentFtp(50),
                        to: Target::PercentFtp(75),
                    },
                ),
                percent_block(1, "Work", 600, 100),
                block(
                    2,
                    "Steady",
                    SegmentKind::Steady,
                    120,
                    TargetSpec::Power(Target::Absolute(watts(150))),
                ),
            ])
            .plan_checksum,
        );
        let snapshot = plan(vec![
            block(
                0,
                "Warm-up",
                SegmentKind::Warmup,
                300,
                TargetSpec::Ramp {
                    from: Target::PercentFtp(50),
                    to: Target::PercentFtp(75),
                },
            ),
            percent_block(1, "Work", 600, 100),
            block(
                2,
                "Steady",
                SegmentKind::Steady,
                120,
                TargetSpec::Power(Target::Absolute(watts(150))),
            ),
        ]);
        let rec = record(
            hdr,
            Vec::new(),
            vec![
                RideIntervention::new(
                    Millis::from_millis(60_000),
                    0,
                    InterventionKind::ScaleStep {
                        step_count: 10,
                        effective_ftp_w: watts(220),
                    },
                ),
                ended(1_020_000),
            ],
            Vec::new(),
            Some(snapshot),
        );
        let model = ride_export(&rec);

        assert_eq!(
            model.laps,
            vec![
                ExportLap {
                    ordinal: 0,
                    label: "Warm-up".into(),
                    start_ms: 0,
                    end_ms: 300_000,
                    // 50 % → 75 % of 200 W = 100 … 150 W, mean 125 W at 100 % scale.
                    target_w: watts(125),
                },
                ExportLap {
                    ordinal: 1,
                    label: "Work".into(),
                    start_ms: 300_000,
                    end_ms: 900_000,
                    // The 10 % step at 60 s is in force at this lap's start:
                    // 100 % of 220 W.
                    target_w: watts(220),
                },
                ExportLap {
                    ordinal: 2,
                    label: "Steady".into(),
                    start_ms: 900_000,
                    end_ms: 1_020_000,
                    // Absolute watts ignore the scale.
                    target_w: watts(150),
                },
            ]
        );
        assert_eq!(model.lap_count(), 3);
        assert_eq!(model.duration_ms, 1_020_000);
        assert_eq!(
            model.snapshot.effective_ftp_w,
            watts(200),
            "the snapshot carries the ride's own header value"
        );
    }

    #[test]
    fn a_next_block_shortens_the_preceding_lap_and_shifts_later_blocks() {
        let trainer = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        );
        let hdr = header(vec![trainer]);
        let snapshot = plan(vec![
            percent_block(0, "Warm-up", 300, 50),
            percent_block(1, "Work", 600, 100),
            percent_block(2, "Cool-down", 120, 40),
        ]);
        let rec = record(
            hdr,
            Vec::new(),
            vec![
                RideIntervention::new(Millis::from_millis(120_000), 1, InterventionKind::NextBlock),
                ended(840_000),
            ],
            Vec::new(),
            Some(snapshot),
        );
        let model = ride_export(&rec);

        let windows: Vec<(i64, i64)> = model
            .laps
            .iter()
            .map(|lap| (lap.start_ms, lap.end_ms))
            .collect();
        assert_eq!(
            windows,
            vec![(0, 120_000), (120_000, 720_000), (720_000, 840_000)],
            "the NextBlock at 120 s ends lap 0 there and moves the later starts"
        );
        assert_eq!(model.laps[0].end_ms - model.laps[0].start_ms, 120_000);
        assert_eq!(model.laps[1].target_w, watts(200));
        assert_eq!(model.laps[2].target_w, watts(80));
    }

    #[test]
    fn a_plan_less_ride_has_no_laps_and_a_free_ride_too() {
        let trainer = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        );
        let plan_less = record(
            header(vec![trainer.clone()]),
            vec![power_tick(1, 0, "kickr", 200)],
            vec![ended(1_000)],
            Vec::new(),
            None,
        );
        let model = ride_export(&plan_less);
        assert!(model.laps.is_empty());
        assert_eq!(model.lap_count(), 0);
        assert_eq!(model.snapshot.workout_name, None);

        let snapshot = plan(vec![percent_block(0, "Work", 60, 100)]);
        let free = record(
            header(vec![trainer]).with_free_ride(),
            vec![power_tick(1, 0, "kickr", 200)],
            vec![ended(60_000)],
            Vec::new(),
            Some(snapshot.clone()),
        );
        let model = ride_export(&free);
        assert!(
            model.laps.is_empty(),
            "a free ride carries no laps even if a plan object were attached"
        );
        assert_eq!(model.snapshot.workout_name, None);
    }

    #[test]
    fn sample_count_equals_the_resolved_series_length_not_the_raw_row_count() {
        let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
        let kickr = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        );
        let strap = RideDevice::new(device("strap"), "Strap", [DeviceRole::HeartRate]);
        let hdr = header(vec![assioma, kickr, strap]);
        let mut samples = Vec::new();
        let mut seq = 1u64;
        for step in 0..4u64 {
            let at = step as i64 * 1_000;
            samples.push(power_tick(seq, at, "assioma", 200 + step as u16));
            seq += 1;
            samples.push(power_tick(seq, at, "kickr", 250 + step as u16));
            seq += 1;
            samples.push(hr_tick(seq, at, "strap", 150 + step as u8));
            seq += 1;
        }
        let rec = record(hdr, samples, vec![ended(4_000)], Vec::new(), None);
        assert_eq!(rec.samples.len(), 12, "raw multi-source rows");
        let model = ride_export(&rec);

        assert_eq!(model.power_w.len(), 4);
        assert_eq!(model.heart_rate_bpm.len(), 4);
        assert_eq!(model.sample_count, 4, "the resolved series length");
        let rows = model.rows();
        assert_eq!(rows.len(), model.sample_count);
        assert_eq!(
            rows,
            vec![
                ExportRow {
                    t_ms: 0,
                    power_w: Some(200),
                    cadence_rpm: None,
                    heart_rate_bpm: Some(150),
                    speed_kmh: None,
                },
                ExportRow {
                    t_ms: 1_000,
                    power_w: Some(201),
                    cadence_rpm: None,
                    heart_rate_bpm: Some(151),
                    speed_kmh: None,
                },
                ExportRow {
                    t_ms: 2_000,
                    power_w: Some(202),
                    cadence_rpm: None,
                    heart_rate_bpm: Some(152),
                    speed_kmh: None,
                },
                ExportRow {
                    t_ms: 3_000,
                    power_w: Some(203),
                    cadence_rpm: None,
                    heart_rate_bpm: Some(153),
                    speed_kmh: None,
                },
            ]
        );
        assert_eq!(rows[0].value(Metric::Power), Some(200));
        assert_eq!(rows[0].value(Metric::Speed), None);
    }

    #[test]
    fn rows_join_metrics_by_timestamp_and_leave_missing_cells_none() {
        let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
        let strap = RideDevice::new(device("strap"), "Strap", [DeviceRole::HeartRate]);
        let hdr = header(vec![assioma, strap]);
        let rec = record(
            hdr,
            vec![
                power_tick(1, 0, "assioma", 200),
                hr_tick(2, 0, "strap", 150),
                power_tick(3, 1_000, "assioma", 205),
                hr_tick(4, 1_500, "strap", 152),
                power_tick(5, 2_000, "assioma", 210),
                hr_tick(6, 2_000, "strap", 155),
            ],
            vec![ended(3_000)],
            Vec::new(),
            None,
        );
        let model = ride_export(&rec);

        let rows = model.rows();
        assert_eq!(
            rows.iter().map(|row| row.t_ms).collect::<Vec<_>>(),
            vec![0, 1_000, 1_500, 2_000]
        );
        assert_eq!(
            (rows[0].power_w, rows[0].heart_rate_bpm),
            (Some(200), Some(150))
        );
        assert_eq!((rows[1].power_w, rows[1].heart_rate_bpm), (Some(205), None));
        assert_eq!((rows[2].power_w, rows[2].heart_rate_bpm), (None, Some(152)));
        assert_eq!(
            (rows[3].power_w, rows[3].heart_rate_bpm),
            (Some(210), Some(155))
        );
        assert_eq!(model.sample_count, 4);
    }

    #[test]
    fn the_later_reading_wins_when_one_metric_repeats_a_timestamp() {
        let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
        let hdr = header(vec![assioma]);
        let rec = record(
            hdr,
            vec![
                power_tick(1, 0, "assioma", 200),
                power_tick(2, 1_000, "assioma", 205),
                power_tick(3, 1_000, "assioma", 215),
                power_tick(4, 2_000, "assioma", 210),
            ],
            vec![ended(3_000)],
            Vec::new(),
            None,
        );
        let model = ride_export(&rec);

        assert_eq!(
            model.rows()[1].power_w,
            Some(215),
            "the later stored reading of the metric at that timestamp is exported"
        );
        assert_eq!(model.sample_count, 3);
    }

    #[test]
    fn snapshot_carries_the_rides_own_values_and_the_max_hr_source() {
        let trainer = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        );
        let stored_plan = plan(vec![percent_block(0, "Sweet Spot", 600, 90)]);
        let hdr = RideHeader::at_start(
            RideId::new("ride-31").unwrap(),
            START_EPOCH_MS,
            watts(225),
            10,
            ControlMode::Sim,
            StartModeSource::Override,
        )
        .with_devices(vec![trainer])
        .with_plan_checksum(stored_plan.plan_checksum)
        .with_max_hr(Some(MaxHr::estimated(186).unwrap()));
        let rec = record(
            hdr,
            vec![power_tick(1, 0, "kickr", 203)],
            vec![ended(600_000)],
            Vec::new(),
            Some(stored_plan),
        );
        let model = ride_export(&rec);

        assert_eq!(
            model.snapshot,
            ExportSnapshot {
                base_ftp_w: watts(225),
                start_scale_n: 10,
                step_count: 0,
                // 225 W at 110 % = 247.5 → 248 W half-up.
                effective_ftp_w: watts(248),
                max_hr_bpm: Some(186),
                max_hr_source: Some(MaxHrSource::Estimated),
                zone_model: ZONE_MODEL.to_owned(),
                workout_name: Some("BE-31 set".into()),
            }
        );
        assert_eq!(model.ride_id.as_str(), "ride-31");
        assert_eq!(model.started_at_epoch_ms, START_EPOCH_MS);
        assert_eq!(
            model.laps[0].target_w,
            watts(223),
            "90 % of 225 W at 110 % scale = 222.75 → 223 W"
        );
    }

    #[test]
    fn a_ride_without_max_hr_has_no_max_hr_source() {
        let trainer = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        );
        let rec = record(
            header(vec![trainer]),
            Vec::new(),
            vec![ended(1_000)],
            Vec::new(),
            None,
        );
        let model = ride_export(&rec);
        assert_eq!(model.snapshot.max_hr_bpm, None);
        assert_eq!(model.snapshot.max_hr_source, None);
        assert_eq!(model.snapshot.workout_name, None);
    }

    #[test]
    fn laps_agree_with_the_summary_interval_table() {
        let trainer = RideDevice::new(
            device("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        );
        let snapshot = plan(vec![
            percent_block(0, "Warm-up", 300, 50),
            percent_block(1, "Work", 600, 100),
            percent_block(2, "Cool-down", 120, 40),
        ]);
        let hdr = header(vec![trainer]).with_plan_checksum(snapshot.plan_checksum);
        let rec = record(
            hdr,
            vec![
                power_tick(1, 0, "kickr", 100),
                power_tick(2, 120_000, "kickr", 200),
                power_tick(3, 720_000, "kickr", 80),
            ],
            vec![
                RideIntervention::new(Millis::from_millis(120_000), 1, InterventionKind::NextBlock),
                RideIntervention::new(
                    Millis::from_millis(400_000),
                    1,
                    InterventionKind::ScaleStep {
                        step_count: 5,
                        effective_ftp_w: watts(210),
                    },
                ),
                ended(840_000),
            ],
            Vec::new(),
            Some(snapshot),
        );
        let model = ride_export(&rec);
        let summary = crate::summary::summarize_ride(&rec, None, true);

        assert_eq!(model.laps.len(), summary.intervals.len());
        for (lap, row) in model.laps.iter().zip(&summary.intervals) {
            assert_eq!(lap.ordinal as usize, row.index);
            assert_eq!(lap.label, row.label);
            assert_eq!(lap.target_w, row.target_w);
            assert!(lap.end_ms >= lap.start_ms);
        }
    }

    #[test]
    fn ride_export_is_deterministic_and_reads_no_clock() {
        let assioma = RideDevice::new(device("assioma"), "Assioma", [DeviceRole::Power]);
        let strap = RideDevice::new(device("strap"), "Strap", [DeviceRole::HeartRate]);
        let snapshot = plan(vec![percent_block(0, "Work", 60, 100)]);
        let hdr = header(vec![assioma, strap]).with_plan_checksum(snapshot.plan_checksum);
        let rec = record(
            hdr,
            vec![
                power_tick(1, 0, "assioma", 200),
                hr_tick(2, 0, "strap", 150),
                power_tick(3, 1_000, "assioma", 210),
                hr_tick(4, 1_000, "strap", 152),
            ],
            vec![
                source_switch(1_000, 0, Metric::HeartRate, Some("strap"), None),
                ended(60_000),
            ],
            Vec::new(),
            Some(snapshot),
        );
        let first = ride_export(&rec);
        let second = ride_export(&rec);
        assert_eq!(first, second);
        assert_eq!(first.rows(), second.rows());
    }

    #[test]
    fn the_export_format_words_are_the_three_lowercase_contract_words() {
        assert_eq!(ExportFormat::parse("fit"), Some(ExportFormat::Fit));
        assert_eq!(ExportFormat::parse("tcx"), Some(ExportFormat::Tcx));
        assert_eq!(ExportFormat::parse("csv"), Some(ExportFormat::Csv));
        assert_eq!(ExportFormat::parse("gpx"), None);
        assert_eq!(ExportFormat::parse("FIT"), None);
        for format in [ExportFormat::Fit, ExportFormat::Tcx, ExportFormat::Csv] {
            assert_eq!(ExportFormat::parse(format.word()), Some(format));
            assert_eq!(format.extension(), format.word());
        }
    }

    #[test]
    fn an_export_stamp_formats_as_the_date_and_wall_clock_minute() {
        let date = CalendarDate::new(2026, 12, 16).unwrap();
        let stamp = ExportStamp::new(date, 18, 5).unwrap();
        assert_eq!(stamp.to_string(), "2026-12-16_1805");
        assert!(ExportStamp::new(date, 24, 0).is_err());
        assert!(ExportStamp::new(date, 12, 60).is_err());
    }

    #[test]
    fn a_backup_stamp_carries_the_wall_clock_second() {
        let date = CalendarDate::new(2026, 12, 16).unwrap();
        let stamp = ExportStamp::with_second(date, 18, 5, 12).unwrap();
        assert_eq!(stamp.second, 12);
        assert_eq!(stamp.to_string(), "2026-12-16_1805");
        assert_eq!(ExportStamp::new(date, 18, 5).unwrap().second, 0);
        assert!(ExportStamp::with_second(date, 18, 5, 60).is_err());
        assert!(matches!(
            ExportStamp::with_second(date, 24, 0, 0),
            Err(DomainError::InvalidExportStamp(_))
        ));
    }
}
