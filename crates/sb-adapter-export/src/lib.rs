//! Export adapter (DATA-05, BE-36). An export is derived, never canonical
//! (ADR-0004): it reads the stored record through the domain export model and
//! writes bytes, and nothing reads it back.
//!
//! Every DATA-05 writer consumes the one [`sb_domain::ExportModel`] of BE-31 —
//! one resolved series per metric, the recorded gaps, the source changes, the
//! plan laps and the ride's own snapshot — so the formats cannot disagree
//! about a timestamp or a stored reading:
//!
//! * **CSV** ([`csv`], [`to_csv`]) writes one row per resolved export row:
//!   `t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh`, empty cells for a
//!   metric the ride carried nothing for.
//! * **TCX** ([`tcx`], [`to_tcx`]) writes a `TrainingCenterDatabase` activity:
//!   the ride's start as `Id`, one `Lap` per plan block (none for a free ride
//!   or a plan-less legacy ride, Q31 = a) and one trackpoint per resolved
//!   export row with HR, cadence and the `TPX` Watts/Speed extension where
//!   present, no `Position` and no invented zero.
//! * **FIT** lands with BE-37; until then [`export`] answers
//!   `PortError::Unavailable` for it, so no caller can mistake a placeholder
//!   for a feature.
//!
//! The connection-log exports of DEV-10 live in [`connection_log`].

#![forbid(unsafe_code)]

pub mod connection_log;
pub mod csv;
pub mod tcx;

pub use csv::to_csv;
pub use tcx::to_tcx;

use sb_domain::ExportModel;
use sb_ports::PortError;

/// The three export formats of DATA-05.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Fit,
    Tcx,
}

/// Render the ride's export model in `format`.
pub fn export(model: &ExportModel, format: Format) -> Result<String, PortError> {
    match format {
        Format::Csv => Ok(to_csv(model)),
        Format::Tcx => Ok(to_tcx(model)),
        Format::Fit => Err(PortError::Unavailable("FIT export lands with BE-37")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{
        ControlMode, DeviceId, DeviceRole, RideDevice, RideHeader, RideId, RideRecord,
        StartModeSource, Watt, ride_export,
    };

    fn empty_model() -> ExportModel {
        let header = RideHeader::at_start(
            RideId::new("ride-empty").unwrap(),
            1_700_000_000_000,
            Watt::new(200).unwrap(),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        )
        .with_devices(vec![RideDevice::new(
            DeviceId::new("kickr"),
            "Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        )]);
        let record = RideRecord {
            header,
            interventions: Vec::new(),
            samples: Vec::new(),
            gaps: Vec::new(),
            connection_log: Vec::new(),
            plan: None,
        };
        ride_export(&record)
    }

    #[test]
    fn csv_and_tcx_are_implemented_and_fit_is_explicitly_absent() {
        let model = empty_model();
        assert_eq!(
            export(&model, Format::Csv).unwrap(),
            "t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh\n"
        );
        assert!(
            export(&model, Format::Tcx)
                .unwrap()
                .contains("<Activities>")
        );
        assert!(matches!(
            export(&model, Format::Fit),
            Err(PortError::Unavailable(_))
        ));
    }
}
