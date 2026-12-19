//! CSV export over the domain `ExportModel` (BE-36, DATA-05).
//!
//! The header is fixed at `t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh`
//! and every line is one **resolved** export row of the model
//! ([`sb_domain::ExportModel::rows`]) — a timestamp any resolved metric series
//! carries, with the metric values present at that timestamp and an empty cell
//! for a metric the ride carried nothing for. There is no row per stored
//! sample, no second pass over the record and no placeholder: a missing strap
//! or a missing speed channel is an empty cell, never a `0` (DATA-01, ADR-0009).
//!
//! The timestamps are the ride-relative `t_ms` offsets the export model
//! carries — the same offsets TCX converts to absolute trackpoint times and
//! the FIT writer will convert to Unix timestamps — so the three formats cannot
//! disagree about when a reading was taken. Stored integers are written
//! verbatim: no resampling, no interpolation, no rounding.

use std::fmt::Write as _;

use sb_domain::ExportModel;

/// The column header of every ride CSV export.
pub const HEADER: &str = "t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh";

/// Render the ride's resolved export rows as CSV.
pub fn to_csv(model: &ExportModel) -> String {
    let mut out = String::from(HEADER);
    out.push('\n');
    for row in model.rows() {
        let _ = write!(out, "{}", row.t_ms);
        for value in [
            row.power_w,
            row.cadence_rpm,
            row.heart_rate_bpm,
            row.speed_kmh,
        ] {
            out.push(',');
            if let Some(value) = value {
                let _ = write!(out, "{value}");
            }
        }
        out.push('\n');
    }
    out
}
