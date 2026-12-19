//! TCX export over the domain `ExportModel` (BE-36, DATA-05).
//!
//! The file is a Garmin `TrainingCenterDatabase` v2 document with one cycling
//! `Activity` for the ride: its `Id` is the ride's start timestamp, the laps
//! are the planned blocks of the export model (a free ride and a plan-less
//! legacy ride carry **no `Lap` element**, Q31 = a) and every trackpoint is
//! one resolved export row — the same rows the CSV writer emits and the FIT
//! writer will emit.
//!
//! Per trackpoint:
//!
//! * `Time` is the row's `t_ms` offset as an absolute UTC timestamp
//!   (`started_at_epoch_ms + t_ms`), so the offset always equals the CSV's
//!   `t_ms`;
//! * `Position` is never written — StatsBiker records no GPS position;
//! * `HeartRateBpm` and `Cadence` appear only when the resolved series carried
//!   a value at that timestamp;
//! * `Watts` travels in the Garmin `ActivityExtension/v2` `TPX` element, and
//!   `Speed` (in metres per second, the TCX unit) in the same element when the
//!   ride carried a speed reading; a trackpoint with neither carries no
//!   `Extensions` element at all. Missing metrics are omitted, never written
//!   as an invented `0`.
//!
//! A ride with laps gets one `Lap` per plan block with the block's start time
//! and duration (`StartTime`, `TotalTimeSeconds`) and the trackpoints whose
//! timestamps fall inside the block's `[start_ms, end_ms)` window; the last
//! lap takes any remaining rows. A ride without laps carries its trackpoints
//! in a `Track` directly under `Activity` — the export has samples and no
//! laps (Q31 = a).
//!
//! No external XML or date crate is used: the adapter's dependency allowlist is
//! empty and the output is small enough to write deterministically by hand.
//! UTC timestamps are derived from the Unix epoch milliseconds with the
//! proleptic Gregorian calendar, and all stored integer readings are written
//! verbatim (no resampling, no interpolation, no rounding of power, cadence or
//! heart rate).

use std::fmt::Write as _;

use sb_domain::{ExportModel, ExportRow};

/// The TCX schema namespace of the root element.
pub const TCX_NAMESPACE: &str = "http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2";
/// The Garmin activity-extension namespace carrying `TPX` (Watts, Speed).
pub const ACTIVITY_EXTENSION_NAMESPACE: &str =
    "http://www.garmin.com/xmlschemas/ActivityExtension/v2";
const XSI_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema-instance";
const TCX_SCHEMA_LOCATION: &str = "http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2 http://www.garmin.com/xmlschemas/TrainingCenterDatabasev2.xsd";

/// Render the ride's export model as a TCX `TrainingCenterDatabase` document.
pub fn to_tcx(model: &ExportModel) -> String {
    let started = model.started_at_epoch_ms as i64;
    let rows = model.rows();
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<TrainingCenterDatabase xmlns=\"{TCX_NAMESPACE}\" xmlns:xsi=\"{XSI_NAMESPACE}\" xsi:schemaLocation=\"{TCX_SCHEMA_LOCATION}\">"
    );
    out.push_str("  <Activities>\n");
    out.push_str("    <Activity Sport=\"Biking\">\n");
    let _ = writeln!(out, "      <Id>{}</Id>", format_utc(started));

    if model.laps.is_empty() {
        if !rows.is_empty() {
            write_track(&mut out, &rows, started, "      ");
        }
    } else {
        let mut cursor = 0usize;
        let lap_count = model.laps.len();
        for (index, lap) in model.laps.iter().enumerate() {
            let last = index + 1 == lap_count;
            let end_ms = lap.end_ms.max(lap.start_ms);
            let mut next = cursor;
            if last {
                next = rows.len();
            } else {
                while next < rows.len() && rows[next].t_ms < end_ms {
                    next += 1;
                }
            }
            let track_rows = &rows[cursor..next];
            cursor = next;

            let lap_start = started + lap.start_ms;
            let duration_ms = (lap.end_ms - lap.start_ms).max(0);
            let _ = writeln!(out, "      <Lap StartTime=\"{}\">", format_utc(lap_start));
            let _ = writeln!(
                out,
                "        <TotalTimeSeconds>{}</TotalTimeSeconds>",
                format_seconds(duration_ms)
            );
            if !track_rows.is_empty() {
                write_track(&mut out, track_rows, started, "        ");
            }
            out.push_str("      </Lap>\n");
        }
    }

    out.push_str("    </Activity>\n");
    out.push_str("  </Activities>\n");
    out.push_str("</TrainingCenterDatabase>\n");
    out
}

/// Write a `Track` element with one `Trackpoint` per resolved export row.
fn write_track(out: &mut String, rows: &[ExportRow], started: i64, indent: &str) {
    let _ = writeln!(out, "{indent}<Track>");
    let inner = format!("{indent}  ");
    let field = format!("{inner}  ");
    for row in rows {
        let _ = writeln!(out, "{inner}<Trackpoint>");
        let _ = writeln!(
            out,
            "{field}<Time>{}</Time>",
            format_utc(started + row.t_ms)
        );
        if let Some(bpm) = row.heart_rate_bpm {
            let _ = writeln!(
                out,
                "{field}<HeartRateBpm><Value>{bpm}</Value></HeartRateBpm>"
            );
        }
        if let Some(cadence) = row.cadence_rpm {
            let _ = writeln!(out, "{field}<Cadence>{cadence}</Cadence>");
        }
        if row.power_w.is_some() || row.speed_kmh.is_some() {
            let _ = writeln!(out, "{field}<Extensions>");
            let tpx = format!("{field}  ");
            let _ = writeln!(out, "{tpx}<TPX xmlns=\"{ACTIVITY_EXTENSION_NAMESPACE}\">");
            if let Some(speed_kmh) = row.speed_kmh {
                let _ = writeln!(out, "{tpx}  <Speed>{}</Speed>", format_speed_kmh(speed_kmh));
            }
            if let Some(watts) = row.power_w {
                let _ = writeln!(out, "{tpx}  <Watts>{watts}</Watts>");
            }
            let _ = writeln!(out, "{tpx}</TPX>");
            let _ = writeln!(out, "{field}</Extensions>");
        }
        let _ = writeln!(out, "{inner}</Trackpoint>");
    }
    let _ = writeln!(out, "{indent}</Track>");
}

/// Format an absolute Unix-epoch millisecond timestamp as a UTC
/// `YYYY-MM-DDTHH:MM:SS[.fff]Z` value (the TCX `DateTime_t` lexical form).
pub(crate) fn format_utc(epoch_ms: i64) -> String {
    let days = epoch_ms.div_euclid(86_400_000);
    let ms_of_day = epoch_ms.rem_euclid(86_400_000);
    let millis = ms_of_day % 1_000;
    let seconds_of_day = ms_of_day / 1_000;
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    let mut out = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
    if millis != 0 {
        out.push('.');
        out.push_str(&fraction_digits(millis));
    }
    out.push('Z');
    out
}

/// Format a non-negative ride-relative duration in milliseconds as TCX
/// `TotalTimeSeconds` (whole seconds when exact, otherwise trimmed decimals).
fn format_seconds(duration_ms: i64) -> String {
    let duration_ms = duration_ms.max(0);
    let secs = duration_ms / 1_000;
    let millis = duration_ms % 1_000;
    if millis == 0 {
        secs.to_string()
    } else {
        format!("{secs}.{}", fraction_digits(millis))
    }
}

/// Trim a three-digit millisecond fraction to its significant digits
/// (`500` → `5`, `050` → `05`, `125` → `125`).
fn fraction_digits(millis: i64) -> String {
    let fixed = format!("{millis:03}");
    fixed.trim_end_matches('0').to_owned()
}

/// Convert a stored speed reading in km/h (the export model's unit) to the TCX
/// `Speed` unit of metres per second with millimetre-per-second precision.
fn format_speed_kmh(kmh: u32) -> String {
    let mps = f64::from(kmh) / 3.6;
    let fixed = format!("{mps:.3}");
    if fixed.contains('.') {
        fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        fixed
    }
}

/// Days since the Unix epoch to a proleptic Gregorian `(year, month, day)`
/// (Howard Hinnant's `civil_from_days` algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_timestamps_follow_the_proleptic_gregorian_calendar() {
        assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc(1_000), "1970-01-01T00:00:01Z");
        assert_eq!(format_utc(1_500), "1970-01-01T00:00:01.5Z");
        assert_eq!(format_utc(1_700_000_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(format_utc(1_700_000_000_125), "2023-11-14T22:13:20.125Z");
        // 2024 is a leap year: 2024-02-29T12:00:00Z.
        assert_eq!(format_utc(1_709_208_000_000), "2024-02-29T12:00:00Z");
    }

    #[test]
    fn durations_and_speeds_keep_their_exact_values() {
        assert_eq!(format_seconds(0), "0");
        assert_eq!(format_seconds(300_000), "300");
        assert_eq!(format_seconds(1_500), "1.5");
        assert_eq!(format_seconds(1_050), "1.05");
        assert_eq!(format_seconds(1_125), "1.125");
        assert_eq!(format_speed_kmh(36), "10");
        assert_eq!(format_speed_kmh(34), "9.444");
        assert_eq!(format_speed_kmh(0), "0");
    }
}
