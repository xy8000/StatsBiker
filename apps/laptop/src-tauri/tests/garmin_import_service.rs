//! BE-83 — the Garmin Connect import run over the real SQLite store, the real
//! `GarminConnect` client and the local fake server (SYNC-10, DATA-11,
//! DATA-07).
//!
//! The acceptance criteria of the card, end to end in the default build:
//! two activities import as two rides with identical ids on a second run
//! (de-duplicated, zero duplicates), a third already local by the start and
//! the device set is not imported twice, a malformed activity is counted and
//! the rest import, there is no resampling and the original timestamps
//! survive, the credential is not logged, and the run is behind the
//! destination's switch (off → zero requests).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{ImportRunStop, WorkoutLibrary, set_credential_for};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, ImportFormat, RideDevice, RideHeader, RideId,
    StartModeSource, Watt,
};
use sb_ports::{
    HistoryPort, ImportAuditPort, PortError, RideLogPort, Secret, SyncDestination, SyncSwitchKind,
    SyncSwitchesPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{
    FAKE_GARMIN_TOKEN, FakeAnswer, FakeIntervalsServer, FakeTrainer, GARMIN_FIT_FIXTURE,
    GARMIN_FIXTURE_START_EPOCH_MS, GARMIN_FIXTURE_START_TIME_GMT, InMemorySecrets, ManualClock,
    garmin_activity_details_body, garmin_activity_list_body, garmin_activity_summary,
    garmin_fixture_rows,
};

const DUMMY_KEY: &str = "garmin-test-key-not-real";
const DEVICE_ID: &str = "3354680353";
const GARMIN: SyncDestination = SyncDestination::Garmin;
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-garmin-import-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn summary(activity_id: &str, started_at_ms: i64) -> String {
    let gmt = if started_at_ms == GARMIN_FIXTURE_START_EPOCH_MS {
        GARMIN_FIXTURE_START_TIME_GMT.to_string()
    } else {
        // The listing's own startTimeGMT for the later activities: the client
        // reads `beginTimestamp` (epoch ms) first, so the text is secondary.
        "2025-12-29 11:20:00".to_string()
    };
    garmin_activity_summary(
        activity_id,
        started_at_ms,
        &gmt,
        DEVICE_ID,
        "Endurance ride",
    )
}

/// Build a directory whose store carries the Garmin switch row (`metadata` on
/// by default) and the Garmin credential in the keystore.
fn prepared_dir(tag: &str, switch_on: bool) -> (DataDir, InMemorySecrets) {
    let dir = DataDir::new(tag);
    let mut secrets = InMemorySecrets::new();
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        if switch_on {
            store
                .set_sync_switch(GARMIN, SyncSwitchKind::Metadata, true)
                .expect("the Garmin switch row is written");
        }
        let key = Secret::new(DUMMY_KEY);
        set_credential_for(GARMIN, &mut secrets, &mut store, &key, 1_000)
            .expect("the Garmin credential is saved");
    }
    (dir, secrets)
}

fn runtime_in(dir: &DataDir, base_url: String, secrets: InMemorySecrets) -> Runtime {
    Runtime {
        clock: Arc::new(ManualClock::new(GARMIN_FIXTURE_START_EPOCH_MS as u64)),
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(secrets),
    }
}

fn shell_in(dir: &DataDir, server: &FakeIntervalsServer, secrets: InMemorySecrets) -> Shell {
    Shell::from_runtime(runtime_in(dir, server.base_url(), secrets), SLOW_TICK)
        .expect("the shell opens over the store")
}

/// The details body of the fixture recording placed at `started_at_ms`.
fn details_at(started_at_ms: i64) -> String {
    let rows = garmin_fixture_rows();
    garmin_activity_details_body(started_at_ms, &rows)
}

#[test]
fn two_activities_import_as_two_rides_and_a_second_run_stores_nothing_new() {
    let server = FakeIntervalsServer::start();
    let second_start = GARMIN_FIXTURE_START_EPOCH_MS + 3_600_000;

    // Run 1: the key exchange, the listing of two activities; the first one
    // arrives as the original FIT file (a ZIP), the second one falls back to
    // the JSON details stream because its FIT file is unreadable.
    server.script_garmin_token();
    server.script_garmin_activity_list(garmin_activity_list_body(&[
        summary("1234567890", GARMIN_FIXTURE_START_EPOCH_MS),
        summary("1234567891", second_start),
    ]));
    server.script_garmin_token();
    server.script_garmin_activity_file_zip();
    server.script_garmin_token();
    server.script(FakeAnswer::bytes(200, b"not a fit file".to_vec()));
    server.script_garmin_token();
    server.script_garmin_activity_details(details_at(second_start));

    let (dir, secrets) = prepared_dir("on", true);
    let shell = shell_in(&dir, &server, secrets);
    // The test seam points the Garmin client at the loopback fake server (one
    // server answers every destination's paths on its port).
    assert_eq!(
        runtime_in(&dir, server.base_url(), InMemorySecrets::new()).destination_base_url(GARMIN),
        server.base_url(),
        "the Garmin client of a test talks to the fake server, never the network"
    );
    let report = shell.import_now().expect("the import run answers a report");
    assert_eq!(report.stop, None);
    assert_eq!(report.listed, 2);
    assert_eq!(report.imported, 2);
    assert_eq!(report.duplicates, 0);
    assert_eq!(report.unparsable, 0);
    assert_eq!(report.failed, 0);
    shell.shutdown();

    // Every request went to the Garmin paths and carried the exchanged token,
    // never the key in a data call.
    let requests = server.requests();
    assert_eq!(
        requests.len(),
        8,
        "token+list, token+FIT, token+FIT, token+JSON"
    );
    assert_eq!(
        requests[0].path,
        "/personalapitoken-service/personal-api/personal-api-key/token"
    );
    assert_eq!(
        requests[0].header("authorization"),
        Some(format!("ApiKey {DUMMY_KEY}").as_str())
    );
    assert_eq!(
        requests[1].path,
        "/activitylist-service/activities/search/activities"
    );
    assert_eq!(
        requests[1].header("authorization"),
        Some(format!("Bearer {FAKE_GARMIN_TOKEN}").as_str())
    );
    assert_eq!(
        requests[3].path,
        "/download-service/files/activity/1234567890"
    );
    assert_eq!(
        requests[7].path,
        "/activity-service/activity/1234567891/details"
    );

    // The two rides are stored under their provenance-derived ids with the
    // source's own timestamps and its gap mark — nothing resampled.
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    let first = RideId::new("import-garmin-1234567890").unwrap();
    let second = RideId::new("import-garmin-1234567891").unwrap();
    for (ride, start, format) in [
        (&first, GARMIN_FIXTURE_START_EPOCH_MS, ImportFormat::Fit),
        (&second, second_start, ImportFormat::Json),
    ] {
        let record = store
            .read_record(ride)
            .expect("the ride reads")
            .unwrap_or_else(|| panic!("ride {ride} is stored"));
        assert_eq!(record.header.started_at_epoch_ms, start as u64);
        let provenance = record.header.import_source.as_ref().expect("provenance");
        assert_eq!(provenance.source.word(), "garmin");
        assert_eq!(provenance.format, format);
        let offsets: Vec<i64> = record
            .samples
            .iter()
            .map(|sample| sample.at.as_millis())
            .collect();
        assert_eq!(offsets, vec![0, 1_000, 2_000, 6_000], "no resampling");
        assert_eq!(record.gaps.len(), 1, "the 4-second hole is one gap mark");
        assert!(
            store.finalisation(ride).unwrap().is_some(),
            "the imported ride is finalised like any ride"
        );
    }
    // History lists both imported rides.
    let rides = store
        .list_rides(&sb_ports::RideHistoryQuery {
            range: sb_ports::HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: sb_ports::HistorySort::Newest,
        })
        .expect("the history reads");
    assert_eq!(rides.len(), 2, "both imported rides are in the history");
    // The audit log holds one row per activity and the watermark is the newest
    // listed start.
    let audit = store.import_audit().expect("the import audit reads");
    assert_eq!(audit.total_count, 2);
    assert_eq!(store.import_watermark(GARMIN).unwrap(), Some(second_start));
    let printed = format!("{audit:?}");
    assert!(!printed.contains(DUMMY_KEY), "no audit row holds the key");
    drop(store);

    // Run 2: the source answers the same two activities again. The listing
    // carries the watermark as `since`, so the older activity is filtered out
    // and the newer one is a duplicate of its ride id — no fetch, no second
    // ride.
    server.script_garmin_token();
    server.script_garmin_activity_list(garmin_activity_list_body(&[
        summary("1234567890", GARMIN_FIXTURE_START_EPOCH_MS),
        summary("1234567891", second_start),
    ]));
    let mut secrets_again = InMemorySecrets::new();
    {
        use sb_ports::SecretPort;
        secrets_again
            .store("statsbiker.sync.garmin", &Secret::new(DUMMY_KEY))
            .expect("the key is in the keystore again");
    }
    let shell = shell_in(&dir, &server, secrets_again);
    let report = shell.import_now().expect("the second run answers a report");
    assert_eq!(report.stop, None);
    assert_eq!(
        report.listed, 1,
        "the listing asks since the watermark; the older activity is filtered out"
    );
    assert_eq!(report.imported, 0, "zero duplicates stored");
    assert_eq!(report.duplicates, 1);
    shell.shutdown();
    let requests = server.requests();
    assert_eq!(
        requests.len(),
        10,
        "the second run made only the token exchange and the listing"
    );
    let list = &requests[9];
    assert_eq!(
        list.query_param("startDate").as_deref(),
        Some("2025-12-29"),
        "the listing starts at the watermark's date"
    );
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    let rides = store
        .list_rides(&sb_ports::RideHistoryQuery {
            range: sb_ports::HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: sb_ports::HistorySort::Newest,
        })
        .expect("the history reads");
    assert_eq!(rides.len(), 2, "the second run added no ride");
    let ids: Vec<String> = rides.iter().map(|ride| ride.ride_id.to_string()).collect();
    assert!(ids.contains(&"import-garmin-1234567890".to_string()));
    assert!(ids.contains(&"import-garmin-1234567891".to_string()));
}

#[test]
fn a_local_ride_by_start_and_device_set_is_not_imported_twice_and_a_malformed_activity_is_counted()
{
    let dir = DataDir::new("mixed");
    // A ride this app holds already: the same start and the same device set as
    // the Garmin activity the source will list (DATA-07).
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        let local = RideId::new("ride-local-1").unwrap();
        let header = RideHeader::at_start(
            local.clone(),
            GARMIN_FIXTURE_START_EPOCH_MS as u64,
            Watt::new(225).unwrap(),
            0,
            ControlMode::Sim,
            StartModeSource::Carried,
        )
        .with_free_ride()
        .with_devices(vec![RideDevice::new(
            DeviceId::new(format!("garmin-{DEVICE_ID}")),
            "Edge 830",
            [DeviceRole::Power],
        )]);
        store.open_ride(&header).expect("the local ride opens");
        let sample = sb_domain::Sample {
            seq: 1,
            at: sb_domain::Millis::from_millis(0),
            source: sb_domain::SourceId::new(
                DeviceId::new(format!("garmin-{DEVICE_ID}")),
                sb_domain::Metric::Power,
            ),
            power: Some(Watt::new(210).unwrap()),
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: None,
        };
        store.append(&local, &[sample]).expect("the sample commits");
        store.finalise(&local).expect("the ride finalises");
        store
            .set_sync_switch(GARMIN, SyncSwitchKind::Metadata, true)
            .expect("the Garmin switch row is written");
    }
    let mut secrets = InMemorySecrets::new();
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        let key = Secret::new(DUMMY_KEY);
        set_credential_for(GARMIN, &mut secrets, &mut store, &key, 1_000).unwrap();
    }

    // Three activities: "777" duplicates the local ride by the start and the
    // device set; "888" is malformed in both formats; "1234567891" imports.
    let malformed_start = GARMIN_FIXTURE_START_EPOCH_MS + 3_600_000;
    let good_start = GARMIN_FIXTURE_START_EPOCH_MS + 7_200_000;
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_list(garmin_activity_list_body(&[
        summary("777", GARMIN_FIXTURE_START_EPOCH_MS),
        summary("888", malformed_start),
        summary("1234567891", good_start),
    ]));
    // "777": the FIT file parses and matches the local ride.
    server.script_garmin_token();
    server.script_garmin_activity_file_zip();
    // "888": both formats are unreadable.
    server.script_garmin_token();
    server.script(FakeAnswer::bytes(200, b"not a fit file".to_vec()));
    server.script_garmin_token();
    server
        .script_garmin_activity_details("{\"metricDescriptors\":[],\"activityDetailMetrics\":[]}");
    // "1234567891": the FIT is unreadable, the details JSON parses.
    server.script_garmin_token();
    server.script(FakeAnswer::bytes(200, b"not a fit file".to_vec()));
    server.script_garmin_token();
    server.script_garmin_activity_details(details_at(good_start));

    let shell = shell_in(&dir, &server, secrets);
    let report = shell.import_now().expect("the import run answers a report");
    assert_eq!(report.stop, None);
    assert_eq!(report.listed, 3);
    assert_eq!(report.duplicates, 1, "the local ride is the one copy");
    assert_eq!(report.unparsable, 1, "the malformed activity is counted");
    assert_eq!(report.imported, 1, "the rest of the batch imports");
    shell.shutdown();

    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    let rides = store
        .list_rides(&sb_ports::RideHistoryQuery {
            range: sb_ports::HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: sb_ports::HistorySort::Newest,
        })
        .expect("the history reads");
    assert_eq!(
        rides.len(),
        2,
        "the local ride and the one imported ride — nothing for the duplicate"
    );
    assert!(
        rides
            .iter()
            .any(|ride| ride.ride_id.as_str() == "import-garmin-1234567891")
    );
    assert!(
        store
            .read_record(&RideId::new("import-garmin-777").unwrap())
            .unwrap()
            .is_none(),
        "the duplicate by start and devices is never stored"
    );
    assert!(
        store
            .read_record(&RideId::new("import-garmin-888").unwrap())
            .unwrap()
            .is_none(),
        "the malformed activity is never partly stored"
    );
    let audit = store.import_audit().expect("the import audit reads");
    assert_eq!(audit.total_count, 3, "one audit row per activity");
    let outcomes: Vec<&str> = audit
        .entries
        .iter()
        .map(|entry| entry.outcome.word())
        .collect();
    assert_eq!(outcomes, vec!["duplicate", "unparsable", "imported"]);
    assert_eq!(
        audit.entries[0].detail.as_deref(),
        Some("sameStartAndDevices"),
        "the duplicate row names the DATA-07 rule"
    );
    assert_eq!(
        audit.entries[0].ride_id.as_ref().map(RideId::as_str),
        Some("ride-local-1")
    );
    let printed = format!("{audit:?}");
    assert!(!printed.contains(DUMMY_KEY), "no audit row holds the key");
    assert!(!printed.contains(FAKE_GARMIN_TOKEN), "{printed}");
}

#[test]
fn with_the_garmin_switches_off_the_run_makes_zero_requests() {
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_list("[]");
    let (dir, secrets) = prepared_dir("off", false);
    let shell = shell_in(&dir, &server, secrets);
    let report = shell.import_now().expect("the run answers a report");
    assert_eq!(report.stop, Some(ImportRunStop::SwitchOff));
    assert_eq!(report.listed, 0);
    assert_eq!(
        server.request_count(),
        0,
        "all switches off: zero requests (PLT-11)"
    );
    assert_eq!(server.answers_remaining(), 2, "nothing was consumed");
    shell.shutdown();

    // The production default is the personal-API host, not the upload host.
    let runtime = runtime_in(
        &dir,
        sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_string(),
        InMemorySecrets::new(),
    );
    assert_eq!(
        runtime.destination_base_url(GARMIN),
        "https://personal.connectapi.garmin.com"
    );
    assert_eq!(
        sb_shell_laptop::DEFAULT_GARMIN_BASE_URL,
        "https://personal.connectapi.garmin.com"
    );
    // A refused keystore reads as no credential: nothing is attempted. (The
    // switch is on here — the switch is checked before the credential.)
    let (available_dir, _secrets) = prepared_dir("unavailable", true);
    let mut unavailable = InMemorySecrets::new();
    unavailable.set_available(false);
    let shell = shell_in(&available_dir, &server, unavailable);
    let report = shell.import_now().expect("the run answers a report");
    assert_eq!(report.stop, Some(ImportRunStop::NoCredential));
    assert_eq!(server.request_count(), 0);
    shell.shutdown();
    let _ = PortError::Unavailable("compile-check the import");
    let _ = GARMIN_FIT_FIXTURE.len();
}
