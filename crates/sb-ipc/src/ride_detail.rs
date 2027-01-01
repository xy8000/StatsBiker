//! Sync core contract (RC-11: SYNC-02, SYNC-05, SYNC-07, SYNC-09)

use crate::{HrZoneTimeDto, SummaryDto, summary_dto};
use sb_app::{ExportPreview, RideDetail};
use sb_domain::{ExportFormat, HR_ZONE_BAND_COUNT, HrZoneTime, hr_zone_shares_permille, hr_zones};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The ride detail's [`SummaryDto`] (RC-05, DATA-04, BE-35, BE-40): the same
/// mapping as the live `summary` — every snapshot value of the ride's own
/// header (including `maxHrSource`), the executed plan's `workoutName` and the
/// stored plan's interval table — plus the resolved export series length
/// `sampleCount` from BE-31's export model (`RideDetail.sample_count`) and,
/// for Q35 = b, the five-band HR-zone time block `hrZoneTimes` joined from
/// the stored `ride_hr_zone_times` rows (BE-39) with the ride's own max-HR
/// bands (BE-30). The live `summary`/`ride_summary` keep `sampleCount: 0` and
/// always carry an empty `hrZoneTimes`.
pub fn ride_detail_dto(detail: &RideDetail) -> SummaryDto {
    SummaryDto {
        sample_count: detail.sample_count,
        hr_zone_times: hr_zone_time_dtos(detail),
        ..summary_dto(&detail.summary, &detail.power_curve_max)
    }
}

/// Join the stored `ride_hr_zone_times` rows (BE-39) with the ride's own
/// max-HR bands (BE-30, from the header's `maxHrBpm`) for the ride-detail
/// HR-zone time block (Q35 = b, issue 548). Empty when the ride had no max HR
/// or no stored rows; five rows in band order otherwise, each carrying the
/// band's percent and bpm bounds with its stored `durationMs` and the band's
/// per-mille share `sharePermille` of the ride's total HR-zone time (the
/// largest-remainder rule of `sb_domain::hr_zone_shares_permille`, so the
/// five shares add up to exactly 1 000 and an empty total gives five zeros).
fn hr_zone_time_dtos(detail: &RideDetail) -> Vec<HrZoneTimeDto> {
    if detail.hr_zone_times.is_empty() {
        return Vec::new();
    }
    let Some(bands) = hr_zones(detail.summary.max_hr_bpm.map(u16::from)) else {
        return Vec::new();
    };
    let stored: [Option<HrZoneTime>; HR_ZONE_BAND_COUNT] = std::array::from_fn(|i| {
        detail
            .hr_zone_times
            .iter()
            .find(|time| time.index == bands[i].index)
            .copied()
    });
    let durations: [i64; HR_ZONE_BAND_COUNT] =
        stored.map(|time| time.map_or(0, |time| time.duration_ms));
    let shares = hr_zone_shares_permille(&durations);
    bands
        .iter()
        .zip(stored)
        .zip(shares)
        .filter_map(|((band, stored), share_permille)| {
            Some(HrZoneTimeDto {
                index: band.index,
                low_percent: band.low_percent,
                high_percent: band.high_percent,
                low_bpm: band.low_bpm,
                high_bpm: band.high_bpm,
                duration_ms: stored?.duration_ms,
                share_permille,
            })
        })
        .collect()
}

/// The three export formats of DATA-05: `fit` (primary), `tcx` and `csv`.
/// Serialises as the lower-case word; UI-29's `FORMAT` segment and its
/// `Export FIT`/`TCX`/`CSV` action read it, and the export commands of BE-38
/// (`export_preview`, `pick_export_destination`, `export_ride`) speak it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
pub enum ExportFormatDto {
    Fit,
    Tcx,
    Csv,
}

/// What the export flow's choice state renders (UI-29) and what the native
/// save dialog's default name is built from (Q32 = c): the ride's export
/// preview numbers, all from the export model (BE-31) over the stored
/// record's own snapshot — never today's settings (ANA-10).
///
/// Q32 = c: there is no export job and no progress type — the export is a
/// synchronous write to the path the athlete chose in the OS save dialog.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ExportPreviewDto {
    /// The format the preview was requested for (UI-29's `FORMAT` segment).
    pub format: ExportFormatDto,
    /// The ride's duration, milliseconds; UI-29's contents line (`50:00`).
    pub duration_ms: i64,
    /// The resolved export series length — not the raw multi-source row
    /// count (BE-31); UI-29's contents line (`2,997 samples`).
    pub sample_count: usize,
    /// The number of planned laps the export carries (0 on a free ride and
    /// on a plan-less ride, Q31 = a); UI-29's contents line (`6 laps`).
    pub interval_count: usize,
    /// The ride's own effective FTP in watts (DATA-13) — the value the FIT
    /// writer stamps as `threshold_power`; UI-29's contents line (`FTP 225 W`).
    pub ftp_w: u16,
    /// The ride's own max HR in bpm; `null` when the ride carried none —
    /// UI-29 omits the `HR max` part of the contents line.
    pub max_hr_bpm: Option<u8>,
    /// The default file name for the OS save dialog (Q32 = c), computed by
    /// the core: `YYYY-MM-DD_HHMM_<workout-slug>.<fit|tcx|csv>`, `free-ride`
    /// for a free ride and `ride-<id>` for a plan-less legacy ride. Differs
    /// per format; UI-29 passes it to `pick_export_destination` and the
    /// athlete may rename it in the dialog.
    pub suggested_file_name: String,
}

/// The written-state answer of `export_ride` (UI-29): what was written,
/// where, how big and how many samples — so the screen prints the written
/// state without path arithmetic.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ExportResultDto {
    /// The format that was written (UI-29's written state).
    pub format: ExportFormatDto,
    /// The file's name — the last component of `place` (UI-29's written state).
    pub file_name: String,
    /// The file's size in bytes (UI-29's written state prints the size).
    pub byte_count: u64,
    /// The resolved export series length, equal to the preview's
    /// `sampleCount`; UI-29's written state (`2,997 samples`).
    pub sample_count: usize,
    /// The full path actually written — the path the athlete chose in the OS
    /// save dialog; UI-29's written state names it.
    pub place: String,
}

impl From<ExportFormat> for ExportFormatDto {
    fn from(format: ExportFormat) -> Self {
        match format {
            ExportFormat::Fit => Self::Fit,
            ExportFormat::Tcx => Self::Tcx,
            ExportFormat::Csv => Self::Csv,
        }
    }
}

impl From<ExportFormatDto> for ExportFormat {
    fn from(format: ExportFormatDto) -> Self {
        match format {
            ExportFormatDto::Fit => Self::Fit,
            ExportFormatDto::Tcx => Self::Tcx,
            ExportFormatDto::Csv => Self::Csv,
        }
    }
}

/// The export choice state's [`ExportPreviewDto`] (RC-05, BE-38): the export
/// use case's preview — the export model's own numbers and the core's
/// suggested file name — mapped to the contract the UI reads.
pub fn export_preview_dto(preview: &ExportPreview) -> ExportPreviewDto {
    ExportPreviewDto {
        format: preview.format.into(),
        duration_ms: preview.duration_ms,
        sample_count: preview.sample_count,
        interval_count: preview.interval_count,
        ftp_w: preview.ftp_w,
        max_hr_bpm: preview.max_hr_bpm,
        suggested_file_name: preview.suggested_file_name.clone(),
    }
}

/// The written-state [`ExportResultDto`] (RC-05, BE-38): what `export_ride`
/// wrote — the format, the file's name (the last component of `place`), its
/// size in bytes, the resolved export series length (equal to the preview's
/// `sampleCount`) and the full path written.
pub fn export_result_dto(
    format: ExportFormat,
    file_name: &str,
    byte_count: u64,
    sample_count: usize,
    place: &str,
) -> ExportResultDto {
    ExportResultDto {
        format: format.into(),
        file_name: file_name.to_owned(),
        byte_count,
        sample_count,
        place: place.to_owned(),
    }
}

// --- Athlete settings: max HR and the five HR zones (RC-06, ANA-12) --------
