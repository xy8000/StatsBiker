//! Post-ride summary: stats, zones, intervals, graph, devices, sync (RC-03)

use crate::{DeviceLineDto, RideUploadDto, device_role_word};
use sb_domain::{DeviceRole, MaxHrSource, PowerCurvePoint, RideDevice, RideSummary};
use serde::Serialize;
use ts_rs::TS;

/// One zone of the ride's zone distribution (WKT-23, ANA-11): the whole
/// ride's time in one of the seven fixed zones, with the share the stacked
/// bar and the `zone · time · share` table print and the per-zone mean power
/// and heart rate the laptop L04 five-column zone table prints.
///
/// The two averages are means over the ride's own samples taken inside this
/// zone (BE-05): a source the ride was missing leaves its average `null`
/// (`N.A.`), never 0, and a zone the ride never entered has no samples and
/// is `null` on both even when the ride had power and a strap.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ZoneShareDto {
    /// The zone word `z1` … `z7` (ANA-11).
    pub zone: &'static str,
    /// The zone name of style guide §13 (`Active recovery` … `Neuromuscular`).
    pub name: String,
    /// The whole ride's time in this zone, seconds (warm-up and cool-down included).
    pub seconds: u32,
    /// Share of the ride's zoned time, per-mille 0 … 1000.
    pub share_permille: u32,
    /// The zone's mean power in watts; `null` with no power source or an unentered zone (`N.A.`).
    pub avg_power_w: Option<u16>,
    /// The zone's mean heart rate in bpm; `null` with no heart-rate source or an unentered zone (`N.A.`).
    pub avg_heart_rate_bpm: Option<u16>,
}

/// The Sweet Spot "of which" line (WKT-23, ANA-11): the 88–94 % FTP band
/// inside Z3/Z4, reported under the zone table and never as an eighth
/// segment.
///
/// `null` when the ride has no power data to zone (the same absence that
/// leaves the power stats `null`); `{ seconds: 0, sharePermille: 0 }` when
/// the ride was zoned and never entered the band.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SweetSpotDto {
    /// The ride's time in the 88–94 % FTP band, seconds.
    pub seconds: u32,
    /// Share of the ride's zoned time, per-mille 0 … 1000.
    pub share_permille: u32,
}

/// One row of the summary's interval table (WKT-23): Block, duration,
/// target W, average W, average cadence and average HR — no deviation
/// column (the deviation is a live gauge signal, never a summary statistic).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SummaryIntervalDto {
    pub index: usize,
    pub label: String,
    pub duration_s: u32,
    /// The block's target as ridden, watts; a ramp's target is the mean of its endpoints.
    pub target_w: u16,
    /// The interval's average power; `null` with no power source (`N.A.`).
    pub avg_power_w: Option<u16>,
    /// The interval's average cadence; `null` with no cadence source (`N.A.`).
    pub avg_cadence_rpm: Option<u8>,
    /// The interval's average heart rate; `null` with no heart-rate source (`N.A.`).
    pub avg_heart_rate_bpm: Option<u8>,
}

/// One point of the summary's ride graph (WKT-23, Q25 = a). `tMs` is
/// ride-relative milliseconds, as the samples were recorded; the core has
/// already decimated the series to ≤ 1200 min/max points.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct GraphPointDto {
    pub t_ms: i64,
    pub power_w: Option<u16>,
    pub heart_rate_bpm: Option<u8>,
}

/// The ride's power and heart-rate traces at min/max compression and the
/// axis ranges the graph prints (WKT-23, UI-16): two channels and no third —
/// cadence is a number, never a trace (LIVE-10).
///
/// A channel the ride had no source for is `null` throughout (points and
/// min/max alike): the screen draws the other trace only and never axes over
/// a fabricated zero. `minPowerW` is the observed minimum, not a forced 0 —
/// the power axis itself starts at 0 W (UI-16).
#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RideGraphDto {
    pub points: Vec<GraphPointDto>,
    /// The lowest power the ride observed; `null` with no power source.
    pub min_power_w: Option<u16>,
    /// The highest power the ride observed; `null` with no power source.
    pub max_power_w: Option<u16>,
    /// The lowest heart rate the ride observed; `null` with no heart-rate source.
    pub min_heart_rate_bpm: Option<u8>,
    /// The highest heart rate the ride observed; `null` with no heart-rate source.
    pub max_heart_rate_bpm: Option<u8>,
}

/// One point of the ride's power curve (DATA-15, issue 551): the best average
/// power the ride sustained over a standard duration.
///
/// `durationS` is the effort's duration in **seconds** — one of 1 s, 5 s,
/// 10 s, 20 s, 30 s, 1 min, 2, 5, 10, 20, 30, 45, 60 min; `bestPowerW` is the
/// best average power in **watts** over a gap-free window of that duration
/// in the ride's stored power samples (the half-up mean over the window,
/// never a held value across a sample gap).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PowerCurvePointDto {
    /// The effort's duration, seconds.
    pub duration_s: u32,
    /// The best average power over that duration, watts.
    pub best_power_w: u16,
}

/// One destination's sync state on the summary (WKT-23, SYNC-07; Operator
/// finding V17-5, 2026-12-25): `state` is the destination's word for this
/// ride — the destination-level `notConfigured` while the destination is
/// really unconfigured (RC-11, SYNC-07: a destination that was never
/// configured shows as not configured, never as an error), and once the
/// destination is configured the ride's own word `localOnly`, `pending`,
/// `synced`, `conflict` or `failed`, derived by the core exactly as the
/// History row derives it (`sb_app::ride_summary_sync_state`, the same
/// derivation as [`HistoryRideDto::sync_state`], so the two views never
/// disagree about the same ride). `nextAttemptAtEpochMs` is the core's
/// computed instant of the next attempt (D-V4-10, ADR-0006), never arithmetic
/// the screen does itself.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncStateDto {
    /// The sync destination the row names (SYNC-07).
    pub destination: String,
    /// The destination's state word for the ride (SYNC-07, D-V4-9): the
    /// destination-level `notConfigured` only while the destination is
    /// unconfigured, else the ride's own word `localOnly`, `pending`,
    /// `synced`, `conflict` or `failed` — never a ride word while the
    /// destination has no key saved.
    pub state: &'static str,
    /// The core's computed instant of the next attempt, epoch milliseconds
    /// (D-V4-10, ADR-0006); `null` when nothing waits or no attempt is
    /// scheduled. The screen prints it and does no arithmetic (D-V4-16).
    pub next_attempt_at_epoch_ms: Option<i64>,
}

// --- Sync switch and ride-upload contract (RC-10: SYNC-16, SYNC-01) ---------

/// The post-ride summary (WKT-23, PLT-16, Q25 = a): every figure the 05
/// Summary screen prints, computed from the stored ride by BE-05.
///
/// Every statistic whose source was absent is `null` — `N.A.` on screen,
/// never a zero (WKT-23). Zones are classified against the ride's own FTP
/// snapshot and scale (DATA-13), over the whole ride including warm-up and
/// cool-down. The summary carries no load figure (Q18 = a), no NP/IF/TSS
/// (DATA-14) and no gap list (WKT-23).
///
/// RC-05 extends the same DTO for the ride detail and the export flow: the
/// ride's own snapshot (`baseFtpW` … `planChecksum`), the executed plan's
/// `workoutName`, the resolved export series length `sampleCount` and the
/// five-band HR-zone time block `hrZoneTimes` (Q35 = b). All snapshot values
/// come from the ride's immutable header — never from today's settings
/// (DATA-13, ANA-10).
#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SummaryDto {
    pub ride_id: String,
    /// Wall-clock start of the ride, epoch milliseconds.
    pub started_at_epoch_ms: i64,
    /// Wall-clock end of the ride, epoch milliseconds.
    pub ended_at_epoch_ms: i64,
    /// The ride's duration as the summary prints it (end − start, BE-05).
    pub duration_ms: i64,
    /// The ride is finalised (DATA-02): `Done` and `Quit` render only then (PLT-16).
    pub finalised: bool,
    /// The ride was a free ride (WKT-26, BE-22): no plan, SIM with manual
    /// resistance. Its summary carries empty `zones` and `intervals`, a
    /// `null` `sweetSpot` and the stats/graph/devices of the recording.
    pub free_ride: bool,
    /// Average power over the whole ride; `null` with no power source (`N.A.`).
    pub avg_power_w: Option<u16>,
    /// Maximum power of the ride; `null` with no power source (`N.A.`).
    pub max_power_w: Option<u16>,
    /// Work over the whole ride, kJ; `null` with no power source (`N.A.`).
    pub work_kj: Option<u32>,
    /// Average cadence over the whole ride; `null` with no cadence source (`N.A.`).
    pub avg_cadence_rpm: Option<u8>,
    /// Average heart rate over the whole ride; `null` with no heart-rate source (`N.A.`).
    pub avg_heart_rate_bpm: Option<u8>,
    /// The seven zones `z1` … `z7` in order (ANA-11); a zone with no time is still listed.
    /// Empty on a free ride (WKT-26).
    pub zones: Vec<ZoneShareDto>,
    /// The Sweet Spot band (88–94 % FTP); `null` when the ride has no power data to zone or is a free ride.
    pub sweet_spot: Option<SweetSpotDto>,
    /// The interval table in plan order (WKT-23); empty on a free ride.
    pub intervals: Vec<SummaryIntervalDto>,
    /// The ride's power and heart-rate graph (WKT-23, Q25 = a).
    pub graph: RideGraphDto,
    /// The devices the ride used (WKT-23), one line each.
    pub devices: Vec<DeviceLineDto>,
    /// The sync state per destination (WKT-23, SYNC-07): the destination's
    /// word for this ride — `notConfigured` only while the destination is
    /// unconfigured, never an error, else the ride's own word `localOnly`,
    /// `pending`, `synced`, `conflict` or `failed` once the ride's stored
    /// facts fill the row (`apply_ride_sync`, Operator finding V17-5,
    /// 2026-12-25). RC-11 adds the core's computed `nextAttemptAtEpochMs` on
    /// [`SyncStateDto`].
    pub sync: Vec<SyncStateDto>,
    /// The ride's upload facts per destination (SYNC-01, RC-10): empty until
    /// the ride has been uploaded, then one row per destination. Carries no
    /// state word (that is RC-11) and no credential.
    pub uploads: Vec<RideUploadDto>,
    /// The executed plan's workout name (WKT-10); `null` for a free ride and
    /// for a plan-less (pre-v0.2, Q31 = a) ride, which UI-27 prints `—`.
    pub workout_name: Option<String>,
    /// The ride's own base FTP in watts from its header snapshot (DATA-13,
    /// ANA-10) — never today's settings. UI-27's snapshot line.
    pub base_ftp_w: u16,
    /// The ride's own stored start scale `n0` in 1 % steps (100 % + n0 is
    /// the percent, e.g. `n = 0` is 100 %). UI-27's snapshot line.
    pub start_scale_n: i16,
    /// The steps `d` this ride took at its header snapshot; UI-27's snapshot
    /// line prints it as `scale … (n = …)`.
    pub step_count: i16,
    /// The ride's own effective FTP in watts (`baseFtpW` at `n0 + d`,
    /// WKT-19, DATA-13). UI-27's snapshot line.
    pub effective_ftp_w: u16,
    /// The max HR in force for this ride's HR zones; `null` when unset —
    /// UI-27 prints `HR max not set`. Never today's settings (ANA-10).
    pub max_hr_bpm: Option<u8>,
    /// The source word of `maxHrBpm`: `measured` or `estimated`; `null`
    /// together with `maxHrBpm` (ANA-12). UI-27 shows it beside the max HR.
    pub max_hr_source: Option<&'static str>,
    /// The power zone model the ride was scored with (ANA-11, DATA-13);
    /// UI-27's snapshot line (`zones FTP Z1–Z7`).
    pub zone_model: String,
    /// The executed plan's checksum (WKT-10, BE-25) in its wire form
    /// `fnv1a64:<16 hex>`; `null` on a free ride and on a plan-less record.
    /// UI-27 shows the snapshot as recorded, not recomputed.
    pub plan_checksum: Option<String>,
    /// The length of the ride's resolved export series — the sample count
    /// the export contents line (UI-29) and UI-27's export entry show
    /// (`2,997 samples`), never the raw multi-source row count.
    pub sample_count: usize,
    /// The five HR-zone bands with their stored time and per-mille share
    /// (Q35 = b), so the UI does no zone arithmetic: five rows when the
    /// ride's header carried a max HR, empty otherwise and always empty on
    /// the live `summary`. Each band's `sharePermille` is its share of the
    /// ride's total HR-zone time (five shares add up to exactly 1 000, all
    /// zero when the total is zero), so the HR-zone block draws the same
    /// bar + legend + table anatomy as the power-zone block (issue 548).
    /// UI-27's five-band HR-zone time block; UI-28 never renders it.
    pub hr_zone_times: Vec<HrZoneTimeDto>,
    /// The ride's single-ride best-effort (mean-max) power curve (DATA-15,
    /// issue 551): one point per standard duration the ride's stored power
    /// series covers without a gap, in ascending duration order —
    /// `durationS` in seconds, `bestPowerW` in watts. A duration longer than
    /// the ride, or with no gap-free window, has no point (the curve never
    /// bridges a sample gap). Empty when the ride recorded no power source:
    /// no zeros, no curve card. Carried by `ride_detail` and by the post-ride
    /// `summary` alike.
    pub power_curve: Vec<PowerCurvePointDto>,
    /// The all-workouts best effort per duration: the pointwise maximum of
    /// every finished ride's curve, this ride included, over the same duration
    /// ladder; empty when no finished ride holds power; free rides and rides
    /// without power contribute nothing.
    pub power_curve_max: Vec<PowerCurvePointDto>,
}

/// One row of the ride detail's five-band HR-zone time block (Q35 = b;
/// UI-27). The band bounds are the ride's own max-HR bands (50–60 / 60–70 /
/// 70–80 / 80–90 / 90–100 % of the max HR the header carried), carried with
/// the stored time and the band's per-mille share so the screen prints them
/// and does no zone arithmetic (ADR-0006).
///
/// The HR block draws the same anatomy as the power-zone block (issue 548)
/// with its own five-band heart-rate palette: the palette key is the band's
/// own index (band 1 … 5 of the HR ramp) and never a power-zone `zone.z*`
/// token (ANA-12).
///
/// Five rows when the ride's header carried a max HR, empty otherwise and
/// always empty on the live `summary` — the live 05 Summary keeps the one
/// power-zone model and shows no HR-zone time (UI-28).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HrZoneTimeDto {
    /// The band index `1` … `5` (50–60 % is 1, 90–100 % is 5); the block's
    /// band word and its HR palette key derive from it.
    pub index: u8,
    /// The band's lower edge in percent of max HR (50, 60, 70, 80, 90).
    pub low_percent: u8,
    /// The band's upper edge in percent of max HR (60, 70, 80, 90, 100).
    pub high_percent: u8,
    /// The band's lower edge in bpm, derived from the ride's own max HR
    /// (UI-27's `lowBpm`–`highBpm` range).
    pub low_bpm: u16,
    /// The band's upper edge in bpm; the top band ends at the stored max HR.
    pub high_bpm: u16,
    /// Time the ride's resolved heart-rate series spent in this band,
    /// milliseconds (UI-27 formats it `mm:ss`); the block's bar segment and
    /// its share track read it.
    pub duration_ms: i64,
    /// This band's share of the ride's total HR-zone time in per-mille
    /// (`0` … `1000`): the five bands of one distribution add up to exactly
    /// `1 000`, and all five are `0` when the ride spent no time in any
    /// band. The screen prints the share text and fills the share track
    /// from it and computes no share itself (ADR-0006, issue 548).
    pub share_permille: u32,
}

/// The post-ride summary as the UI contract carries it (RC-03, WKT-23):
/// BE-05's [`RideSummary`] mapped one-to-one.
///
/// Every statistic whose source the ride was missing stays `null` — never
/// zero; the seven zones are always seven rows; the sync row starts as
/// `notConfigured` for Intervals.icu, the only v0.1 destination, and never an
/// error (WKT-23, Q25 = a) — the shell fills it with the ride's own word
/// through [`apply_ride_sync`] once the destination has a key saved. The
/// summary carries no load figure (Q18 = a), no NP/IF/TSS (DATA-14) and no
/// gap list.
pub fn summary_dto(summary: &RideSummary, power_curve_max: &[PowerCurvePoint]) -> SummaryDto {
    SummaryDto {
        ride_id: summary.ride_id.as_str().to_owned(),
        started_at_epoch_ms: i64::try_from(summary.started_at_epoch_ms).unwrap_or(i64::MAX),
        ended_at_epoch_ms: i64::try_from(summary.ended_at_epoch_ms).unwrap_or(i64::MAX),
        duration_ms: summary.duration_ms,
        finalised: summary.finalised,
        free_ride: summary.free_ride,
        avg_power_w: summary.avg_power_w.map(|watts| watts.value()),
        max_power_w: summary.max_power_w.map(|watts| watts.value()),
        work_kj: summary.work_kj,
        avg_cadence_rpm: summary.avg_cadence_rpm,
        avg_heart_rate_bpm: summary.avg_heart_rate_bpm,
        zones: summary
            .zones
            .iter()
            .map(|zone| ZoneShareDto {
                zone: zone.zone.word(),
                name: zone.zone.name().to_owned(),
                seconds: zone.seconds,
                share_permille: zone.share_permille,
                avg_power_w: zone.avg_power_w.map(|watts| watts.value()),
                avg_heart_rate_bpm: zone.avg_heart_rate_bpm,
            })
            .collect(),
        sweet_spot: summary.sweet_spot.as_ref().map(|sweet_spot| SweetSpotDto {
            seconds: sweet_spot.seconds,
            share_permille: sweet_spot.share_permille,
        }),
        intervals: summary
            .intervals
            .iter()
            .map(|row| SummaryIntervalDto {
                index: row.index,
                label: row.label.clone(),
                duration_s: row.duration_s,
                target_w: row.target_w.value(),
                avg_power_w: row.avg_power_w.map(|watts| watts.value()),
                avg_cadence_rpm: row.avg_cadence_rpm,
                avg_heart_rate_bpm: row.avg_heart_rate_bpm,
            })
            .collect(),
        graph: RideGraphDto {
            points: summary
                .graph
                .points
                .iter()
                .map(|point| GraphPointDto {
                    t_ms: point.t_ms,
                    power_w: point.power_w.map(|watts| watts.value()),
                    heart_rate_bpm: point.heart_rate_bpm,
                })
                .collect(),
            min_power_w: summary.graph.min_power_w.map(|watts| watts.value()),
            max_power_w: summary.graph.max_power_w.map(|watts| watts.value()),
            min_heart_rate_bpm: summary.graph.min_heart_rate_bpm,
            max_heart_rate_bpm: summary.graph.max_heart_rate_bpm,
        },
        devices: summary.devices.iter().map(ride_device_line).collect(),
        sync: vec![SyncStateDto {
            destination: "Intervals.icu".to_owned(),
            state: "notConfigured",
            next_attempt_at_epoch_ms: None,
        }],
        // RC-10: nothing is uploaded by default; the contract carries an
        // empty list until the stored upload facts fill it.
        uploads: Vec::new(),
        workout_name: summary.workout_name.clone(),
        base_ftp_w: summary.base_ftp_w.value(),
        start_scale_n: summary.start_scale_n,
        step_count: summary.step_count,
        effective_ftp_w: summary.effective_ftp_w.value(),
        max_hr_bpm: summary.max_hr_bpm,
        max_hr_source: summary.max_hr_source.map(MaxHrSource::word),
        zone_model: summary.zone_model.clone(),
        plan_checksum: summary.plan_checksum.map(|checksum| checksum.to_string()),
        // The resolved export series length comes from BE-31's export model
        // and is filled by the ride-detail mapper (`ride_detail_dto`, BE-35);
        // the live summary carries no export.
        sample_count: 0,
        // Q35 = b: the live summary shows no HR-zone time; BE-40 fills the
        // five bands for ride_detail only.
        hr_zone_times: Vec::new(),
        // DATA-15: the curve is computed from the ride's own raw power
        // samples (BE-05's summary), so the post-ride summary and the ride
        // detail carry the same curve.
        power_curve: power_curve_points_dto(&summary.power_curve),
        // DATA-15 (issue 788): the all-workouts Max curve is derived by the
        // use case from the store and passed in explicitly, so neither call
        // site can forget it.
        power_curve_max: power_curve_points_dto(power_curve_max),
    }
}

/// Map one curve of domain points to the wire points (DATA-15): the ride's
/// own `power_curve` and the all-workouts `power_curve_max` share the shape.
fn power_curve_points_dto(points: &[PowerCurvePoint]) -> Vec<PowerCurvePointDto> {
    points
        .iter()
        .map(|point| PowerCurvePointDto {
            duration_s: point.duration_s,
            best_power_w: point.best_power_w.value(),
        })
        .collect()
}

/// One ride-header device as the summary's device line (WKT-23, DEV-04,
/// RC-01): the role words of the wire contract, the capabilities the role
/// assignment grants, and `ready` — the devices a stored ride used were
/// connected for its whole length.
fn ride_device_line(device: &RideDevice) -> DeviceLineDto {
    let holds = |role: DeviceRole| device.roles.contains(&role);
    DeviceLineDto {
        id: device.device.as_str().to_owned(),
        name: device.name.clone(),
        role: device
            .roles
            .first()
            .map(|role| device_role_word(*role))
            .unwrap_or("control"),
        state: "ready",
        control: holds(DeviceRole::Control),
        simulation: holds(DeviceRole::Control),
        resistance: holds(DeviceRole::Control),
        power: holds(DeviceRole::Power),
        cadence: holds(DeviceRole::Cadence),
        heart_rate: holds(DeviceRole::HeartRate),
        speed: holds(DeviceRole::Speed),
        missing_characteristics: Vec::new(),
        read_only_reason: None,
        contention: None,
        connection_limit: None,
        ready: true,
    }
}
