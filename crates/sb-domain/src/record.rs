//! The ride record's self-describing metadata (DATA-12, DATA-13, DATA-14,
//! WKT-12, WKT-17, WKT-18, DEV-04, DEV-06).
//!
//! A ride is more than its samples: it carries the athlete values it was
//! actually ridden at (DATA-13) so analysis never reads the athlete's current
//! settings, the devices and the roles they held (DEV-04, DATA-14), the
//! interventions — pause, resume with its lead-in, next block, mode switch,
//! scale step and how the ride ended — with ride-relative time and block index
//! (WKT-12, WKT-18, ACT-02), and the gap marks with start, end and cause
//! (DEV-06, NFR-06: [`crate::gap::RideGap`]). Everything here is a plain typed
//! value; the store adapter decides how to persist it and an export can
//! serialise it (DATA-12).

use crate::device::DeviceId;
use crate::hr_zone::{MaxHr, MaxHrSource};
use crate::mode::ControlMode;
use crate::plan::PlanChecksum;
use crate::plan_snapshot::RidePlanSnapshot;
use crate::ride::{Millis, RideId, Sample};
use crate::scale::{SCALE_MAX_N, SCALE_MIN_N, clamp_scale_n};
use crate::workout::Watt;
use crate::zone::ZONE_MODEL;

/// The version of the ride record layout (DATA-12, PLT-09 forward rule).
/// A record written by a version this build does not know is a loud error,
/// never a best-effort read.
pub const RIDE_RECORD_SCHEMA_VERSION: u16 = 1;

/// Where the mode a ride started in came from (WKT-17): the remembered mode
/// carried into this ride, or the athlete's one-tap override on the pre-start
/// screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StartModeSource {
    /// The mode memory carried from the previous start (the default).
    #[default]
    Carried,
    /// The athlete overrode the carried mode before starting.
    Override,
}

impl StartModeSource {
    pub fn as_str(self) -> &'static str {
        match self {
            StartModeSource::Carried => "carried",
            StartModeSource::Override => "override",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "carried" => Some(StartModeSource::Carried),
            "override" => Some(StartModeSource::Override),
            _ => None,
        }
    }
}

/// The roles an athlete or the app assigns to a connected device (DEV-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DeviceRole {
    Control,
    Power,
    Cadence,
    HeartRate,
    Speed,
}

impl DeviceRole {
    pub fn as_str(self) -> &'static str {
        match self {
            DeviceRole::Control => "control",
            DeviceRole::Power => "power",
            DeviceRole::Cadence => "cadence",
            DeviceRole::HeartRate => "heart_rate",
            DeviceRole::Speed => "speed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "control" => Some(DeviceRole::Control),
            "power" => Some(DeviceRole::Power),
            "cadence" => Some(DeviceRole::Cadence),
            "heart_rate" => Some(DeviceRole::HeartRate),
            "speed" => Some(DeviceRole::Speed),
            _ => None,
        }
    }

    /// The metric a metric role measures (DEV-04): `control` is not a metric.
    pub fn metric(self) -> Option<crate::device::Metric> {
        use crate::device::Metric;
        match self {
            DeviceRole::Control => None,
            DeviceRole::Power => Some(Metric::Power),
            DeviceRole::Cadence => Some(Metric::Cadence),
            DeviceRole::HeartRate => Some(Metric::HeartRate),
            DeviceRole::Speed => Some(Metric::Speed),
        }
    }
}

/// One device in the ride header's device list, with its role assignment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideDevice {
    pub device: DeviceId,
    /// The display name the device advertised when it was recorded.
    pub name: String,
    /// The roles assigned to it for this ride; a trainer may hold several.
    pub roles: Vec<DeviceRole>,
}

impl RideDevice {
    pub fn new(
        device: DeviceId,
        name: impl Into<String>,
        roles: impl IntoIterator<Item = DeviceRole>,
    ) -> Self {
        Self {
            device,
            name: name.into(),
            roles: roles.into_iter().collect(),
        }
    }
}

/// The immutable header row of one ride (BE-03, DATA-13, DATA-14, WKT-17).
///
/// Written once when the ride opens. It carries the athlete values the ride
/// was ridden at — base FTP, the stored start scale `n0`, the step count and
/// the resulting effective FTP, and the zone model — plus the max HR in force
/// (`None` until ANA-12 in v0.4), the start mode and its source, and the
/// device list with role assignment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideHeader {
    pub schema_version: u16,
    pub ride_id: RideId,
    /// Wall-clock start time in milliseconds since the Unix epoch.
    pub started_at_epoch_ms: u64,
    /// The athlete's base FTP in force at start (WKT-16, DATA-13).
    pub base_ftp_w: Watt,
    /// The stored start scale `n0` in 1 % steps (WKT-19, DATA-13).
    pub start_scale_n: i16,
    /// The steps `d` taken by this ride at the header snapshot (0 at start).
    pub step_count: i16,
    /// `base_ftp_w` scaled by `n0 + step_count` (WKT-19, DATA-13).
    pub effective_ftp_w: Watt,
    /// The zone model applied for this ride (ANA-11, DATA-13).
    pub zone_model: String,
    /// The max HR in force for HR zones; `None` until ANA-12 arrives (Q19).
    pub max_hr_bpm: Option<u8>,
    /// Where `max_hr_bpm` came from (ANA-12, BE-30): `measured` or
    /// `estimated`. `None` together with an unset max HR, and on a record
    /// whose source was not yet stored. The export snapshot of BE-31 carries
    /// the word beside the value; BE-32 persists the column.
    pub max_hr_source: Option<MaxHrSource>,
    /// The mode the ride started in (WKT-17).
    pub start_mode: ControlMode,
    /// Where the start mode came from (WKT-17).
    pub start_mode_source: StartModeSource,
    /// This ride is a free ride (WKT-26, BE-22): no plan, SIM with manual
    /// resistance and no target. The stored record carries the fact itself,
    /// so a summary computed without the executed plan still has no zones
    /// and no interval rows.
    pub free_ride: bool,
    /// The checksum of the plan this ride executes (WKT-10, BE-25): the
    /// previewed plan's [`PlanChecksum`], written at Start. `None` on a free
    /// ride (there is no plan), on an imported ride (a plan-less record,
    /// BE-82) and on records written before migration 12.
    pub plan_checksum: Option<PlanChecksum>,
    /// Where an imported ride came from (SYNC-10, DATA-11, BE-82): the source,
    /// the source's activity id and the format the activity arrived in. `None`
    /// on a ride this app recorded itself — every ride of the session flow.
    ///
    /// Stored in the three typed columns of migration 32
    /// (`import_source`, `import_activity_id`, `import_format`, all set or
    /// none) and never an edit of an existing header: the header is
    /// insert-only (ADR-0004).
    pub import_source: Option<crate::import::ImportProvenance>,
    /// The devices and their assigned roles (DEV-04, DATA-14).
    pub devices: Vec<RideDevice>,
}

impl RideHeader {
    /// Header at the moment a ride opens: `step_count` is zero, the effective
    /// FTP is `base_ftp_w` scaled by `n0`, the zone model is the fixed v1
    /// model, max HR is absent (Q19 = a) and the device list starts empty.
    pub fn at_start(
        ride_id: RideId,
        started_at_epoch_ms: u64,
        base_ftp_w: Watt,
        start_scale_n: i16,
        start_mode: ControlMode,
        start_mode_source: StartModeSource,
    ) -> Self {
        let start_scale_n = clamp_scale_n(start_scale_n);
        let effective_ftp_w =
            crate::scale::FtpScale::starting_at(base_ftp_w, start_scale_n).effective_ftp();
        Self {
            schema_version: RIDE_RECORD_SCHEMA_VERSION,
            ride_id,
            started_at_epoch_ms,
            base_ftp_w,
            start_scale_n,
            step_count: 0,
            effective_ftp_w,
            zone_model: ZONE_MODEL.to_owned(),
            max_hr_bpm: None,
            max_hr_source: None,
            start_mode,
            start_mode_source,
            free_ride: false,
            plan_checksum: None,
            import_source: None,
            devices: Vec::new(),
        }
    }

    /// Record the ride as a free ride (WKT-26, BE-22): no plan, SIM with
    /// manual resistance and no target.
    pub fn with_free_ride(mut self) -> Self {
        self.free_ride = true;
        self
    }

    /// Record the provenance of an imported ride (SYNC-10, BE-82): the source,
    /// the source's activity id and the format the activity arrived in.
    pub fn with_import_source(mut self, provenance: crate::import::ImportProvenance) -> Self {
        self.import_source = Some(provenance);
        self
    }

    /// Does this header carry an FTP snapshot (DATA-13, ANA-10)?
    ///
    /// Every ride this app records does: the athlete's base FTP in force at
    /// start, with its scale and step count. An **imported** ride does not
    /// (BE-82, ANA-10): the source delivered sample values, not the FTP this
    /// app interpreted them against, so the snapshot fields stay at zero
    /// (`0 W`) and this answers `false`. Nothing is computed from a zero FTP:
    /// [`crate::summarize_ride`] produces no zone distribution and no Sweet
    /// Spot line for such a ride.
    pub fn carries_ftp_snapshot(&self) -> bool {
        self.base_ftp_w.value() > 0
    }

    /// Record the checksum of the plan this ride executes (WKT-10, BE-25):
    /// the value the pre-ride check showed at Start.
    pub fn with_plan_checksum(mut self, checksum: PlanChecksum) -> Self {
        self.plan_checksum = Some(checksum);
        self
    }

    pub fn with_devices(mut self, devices: Vec<RideDevice>) -> Self {
        self.devices = devices;
        self
    }

    pub fn with_max_hr_bpm(mut self, max_hr_bpm: Option<u8>) -> Self {
        self.max_hr_bpm = max_hr_bpm;
        self
    }

    /// Record the max HR and its source together as a [`MaxHr`] value
    /// (ANA-12, BE-30): `None` clears both.
    pub fn with_max_hr(mut self, max_hr: Option<MaxHr>) -> Self {
        self.max_hr_bpm = max_hr.map(MaxHr::bpm);
        self.max_hr_source = max_hr.map(MaxHr::source);
        self
    }

    /// Validate the snapshot fields the store can type-check: the scales in
    /// their documented range, a named zone model and a usable max HR when one
    /// is present. Returns a human-readable reason on violation.
    pub fn validate_snapshot(&self) -> Result<(), String> {
        if !(SCALE_MIN_N..=SCALE_MAX_N).contains(&self.start_scale_n) {
            return Err(format!(
                "start_scale_n {} is outside {SCALE_MIN_N}..={SCALE_MAX_N}",
                self.start_scale_n
            ));
        }
        if !(SCALE_MIN_N..=SCALE_MAX_N).contains(&self.step_count) {
            return Err(format!(
                "step_count {} is outside {SCALE_MIN_N}..={SCALE_MAX_N}",
                self.step_count
            ));
        }
        if self.zone_model.trim().is_empty() {
            return Err("zone_model is empty".to_string());
        }
        match (self.free_ride, self.plan_checksum) {
            (true, Some(_)) => return Err("a free ride carries no plan checksum".to_string()),
            // An imported ride is plan-less like a pre-v0.2 record and is not a
            // free ride (BE-82): its provenance is what says so, and it must
            // not claim a plan it never had.
            (false, None) if self.import_source.is_none() => {
                return Err("a planned ride header must carry the plan checksum".to_string());
            }
            _ => {}
        }
        if self.import_source.is_some() && (self.free_ride || self.plan_checksum.is_some()) {
            return Err(
                "an imported ride carries no plan and is not a free ride (BE-82)".to_string(),
            );
        }
        if let Some(provenance) = &self.import_source {
            provenance.validate().map_err(|error| error.to_string())?;
        }
        if self.max_hr_source.is_some() && self.max_hr_bpm.is_none() {
            return Err("max_hr_source is set but max_hr_bpm is unset".to_string());
        }
        if let Some(hr) = self.max_hr_bpm
            && hr == 0
        {
            return Err("max_hr_bpm must be greater than zero".to_string());
        }
        Ok(())
    }
}

/// How a ride ended (the `ended-by` intervention, WKT-22, PLT-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndedBy {
    /// The workout reached its end on the plan.
    WorkoutComplete,
    /// The athlete ended the ride.
    Athlete,
    /// The athlete confirmed the guarded mid-workout leave (PLT-16).
    GuardedLeave,
}

impl EndedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            EndedBy::WorkoutComplete => "workout_complete",
            EndedBy::Athlete => "athlete",
            EndedBy::GuardedLeave => "guarded_leave",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "workout_complete" => Some(EndedBy::WorkoutComplete),
            "athlete" => Some(EndedBy::Athlete),
            "guarded_leave" => Some(EndedBy::GuardedLeave),
            _ => None,
        }
    }
}

/// What one intervention did (WKT-12, WKT-18, ACT-02, §8.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterventionKind {
    /// Pause steps the target to 20 % and freezes the clock (LIVE-12).
    Pause,
    /// Resume restores the full target at `Continue` and opens the 5 s
    /// lead-in; the lead-in span is written as part of the paused span
    /// (WKT-12).
    Resume { lead_in_ms: u64 },
    /// `Next` advances to the next block, forward only (WKT-12).
    NextBlock,
    /// A mid-workout ERG↔SIM switch (WKT-18, DEV-08).
    ModeSwitch { to: ControlMode },
    /// The resolved source of one metric changed — the operator reordered the
    /// priority, or the source in use dropped and a fallback took over. This
    /// is the DEV-04 source-switch / DATA-05 failover marker: old and new
    /// source of the metric, with the intervention's ride-relative time.
    /// `from` is `None` when no source was resolved before (an added lower
    /// source never writes a marker: the change is recorded only when a
    /// resolved source is replaced).
    SourceSwitch {
        metric: crate::device::Metric,
        from: Option<DeviceId>,
        to: Option<DeviceId>,
    },
    /// One press of the scale stepper: the ride's step count `d` and the
    /// resulting effective FTP at that moment (WKT-19, WKT-29, §8.9).
    ScaleStep {
        step_count: i16,
        effective_ftp_w: Watt,
    },
    /// The ride ended, and by what (WKT-22, PLT-16).
    EndedBy(EndedBy),
}

/// One intervention row: ride-relative timestamp, block index and payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideIntervention {
    pub at: Millis,
    pub block_index: u32,
    pub kind: InterventionKind,
}

impl RideIntervention {
    pub fn new(at: Millis, block_index: u32, kind: InterventionKind) -> Self {
        Self {
            at,
            block_index,
            kind,
        }
    }
}

/// The complete stored ride record returned by `RideLogPort::read_record`:
/// header (with devices), interventions, samples and the gap marks (BE-19,
/// DEV-06, NFR-06) in stored order.
///
/// `gaps` is the honest record of what is missing from `samples`: each
/// [`RideGap`] names a source, the last sample before a silence, the first
/// sample after it, the cause and the expected period — never a synthetic
/// sample. The sample sequence around a gap stays contiguous (DATA-01,
/// DATA-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideRecord {
    pub header: RideHeader,
    pub interventions: Vec<RideIntervention>,
    pub samples: Vec<Sample>,
    /// The stored gap marks of the ride (BE-19, DEV-06). Empty for a ride
    /// with no gap and for a record written before migration 7.
    pub gaps: Vec<crate::gap::RideGap>,
    /// The per-ride connection log (DEV-10, ERG-04, BE-20): the projected
    /// device moves, setpoint writes, fault decisions, notice transitions and
    /// reconnect attempts, in stored order. Empty for a ride with no logged
    /// event and for a record written before migration 8.
    pub connection_log: Vec<crate::connection_log::ConnectionLogEntry>,
    /// The executed plan of a planned ride (BE-29, BE-27, DATA-01, DATA-02,
    /// WKT-10, Q31 = a): the immutable snapshot of the adjusted plan the
    /// preview showed and the session ran, whose [`RidePlanSnapshot::plan_checksum`]
    /// equals the header's `plan_checksum`. It is what the summary's interval
    /// table and workout name are computed from — the record, not the shell,
    /// is the source of truth (DATA-06, DATA-13). `None` on a free ride
    /// (WKT-26) and on a ride stored before the plan was persisted, which
    /// yields no interval rows and no workout name.
    pub plan: Option<RidePlanSnapshot>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::ControlMode;

    fn header(base_ftp_w: u16) -> RideHeader {
        RideHeader::at_start(
            RideId::new("ride-hdr-1").unwrap(),
            1_700_000_000_000,
            Watt::new(base_ftp_w).unwrap(),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        )
        .with_free_ride()
    }

    #[test]
    fn with_max_hr_records_the_value_and_its_source_word() {
        let measured = header(200).with_max_hr(Some(MaxHr::measured(185).unwrap()));
        assert_eq!(measured.max_hr_bpm, Some(185));
        assert_eq!(measured.max_hr_source, Some(MaxHrSource::Measured));
        assert_eq!(measured.validate_snapshot(), Ok(()));

        let estimated = header(200).with_max_hr(Some(MaxHr::estimated(186).unwrap()));
        assert_eq!(estimated.max_hr_bpm, Some(186));
        assert_eq!(estimated.max_hr_source, Some(MaxHrSource::Estimated));

        let cleared = measured.with_max_hr(None);
        assert_eq!(cleared.max_hr_bpm, None);
        assert_eq!(cleared.max_hr_source, None);
    }

    #[test]
    fn a_max_hr_source_without_a_max_hr_is_refused() {
        let mut orphan = header(200);
        orphan.max_hr_source = Some(MaxHrSource::Measured);
        assert!(orphan.validate_snapshot().is_err());

        // A bpm without a source stays accepted: records written before the
        // source word was carried have one.
        let legacy = header(200).with_max_hr_bpm(Some(185));
        assert_eq!(legacy.max_hr_source, None);
        assert_eq!(legacy.validate_snapshot(), Ok(()));
    }

    #[test]
    fn a_planned_header_without_a_plan_checksum_is_still_refused() {
        let mut planned = header(200);
        planned.free_ride = false;
        assert!(planned.validate_snapshot().is_err());
    }

    #[test]
    fn an_imported_header_carries_no_plan_and_is_not_a_free_ride() {
        let provenance = crate::import::ImportProvenance::new(
            crate::import::ImportSource::Garmin,
            "1234567890",
            crate::import::ImportFormat::Fit,
        )
        .unwrap();
        let mut imported = RideHeader::at_start(
            RideId::new("import-garmin-1234567890").unwrap(),
            1_767_000_000_000,
            Watt::ZERO,
            0,
            ControlMode::Sim,
            StartModeSource::Carried,
        )
        .with_import_source(provenance.clone());
        assert_eq!(imported.validate_snapshot(), Ok(()));
        assert!(!imported.carries_ftp_snapshot());

        // The plan-shaped record stays a loud refusal: an imported ride never
        // claims a plan checksum, and it is not a free ride either.
        imported.plan_checksum = PlanChecksum::parse("fnv1a64:0123456789abcdef");
        assert!(imported.validate_snapshot().is_err());
        imported.plan_checksum = None;
        imported.free_ride = true;
        assert!(imported.validate_snapshot().is_err());
    }

    #[test]
    fn a_recorded_header_carries_an_ftp_snapshot_and_no_import_provenance() {
        let recorded = RideHeader::at_start(
            RideId::new("ride-1797444000000").unwrap(),
            1_700_000_000_000,
            Watt::new(200).unwrap(),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        );
        assert!(recorded.carries_ftp_snapshot());
        assert_eq!(recorded.import_source, None);
    }

    /// Every documented violation of the snapshot fields is refused with its
    /// own reason — both scale bounds, a blank zone model, a free ride that
    /// claims a plan, a zero max HR — and the documented good shapes pass.
    #[test]
    fn validate_snapshot_refuses_each_documented_violation() {
        let mut bad_scale = header(200);
        bad_scale.start_scale_n = SCALE_MAX_N + 1;
        let err = bad_scale.validate_snapshot().unwrap_err();
        assert!(err.contains("start_scale_n"), "{err}");
        bad_scale.start_scale_n = SCALE_MIN_N - 1;
        let err = bad_scale.validate_snapshot().unwrap_err();
        assert!(err.contains("start_scale_n"), "{err}");

        let mut bad_step = header(200);
        bad_step.step_count = SCALE_MAX_N + 1;
        let err = bad_step.validate_snapshot().unwrap_err();
        assert!(err.contains("step_count"), "{err}");
        bad_step.step_count = SCALE_MIN_N - 1;
        let err = bad_step.validate_snapshot().unwrap_err();
        assert!(err.contains("step_count"), "{err}");

        let mut blank_model = header(200);
        blank_model.zone_model = "   ".to_owned();
        assert_eq!(
            blank_model.validate_snapshot(),
            Err("zone_model is empty".to_string())
        );

        let mut free_with_plan = header(200);
        free_with_plan.plan_checksum = PlanChecksum::parse("fnv1a64:0123456789abcdef");
        assert!(
            free_with_plan
                .validate_snapshot()
                .unwrap_err()
                .contains("free ride carries no plan checksum")
        );

        let mut zero_hr = header(200).with_max_hr_bpm(Some(0));
        zero_hr.max_hr_source = Some(MaxHrSource::Measured);
        assert!(
            zero_hr
                .validate_snapshot()
                .unwrap_err()
                .contains("max_hr_bpm must be greater than zero")
        );
        assert!(
            header(200)
                .with_max_hr_bpm(Some(0))
                .validate_snapshot()
                .unwrap_err()
                .contains("max_hr_bpm must be greater than zero")
        );

        // The documented good shapes: a free ride without a plan at the top
        // of the scale, and a planned ride with its checksum at the bottom.
        let mut free_at_top = header(200);
        free_at_top.step_count = SCALE_MAX_N;
        assert_eq!(free_at_top.validate_snapshot(), Ok(()));

        let planned = RideHeader::at_start(
            RideId::new("ride-planned-1").unwrap(),
            1_700_000_000_000,
            Watt::new(200).unwrap(),
            SCALE_MIN_N,
            ControlMode::Erg,
            StartModeSource::Override,
        )
        .with_plan_checksum(PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap());
        assert_eq!(planned.validate_snapshot(), Ok(()));
    }

    /// The start-mode source, the device roles and the `ended-by` words are
    /// the stored vocabulary: every word round-trips, an unknown word is
    /// refused, and the start mode defaults to the carried mode (WKT-17).
    #[test]
    fn every_start_mode_source_role_and_end_word_round_trips() {
        assert_eq!(StartModeSource::default(), StartModeSource::Carried);
        for source in [StartModeSource::Carried, StartModeSource::Override] {
            assert_eq!(StartModeSource::parse(source.as_str()), Some(source));
        }
        assert_eq!(StartModeSource::Carried.as_str(), "carried");
        assert_eq!(StartModeSource::Override.as_str(), "override");
        assert_eq!(StartModeSource::parse("bogus"), None);
        assert_eq!(StartModeSource::parse(""), None);

        let roles = [
            (DeviceRole::Control, "control"),
            (DeviceRole::Power, "power"),
            (DeviceRole::Cadence, "cadence"),
            (DeviceRole::HeartRate, "heart_rate"),
            (DeviceRole::Speed, "speed"),
        ];
        for (role, word) in roles {
            assert_eq!(role.as_str(), word);
            assert_eq!(DeviceRole::parse(word), Some(role));
        }
        assert_eq!(DeviceRole::parse("hr"), None);
        assert_eq!(DeviceRole::parse(""), None);

        let ended = [
            (EndedBy::WorkoutComplete, "workout_complete"),
            (EndedBy::Athlete, "athlete"),
            (EndedBy::GuardedLeave, "guarded_leave"),
        ];
        for (ended_by, word) in ended {
            assert_eq!(ended_by.as_str(), word);
            assert_eq!(EndedBy::parse(word), Some(ended_by));
        }
        assert_eq!(EndedBy::parse("done"), None);
        assert_eq!(EndedBy::parse(""), None);
    }
}
