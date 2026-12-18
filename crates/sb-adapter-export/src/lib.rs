//! Export adapter (DATA-05, W4). An export is derived, never canonical
//! (ADR-0004): it reads committed samples and writes bytes, and nothing reads
//! it back.
//!
//! At baseline the CSV writer is real and tested; FIT and TCX return
//! `PortError::Unavailable` with the wave that lands them, so no caller can
//! mistake a placeholder for a feature. The rule that matters now is the one
//! this module already obeys: **one resolved series per metric leaves the app**
//! — the log keeps every source, the export carries the resolved one.

#![forbid(unsafe_code)]

pub mod connection_log;

use sb_domain::{Metric, Sample};
use sb_ports::PortError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Fit,
    Tcx,
}

/// Render committed samples in `format`.
pub fn export(samples: &[Sample], format: Format) -> Result<String, PortError> {
    match format {
        Format::Csv => Ok(to_csv(samples)),
        Format::Fit => Err(PortError::Unavailable("FIT export lands with W4")),
        Format::Tcx => Err(PortError::Unavailable("TCX export lands with W4")),
    }
}

/// `t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh`, one line per stored
/// sample, no resampling (DATA-05). Empty cells stay empty: a missing strap is
/// not a 0, and a power or heart-rate sample carries no speed (ADR-0009).
pub fn to_csv(samples: &[Sample]) -> String {
    let mut out = String::from("t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh\n");
    for s in samples {
        out.push_str(&format!(
            "{},{},{},{},{}\n",
            s.at.as_millis(),
            s.power.map_or(String::new(), |w| w.value().to_string()),
            s.cadence_rpm.map_or(String::new(), |c| c.to_string()),
            s.heart_rate_bpm.map_or(String::new(), |h| h.to_string()),
            s.speed_kmh.map_or(String::new(), |v| v.to_string()),
        ));
    }
    out
}

/// The metric a source contributes, used to pick the resolved series when a
/// ride recorded two power meters (DEV-04, DATA-05).
pub fn metric_of(sample: &Sample) -> Metric {
    sample.source.metric
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{DeviceId, Millis, SourceId, Watt};

    fn sample(seq: u64, power: Option<u16>, hr: Option<u8>) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(seq as i64 * 1_000),
            source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
            power: power.map(|p| Watt::new(p).unwrap()),
            cadence_rpm: Some(90),
            heart_rate_bpm: hr,
            speed_kmh: None,
        }
    }

    #[test]
    fn csv_has_one_row_per_sample_and_no_invented_values() {
        let csv = to_csv(&[sample(1, Some(200), None), sample(2, Some(210), Some(150))]);
        let lines: Vec<_> = csv.lines().collect();
        assert_eq!(
            lines[0],
            "t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh"
        );
        assert_eq!(lines[1], "1000,200,90,,");
        assert_eq!(lines[2], "2000,210,90,150,");
    }

    /// A speed reading is a stored sample like any other; the CSV reproduces
    /// its value and leaves the other metric cells empty (DATA-01, DATA-05,
    /// ADR-0009).
    #[test]
    fn csv_carries_a_speed_sample_with_its_value() {
        let speed = Sample {
            seq: 3,
            at: Millis::from_millis(3_000),
            source: SourceId::new(DeviceId::new("csc"), Metric::Speed),
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: Some(34),
        };
        let csv = to_csv(&[speed]);
        let lines: Vec<_> = csv.lines().collect();
        assert_eq!(lines[1], "3000,,,,34");
    }

    #[test]
    fn fit_and_tcx_are_explicitly_absent() {
        assert!(matches!(
            export(&[], Format::Fit),
            Err(PortError::Unavailable(_))
        ));
        assert!(matches!(
            export(&[], Format::Tcx),
            Err(PortError::Unavailable(_))
        ));
    }
}
