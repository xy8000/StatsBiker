//! Test doubles, one per port. They are the reason the port contract is worth
//! having: a use case that cannot be driven with these is a use case that
//! reached around its port.
//!
//! `sb-testkit` is a dev-dependency of the inner crates and of the adapters'
//! contract tests. It must never appear in a product binary, which is why the
//! dependency checker treats dev-edges separately (`scripts/arch_rules.py`).

#![forbid(unsafe_code)]

pub mod app_exit;
pub mod athlete_value_client;
pub mod background;
pub mod budget;
pub mod capabilities;
pub mod cluster;
pub mod cluster_replication;
pub mod cluster_session;
pub mod document_write;
pub mod duplicates;
pub mod error_reports;
pub mod fake_intervals;
pub mod fullscreen;
pub mod garmin_fixtures;
pub mod gear_watts;
pub mod history;
pub mod import_audit;
pub mod import_source;
pub mod library;
pub mod notifications;
pub mod planned;
pub mod recording;
pub mod remembered;
pub mod retention;
pub mod ride_log;
pub mod screen_awake;
pub mod secret;
pub mod settings;
pub mod sync_athlete_values;
pub mod sync_credentials;
pub mod sync_delete;
pub mod sync_field_mapping;
pub mod sync_queue;
pub mod sync_remote_check;
pub mod sync_switches;
pub mod trainer;
pub mod upload;
pub mod workout_import;

use std::collections::VecDeque;

use sb_domain::{
    ConnectionLogEntry, HrSample, HrZoneTime, Metric, Millis, RideGap, RideHeader, RideId,
    RideIntervention, RidePlanSnapshot, RideRecord, Sample, ride_export, ride_hr_zone_times,
    summarize_ride,
};
use sb_domain::{DeviceId, DeviceState, GearLevel, SourceId, Watt};
use sb_ports::{
    Ack, Capabilities, ClockPort, Committed, DeviceKind, DiscoveredTrainer, Finalised,
    FinalisedPowerSeries, MissingCharacteristic, MissingCharacteristics, PortError,
    READ_ONLY_TRAINER_REASON, RememberedDevice, RememberedDevicesPort, RideDeletion, RideLogPort,
    RideMerge, SampleTick, TrainerPort,
};

pub use app_exit::FakeAppExit;
pub use athlete_value_client::{AthleteValueCall, FakeAthleteValueClient};
pub use background::FakeClusterKeepAlive;
pub use budget::{TIME_SCALE_ENV, test_budget};
pub use capabilities::FakeProbe;
pub use cluster::{
    FAKE_PAIRING_CODE, FakeClock, FakeClusterIdentity, FakeClusterLink, FakeClusterService,
    InMemoryClusterDiscovery, InMemoryClusterTrust, fake_this_device,
};
pub use cluster_replication::InMemoryClusterReplication;
pub use cluster_session::InMemoryClusterSessionStore;
pub use document_write::{DocumentWriteCall, FakeDocumentWrite};
pub use duplicates::duplicates_port_contract;
pub use error_reports::InMemoryErrorReports;
pub use fake_intervals::{
    CapturedPart, CapturedRequest, FAKE_ATHLETE_ID, FakeAnswer, FakeIntervalsServer,
    UNSCRIPTED_BODY, activity_body, athlete_body, sport_settings_body, strava_upload_created_body,
    strava_upload_error_body, upload_already_exists_body, upload_created_body,
};
pub use fullscreen::FakeFullscreen;
pub use garmin_fixtures::{
    FAKE_GARMIN_TOKEN, GARMIN_FIT_FIXTURE, GARMIN_FIXTURE_START_EPOCH_MS,
    GARMIN_FIXTURE_START_TIME_GMT, GARMIN_ZIP_FIXTURE, GarminDetailsRow,
    garmin_activity_details_body, garmin_activity_list_body, garmin_activity_summary,
    garmin_fixture_rows, garmin_token_body,
};
pub use gear_watts::{InMemoryTrainerGearWatts, trainer_gear_watts_port_contract};
pub use history::history_port_contract;
pub use import_audit::{InMemoryImportAudit, import_audit_entry, import_audit_port_contract};
pub use import_source::{FakeImportSource, ImportSourceCall};
pub use library::{InMemoryLibrary, library_source_port_contract};
pub use notifications::{FakeLiveNotification, FakeNotificationActionSink};
pub use planned::{InMemoryPlanned, planned_entry_port_contract};
pub use recording::{FakeRideRecording, RecordingCall};
pub use remembered::{InMemoryRememberedDevices, remembered_devices_port_contract};
pub use retention::retention_port_contract;
pub use ride_log::ride_log_port_contract;
pub use screen_awake::FakeScreenAwake;
pub use secret::{InMemorySecrets, secret_port_contract, secret_port_unavailable_contract};
pub use settings::{InMemorySettings, settings_port_contract};
pub use sync_athlete_values::{InMemoryAthleteValues, athlete_values_port_contract};
pub use sync_credentials::{InMemorySyncCredentials, sync_credentials_port_contract};
pub use sync_delete::{CapturedRemoteDelete, FakeRemoteDelete};
pub use sync_field_mapping::{
    DEFAULT_FIELD_MAPPINGS, DefaultFieldMappings, InMemoryFieldMappings,
    field_mapping_port_contract,
};
pub use sync_queue::{InMemorySyncQueue, sync_queue_port_contract};
pub use sync_remote_check::{InMemorySyncRemoteCheck, sync_remote_check_port_contract};
pub use sync_switches::{InMemorySyncSwitches, sync_switches_port_contract};
pub use trainer::{read_only_trainer_contract, sensor_port_contract, trainer_port_contract};
pub use upload::{
    CapturedActivityRead, CapturedProbe, CapturedUpload, FakeCredentialProbe, FakeRemoteActivity,
    FakeRideFile, FakeUpload, PanickingUpload, RecordedRender,
};
pub use workout_import::{
    FakeWorkoutImportSource, InMemoryImportedLibrary, WorkoutImportCall,
    imported_template_port_contract,
};

/// A programmable trainer: scripted discovery, scripted acknowledgements, a
/// queue of readings, and a record of every write.
#[derive(Debug, Default)]
pub struct FakeTrainer {
    pub discoverable: Vec<DiscoveredTrainer>,
    pub capabilities: Capabilities,
    pub writes: Vec<Watt>,
    pub releases: usize,
    /// How many times `request_control` was called (granted or refused), so a
    /// test can prove pairing did not call a control write before checking the
    /// capability (DEV-01, BE-14).
    pub control_requests: usize,
    pub samples: VecDeque<SampleTick>,
    pub fail_next: Option<PortError>,
    /// Scripted `release` failures: the next `release()` returns the error
    /// without counting a release (WKT-18, §8.8 ERG → SIM refusal path).
    pub fail_next_release: Option<PortError>,
    /// Every SIM gear command the trainer accepted, in write order
    /// (WKT-26, operator decision 2026-12-23).
    pub resistance_writes: Vec<GearLevel>,
    /// A scripted `set_gear` failure consumed by the next call.
    pub fail_next_resistance: Option<PortError>,
    pub connected: Option<DeviceId>,
    pub state: Option<DeviceState>,
    /// Read-only sensors the fake advertises beside its trainer (DEV-02,
    /// BE-15): their discovery row and the capabilities their connect answers
    /// with. Connecting one of these ids never touches the trainer link.
    pub sensors: Vec<(DiscoveredTrainer, Capabilities)>,
    /// Standard-GATT sensor facts per device id (HR-Tracker #236): merged
    /// into the connect answer of the named sensor. Empty yields `None/None`.
    pub sensor_facts: Vec<(DeviceId, sb_ports::SensorFacts)>,
    /// Devices the fake currently holds a link to (HR-Tracker #236, B1): a
    /// successful connect adds its id, a disconnect clears the list; a test
    /// can drop one link with [`FakeTrainer::lose_link`].
    pub linked: Vec<DeviceId>,
    /// How many times `scan` was called, so a test can prove a remembered
    /// device reconnected without a scan (DEV-11, BE-17).
    pub scans: usize,
    /// Device ids whose connect fails `NotFound`: a remembered device that is
    /// not present at start (DEV-11, BE-17).
    pub missing: Vec<DeviceId>,
    /// Scripted connect failures consumed by the next `connect` calls, as the
    /// link being lost and retried (DEV-07, BE-18).
    pub connect_errors: VecDeque<PortError>,
    /// Scripted `request_control` failures: the reconnect connected but did
    /// not get FTMS control (DEV-07, BE-18).
    pub request_control_errors: VecDeque<PortError>,
    /// Scripted poll failures: the next `poll_sample` returns the error and
    /// moves the port to `Lost`, as a dropped link (DEV-07, BE-18).
    pub poll_errors: VecDeque<PortError>,
    /// Every device id `connect` was called with, in call order: the proof
    /// that one connect owner connected a device once (device report F1).
    pub connect_calls: Vec<DeviceId>,
    /// Remembered ids whose device now advertises under a different platform
    /// address (DEV-11, report F5): old id -> new id. A remembered connect of
    /// the old id answers under the new one, as the BLE adapter resolves it by
    /// name and kind.
    pub address_changes: Vec<(DeviceId, DeviceId)>,
}

/// The link signal the fake trainer and its sensors advertise (BE-46): a
/// fixed reading so a use case sees a signal word, not `Unknown`.
pub const FAKE_RSSI_DBM: i8 = -58;

/// The discovery kind a fake peripheral advertises when only its capabilities
/// are known: a trainer reports control (or a named missing characteristic),
/// a strap heart rate, a meter power and a speed/cadence sensor the pair.
pub fn kind_for_capabilities(capabilities: &Capabilities) -> DeviceKind {
    if capabilities.control || !capabilities.missing.is_empty() {
        DeviceKind::Trainer
    } else if capabilities.heart_rate {
        DeviceKind::HeartRate
    } else if capabilities.power {
        DeviceKind::CyclingPower
    } else if capabilities.cadence || capabilities.speed {
        DeviceKind::SpeedCadence
    } else {
        DeviceKind::Trainer
    }
}

impl FakeTrainer {
    pub fn new(capabilities: Capabilities) -> Self {
        Self {
            capabilities,
            discoverable: vec![DiscoveredTrainer {
                id: DeviceId::new("fake-kickr"),
                name: "Fake Kickr".into(),
                kind: DeviceKind::Trainer,
                controllable: capabilities.control,
                rssi: Some(FAKE_RSSI_DBM),
            }],
            state: Some(DeviceState::Idle),
            ..Default::default()
        }
    }

    /// A read-only sensor beside the trainer (DEV-02, DEV-05): it is
    /// discovered read-only and connects independently of the trainer, so a
    /// test can add it mid-ride.
    pub fn with_sensor(
        mut self,
        id: impl Into<String>,
        name: impl Into<String>,
        capabilities: Capabilities,
    ) -> Self {
        let device = DiscoveredTrainer {
            id: DeviceId::new(id),
            name: name.into(),
            kind: kind_for_capabilities(&capabilities),
            controllable: false,
            rssi: Some(FAKE_RSSI_DBM),
        };
        self.discoverable.push(device.clone());
        self.sensors.push((device, capabilities));
        self
    }

    /// A read-only trainer (DEV-01, BE-14): no Control Point, so `control` is
    /// false with the missing characteristic and the labelled reason, and
    /// readings still flow for a record-only ride.
    pub fn read_only() -> Self {
        Self::new(Capabilities {
            control: false,
            simulation: false,
            resistance: false,
            power: true,
            cadence: true,
            missing: MissingCharacteristics::CONTROL_POINT,
            ..Capabilities::default()
        })
    }

    /// The labelled DEV-01 refusal of a control write on this fake.
    fn read_only_error(&self) -> PortError {
        PortError::Unsupported(
            self.capabilities
                .read_only_reason()
                .unwrap_or(READ_ONLY_TRAINER_REASON),
        )
    }

    /// A controllable trainer that emits `n` 1 Hz power/cadence readings.
    pub fn with_samples(mut self, n: u16) -> Self {
        for i in 0..n {
            self.samples.push_back(SampleTick {
                source: SourceId::new(DeviceId::new("fake-kickr"), sb_domain::Metric::Power),
                at: Millis::from_millis(i as i64 * 1_000),
                power: Some(Watt::new(200).unwrap()),
                cadence_rpm: Some(90),
                heart_rate_bpm: None,
                speed_kmh: None,
            });
        }
        self
    }

    pub fn last_write(&self) -> Option<Watt> {
        self.writes.last().copied()
    }

    /// Attach the standard-GATT facts (battery percent, body sensor location)
    /// the named sensor reports at connect (HR-Tracker #236).
    pub fn with_sensor_facts(
        mut self,
        id: impl Into<String>,
        facts: sb_ports::SensorFacts,
    ) -> Self {
        self.sensor_facts.push((DeviceId::new(id), facts));
        self
    }

    /// Drop one link without a poll error (HR-Tracker #236, B1): the device
    /// leaves `linked_devices()` while the port state stays as it is, the way
    /// a strap that is taken off stops its notification stream without a ride
    /// poll noticing it.
    pub fn lose_link(&mut self, id: &DeviceId) {
        self.linked.retain(|linked| linked != id);
    }

    /// An id whose connect fails `NotFound`: a device that is not present
    /// when the app tries to reconnect it (DEV-11, BE-17).
    pub fn with_missing(mut self, id: impl Into<String>) -> Self {
        self.missing.push(DeviceId::new(id));
        self
    }

    /// The remembered device `old` now advertises under the platform address
    /// `new` (DEV-11, report F5): a remembered connect of `old` finds the
    /// device under `new` and answers with the new id.
    pub fn with_address_change(mut self, old: impl Into<String>, new: impl Into<String>) -> Self {
        self.address_changes
            .push((DeviceId::new(old), DeviceId::new(new)));
        self
    }
}

impl TrainerPort for FakeTrainer {
    fn scan(&mut self, _timeout: std::time::Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.scans += 1;
        Ok(self.discoverable.clone())
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.connect_calls.push(id.clone());
        // A sensor connecting (or failing to connect) beside the trainer never
        // moves the one port state: only the trainer's connect does (DEV-04,
        // #325 — the BLE adapter behaves the same way).
        let sensor = self.sensors.iter().any(|(device, _)| &device.id == id);
        if let Some(error) = self.connect_errors.pop_front() {
            if !sensor {
                self.state = Some(DeviceState::Lost);
            }
            return Err(error);
        }
        if self.missing.contains(id) {
            if !sensor {
                self.state = Some(DeviceState::Lost);
            }
            return Err(PortError::NotFound(id.to_string()));
        }
        self.connected = Some(id.clone());
        self.state = Some(DeviceState::Ready);
        if !self.linked.contains(id) {
            self.linked.push(id.clone());
        }
        let facts = self
            .sensor_facts
            .iter()
            .find(|(device, _)| device == id)
            .map(|(_, facts)| *facts)
            .unwrap_or_default();
        if let Some((_, capabilities)) = self.sensors.iter().find(|(device, _)| &device.id == id) {
            let mut capabilities = *capabilities;
            capabilities.sensor = facts;
            return Ok(capabilities);
        }
        let mut capabilities = self.capabilities;
        capabilities.sensor = facts;
        Ok(capabilities)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.control_requests += 1;
        if let Some(error) = self.request_control_errors.pop_front() {
            return Err(error);
        }
        if !self.capabilities.control {
            return Err(self.read_only_error());
        }
        Ok(())
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        if let Some(e) = self.fail_next.take() {
            self.state = Some(DeviceState::Degraded);
            return Err(e);
        }
        if !self.capabilities.control {
            return Err(self.read_only_error());
        }
        self.writes.push(target);
        Ok(Ack { at: Millis::ZERO })
    }

    fn release(&mut self) -> Result<(), PortError> {
        if let Some(error) = self.fail_next_release.take() {
            return Err(error);
        }
        if !self.capabilities.control {
            return Err(self.read_only_error());
        }
        self.releases += 1;
        Ok(())
    }

    fn set_gear(&mut self, gear: GearLevel) -> Result<Ack, PortError> {
        if let Some(error) = self.fail_next_resistance.take() {
            return Err(error);
        }
        if !self.capabilities.control {
            return Err(self.read_only_error());
        }
        if !self.capabilities.resistance {
            return Err(PortError::Unsupported(
                MissingCharacteristic::TargetResistance.reason(),
            ));
        }
        self.resistance_writes.push(gear);
        Ok(Ack { at: Millis::ZERO })
    }

    fn state(&self) -> DeviceState {
        self.state.unwrap_or(DeviceState::Closed)
    }

    fn poll_sample(&mut self, _wait: std::time::Duration) -> Result<Option<SampleTick>, PortError> {
        if let Some(error) = self.poll_errors.pop_front() {
            self.state = Some(DeviceState::Lost);
            return Err(error);
        }
        Ok(self.samples.pop_front())
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.state = Some(DeviceState::Closed);
        self.linked.clear();
        Ok(())
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        // DEV-11, DEV-04: one link goes, the others stay. The port is closed
        // only when the last link is gone, as the adapters do it.
        self.linked.retain(|linked| linked != device);
        if self.connected.as_ref() == Some(device) {
            self.connected = None;
        }
        if self.linked.is_empty() {
            self.state = Some(DeviceState::Closed);
        }
        Ok(())
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.linked.clone()
    }

    /// DEV-11, DEV-13 (device report F5): the fake resolves a remembered
    /// device's changed platform address the way the BLE adapter does — by its
    /// remembered identity — and answers under the id it found.
    fn connect_remembered(
        &mut self,
        remembered: &sb_ports::RememberedIdentity,
    ) -> Result<sb_ports::RememberedConnect, PortError> {
        let resolved = self
            .address_changes
            .iter()
            .find(|(old, _)| old == &remembered.id)
            .map(|(_, new)| new.clone())
            .unwrap_or_else(|| remembered.id.clone());
        let capabilities = self.connect(&resolved)?;
        Ok(sb_ports::RememberedConnect {
            id: resolved,
            capabilities,
        })
    }
}

/// A log that keeps every batch, so a test can assert *how many transactions*
/// a use case made — the property that makes NFR-02 checkable — and the ride
/// record rows of BE-03 so the header and interventions can be asserted too.
#[derive(Debug, Default)]
pub struct InMemoryLog {
    pub batches: Vec<Vec<Sample>>,
    pub rides: Vec<RideId>,
    pub finalised: Vec<RideId>,
    pub headers: Vec<RideHeader>,
    pub interventions: Vec<(RideId, RideIntervention)>,
    pub samples: Vec<(RideId, Vec<Sample>)>,
    /// The gap marks appended per ride, in append order (BE-19, DEV-06).
    pub gaps: Vec<(RideId, RideGap)>,
    /// The connection-log rows appended per ride, in append order (BE-20).
    pub connection_entries: Vec<(RideId, ConnectionLogEntry)>,
    /// The executed plan snapshot of each planned ride opened through
    /// `open_planned_ride` (BE-27 follow-up, BE-33, DATA-01).
    pub plans: Vec<(RideId, RidePlanSnapshot)>,
    /// The finalisation index rows written once per finalised ride (BE-32):
    /// a repeat finalise returns the stored value unchanged.
    pub finalisations: Vec<(RideId, Finalised)>,
    /// The HR-zone time rows written once by the first finalise for a ride
    /// whose header carries a max HR (Q35 = b, BE-39).
    pub hr_zone_times: Vec<(RideId, Vec<HrZoneTime>)>,
    /// The insert-only `ride_merges` rows written by `DuplicatesPort::merge_rides`
    /// (BE-41, DATA-07), in merge order.
    pub merges: Vec<RideMerge>,
    /// The insert-only `ride_deletions` tombstones written by
    /// `RetentionPort::delete_ride` (BE-42, DATA-09), in delete order.
    pub deletions: Vec<RideDeletion>,
    /// The sync queue, per-ride state, conflict record and audit log in the
    /// same double (BE-67): the confirmed delete clears the working sync rows
    /// in the same step, as the SQLite store's transaction does, so a retained
    /// ride's queue/state/conflict rows disappear with it while the audit rows
    /// stay. Defaults to empty.
    pub sync: crate::sync_queue::InMemorySyncQueue,
    /// The remembered-devices store in the same double (BE-48): the pairing
    /// use case takes one store port that is both the ride log and the
    /// remembered store, as the SQLite store is. Defaults to empty.
    pub remembered: crate::remembered::InMemoryRememberedDevices,
    /// The settings store in the same double (BE-49): the forget use case
    /// takes one store that is the ride log, the remembered store and the
    /// settings port together, as the SQLite store is. Defaults to fresh.
    pub settings: crate::settings::InMemorySettings,
}

impl InMemoryLog {
    fn header(&self, ride: &RideId) -> Option<&RideHeader> {
        self.headers.iter().find(|header| header.ride_id == *ride)
    }

    fn ride_samples(&self, ride: &RideId) -> &[Sample] {
        self.samples
            .iter()
            .find(|(id, _)| id == ride)
            .map_or(&[], |(_, samples)| samples.as_slice())
    }

    fn last_seq(&self, ride: &RideId) -> Option<u64> {
        self.header(ride)?;
        Some(self.ride_samples(ride).last().map_or(0, |s| s.seq))
    }
}

impl RideLogPort for InMemoryLog {
    fn open_ride(&mut self, header: &RideHeader) -> Result<(), PortError> {
        if self.header(&header.ride_id).is_some() {
            return Err(PortError::Store(format!(
                "ride {} is already stored",
                header.ride_id
            )));
        }
        self.rides.push(header.ride_id.clone());
        self.headers.push(header.clone());
        self.samples.push((header.ride_id.clone(), Vec::new()));
        Ok(())
    }

    fn open_planned_ride(
        &mut self,
        header: &RideHeader,
        plan: &RidePlanSnapshot,
    ) -> Result<(), PortError> {
        if header.free_ride {
            return Err(PortError::Store(
                "invalid ride plan: a free ride carries no plan".to_string(),
            ));
        }
        let Some(expected) = header.plan_checksum else {
            return Err(PortError::Store(
                "invalid ride plan: a planned ride header must carry the plan checksum".to_string(),
            ));
        };
        if plan.plan_checksum != expected {
            return Err(PortError::Store(format!(
                "invalid ride plan: plan checksum {} does not match header plan_checksum {expected}",
                plan.plan_checksum
            )));
        }
        plan.validate()
            .map_err(|error| PortError::Store(format!("invalid ride plan: {error}")))?;
        if self.header(&header.ride_id).is_some() {
            return Err(PortError::Store(format!(
                "ride {} is already stored",
                header.ride_id
            )));
        }
        self.rides.push(header.ride_id.clone());
        self.headers.push(header.clone());
        self.samples.push((header.ride_id.clone(), Vec::new()));
        self.plans.push((header.ride_id.clone(), plan.clone()));
        Ok(())
    }

    fn append(&mut self, ride: &RideId, batch: &[Sample]) -> Result<Committed, PortError> {
        let Some(last) = self.last_seq(ride) else {
            return Err(PortError::Store(format!("ride {ride} is not opened")));
        };
        for (index, sample) in batch.iter().enumerate() {
            let expected = last.saturating_add(1).saturating_add(index as u64);
            if sample.seq != expected {
                return Err(PortError::Store(format!(
                    "sample sequence {} does not follow {}, expected {expected}",
                    sample.seq,
                    expected - 1
                )));
            }
        }
        if batch.is_empty() {
            return Ok(Committed::new(ride.clone(), last));
        }
        if let Some((_, samples)) = self.samples.iter_mut().find(|(id, _)| id == ride) {
            samples.extend_from_slice(batch);
        }
        self.batches.push(batch.to_vec());
        Ok(Committed::new(
            ride.clone(),
            batch.last().map_or(last, |s| s.seq),
        ))
    }

    fn append_intervention(
        &mut self,
        ride: &RideId,
        intervention: &RideIntervention,
    ) -> Result<(), PortError> {
        if self.header(ride).is_none() {
            return Err(PortError::Store(format!("ride {ride} is not opened")));
        }
        self.interventions
            .push((ride.clone(), intervention.clone()));
        Ok(())
    }

    fn append_gap(&mut self, ride: &RideId, gap: &RideGap) -> Result<(), PortError> {
        if self.header(ride).is_none() {
            return Err(PortError::Store(format!("ride {ride} is not opened")));
        }
        gap.validate().map_err(PortError::Store)?;
        self.gaps.push((ride.clone(), gap.clone()));
        Ok(())
    }

    fn append_connection_entry(
        &mut self,
        ride: &RideId,
        entry: &ConnectionLogEntry,
    ) -> Result<(), PortError> {
        if self.header(ride).is_none() {
            return Err(PortError::Store(format!("ride {ride} is not opened")));
        }
        if entry.at.as_millis() < 0 {
            return Err(PortError::Store(format!(
                "invalid connection log entry: at_ms {} is negative",
                entry.at.as_millis()
            )));
        }
        self.connection_entries.push((ride.clone(), entry.clone()));
        Ok(())
    }

    fn last_committed(&self, ride: &RideId) -> Result<Option<u64>, PortError> {
        Ok(self.last_seq(ride))
    }

    fn unfinished_ride(&self) -> Result<Option<RideId>, PortError> {
        // The newest stored ride that was never finalised (BE-27).
        let mut newest: Option<&RideHeader> = None;
        for header in &self.headers {
            if self.finalised.contains(&header.ride_id) {
                continue;
            }
            let newer = match newest {
                Some(current) => {
                    (header.started_at_epoch_ms, header.ride_id.as_str())
                        > (current.started_at_epoch_ms, current.ride_id.as_str())
                }
                None => true,
            };
            if newer {
                newest = Some(header);
            }
        }
        Ok(newest.map(|header| header.ride_id.clone()))
    }

    fn read(&self, ride: &RideId) -> Result<Vec<Sample>, PortError> {
        Ok(self.ride_samples(ride).to_vec())
    }

    fn read_record(&self, ride: &RideId) -> Result<Option<RideRecord>, PortError> {
        let Some(header) = self.header(ride) else {
            return Ok(None);
        };
        let interventions = self
            .interventions
            .iter()
            .filter(|(id, _)| id == ride)
            .map(|(_, intervention)| intervention.clone())
            .collect();
        let gaps = self
            .gaps
            .iter()
            .filter(|(id, _)| id == ride)
            .map(|(_, gap)| gap.clone())
            .collect();
        let connection_log = self
            .connection_entries
            .iter()
            .filter(|(id, _)| id == ride)
            .map(|(_, entry)| entry.clone())
            .collect();
        let plan = self
            .plans
            .iter()
            .find(|(id, _)| id == ride)
            .map(|(_, plan)| plan.clone());
        Ok(Some(RideRecord {
            header: header.clone(),
            interventions,
            samples: self.ride_samples(ride).to_vec(),
            gaps,
            connection_log,
            plan,
        }))
    }

    fn finalised_power_series(&self) -> Result<Vec<FinalisedPowerSeries>, PortError> {
        // The double mirrors the SQLite predicate: every finalisation row is
        // a counted ride; a ride whose samples carry no power is absent.
        let mut series = Vec::new();
        for (ride, finalised) in &self.finalisations {
            let samples: Vec<Sample> = self
                .ride_samples(ride)
                .iter()
                .filter(|sample| sample.power.is_some())
                .cloned()
                .collect();
            if samples.is_empty() {
                continue;
            }
            series.push(FinalisedPowerSeries {
                ride: ride.clone(),
                duration_ms: i64::try_from(finalised.duration_ms).unwrap_or(i64::MAX),
                samples,
            });
        }
        Ok(series)
    }

    fn finalisation(&self, ride: &RideId) -> Result<Option<Finalised>, PortError> {
        // The double's finalisation table mirrors the SQLite index row: absent
        // until `finalise` wrote it (BE-35).
        Ok(self
            .finalisations
            .iter()
            .find(|(id, _)| id == ride)
            .map(|(_, row)| row.clone()))
    }

    fn finalise(&mut self, ride: &RideId) -> Result<Finalised, PortError> {
        // A repeat finalise answers the stored row (BE-32): the in-memory
        // double mirrors the SQLite adapter's insert-once semantics.
        if let Some((_, stored)) = self.finalisations.iter().find(|(id, _)| id == ride) {
            return Ok(stored.clone());
        }
        let Some(last_seq) = self.last_seq(ride) else {
            return Err(PortError::Store(format!("ride {ride} is not stored")));
        };
        let record = self
            .read_record(ride)?
            .ok_or_else(|| PortError::Store(format!("ride {ride} is not stored")))?;
        let summary = summarize_ride(&record, None, true);
        let finalised = Finalised {
            ride: ride.clone(),
            last_seq,
            content_hash: sb_domain::content_hash(&record),
            ended_at_ms: summary.ended_at_epoch_ms,
            duration_ms: u64::try_from(summary.duration_ms.max(0)).unwrap_or(0),
            work_kj: summary.work_kj,
            avg_power_w: summary.avg_power_w,
            finalised_at_ms: summary.ended_at_epoch_ms,
        };
        self.finalised.push(ride.clone());
        self.finalisations.push((ride.clone(), finalised.clone()));
        // Q35 = b (BE-39): the five band times of the resolved heart-rate
        // series when the header carries a max HR; none otherwise.
        if let Some(max_hr_bpm) = record.header.max_hr_bpm {
            let model = ride_export(&record);
            let samples: Vec<HrSample> = model
                .series(Metric::HeartRate)
                .iter()
                .filter_map(|point| {
                    u8::try_from(point.value).ok().map(|bpm| HrSample {
                        at: Millis::from_millis(point.t_ms),
                        bpm,
                    })
                })
                .collect();
            let rows = ride_hr_zone_times(&samples, Some(u16::from(max_hr_bpm)));
            if !rows.is_empty() {
                self.hr_zone_times.push((ride.clone(), rows));
            }
        }
        Ok(finalised)
    }

    fn hr_zone_times(&self, ride: &RideId) -> Result<Vec<HrZoneTime>, PortError> {
        Ok(self
            .hr_zone_times
            .iter()
            .find(|(id, _)| id == ride)
            .map(|(_, times)| times.clone())
            .unwrap_or_default())
    }

    fn discard_ride(&mut self, ride: &RideId) -> Result<(), PortError> {
        if self.header(ride).is_none() {
            return Err(PortError::Store(format!(
                "ride '{ride}' is not stored and cannot be discarded"
            )));
        }
        if self.finalised.contains(ride) {
            return Err(PortError::Store(format!(
                "ride '{ride}' is finalised and cannot be discarded"
            )));
        }
        // Every row of the double goes in one step and **no** tombstone is
        // written (SYNC-18): the ride leaves no trace, the audit rows
        // included.
        self.rides.retain(|id| id != ride);
        self.headers.retain(|header| header.ride_id != *ride);
        self.interventions.retain(|(id, _)| id != ride);
        self.samples.retain(|(id, _)| id != ride);
        self.gaps.retain(|(id, _)| id != ride);
        self.connection_entries.retain(|(id, _)| id != ride);
        self.plans.retain(|(id, _)| id != ride);
        self.finalisations.retain(|(id, _)| id != ride);
        self.hr_zone_times.retain(|(id, _)| id != ride);
        self.merges
            .retain(|merge| merge.ride_id != *ride && merge.merged_into != *ride);
        self.sync.discard_ride_rows(ride);
        Ok(())
    }
}

impl RememberedDevicesPort for InMemoryLog {
    fn load_remembered_devices(&self) -> Result<Vec<RememberedDevice>, PortError> {
        self.remembered.load_remembered_devices()
    }

    fn remember_device(&mut self, device: &RememberedDevice) -> Result<(), PortError> {
        self.remembered.remember_device(device)
    }

    fn forget_device(&mut self, id: &DeviceId) -> Result<(), PortError> {
        self.remembered.forget_device(id)
    }
}

impl sb_ports::SettingsPort for InMemoryLog {
    fn load(&self) -> Result<sb_ports::AthleteSettings, PortError> {
        self.settings.load()
    }

    fn save(
        &mut self,
        patch: &sb_ports::SettingsPatch,
    ) -> Result<sb_ports::AthleteSettings, PortError> {
        self.settings.save(patch)
    }

    fn load_source_priority(&self) -> Result<sb_domain::SourcePriority, PortError> {
        self.settings.load_source_priority()
    }

    fn save_metric_priority(
        &mut self,
        metric: Metric,
        order: &[DeviceId],
    ) -> Result<sb_domain::SourcePriority, PortError> {
        self.settings.save_metric_priority(metric, order)
    }

    fn first_run_done(&self) -> Result<bool, PortError> {
        self.settings.first_run_done()
    }

    fn mark_first_run_done(&mut self) -> Result<bool, PortError> {
        self.settings.mark_first_run_done()
    }
}

/// A clock the test advances by hand. The monotonic counter is an atomic
/// behind an `Arc`, so the clock is `Send + Sync` and can be shared between a
/// test and an owned runtime (`Arc<dyn ClockPort + Send + Sync>`) — a shell
/// with a tick thread uses the same advance-by-hand clock, never wall time.
#[derive(Debug, Clone)]
pub struct ManualClock {
    mono: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub epoch: u64,
}

impl Default for ManualClock {
    fn default() -> Self {
        Self::new(0)
    }
}

impl ManualClock {
    pub fn new(epoch_ms: u64) -> Self {
        Self {
            mono: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            epoch: epoch_ms,
        }
    }

    pub fn advance_ms(&self, ms: u64) {
        self.mono.fetch_add(ms, std::sync::atomic::Ordering::SeqCst);
    }
}

impl ClockPort for ManualClock {
    fn epoch_millis(&self) -> u64 {
        self.epoch
    }

    fn monotonic_millis(&self) -> u64 {
        self.mono.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::SettingsPort;

    /// BE-79 (PLT-21): the log double delegates the `first_run_done` setting
    /// to its settings double (fresh false, mark true).
    #[test]
    fn the_log_double_delegates_the_first_run_flag_to_its_settings() {
        let mut log = InMemoryLog::default();
        assert!(!log.first_run_done().expect("fresh flag reads"));
        assert!(log.mark_first_run_done().expect("mark the first run done"));
        assert!(log.first_run_done().expect("flag after the mark"));
    }

    /// SYNC-18: the double's discard mirrors the SQLite discard — a
    /// never-finalised ride's rows go with no tombstone, while an unknown or a
    /// finalised ride is refused and nothing changes.
    #[test]
    fn the_discard_double_refuses_unknown_and_finalised_rides_and_removes_the_rows() {
        use sb_domain::{
            ControlMode, InterventionKind, Millis, RideHeader, RideId, RideIntervention,
            StartModeSource, Watt,
        };
        use sb_ports::RideLogPort;

        let header = |ride: &str| {
            RideHeader::at_start(
                RideId::new(ride).expect("a valid ride id"),
                1_796_000_000_000,
                Watt::new(200).expect("in range"),
                0,
                ControlMode::Erg,
                StartModeSource::Carried,
            )
        };
        let mut log = InMemoryLog::default();
        let unknown = RideId::new("ride-unknown").expect("a valid ride id");
        assert!(
            log.discard_ride(&unknown).is_err(),
            "an unknown ride is refused"
        );

        // A finalised ride is refused and keeps its rows.
        let finalised = RideId::new("ride-finalised").expect("a valid ride id");
        log.open_ride(&header("ride-finalised")).expect("open");
        log.finalise(&finalised).expect("finalise");
        assert!(
            log.discard_ride(&finalised).is_err(),
            "a finalised ride cannot be discarded"
        );
        assert_eq!(log.headers.len(), 1);
        assert_eq!(log.finalisations.len(), 1);

        // A never-finalised ride's rows go, and no tombstone is written.
        let short = RideId::new("ride-short").expect("a valid ride id");
        log.open_ride(&header("ride-short")).expect("open");
        log.append_intervention(
            &short,
            &RideIntervention::new(Millis::from_millis(1_000), 0, InterventionKind::Pause),
        )
        .expect("append a pause");
        log.discard_ride(&short).expect("discard the short ride");
        assert_eq!(log.headers.len(), 1, "only the finalised ride stays");
        assert_eq!(log.headers[0].ride_id, finalised);
        assert_eq!(log.rides, vec![finalised.clone()]);
        assert!(log.interventions.is_empty());
        assert!(
            log.read_record(&short).expect("read").is_none(),
            "the discarded ride is gone from every read"
        );
        assert!(log.deletions.is_empty(), "no tombstone is written");
        assert_eq!(
            log.unfinished_ride().expect("read"),
            None,
            "no unfinished ride is offered after the discard"
        );
    }

    /// DATA-15 (issue 788): the double's `finalised_power_series` mirrors the
    /// SQLite read — finalised rides with power only, the ride's power rows
    /// in stored order, duration from the finalisation.
    #[test]
    fn the_double_answers_finalised_power_series_for_finalised_rides_with_power() {
        use sb_domain::{
            ControlMode, DeviceId, Metric, Millis, RideHeader, RideId, Sample, SourceId,
            StartModeSource, Watt,
        };
        use sb_ports::RideLogPort;

        let header = |ride: &RideId| {
            RideHeader::at_start(
                ride.clone(),
                1_796_000_000_000,
                Watt::new(200).expect("in range"),
                0,
                ControlMode::Erg,
                StartModeSource::Carried,
            )
        };
        let sample = |seq: u64, t_ms: i64, power_w: Option<u16>, metric: Metric| Sample {
            seq,
            at: Millis::from_millis(t_ms),
            source: SourceId::new(DeviceId::new("kickr"), metric),
            power: power_w.map(|value| Watt::new(value).expect("in range")),
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: None,
        };
        let mut log = InMemoryLog::default();

        // Finalised with power and a non-power row in between.
        let with_power = RideId::new("ride-power").expect("a valid ride id");
        log.open_ride(&header(&with_power)).expect("open");
        log.append(
            &with_power,
            &[
                sample(1, 0, Some(200), Metric::Power),
                sample(2, 500, None, Metric::HeartRate),
                sample(3, 1_000, Some(220), Metric::Power),
            ],
        )
        .expect("append");
        log.finalise(&with_power).expect("finalise");

        // Finalised without power: absent.
        let without_power = RideId::new("ride-no-power").expect("a valid ride id");
        log.open_ride(&header(&without_power)).expect("open");
        log.append(&without_power, &[sample(1, 0, None, Metric::HeartRate)])
            .expect("append");
        log.finalise(&without_power).expect("finalise");

        // Unfinished with power: absent.
        let unfinished = RideId::new("ride-unfinished").expect("a valid ride id");
        log.open_ride(&header(&unfinished)).expect("open");
        log.append(&unfinished, &[sample(1, 0, Some(500), Metric::Power)])
            .expect("append");

        let series = log.finalised_power_series().expect("the read answers");
        assert_eq!(series.len(), 1, "only the finalised ride with power");
        assert_eq!(series[0].ride, with_power);
        assert_eq!(
            series[0].duration_ms, 1_000,
            "the finalisation's duration (one second after the first sample)"
        );
        assert_eq!(
            series[0]
                .samples
                .iter()
                .map(|sample| (sample.seq, sample.power.map(|w| w.value())))
                .collect::<Vec<_>>(),
            vec![(1, Some(200)), (3, Some(220))],
            "only the power rows, in stored order"
        );
    }
}
