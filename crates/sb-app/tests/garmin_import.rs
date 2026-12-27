//! BE-83 — the import run over the testkit doubles (SYNC-10, DATA-11,
//! DATA-07): the destination's switch gates the run (off → zero calls), a
//! missing or refused credential makes no call, two activities become two
//! rides whose samples keep the source's own timestamps, a second run of the
//! same listing stores nothing new, an activity already local by the start
//! and the device set is not imported twice, a malformed activity is counted
//! and the rest import, one audit row is written per activity, the watermark
//! is the newest listed start, and no credential reaches an audit row.
//!
//! The wire formats themselves (the ZIP, the FIT decode, the JSON details) are
//! proved against the local fake server in `sb-adapter-sync`'s
//! `tests/garmin_import.rs`; here the source is the scripted double.

use sb_app::{
    ImportRunPorts, ImportRunReport, ImportRunStop, credential_reference, run_import,
    set_credential_for,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, IMPORT_DUPLICATE_SAME_ID,
    IMPORT_DUPLICATE_SAME_START_AND_DEVICES, ImportFormat, ImportProvenance, ImportSource,
    ImportedActivity, Metric, Millis, RideDevice, RideHeader, RideId, Sample, SourceId,
    StartModeSource, Watt,
};
use sb_ports::{
    ImportActivityOutcome, ImportActivityReport, ImportAuditOutcome, ImportAuditPort,
    ImportListOutcome, ImportListReport, RemoteImportActivity, RideLogPort, Secret, SecretPort,
    SyncCredentialState, SyncCredentialsPort, SyncDestination, SyncSwitchKind, SyncSwitchesPort,
};
use sb_testkit::{
    FakeImportSource, ImportSourceCall, InMemoryImportAudit, InMemoryLog, InMemorySecrets,
    InMemorySyncCredentials, InMemorySyncSwitches,
};

const START_MS: i64 = 1_767_000_000_000;
const DEVICE_ID: &str = "garmin-3354680353";
const DUMMY_KEY: &str = "garmin-test-key-not-real";
const GARMIN: SyncDestination = SyncDestination::Garmin;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn garmin_device() -> RideDevice {
    RideDevice::new(
        DeviceId::new(DEVICE_ID),
        "Garmin",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )
}

/// One activity as the adapter would hand it over: four samples at the
/// source's own timestamps with the 4-second hole, no value invented.
fn imported_activity(
    activity_id: &str,
    started_at_epoch_ms: i64,
    format: ImportFormat,
) -> ImportedActivity {
    let source = SourceId::new(DeviceId::new(DEVICE_ID), Metric::Power);
    let ticks = [
        (0_i64, 180_u16, Some(132_u8)),
        (1_000, 185, Some(134)),
        (2_000, 190, None),
        (6_000, 195, Some(141)),
    ];
    ImportedActivity {
        provenance: ImportProvenance::new(ImportSource::Garmin, activity_id, format).unwrap(),
        started_at_epoch_ms: started_at_epoch_ms as u64,
        devices: vec![garmin_device()],
        samples: ticks
            .iter()
            .enumerate()
            .map(|(index, (offset, power, hr))| Sample {
                seq: index as u64 + 1,
                at: Millis::from_millis(*offset),
                source: source.clone(),
                power: Some(watts(*power)),
                cadence_rpm: Some(88),
                heart_rate_bpm: *hr,
                speed_kmh: Some(24),
            })
            .collect(),
        gaps: vec![sb_domain::RideGap::new(
            source,
            Millis::from_millis(2_000),
            Millis::from_millis(6_000),
            sb_domain::GapCause::NoSample,
            1_000,
        )],
    }
}

fn listed(activity_id: &str, started_at_epoch_ms: i64) -> RemoteImportActivity {
    RemoteImportActivity {
        activity_id: activity_id.to_string(),
        started_at_epoch_ms,
        device: garmin_device(),
        formats: vec![ImportFormat::Fit, ImportFormat::Json],
    }
}

fn listed_report(activities: Vec<RemoteImportActivity>) -> ImportListReport {
    ImportListReport {
        outcome: ImportListOutcome::Listed,
        http_status: Some(200),
        activities,
        retry_after_s: None,
        error_text: None,
    }
}

fn imported_report(activity: ImportedActivity) -> ImportActivityReport {
    ImportActivityReport {
        outcome: ImportActivityOutcome::Imported,
        http_status: Some(200),
        activity: Some(activity),
        retry_after_s: None,
        error_text: None,
    }
}

fn unparsable_report(reason: &str) -> ImportActivityReport {
    ImportActivityReport {
        outcome: ImportActivityOutcome::Unparsable,
        http_status: Some(200),
        activity: None,
        retry_after_s: None,
        error_text: Some(reason.to_string()),
    }
}

/// One harness of the run's doubles.
struct Harness {
    log: InMemoryLog,
    switches: InMemorySyncSwitches,
    records: InMemorySyncCredentials,
    secrets: InMemorySecrets,
    audit: InMemoryImportAudit,
    source: FakeImportSource,
}

impl Harness {
    fn new() -> Self {
        Self {
            log: InMemoryLog::default(),
            switches: InMemorySyncSwitches::new(),
            records: InMemorySyncCredentials::new(),
            secrets: InMemorySecrets::new(),
            audit: InMemoryImportAudit::new(),
            source: FakeImportSource::new(),
        }
    }

    fn download_switch(&mut self, on: bool) {
        self.switches
            .set_sync_switch(GARMIN, SyncSwitchKind::Metadata, on)
            .unwrap();
    }

    fn save_credential(&mut self) {
        let key = Secret::new(DUMMY_KEY);
        set_credential_for(GARMIN, &mut self.secrets, &mut self.records, &key, 1_000).unwrap();
    }

    fn run(&mut self, now_ms: i64) -> ImportRunReport {
        let mut ports = ImportRunPorts {
            switches: &self.switches,
            records: &mut self.records,
            secrets: &self.secrets,
            source: &self.source,
            audit: &mut self.audit,
            log: &mut self.log,
        };
        run_import(&mut ports, now_ms).expect("the run answers a report")
    }

    fn rides(&self) -> u32 {
        self.log.rides.len() as u32
    }
}

#[test]
fn with_the_switch_off_the_run_makes_no_call_and_writes_nothing() {
    let mut harness = Harness::new();
    harness.save_credential();
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::SwitchOff));
    assert_eq!(report.listed, 0);
    assert!(
        harness.source.made_no_call(),
        "all switches off: zero requests (PLT-11, SYNC-16)"
    );
    assert_eq!(harness.audit.import_audit().unwrap().total_count, 0);
    assert_eq!(harness.rides(), 0);

    // `ride upload` alone does not open a pull source (BE-83).
    harness
        .switches
        .set_sync_switch(GARMIN, SyncSwitchKind::RideUpload, true)
        .unwrap();
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::SwitchOff));
    assert!(harness.source.made_no_call());
}

#[test]
fn without_a_credential_or_with_a_refused_one_the_run_makes_no_call() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::NoCredential));
    assert!(harness.source.made_no_call());

    // A rejected credential record: no request until a key is replaced.
    harness.save_credential();
    harness
        .records
        .mark_rejected(GARMIN)
        .expect("a stored record can be marked rejected");
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::CredentialRejected));
    assert!(harness.source.made_no_call());
}

#[test]
fn two_activities_become_two_rides_with_the_sources_own_timestamps_and_a_second_run_stores_nothing_new()
 {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness.source.script_listing(listed_report(vec![
        listed("1234567890", START_MS),
        listed("1234567891", START_MS + 3_600_000),
    ]));
    harness
        .source
        .script_fetch(imported_report(imported_activity(
            "1234567890",
            START_MS,
            ImportFormat::Fit,
        )));
    harness
        .source
        .script_fetch(imported_report(imported_activity(
            "1234567891",
            START_MS + 3_600_000,
            ImportFormat::Fit,
        )));

    let report = harness.run(5_000);
    assert_eq!(report.stop, None);
    assert_eq!(report.listed, 2);
    assert_eq!(report.imported, 2);
    assert_eq!(report.duplicates, 0);
    assert_eq!(report.unparsable, 0);
    assert_eq!(harness.rides(), 2);

    // The rides are named after the provenance, carry the source's start and
    // its samples and gap at their own timestamps (no resampling).
    let ride = RideId::new("import-garmin-1234567890").unwrap();
    let record = harness
        .log
        .read_record(&ride)
        .unwrap()
        .expect("the imported ride is stored");
    assert_eq!(record.header.started_at_epoch_ms, START_MS as u64);
    assert_eq!(
        record.header.import_source.as_ref().unwrap().activity_id,
        "1234567890"
    );
    assert_eq!(
        record.header.import_source.as_ref().unwrap().format,
        ImportFormat::Fit
    );
    let offsets: Vec<i64> = record
        .samples
        .iter()
        .map(|sample| sample.at.as_millis())
        .collect();
    assert_eq!(offsets, vec![0, 1_000, 2_000, 6_000]);
    assert_eq!(record.gaps.len(), 1);
    assert_eq!(record.header.devices, vec![garmin_device()]);
    assert!(
        harness
            .log
            .read_record(&RideId::new("import-garmin-1234567891").unwrap())
            .unwrap()
            .is_some()
    );

    // One audit row per activity, and the watermark is the newest start.
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(audit.total_count, 2);
    assert_eq!(audit.entries[0].outcome, ImportAuditOutcome::Imported);
    assert_eq!(
        audit.entries[0].ride_id.as_ref().map(RideId::as_str),
        Some("import-garmin-1234567890")
    );
    assert_eq!(
        harness.audit.import_watermark(GARMIN).unwrap(),
        Some(START_MS + 3_600_000)
    );
    let calls = harness.source.calls();
    assert_eq!(
        calls[0],
        ImportSourceCall::List {
            since_epoch_ms: None
        },
        "the first run lists from the beginning"
    );

    // The second run: the same listing comes back (the source ignores the
    // date filter). Every activity is a duplicate of its ride id — no fetch,
    // no second ride — and the listing carried the watermark as `since`.
    harness.source.script_listing(listed_report(vec![
        listed("1234567890", START_MS),
        listed("1234567891", START_MS + 3_600_000),
    ]));
    let fetches_before = harness.source.fetch_count();
    let report = harness.run(6_000);
    assert_eq!(report.stop, None);
    assert_eq!(report.imported, 0);
    assert_eq!(report.duplicates, 2);
    assert_eq!(harness.rides(), 2, "zero duplicates stored");
    assert_eq!(
        harness.source.fetch_count(),
        fetches_before,
        "a duplicate by the activity id is not fetched again"
    );
    assert_eq!(
        harness.source.calls().last(),
        Some(&ImportSourceCall::List {
            since_epoch_ms: Some(START_MS + 3_600_000)
        }),
        "the listing asks since the watermark"
    );
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(audit.total_count, 4);
    assert_eq!(audit.entries[2].outcome, ImportAuditOutcome::Duplicate);
    assert_eq!(
        audit.entries[2].detail.as_deref(),
        Some(IMPORT_DUPLICATE_SAME_ID)
    );
}

#[test]
fn an_activity_already_local_by_the_start_and_the_device_set_is_not_imported_twice() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();

    // A local ride at the same start with the same device set (recorded here,
    // not imported): the DATA-07 duplicate rule must see it.
    let local = RideId::new("ride-local-1").unwrap();
    let header = RideHeader::at_start(
        local.clone(),
        START_MS as u64,
        watts(225),
        0,
        ControlMode::Sim,
        StartModeSource::Carried,
    )
    .with_devices(vec![garmin_device()]);
    harness.log.open_ride(&header).unwrap();
    harness
        .log
        .append(
            &local,
            &[imported_activity("x", START_MS, ImportFormat::Fit).samples[0].clone()],
        )
        .unwrap();
    harness.log.finalise(&local).unwrap();
    assert_eq!(harness.rides(), 1);

    harness
        .source
        .script_listing(listed_report(vec![listed("555000111", START_MS)]));
    harness
        .source
        .script_fetch(imported_report(imported_activity(
            "555000111",
            START_MS,
            ImportFormat::Fit,
        )));
    let report = harness.run(5_000);
    assert_eq!(report.imported, 0);
    assert_eq!(report.duplicates, 1);
    assert_eq!(harness.rides(), 1, "the local ride is the one copy");
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(audit.total_count, 1);
    assert_eq!(audit.entries[0].outcome, ImportAuditOutcome::Duplicate);
    assert_eq!(
        audit.entries[0].detail.as_deref(),
        Some(IMPORT_DUPLICATE_SAME_START_AND_DEVICES)
    );
    assert_eq!(
        audit.entries[0].ride_id.as_ref().map(RideId::as_str),
        Some("ride-local-1"),
        "the audit row names the local ride that already holds the recording"
    );
}

#[test]
fn a_malformed_activity_is_counted_and_the_rest_of_the_batch_imports() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness.source.script_listing(listed_report(vec![
        listed("1234567890", START_MS),
        listed("1234567891", START_MS + 3_600_000),
    ]));
    // The first activity is unreadable in both formats it offers; the second
    // imports on its first format.
    harness
        .source
        .script_fetch(unparsable_report("the FIT file could not be decoded"));
    harness
        .source
        .script_fetch(unparsable_report("the details carry no sample row"));
    harness
        .source
        .script_fetch(imported_report(imported_activity(
            "1234567891",
            START_MS + 3_600_000,
            ImportFormat::Fit,
        )));
    let report = harness.run(5_000);
    assert_eq!(
        report.stop, None,
        "the batch continues past the malformed one"
    );
    assert_eq!(report.listed, 2);
    assert_eq!(report.unparsable, 1);
    assert_eq!(report.imported, 1);
    assert_eq!(harness.rides(), 1);
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(audit.total_count, 2);
    assert_eq!(audit.entries[0].outcome, ImportAuditOutcome::Unparsable);
    assert!(
        audit.entries[0]
            .detail
            .as_deref()
            .unwrap()
            .contains("no sample row"),
        "the row keeps the last reason: {:?}",
        audit.entries[0].detail
    );
    assert_eq!(audit.entries[1].outcome, ImportAuditOutcome::Imported);
}

#[test]
fn a_json_fallback_imports_the_activity_the_fit_file_could_not_deliver() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness
        .source
        .script_listing(listed_report(vec![listed("1234567890", START_MS)]));
    harness
        .source
        .script_fetch(unparsable_report("the ZIP holds no FIT file"));
    harness
        .source
        .script_fetch(imported_report(imported_activity(
            "1234567890",
            START_MS,
            ImportFormat::Json,
        )));
    let report = harness.run(5_000);
    assert_eq!(report.imported, 1);
    assert_eq!(report.unparsable, 0);
    let calls = harness.source.calls();
    assert_eq!(
        calls[1],
        ImportSourceCall::Fetch {
            activity_id: "1234567890".to_string(),
            format: ImportFormat::Fit
        }
    );
    assert_eq!(
        calls[2],
        ImportSourceCall::Fetch {
            activity_id: "1234567890".to_string(),
            format: ImportFormat::Json
        },
        "the listing's format order is followed"
    );
    let record = harness
        .log
        .read_record(&RideId::new("import-garmin-1234567890").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(
        record.header.import_source.as_ref().unwrap().format,
        ImportFormat::Json
    );
}

#[test]
fn a_refused_credential_on_the_listing_marks_the_record_and_stops() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness.source.script_listing(ImportListReport {
        outcome: ImportListOutcome::AuthRejected,
        http_status: Some(401),
        activities: Vec::new(),
        retry_after_s: None,
        error_text: Some("401 Unauthorized".to_string()),
    });
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::AuthRejected));
    assert_eq!(report.imported, 0);
    assert_eq!(
        harness
            .records
            .credential_record(GARMIN)
            .unwrap()
            .unwrap()
            .state,
        SyncCredentialState::Rejected,
        "the credential record is marked rejected (SYNC-09)"
    );
    assert_eq!(
        harness.audit.import_watermark(GARMIN).unwrap(),
        None,
        "a stopped run stores no watermark"
    );

    // A 401 on a fetch stops the run the same way and counts the activity.
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness
        .source
        .script_listing(listed_report(vec![listed("1234567890", START_MS)]));
    harness.source.script_fetch(ImportActivityReport {
        outcome: ImportActivityOutcome::AuthRejected,
        http_status: Some(401),
        activity: None,
        retry_after_s: None,
        error_text: Some("401 Unauthorized".to_string()),
    });
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::AuthRejected));
    assert_eq!(report.failed, 1);
    assert_eq!(
        harness.audit.import_audit().unwrap().entries[0].outcome,
        ImportAuditOutcome::Failed
    );
    assert_eq!(
        harness
            .records
            .credential_record(GARMIN)
            .unwrap()
            .unwrap()
            .state,
        SyncCredentialState::Rejected
    );
}

#[test]
fn a_failed_listing_stops_the_run_and_no_credential_reaches_an_audit_row() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness.source.script_listing(ImportListReport {
        outcome: ImportListOutcome::Failed,
        http_status: Some(503),
        activities: Vec::new(),
        retry_after_s: None,
        error_text: Some("503 Service Unavailable".to_string()),
    });
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::ListingFailed));
    assert_eq!(harness.audit.import_audit().unwrap().total_count, 0);
    assert_eq!(harness.audit.import_watermark(GARMIN).unwrap(), None);

    // Every row the run writes stays free of the key, and the credential is
    // stored under the Garmin destination's own reference.
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    assert_eq!(
        credential_reference(GARMIN),
        "statsbiker.sync.garmin",
        "the pull-only destination has its own keystore reference"
    );
    assert_eq!(
        harness
            .secrets
            .read("statsbiker.sync.garmin")
            .unwrap()
            .unwrap()
            .expose(),
        DUMMY_KEY
    );
    harness
        .source
        .script_listing(listed_report(vec![listed("1234567890", START_MS)]));
    harness
        .source
        .script_fetch(unparsable_report("the FIT file could not be decoded"));
    harness
        .source
        .script_fetch(unparsable_report("the details carry no sample row"));
    harness.run(5_000);
    let audit = harness.audit.import_audit().unwrap();
    let printed = format!("{audit:?}");
    assert!(
        !printed.contains(DUMMY_KEY),
        "no audit row holds the key: {printed}"
    );
}

#[test]
fn every_stop_word_is_the_contract_word() {
    assert_eq!(ImportRunStop::SwitchOff.word(), "switchOff");
    assert_eq!(ImportRunStop::NoCredential.word(), "noCredential");
    assert_eq!(
        ImportRunStop::CredentialRejected.word(),
        "credentialRejected"
    );
    assert_eq!(
        ImportRunStop::KeystoreUnavailable.word(),
        "keystoreUnavailable"
    );
    assert_eq!(ImportRunStop::AuthRejected.word(), "authRejected");
    assert_eq!(ImportRunStop::ListingFailed.word(), "listingFailed");
}

#[test]
fn a_keystore_that_is_unavailable_stops_the_run_without_a_call() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness.secrets.set_available(false);
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::NoCredential));
    assert!(harness.source.made_no_call());
    assert_eq!(harness.audit.import_audit().unwrap().total_count, 0);
}

#[test]
fn an_empty_listing_stores_no_watermark_and_no_audit_row() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness.source.script_listing(listed_report(Vec::new()));
    let report = harness.run(5_000);
    assert_eq!(report.stop, None);
    assert_eq!(report.listed, 0);
    assert_eq!(report.imported, 0);
    assert_eq!(harness.audit.import_audit().unwrap().total_count, 0);
    assert_eq!(
        harness.audit.import_watermark(GARMIN).unwrap(),
        None,
        "nothing listed, nothing to watermark"
    );
}

#[test]
fn an_activity_id_the_domain_refuses_is_counted_as_unparsable_and_the_batch_continues() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness.source.script_listing(listed_report(vec![
        listed("bad id", START_MS),
        listed("1234567890", START_MS + 1_000),
    ]));
    harness
        .source
        .script_fetch(imported_report(imported_activity(
            "1234567890",
            START_MS + 1_000,
            ImportFormat::Fit,
        )));
    let report = harness.run(5_000);
    assert_eq!(report.stop, None);
    assert_eq!(report.listed, 2);
    assert_eq!(
        report.unparsable, 1,
        "the refused id is counted, not stored"
    );
    assert_eq!(report.imported, 1, "the rest of the batch imports");
    assert_eq!(
        harness.source.fetch_count(),
        1,
        "the refused activity is not fetched"
    );
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(audit.entries[0].outcome, ImportAuditOutcome::Unparsable);
    assert!(
        audit.entries[0]
            .detail
            .as_deref()
            .unwrap()
            .contains("whitespace"),
        "{:?}",
        audit.entries[0].detail
    );
    assert_eq!(audit.entries[1].outcome, ImportAuditOutcome::Imported);
}

#[test]
fn an_activity_the_one_conversion_refuses_is_counted_in_both_formats() {
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    // An activity the source hands over that the domain's conversion refuses:
    // no device at all (the provenance itself is fine).
    let mut broken = imported_activity("1234567890", START_MS, ImportFormat::Fit);
    broken.devices.clear();
    harness
        .source
        .script_listing(listed_report(vec![listed("1234567890", START_MS)]));
    harness.source.script_fetch(imported_report(broken.clone()));
    let report = harness.run(5_000);
    assert_eq!(report.stop, None);
    assert_eq!(report.imported, 0);
    assert_eq!(report.unparsable, 1);
    assert_eq!(harness.rides(), 0, "never a partly stored ride");
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(audit.entries[0].outcome, ImportAuditOutcome::Unparsable);
    assert!(
        audit.entries[0]
            .detail
            .as_deref()
            .unwrap()
            .contains("no device"),
        "{:?}",
        audit.entries[0].detail
    );
}

#[test]
fn a_failed_fetch_stops_the_run_and_is_counted_with_the_default_reasons() {
    // A failed fetch (no reason line) stops the run at the first activity.
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness.source.script_listing(listed_report(vec![
        listed("1234567890", START_MS),
        listed("1234567891", START_MS + 1_000),
    ]));
    harness.source.script_fetch(ImportActivityReport {
        outcome: ImportActivityOutcome::Failed,
        http_status: None,
        activity: None,
        retry_after_s: None,
        error_text: None,
    });
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::ListingFailed));
    assert_eq!(report.failed, 1);
    assert_eq!(report.imported, 0);
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(audit.total_count, 1, "the batch stops at the failed one");
    assert_eq!(audit.entries[0].outcome, ImportAuditOutcome::Failed);
    assert_eq!(
        audit.entries[0].detail.as_deref(),
        Some("the activity fetch failed")
    );
    assert_eq!(harness.audit.import_watermark(GARMIN).unwrap(), None);

    // An auth refusal at the token stage carries no server reason either.
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness
        .source
        .script_listing(listed_report(vec![listed("1234567890", START_MS)]));
    harness.source.script_fetch(ImportActivityReport {
        outcome: ImportActivityOutcome::AuthRejected,
        http_status: Some(401),
        activity: None,
        retry_after_s: None,
        error_text: None,
    });
    let report = harness.run(5_000);
    assert_eq!(report.stop, Some(ImportRunStop::AuthRejected));
    assert_eq!(report.failed, 1);
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(
        audit.entries[0].detail.as_deref(),
        Some("the credential was refused")
    );

    // An unparsable answer without a reason line still reads as one reason.
    let mut harness = Harness::new();
    harness.download_switch(true);
    harness.save_credential();
    harness
        .source
        .script_listing(listed_report(vec![RemoteImportActivity {
            activity_id: "1234567890".to_string(),
            started_at_epoch_ms: START_MS,
            device: garmin_device(),
            formats: vec![ImportFormat::Json],
        }]));
    harness.source.script_fetch(ImportActivityReport {
        outcome: ImportActivityOutcome::Unparsable,
        http_status: Some(200),
        activity: None,
        retry_after_s: None,
        error_text: None,
    });
    let report = harness.run(5_000);
    assert_eq!(report.unparsable, 1);
    let audit = harness.audit.import_audit().unwrap();
    assert_eq!(
        audit.entries[0].detail.as_deref(),
        Some("the activity could not be parsed")
    );
}

#[test]
fn the_garmin_record_reads_the_credential_and_the_last_run_from_the_stored_rows() {
    // UI-49 (SYNC-10, BE-83): the Garmin record the sync screen's tile and its
    // queue row read — the state word from the credential record and the
    // import audit log, the last run's instant and its four counts.
    use sb_app::garmin_import_state;
    use sb_testkit::import_audit_entry;

    let records = InMemorySyncCredentials::new();
    let secrets = InMemorySecrets::new();
    let audit = InMemoryImportAudit::new();

    // A fresh store: no credential and no audit row — not configured.
    let fresh = garmin_import_state(&records, &secrets, &audit).expect("the record reads");
    assert_eq!(fresh.destination, "garmin");
    assert_eq!(fresh.state, "notConfigured");
    assert_eq!(fresh.last_run_at_epoch_ms, None);
    assert_eq!(fresh.imported_count, 0);
    assert_eq!(fresh.duplicate_count, 0);
    assert_eq!(fresh.unparsable_count, 0);
    assert_eq!(fresh.failed_count, 0);
    assert_eq!(fresh.credential.state, SyncCredentialState::None);
    assert_eq!(fresh.credential.last_four, None);

    // A saved credential with no run yet: configured (the same word a saved
    // Strava credential reads with an empty queue).
    let mut records = InMemorySyncCredentials::new();
    let mut secrets = InMemorySecrets::new();
    set_credential_for(
        GARMIN,
        &mut secrets,
        &mut records,
        &Secret::new(DUMMY_KEY),
        1_000,
    )
    .expect("the Garmin credential saves");
    let saved = garmin_import_state(&records, &secrets, &audit).expect("the record reads");
    assert_eq!(saved.state, "synced");
    assert_eq!(saved.last_run_at_epoch_ms, None);
    assert_eq!(saved.credential.state, SyncCredentialState::Saved);
    assert_eq!(saved.credential.last_four.as_deref(), Some("real"));

    // Two runs: the older run's failed row is not the last run's count.
    let mut audit = InMemoryImportAudit::new();
    for (activity, outcome, ride, detail, at_ms) in [
        (
            "old-1",
            ImportAuditOutcome::Failed,
            None,
            Some("HTTP 500"),
            1_000_i64,
        ),
        (
            "a-1",
            ImportAuditOutcome::Imported,
            Some("import-garmin-a-1"),
            None,
            2_000,
        ),
        (
            "a-2",
            ImportAuditOutcome::Imported,
            Some("import-garmin-a-2"),
            None,
            2_000,
        ),
        (
            "a-3",
            ImportAuditOutcome::Duplicate,
            Some("import-garmin-a-1"),
            Some(IMPORT_DUPLICATE_SAME_ID),
            2_000,
        ),
    ] {
        let mut entry = import_audit_entry(activity, outcome, ride, detail);
        entry.destination = GARMIN;
        entry.at_ms = at_ms;
        audit.append_import_audit(&entry).expect("the row appends");
    }
    let run = garmin_import_state(&records, &secrets, &audit).expect("the record reads");
    assert_eq!(run.state, "synced");
    assert_eq!(run.last_run_at_epoch_ms, Some(2_000));
    assert_eq!(run.imported_count, 2);
    assert_eq!(run.duplicate_count, 1);
    assert_eq!(run.unparsable_count, 0);
    assert_eq!(run.failed_count, 0);

    // A last run whose rows all failed or could not be read reads `failed`.
    let mut entry =
        import_audit_entry("a-4", ImportAuditOutcome::Unparsable, None, Some("bad fit"));
    entry.destination = GARMIN;
    entry.at_ms = 3_000;
    audit.append_import_audit(&entry).expect("the row appends");
    let unreadable = garmin_import_state(&records, &secrets, &audit).expect("the record reads");
    assert_eq!(unreadable.state, "failed");
    assert_eq!(unreadable.last_run_at_epoch_ms, Some(3_000));
    assert_eq!(unreadable.unparsable_count, 1);
    assert_eq!(unreadable.imported_count, 0);

    // A refused credential reads `failed` whatever the last run stored, and
    // no credential of any other destination changes the Garmin record.
    let mut with_intervals = records.clone();
    set_credential_for(
        SyncDestination::Intervals,
        &mut secrets,
        &mut with_intervals,
        &Secret::new(DUMMY_KEY),
        1_000,
    )
    .expect("the Intervals credential saves");
    assert_eq!(
        garmin_import_state(&with_intervals, &secrets, &audit)
            .expect("the record reads")
            .destination,
        "garmin"
    );
    records
        .mark_rejected(GARMIN)
        .expect("the record is marked rejected");
    let refused = garmin_import_state(&records, &secrets, &audit).expect("the record reads");
    assert_eq!(refused.state, "failed");

    // The view prints no key.
    let printed = format!("{refused:?}");
    assert!(!printed.contains(DUMMY_KEY), "{printed}");
}
