//! Garmin activity import: the activity a source pulled, and the one
//! conversion into the native ride record (SYNC-10, DATA-11, ANA-10, BE-82).
//!
//! SYNC-10 pulls activities from the Garmin Connect Personal API — the summary
//! as JSON or the original activity file as FIT (the bytes are parsed by the
//! sync adapter, BE-83). Whatever the wire format carried, the app works on one
//! [`ImportedActivity`] here: the source's activity id, the format it arrived
//! in, the ride's start, the device identity, the samples at their own
//! timestamps and the gap marks. [`imported_ride_record`] converts that
//! **once** into the native [`RideRecord`] every other part of the app already
//! speaks (DATA-11: the native append-only log is the canonical record — an
//! import is a conversion into it, never a second representation beside it).
//!
//! **Provenance travels with the record.** The header carries the source, the
//! source activity id and the source format in [`RideHeader::import_source`],
//! so a stored ride still says where it came from after a restart, a backup
//! and a restore, and the de-duplication of a second import can ask the stored
//! header (BE-83).
//!
//! **Pure by construction.** Nothing here reads a clock, opens a file or a
//! socket. The start is the source's own, the ride id is derived from the
//! provenance alone ([`import_ride_id`]), a sample's time is the source's
//! timestamp relative to the ride's start, and a gap is the source's own mark:
//! the same activity always converts to the same record.
//!
//! **Nothing is invented.** A metric the source did not deliver stays `None`
//! on its sample — no interpolation, no resampling, no derived row. The record
//! carries no plan, no intervention, no connection-log entry, no max HR and
//! **no FTP snapshot** (ANA-10: an imported ride is not interpreted against an
//! FTP of this app — the header's FTP fields stay at zero and
//! [`RideHeader::carries_ftp_snapshot`] answers `false`, so neither a zone nor
//! a scaled target is computed from a made-up FTP).

use crate::device::DeviceId;
use crate::error::DomainError;
use crate::gap::RideGap;
use crate::mode::ControlMode;
use crate::record::{RideDevice, RideHeader, RideRecord, StartModeSource};
use crate::ride::{RideId, RideLog, Sample};
use crate::workout::Watt;
use crate::zone::ZONE_MODEL;

/// Where an imported activity came from (SYNC-10). One word today — the
/// Garmin Connect Personal API — and the stored word is the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportSource {
    /// Garmin Connect, through the free Personal API (pull-only, SYNC-10).
    Garmin,
}

impl ImportSource {
    /// The stored word of the source.
    pub const fn word(self) -> &'static str {
        match self {
            ImportSource::Garmin => "garmin",
        }
    }

    /// The source a stored word names; `None` for anything else (a loud read
    /// error in the store, never a default).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "garmin" => Some(ImportSource::Garmin),
            _ => None,
        }
    }
}

/// The wire format an import delivered the activity in (SYNC-10): the Garmin
/// Personal API answers the activity summary as JSON and the original file as
/// FIT. The format is provenance, not a second storage shape — both convert to
/// the one [`ImportedActivity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportFormat {
    /// The JSON activity representation of the source API.
    Json,
    /// The original FIT activity file.
    Fit,
}

impl ImportFormat {
    /// The stored word of the format.
    pub const fn word(self) -> &'static str {
        match self {
            ImportFormat::Json => "json",
            ImportFormat::Fit => "fit",
        }
    }

    /// The format a stored word names; `None` for anything else.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "json" => Some(ImportFormat::Json),
            "fit" => Some(ImportFormat::Fit),
            _ => None,
        }
    }
}

/// The provenance of one imported activity (SYNC-10, DATA-11): which source it
/// came from, that source's activity id and the format it arrived in.
///
/// Stored on the ride header ([`RideHeader::import_source`]) so the provenance
/// of a stored ride outlives the import run. The source activity id is the
/// de-duplication key (DATA-07, BE-83): a second import of the same activity
/// names the same id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportProvenance {
    /// The source the activity was pulled from.
    pub source: ImportSource,
    /// The activity id at the source, exactly as the source delivered it.
    pub activity_id: String,
    /// The wire format the source delivered the activity in.
    pub format: ImportFormat,
}

impl ImportProvenance {
    /// The provenance of an activity, validated: the source activity id must
    /// name something (non-empty, no whitespace, no control character) — it is
    /// the de-duplication key and it becomes part of the ride id.
    pub fn new(
        source: ImportSource,
        activity_id: impl Into<String>,
        format: ImportFormat,
    ) -> Result<Self, DomainError> {
        let provenance = Self {
            source,
            activity_id: activity_id.into(),
            format,
        };
        provenance.validate()?;
        Ok(provenance)
    }

    /// The invariants of the provenance:
    /// * the source activity id is non-empty, no longer than
    ///   [`IMPORT_ACTIVITY_ID_MAX_CHARS`] characters and carries no whitespace
    ///   and no control character (it is the DATA-07 de-duplication key and
    ///   part of the ride id);
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.activity_id.is_empty() {
            return Err(DomainError::InvalidImportedActivity(
                "the source activity id is empty".to_string(),
            ));
        }
        if self.activity_id.chars().count() > IMPORT_ACTIVITY_ID_MAX_CHARS {
            return Err(DomainError::InvalidImportedActivity(format!(
                "the source activity id is longer than {IMPORT_ACTIVITY_ID_MAX_CHARS} characters"
            )));
        }
        if self
            .activity_id
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
        {
            return Err(DomainError::InvalidImportedActivity(format!(
                "the source activity id {:?} carries whitespace or a control character",
                self.activity_id
            )));
        }
        Ok(())
    }

    /// Rebuild the provenance from its stored words (BE-82): the store keeps
    /// the source, the activity id and the format in three typed columns and
    /// they are all set or none is. Any other combination is a loud error, and
    /// so is a word outside the vocabulary — never a default.
    pub fn from_stored(
        source: Option<&str>,
        activity_id: Option<String>,
        format: Option<&str>,
    ) -> Result<Option<Self>, DomainError> {
        match (source, activity_id, format) {
            (None, None, None) => Ok(None),
            (Some(source), Some(activity_id), Some(format)) => {
                let source = ImportSource::parse(source).ok_or_else(|| {
                    DomainError::InvalidImportedActivity(format!(
                        "unknown import source {source:?}"
                    ))
                })?;
                let format = ImportFormat::parse(format).ok_or_else(|| {
                    DomainError::InvalidImportedActivity(format!(
                        "unknown import format {format:?}"
                    ))
                })?;
                let provenance = Self {
                    source,
                    activity_id,
                    format,
                };
                provenance.validate()?;
                Ok(Some(provenance))
            }
            _ => Err(DomainError::InvalidImportedActivity(
                "the import provenance is only partly stored".to_string(),
            )),
        }
    }
}

/// Longest source activity id the domain accepts: an id is an identifier, not
/// a payload, and it becomes part of the ride id.
pub const IMPORT_ACTIVITY_ID_MAX_CHARS: usize = 128;

/// The import audit's event word (BE-83, SYNC-10): one row per activity the
/// import run pulled — the row's outcome word says what became of it.
pub const IMPORT_EVENT_ACTIVITY: &str = "activity";
/// The import audit outcome of an activity that became a new local ride
/// (BE-83, DATA-11).
pub const IMPORT_OUTCOME_IMPORTED: &str = "imported";
/// The import audit outcome of an activity already held locally (BE-83,
/// DATA-07): the row's detail names the rule that recognised it — the source
/// activity id or the start and device set.
pub const IMPORT_OUTCOME_DUPLICATE: &str = "duplicate";
/// The duplicate rule word of a ride already stored under the same source
/// activity id (BE-82's `import-<source>-<activity id>` ride id).
pub const IMPORT_DUPLICATE_SAME_ID: &str = "sameActivityId";
/// The duplicate rule word of a local ride starting at the same instant with
/// the same device set (DATA-07).
pub const IMPORT_DUPLICATE_SAME_START_AND_DEVICES: &str = "sameStartAndDevices";
/// The import audit outcome of an activity the source delivered in a shape
/// this build could not read (BE-83): counted, never a partly stored ride.
pub const IMPORT_OUTCOME_UNPARSABLE: &str = "unparsable";
/// The import audit outcome of an activity whose fetch failed at the source
/// (BE-83): counted, nothing stored.
pub const IMPORT_OUTCOME_FAILED: &str = "failed";

/// One activity pulled from an import source, before the conversion (SYNC-10,
/// DATA-11, BE-82).
///
/// This is the domain's view of a Garmin activity: the provenance, the ride's
/// start, the device identity, the samples **at their own timestamps** and the
/// gap marks the source's own record shows. The adapter (BE-83) parses JSON or
/// FIT into this value; [`imported_ride_record`] turns it into the native
/// record. Nothing in it is derived or filled in by the domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedActivity {
    /// Where the activity came from: source, source activity id, format.
    pub provenance: ImportProvenance,
    /// Wall-clock start of the ride in milliseconds since the Unix epoch, as
    /// the source recorded it — never the import's own instant.
    pub started_at_epoch_ms: u64,
    /// The device identity the source named for the recording (SYNC-10: the
    /// device identity survives the import). At least one device; every
    /// sample's and every gap's device must be named here.
    pub devices: Vec<RideDevice>,
    /// The samples as the source delivered them, in order, at their own
    /// timestamps relative to the ride start: `seq` contiguous from 1 and `at`
    /// non-decreasing (DATA-01: no averaging, no decimation, no resampling).
    pub samples: Vec<Sample>,
    /// The gap marks the source's record implies — a span in which a source
    /// delivered no sample, declared as a mark beside the samples and never
    /// filled with an interpolated row (DEV-06, NFR-06).
    pub gaps: Vec<RideGap>,
}

impl ImportedActivity {
    /// The ride id the activity converts to: derived from the provenance alone
    /// ([`import_ride_id`]).
    pub fn ride_id(&self) -> Result<RideId, DomainError> {
        import_ride_id(&self.provenance)
    }

    /// The invariants the conversion relies on. A violation is a loud refusal
    /// of the whole activity — never a partly converted record:
    ///
    /// * the provenance is valid;
    /// * at least one device is named, every device id is non-empty and no
    ///   device appears twice (the header's device list is a set of ids);
    /// * at least one sample is present;
    /// * every sample runs `seq` 1, 2, 3, … in order, time never goes
    ///   backwards, its time is not negative, it carries at least one value
    ///   and its device is one of the activity's devices;
    /// * every gap passes [`RideGap::validate`] and names one of the
    ///   activity's devices.
    pub fn validate(&self) -> Result<(), DomainError> {
        self.provenance.validate()?;
        if self.devices.is_empty() {
            return Err(invalid("the activity names no device"));
        }
        for (index, device) in self.devices.iter().enumerate() {
            if device.device.as_str().trim().is_empty() {
                return Err(invalid("a device carries an empty device id"));
            }
            if self.devices[..index]
                .iter()
                .any(|earlier| earlier.device == device.device)
            {
                return Err(invalid(format!(
                    "device {} appears twice in the device list",
                    device.device
                )));
            }
        }
        if self.samples.is_empty() {
            return Err(invalid("the activity carries no sample"));
        }
        let _ = RideLog::restore(self.ride_id()?, &self.samples)?;
        for sample in &self.samples {
            if sample.at.as_millis() < 0 {
                return Err(invalid(format!(
                    "sample {} carries a negative timestamp {} ms",
                    sample.seq,
                    sample.at.as_millis()
                )));
            }
            if sample.power.is_none()
                && sample.cadence_rpm.is_none()
                && sample.heart_rate_bpm.is_none()
                && sample.speed_kmh.is_none()
            {
                return Err(invalid(format!(
                    "sample {} carries no value for any metric",
                    sample.seq
                )));
            }
            if !self.knows_device(&sample.source.device) {
                return Err(invalid(format!(
                    "sample {} names device {}, which is not in the activity's device list",
                    sample.seq, sample.source.device
                )));
            }
        }
        for gap in &self.gaps {
            gap.validate()
                .map_err(|reason| invalid(format!("gap: {reason}")))?;
            if !self.knows_device(&gap.source.device) {
                return Err(invalid(format!(
                    "a gap names device {}, which is not in the activity's device list",
                    gap.source.device
                )));
            }
        }
        Ok(())
    }

    fn knows_device(&self, device: &DeviceId) -> bool {
        self.devices.iter().any(|known| &known.device == device)
    }
}

fn invalid(reason: impl Into<String>) -> DomainError {
    DomainError::InvalidImportedActivity(reason.into())
}

/// The ride id of an imported activity (SYNC-10, BE-82): `import-<source>-<source
/// activity id>`, e.g. `import-garmin-1234567890`.
///
/// Derived from the provenance alone and never from a clock, so a second
/// import of the same activity names the same ride (DATA-07: the arrival
/// cannot mint a second ride for it) and the conversion stays pure.
pub fn import_ride_id(provenance: &ImportProvenance) -> Result<RideId, DomainError> {
    provenance.validate()?;
    RideId::new(format!(
        "import-{}-{}",
        provenance.source.word(),
        provenance.activity_id
    ))
}

/// The one conversion of an imported activity into the native ride record
/// (SYNC-10, DATA-11, ANA-10, BE-82).
///
/// What the record carries:
/// * **the header** at the activity's own start, with the provenance on
///   [`RideHeader::import_source`], the device identity as its device list, and
///   the ride id of [`import_ride_id`];
/// * **no plan** — `plan_checksum` is `None`, `free_ride` is `false` and
///   `plan` is `None`: a plan-less imported ride, like a pre-v0.2 record, with
///   no interval rows and no workout name (it is not a free ride: the athlete
///   did not ride it here, and the history must not call it one);
/// * **no FTP snapshot** (ANA-10) — `base_ftp_w`, `effective_ftp_w` and
///   `start_scale_n` stay at zero, no max HR is assumed and
///   [`RideHeader::carries_ftp_snapshot`] answers `false`: the import states
///   that the values were interpreted against no FTP rather than inventing the
///   athlete's current one;
/// * **the samples at their own timestamps**, in the source's order, and the
///   gaps as the source's marks — nothing interpolated, nothing dropped;
/// * **no intervention and no connection-log entry**: nothing was controlled
///   and no setpoint was written, so nothing is claimed about a control the
///   app never had.
///
/// Pure: it reads no clock and does no I/O, and the same activity always
/// converts to the same record. An activity that breaks one of the
/// [`ImportedActivity::validate`] invariants is refused whole.
pub fn imported_ride_record(activity: &ImportedActivity) -> Result<RideRecord, DomainError> {
    activity.validate()?;
    let provenance = activity.provenance.clone();
    let header = RideHeader {
        schema_version: crate::RIDE_RECORD_SCHEMA_VERSION,
        ride_id: import_ride_id(&provenance)?,
        started_at_epoch_ms: activity.started_at_epoch_ms,
        // ANA-10: no FTP snapshot of this app was in force — 0 W is the
        // documented "no FTP" value of the header (`carries_ftp_snapshot`).
        base_ftp_w: Watt::ZERO,
        start_scale_n: 0,
        step_count: 0,
        effective_ftp_w: Watt::ZERO,
        zone_model: ZONE_MODEL.to_owned(),
        max_hr_bpm: None,
        max_hr_source: None,
        // The app controlled nothing on this ride: SIM with no target is the
        // mode word for "no ERG setpoint was ever written", and nothing was
        // overridden by the athlete on a pre-start screen.
        start_mode: ControlMode::Sim,
        start_mode_source: StartModeSource::Carried,
        free_ride: false,
        plan_checksum: None,
        devices: activity.devices.clone(),
        import_source: Some(provenance),
    };
    header
        .validate_snapshot()
        .map_err(|reason| invalid(format!("imported header: {reason}")))?;
    Ok(RideRecord {
        header,
        interventions: Vec::new(),
        samples: activity.samples.clone(),
        gaps: activity.gaps.clone(),
        connection_log: Vec::new(),
        plan: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Metric, SourceId};
    use crate::gap::GapCause;
    use crate::record::DeviceRole;
    use crate::ride::Millis;

    const EDGE: &str = "garmin-edge-830";

    fn edge() -> RideDevice {
        RideDevice::new(
            DeviceId::new(EDGE),
            "Garmin Edge 830",
            [
                DeviceRole::Power,
                DeviceRole::Cadence,
                DeviceRole::HeartRate,
                DeviceRole::Speed,
            ],
        )
    }

    /// One tick of the Garmin fixture: the head unit's own record for that
    /// second. `heart_rate` may be `None` — the strap delivered nothing for
    /// that second.
    fn tick(
        seq: u64,
        at_ms: i64,
        power_w: u16,
        cadence_rpm: u8,
        heart_rate: Option<u8>,
        speed_kmh: Option<u16>,
    ) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(at_ms),
            source: SourceId::new(DeviceId::new(EDGE), Metric::Power),
            power: Some(Watt::new(power_w).unwrap()),
            cadence_rpm: Some(cadence_rpm),
            heart_rate_bpm: heart_rate,
            speed_kmh,
        }
    }

    /// A Garmin Edge 830 endurance ride as the source delivers it: 8 ticks at
    /// their own timestamps with a 4-second hole in the middle (ticks 4..7 are
    /// missing from the file), one tick whose heart rate the strap did not
    /// deliver and one tick without speed.
    fn garmin_activity() -> ImportedActivity {
        ImportedActivity {
            provenance: ImportProvenance::new(
                ImportSource::Garmin,
                "1234567890",
                ImportFormat::Fit,
            )
            .unwrap(),
            started_at_epoch_ms: 1_767_000_000_000,
            devices: vec![edge()],
            samples: vec![
                tick(1, 0, 180, 88, Some(132), Some(24)),
                tick(2, 1_000, 185, 89, Some(134), Some(25)),
                tick(3, 2_000, 190, 90, None, Some(25)),
                // The 4 s hole: the file carries no record for 3 000..6 000 ms.
                tick(4, 7_000, 195, 90, Some(141), None),
                tick(5, 8_000, 200, 91, Some(143), Some(26)),
                tick(6, 9_000, 200, 91, Some(144), Some(26)),
                tick(7, 10_000, 198, 90, Some(143), Some(26)),
                tick(8, 11_000, 190, 89, Some(140), Some(25)),
            ],
            gaps: vec![RideGap::new(
                SourceId::new(DeviceId::new(EDGE), Metric::Power),
                Millis::from_millis(2_000),
                Millis::from_millis(7_000),
                GapCause::NoSample,
                1_000,
            )],
        }
    }

    #[test]
    fn a_garmin_activity_converts_to_a_record_with_the_sources_samples_timestamps_gaps_and_devices()
    {
        let activity = garmin_activity();
        let record = imported_ride_record(&activity).unwrap();

        assert_eq!(record.samples, activity.samples, "the samples verbatim");
        assert_eq!(record.samples.len(), 8, "no row dropped, none added");
        let times: Vec<i64> = record
            .samples
            .iter()
            .map(|sample| sample.at.as_millis())
            .collect();
        assert_eq!(
            times,
            vec![0, 1_000, 2_000, 7_000, 8_000, 9_000, 10_000, 11_000],
            "the source's own timestamps, no resampling"
        );
        assert_eq!(record.gaps, activity.gaps, "the gap mark is the source's");
        assert_eq!(record.gaps.len(), 1);
        assert_eq!(record.gaps[0].missed_count(), 4, "3 000..6 000 ms missed");
        assert_eq!(record.header.devices, vec![edge()], "the device identity");
        assert_eq!(record.header.started_at_epoch_ms, 1_767_000_000_000);
    }

    #[test]
    fn the_provenance_is_on_the_header_and_names_the_source_id_and_format() {
        let record = imported_ride_record(&garmin_activity()).unwrap();
        let provenance = record.header.import_source.as_ref().unwrap();
        assert_eq!(provenance.source, ImportSource::Garmin);
        assert_eq!(provenance.activity_id, "1234567890");
        assert_eq!(provenance.format, ImportFormat::Fit);
        assert_eq!(record.header.ride_id.as_str(), "import-garmin-1234567890");
        assert_eq!(
            import_ride_id(provenance).unwrap(),
            record.header.ride_id,
            "the ride id is derived from the provenance alone"
        );
        assert_eq!(record.header.validate_snapshot(), Ok(()));
    }

    #[test]
    fn a_json_activity_keeps_its_format_and_a_second_source_activity_gets_another_id() {
        let mut activity = garmin_activity();
        activity.provenance =
            ImportProvenance::new(ImportSource::Garmin, "9876543210", ImportFormat::Json).unwrap();
        let record = imported_ride_record(&activity).unwrap();
        let provenance = record.header.import_source.as_ref().unwrap();
        assert_eq!(provenance.format, ImportFormat::Json);
        assert_eq!(record.header.ride_id.as_str(), "import-garmin-9876543210");
    }

    #[test]
    fn the_conversion_is_pure_deterministic_and_reads_no_clock() {
        let activity = garmin_activity();
        let first = imported_ride_record(&activity).unwrap();
        let second = imported_ride_record(&activity).unwrap();
        assert_eq!(
            first, second,
            "the same activity converts to the same record"
        );
        assert_eq!(
            first.header.started_at_epoch_ms, activity.started_at_epoch_ms,
            "the start is the source's, never the conversion's instant"
        );
        assert_eq!(crate::content_hash(&first), crate::content_hash(&second));
    }

    #[test]
    fn no_value_is_invented_for_a_missing_metric() {
        let record = imported_ride_record(&garmin_activity()).unwrap();
        let no_hr = record.samples.iter().find(|s| s.seq == 3).unwrap();
        assert_eq!(
            no_hr.heart_rate_bpm, None,
            "the missing heart rate stays absent"
        );
        assert_eq!(no_hr.power, Some(Watt::new(190).unwrap()));
        let no_speed = record.samples.iter().find(|s| s.seq == 4).unwrap();
        assert_eq!(no_speed.speed_kmh, None, "the missing speed stays absent");
        assert!(record.samples.iter().all(|s| s.heart_rate_bpm != Some(0)));
    }

    #[test]
    fn the_imported_ride_carries_no_plan_no_ftp_snapshot_and_no_control_claim() {
        let record = imported_ride_record(&garmin_activity()).unwrap();
        let header = &record.header;
        assert_eq!(header.plan_checksum, None, "no plan checksum");
        assert_eq!(record.plan, None, "no executed plan");
        assert!(!header.free_ride, "an imported ride is not a free ride");
        assert_eq!(header.base_ftp_w, Watt::ZERO, "no FTP snapshot (ANA-10)");
        assert_eq!(header.effective_ftp_w, Watt::ZERO);
        assert_eq!(header.start_scale_n, 0);
        assert_eq!(header.step_count, 0);
        assert!(
            !header.carries_ftp_snapshot(),
            "no FTP to interpret against"
        );
        assert_eq!(header.max_hr_bpm, None, "no max HR is assumed");
        assert_eq!(header.max_hr_source, None);
        assert!(record.interventions.is_empty());
        assert!(record.connection_log.is_empty());
    }

    #[test]
    fn an_imported_ride_summarises_without_zones_intervals_or_a_workout_name() {
        let record = imported_ride_record(&garmin_activity()).unwrap();
        let summary = crate::summarize_ride(&record, None, true);
        assert!(
            summary.zones.is_empty(),
            "no zone is computed from an FTP the import never had"
        );
        assert_eq!(summary.sweet_spot, None);
        assert!(summary.intervals.is_empty());
        assert_eq!(summary.workout_name, None);
        assert!(!summary.free_ride);
        assert_eq!(summary.avg_power_w.map(Watt::value), Some(192));
        assert_eq!(summary.duration_ms, 11_000, "from the samples' own times");
    }

    #[test]
    fn the_stored_words_round_trip_and_a_partial_or_unknown_provenance_is_refused() {
        assert_eq!(
            ImportProvenance::from_stored(None, None, None).unwrap(),
            None
        );
        let stored = ImportProvenance::from_stored(
            Some("garmin"),
            Some("1234567890".to_string()),
            Some("fit"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(stored.source, ImportSource::Garmin);
        assert_eq!(stored.format, ImportFormat::Fit);
        assert_eq!(stored.activity_id, "1234567890");
        assert!(ImportProvenance::from_stored(Some("garmin"), None, None).is_err());
        assert!(ImportProvenance::from_stored(None, Some("1".to_string()), None).is_err());
        assert!(
            ImportProvenance::from_stored(Some("strava"), Some("1".to_string()), Some("fit"))
                .is_err()
        );
        assert!(
            ImportProvenance::from_stored(Some("garmin"), Some("1".to_string()), Some("csv"))
                .is_err()
        );
        assert!(
            ImportProvenance::from_stored(Some("garmin"), Some(" ".to_string()), Some("fit"))
                .is_err()
        );
    }

    #[test]
    fn an_empty_or_padded_activity_id_is_refused() {
        for bad in ["", "  ", "123 456", "123\n456", "123\t"] {
            let error =
                ImportProvenance::new(ImportSource::Garmin, bad, ImportFormat::Fit).unwrap_err();
            assert!(
                matches!(error, DomainError::InvalidImportedActivity(_)),
                "{bad:?}: {error:?}"
            );
        }
    }

    #[test]
    fn a_non_numeric_activity_id_is_kept_as_the_source_wrote_it() {
        let provenance = ImportProvenance::new(
            ImportSource::Garmin,
            "act-2026_04-13:07",
            ImportFormat::Json,
        )
        .unwrap();
        assert_eq!(provenance.activity_id, "act-2026_04-13:07");
        assert_eq!(
            import_ride_id(&provenance).unwrap().as_str(),
            "import-garmin-act-2026_04-13:07"
        );
    }

    #[test]
    fn the_words_round_trip_through_parse() {
        assert_eq!(
            ImportSource::parse(ImportSource::Garmin.word()),
            Some(ImportSource::Garmin)
        );
        assert_eq!(ImportSource::parse("intervals"), None);
        assert_eq!(ImportFormat::parse("json"), Some(ImportFormat::Json));
        assert_eq!(ImportFormat::parse("fit"), Some(ImportFormat::Fit));
        assert_eq!(ImportFormat::parse("tcx"), None);
    }

    #[test]
    fn an_activity_without_a_device_or_a_sample_is_refused_whole() {
        let mut no_device = garmin_activity();
        no_device.devices.clear();
        assert!(matches!(
            imported_ride_record(&no_device),
            Err(DomainError::InvalidImportedActivity(_))
        ));

        let mut no_sample = garmin_activity();
        no_sample.samples.clear();
        no_sample.gaps.clear();
        assert!(imported_ride_record(&no_sample).is_err());

        let mut duplicate_device = garmin_activity();
        duplicate_device.devices.push(edge());
        assert!(imported_ride_record(&duplicate_device).is_err());

        let mut empty_id = garmin_activity();
        empty_id.devices[0].device = DeviceId::new("  ");
        assert!(imported_ride_record(&empty_id).is_err());
    }

    #[test]
    fn a_sequence_or_a_timestamp_the_log_refuses_refuses_the_activity() {
        let mut skipped = garmin_activity();
        skipped.samples[3].seq = 6;
        assert_eq!(
            imported_ride_record(&skipped).unwrap_err(),
            DomainError::NonMonotonicSequence {
                expected: 4,
                got: 6
            }
        );

        let mut backwards = garmin_activity();
        backwards.samples[1].at = Millis::from_millis(-1);
        assert!(imported_ride_record(&backwards).is_err());

        let mut time_travel = garmin_activity();
        time_travel.samples[1].at = Millis::from_millis(5_000);
        assert!(matches!(
            imported_ride_record(&time_travel),
            Err(DomainError::TimeWentBackwards { .. })
        ));
    }

    #[test]
    fn a_sample_with_no_value_or_an_unknown_device_is_refused() {
        let mut empty_row = garmin_activity();
        let sample = &mut empty_row.samples[0];
        sample.power = None;
        sample.cadence_rpm = None;
        sample.heart_rate_bpm = None;
        sample.speed_kmh = None;
        assert!(imported_ride_record(&empty_row).is_err());

        let mut stranger = garmin_activity();
        stranger.samples[0].source = SourceId::new(DeviceId::new("kickr"), Metric::Power);
        assert!(imported_ride_record(&stranger).is_err());
    }

    #[test]
    fn a_gap_that_names_no_missed_sample_or_an_unknown_device_is_refused() {
        let mut no_missed = garmin_activity();
        no_missed.gaps = vec![RideGap::new(
            SourceId::new(DeviceId::new(EDGE), Metric::Power),
            Millis::from_millis(2_000),
            Millis::from_millis(2_500),
            GapCause::NoSample,
            1_000,
        )];
        assert!(imported_ride_record(&no_missed).is_err());

        let mut stranger = garmin_activity();
        stranger.gaps[0].source = SourceId::new(DeviceId::new("strap"), Metric::HeartRate);
        assert!(imported_ride_record(&stranger).is_err());
    }

    #[test]
    fn an_activity_without_a_gap_converts_with_no_gap_mark() {
        let mut activity = garmin_activity();
        activity.gaps.clear();
        let record = imported_ride_record(&activity).unwrap();
        assert!(record.gaps.is_empty());
        assert_eq!(record.samples.len(), 8);
        assert_eq!(activity.ride_id().unwrap(), record.header.ride_id);
    }
}
