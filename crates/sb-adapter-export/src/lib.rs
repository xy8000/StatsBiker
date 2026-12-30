//! Export adapter (DATA-05, BE-36, BE-37). An export is derived, never
//! canonical (ADR-0004): it reads the stored record through the domain export
//! model and writes bytes, and nothing reads it back.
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
//! * **FIT** ([`fit`], [`to_fit`]) writes a FIT Protocol 2.0 activity file:
//!   one `record` per resolved export row, `threshold_power` =
//!   `effective_ftp_w` in the session, one `lap` per plan block with target
//!   power in a developer field, gap events, failover events with developer
//!   fields naming both devices and the time, and the snapshot developer
//!   fields.
//!
//! [`export`] dispatches all three formats to bytes — CSV and TCX as UTF-8
//! text, FIT as its binary file.
//!
//! [`write`] is the export file write of BE-38 (Q32 = c): [`write_export`]
//! renders the model in the chosen format and writes it **synchronously and
//! atomically** to exactly the path the athlete chose in the OS save dialog —
//! a temp file in the destination's own directory, then a rename over the
//! target. A failed write removes the temp file and leaves no partial file;
//! the destination's previous file stays whole.
//!
//! The connection-log exports of DEV-10 live in [`connection_log`]. The sync
//! audit log's plain-text export (UI-39, SYNC-07) lives in [`sync_audit`].
//! The diagnostics report export of BE-78 (PLT-10, DEV-10) lives in
//! [`diagnostics`] — the JSON and plain-text renderings of one report entry
//! list.

#![forbid(unsafe_code)]

pub mod backup;
pub mod connection_log;
pub mod csv;
pub mod diagnostics;
pub mod error_reports;
pub mod fit;
pub mod sync_audit;
pub mod tcx;
pub mod write;

pub use backup::BackupFiles;
pub use csv::to_csv;
pub use diagnostics::{
    DIAGNOSTICS_REPORT_VERSION, DiagnosticsExportFormat, ParsedReportEntry,
    export_diagnostics_report, parse_text as parse_diagnostics_text,
    to_json as diagnostics_to_json, to_text as diagnostics_to_text,
};
pub use error_reports::{
    ERROR_DIR_NAME, ErrorReports, LAUNCH_LOG_NAME, MAX_REPORT_BYTES, MAX_REPORT_FILES,
    NoErrorReports, epoch_ms, parse_report_name, prune, rust_panic_report, start_error_report,
    write_report, write_timestamped_report,
};
pub use fit::to_fit;
pub use tcx::to_tcx;
pub use write::{
    DOCUMENT_SCHEME, WrittenExport, is_document_destination, write_export, write_export_file,
    write_export_file_via, write_export_via,
};

use sb_domain::ExportModel;
use sb_ports::{PortError, RideFilePort};

/// The three export formats of DATA-05, the domain's one format vocabulary
/// (BE-38: `sb_domain::ExportFormat`, re-exported here under the name the
/// writers were published with).
pub use sb_domain::ExportFormat as Format;

/// Render the ride's export model in `format`.
///
/// CSV and TCX return their UTF-8 text as bytes; FIT returns the binary FIT
/// activity file (see [`fit`]).
pub fn export(model: &ExportModel, format: Format) -> Result<Vec<u8>, PortError> {
    match format {
        Format::Csv => Ok(to_csv(model).into_bytes()),
        Format::Tcx => Ok(to_tcx(model).into_bytes()),
        Format::Fit => to_fit(model),
    }
}

/// The [`RideFilePort`] adapter over [`export`] (BE-56, D-V4-7).
///
/// One line of delegation and no state: the upload use case asks this port
/// for the ride's FIT bytes and gets exactly what the athlete's own FIT
/// export writes, because both call [`export`]. The port is what keeps
/// `sb-app` free of an export adapter (R4).
#[derive(Debug, Clone, Copy, Default)]
pub struct RideFiles;

impl RideFiles {
    /// The one adapter value.
    pub const fn new() -> Self {
        Self
    }
}

impl RideFilePort for RideFiles {
    fn render(&self, model: &ExportModel, format: Format) -> Result<Vec<u8>, PortError> {
        export(model, format)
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
    fn all_three_formats_are_implemented_over_the_one_export_model() {
        let model = empty_model();
        assert_eq!(
            export(&model, Format::Csv).unwrap(),
            b"t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh\n"
        );
        let tcx = String::from_utf8(export(&model, Format::Tcx).unwrap()).unwrap();
        assert!(tcx.contains("<Activities>"));
        let fit = export(&model, Format::Fit).unwrap();
        assert_eq!(&fit[8..12], b".FIT", "a FIT file carries the .FIT marker");
        assert_eq!(fit, to_fit(&model).unwrap());
    }

    #[test]
    fn the_ride_file_port_renders_the_same_bytes_as_the_export_function() {
        let model = empty_model();
        let port = RideFiles::new();
        for format in [Format::Csv, Format::Tcx, Format::Fit] {
            assert_eq!(
                port.render(&model, format).unwrap(),
                export(&model, format).unwrap(),
                "{format:?} through the port is the export function's bytes"
            );
        }
    }
}
