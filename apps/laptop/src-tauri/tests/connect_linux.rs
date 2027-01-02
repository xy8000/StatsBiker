//! BE-87 — the v0.4 Linux rehearsal (DATA-10, PLT-09, WKT-25, SYNC-01…SYNC-09,
//! SYNC-13, SYNC-16, NFR-64).
//!
//! One rehearsal over the shell's service layer, the simulator, temporary data
//! directories, a hand-advanced `ManualClock`, the loopback
//! `FakeIntervalsServer` and an in-memory keystore:
//!
//! finish two rides (planned + free) with `ride upload` on → both upload to
//! the fake server → drop and reopen the shell → history shows the synced
//! words and the ride detail the destination, remote id and time → a remote
//! edit raises a conflict, `keepLocal` closes it → a `remoteMissing` is
//! re-uploaded only by `repair_ride` (new remote id) → delete one synced ride
//! (tombstone, never re-uploaded) → `backup_store` writes the v2 document →
//! `restore_backup` into a fresh data dir → open the fresh dir: identical ride
//! ids, summaries and spot-checked samples, the templates, the sync switches
//! and the credential reference (the key is asked for again) → delete a
//! starter file, `restore_starter_workouts` re-adds exactly it and leaves an
//! edited one untouched → an older store (seeded at the previous schema) opens
//! on the new build: a pre-migration backup file exists, `schema_history` has
//! one row and a rollback restores the old store with its ride count → with
//! every switch off, zero requests.
//!
//! Every assertion reads the stored record, a DTO, the fake server's captured
//! requests or a restored store; no wall clock drives a core instant and no
//! request leaves loopback. The key never appears in the dump, an audit row or
//! any DTO the rehearsal saw. Only the `sim` build has a trainer to ride
//! against (Q9 = a), so without the feature this target compiles to zero
//! tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::Connection;
use sb_adapter_sim::SimTrainer;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore, WORKOUTS_DIR_NAME};
use sb_app::WorkoutLibrary;
use sb_domain::{
    ConflictResolution, ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis,
    RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, SyncState,
    Watt, format_duration_hms, format_utc_stamp,
};
use sb_ipc::{
    ExportFormatDto, HistoryDto, HistoryQueryDto, HistoryRideDto, SyncStatusDto, SyncSwitchesDto,
};
use sb_ports::{
    Capabilities, DeletionReason, KeystoreAvailability, PortError, RetentionPort, RideLogPort,
    Secret, SecretPort, SyncCredentialsPort, SyncDestination, SyncQueuePort, SyncRemoteCheckPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeIntervalsServer, FakeTrainer, InMemorySecrets, ManualClock};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
/// The keystore reference of the one destination (`CREDENTIAL_REFERENCE`).
const CREDENTIAL_REFERENCE: &str = "statsbiker.sync.intervals";
/// The newest shipped migration this build carries (migration 41: drops the
/// replication meta rows of unfinished rides, issue #801 Card 1).
const CURRENT_VERSION: u32 = 41;
/// The schema the older store in the migration stage is seeded at.
const PREVIOUS_VERSION: u32 = 27;
/// The four switches in the contract's fixed order (`SyncSwitchesDto`).
const SWITCH_KINDS: [&str; 4] = [
    "metadata",
    "plannedWorkouts",
    "templateLibrary",
    "rideUpload",
];
/// 2026-12-16T18:00:00Z: the rehearsal's epoch; every instant below is derived
/// from it, never from the wall clock.
const EPOCH_MS: u64 = 1_797_444_000_000;
/// The shell instants of the rehearsal's stages, each a fresh restart over a
/// data dir (a new `ManualClock`; the clock's epoch is immutable).
const SHELL_1_MS: u64 = EPOCH_MS;
/// Thirty seconds later: the reopened shell that records the free ride.
const SHELL_1B_MS: u64 = EPOCH_MS + 30_000;
const SHELL_2_MS: u64 = EPOCH_MS + 60_000;
/// One remote-check interval later: the remote edit of ride A.
const EDIT_MS: u64 = EPOCH_MS + 3_600_000;
/// One interval after that: ride B's remote copy is gone.
const MISSING_MS: u64 = EPOCH_MS + 7_200_000;
/// The third shell: the deleted ride, the backup and the source details.
const SHELL_3_MS: u64 = MISSING_MS + 60_000;
/// The fresh data dir the backup is restored into (two opens).
const SHELL_4_MS: u64 = SHELL_3_MS + 60_000;
const SHELL_5_MS: u64 = SHELL_3_MS + 120_000;
/// The older store of the migration stage.
const OLD_STORE_MS: u64 = EPOCH_MS + 3_600_000;
/// Long enough that the background tick thread never fires during the test.
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Every DTO the rehearsal hands back is serialised, checked for the key and
/// kept for the final sweep — "the key never appears in a DTO JSON".
macro_rules! seen {
    ($seen:expr, $label:expr, $value:expr) => {{
        let value = $value;
        let json = serde_json::to_string(&value).expect("the DTO serialises");
        assert_no_key($label, &json);
        $seen.push(format!("{}: {}", $label, json));
        value
    }};
}

macro_rules! seen_text {
    ($seen:expr, $label:expr, $text:expr) => {{
        let text = $text;
        assert_no_key($label, &text);
        $seen.push(format!("{}: {}", $label, &text[..text.len().min(512)]));
        text
    }};
}

fn assert_no_key(label: &str, text: &str) {
    assert!(!text.contains(DUMMY_KEY), "{label} carries the key: {text}");
}

fn at(epoch_ms: u64) -> i64 {
    i64::try_from(epoch_ms).expect("the rehearsal instant fits an i64")
}

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-connect-linux-{tag}-{}-{}",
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

    fn db(&self) -> PathBuf {
        self.0.join(DATABASE_FILE_NAME)
    }

    fn workouts(&self) -> PathBuf {
        self.0.join(WORKOUTS_DIR_NAME)
    }

    fn backups(&self) -> PathBuf {
        self.0.join("backups")
    }

    fn backup_files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.backups())
            .expect("the backup folder reads")
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".db"))
            .collect();
        names.sort();
        names
    }

    fn starter_files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.workouts())
            .expect("the starter folder reads")
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".json"))
            .collect();
        names.sort();
        names
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .expect("the temp dir is readable")
            .map(|entry| {
                entry
                    .expect("a readable entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The testkit's `InMemorySecrets` behind a shared handle: the shell owns the
/// port through `Runtime::secrets` and the test can still read the keystore
/// double's references (references only — never a value).
struct SharedSecrets(Arc<Mutex<InMemorySecrets>>);

impl SecretPort for SharedSecrets {
    fn availability(&self) -> KeystoreAvailability {
        self.0.lock().expect("secrets lock").availability()
    }

    fn store(&mut self, reference: &str, secret: &Secret) -> Result<(), PortError> {
        self.0
            .lock()
            .expect("secrets lock")
            .store(reference, secret)
    }

    fn read(&self, reference: &str) -> Result<Option<Secret>, PortError> {
        self.0.lock().expect("secrets lock").read(reference)
    }

    fn delete(&mut self, reference: &str) -> Result<(), PortError> {
        self.0.lock().expect("secrets lock").delete(reference)
    }
}

/// The runtime over the temp dir: the simulator, the store, the manual clock,
/// the fake server's base URL and the shared keystore double.
fn runtime_in(
    dir: &DataDir,
    clock: Arc<ManualClock>,
    base_url: String,
    secrets: Arc<Mutex<InMemorySecrets>>,
) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(SharedSecrets(secrets)),
    }
}

/// Open one shell at `epoch_ms` over the data dir and keystore. The runner
/// thread is not started (`Shell::from_runtime` never starts it), so every
/// sync pass of the rehearsal is the test's own `sync_tick`.
fn open_shell(
    dir: &DataDir,
    epoch_ms: u64,
    base_url: &str,
    secrets: &Arc<Mutex<InMemorySecrets>>,
) -> (Shell, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::new(epoch_ms));
    let shell = Shell::from_runtime(
        runtime_in(
            dir,
            Arc::clone(&clock),
            base_url.to_string(),
            Arc::clone(secrets),
        ),
        SLOW_TICK,
    )
    .expect("the shell opens over the temp store");
    (shell, clock)
}

/// The runtime of the default-build-only assertions (the migration stage needs
/// no trainer): the same store, clock and fake server URL, a plain fake
/// trainer and a fresh keystore.
fn runtime_plain(dir: &DataDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(InMemorySecrets::new()),
    }
}

fn store_in(dir: &DataDir) -> SqliteStore {
    SqliteStore::open_in_data_dir(dir.path()).expect("the store opens")
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).expect("a valid ride id")
}

fn history_query() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "all".to_string(),
        workout_id: None,
        sort: "newest".to_string(),
    }
}

fn history_row<'a>(history: &'a HistoryDto, ride: &str) -> &'a HistoryRideDto {
    history
        .rides
        .iter()
        .find(|row| row.ride_id == ride)
        .unwrap_or_else(|| panic!("the ride {ride} is listed in history"))
}

fn switch_pairs(switches: &SyncSwitchesDto) -> Vec<(String, bool)> {
    switches
        .switches
        .iter()
        .map(|switch| (switch.kind.to_string(), switch.enabled))
        .collect()
}

fn status_switch_pairs(status: &SyncStatusDto) -> Vec<(String, bool)> {
    switch_pairs(&status.switches)
}

/// Record and finish one planned ride through the sim flow (list → choose → GO
/// → pump `samples` samples a second apart → finish).
fn record_and_finish(shell: &Shell, clock: &ManualClock, samples: usize) -> String {
    let paired = shell
        .pair_trainer(50)
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device_id, "sim-trainer");
    assert!(paired.control, "the simulator is a controllable trainer");
    let listing = shell.workout_library().expect("the library lists");
    let highlighted = listing
        .preselected_id
        .clone()
        .expect("WKT-20/24: something is always highlighted");
    shell
        .choose_workout(&highlighted)
        .expect("the highlighted entry is in the library");
    let running = shell
        .go(None)
        .expect("GO reaches the trainer and starts the ride");
    assert_eq!(running.state, "running");
    let ride = running.ride_id.clone().expect("GO opens the ride");
    for index in 0..samples {
        assert_eq!(shell.pump(1).expect("a sample appends"), 1);
        if index + 1 < samples {
            clock.advance_ms(1_000);
        }
    }
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride);
    assert!(summary.finalised, "DATA-02: the ride is finalised");
    ride
}

/// Record and finish one free ride (WKT-26: no plan, SIM with manual gears).
fn record_and_finish_free(shell: &Shell, clock: &ManualClock, samples: usize) -> String {
    let paired = shell
        .pair_trainer(50)
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device_id, "sim-trainer");
    let running = shell.start_free_ride().expect("the free ride starts");
    let ride = running.ride_id.clone().expect("the free ride opens a ride");
    for index in 0..samples {
        assert_eq!(shell.pump(1).expect("a sample appends"), 1);
        if index + 1 < samples {
            clock.advance_ms(1_000);
        }
    }
    let summary = shell.finish_ride().expect("finish finalises the free ride");
    assert!(summary.free_ride, "WKT-26: the ride carries no plan");
    assert_eq!(summary.ride_id, ride);
    ride
}

/// Script the unchanged single-activity read of one stored ride (BE-65): the
/// facts the upload wrote, read from the stored record — the plan's workout
/// name, the ride's own start and the export model's duration.
fn script_unchanged_stored(
    server: &FakeIntervalsServer,
    remote_id: &str,
    dir: &DataDir,
    ride: &str,
) {
    let record = store_in(dir)
        .read_record(&ride_id(ride))
        .expect("the ride reads")
        .expect("the ride record exists");
    let name = record
        .plan
        .as_ref()
        .map(|plan| plan.workout_name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Free ride".to_string());
    let export = sb_domain::ride_export(&record);
    let start =
        format_utc_stamp(i64::try_from(record.header.started_at_epoch_ms).expect("the start fits"));
    let duration_s = u32::try_from(export.duration_ms.div_euclid(1_000)).unwrap_or(0);
    server.script_activity(remote_id, &name, &start, duration_s);
}

/// Script the single-activity reads the shell's remote-check cadence pass will
/// make (BE-65 follow-up): one per `synced` ride without a conflict record, in
/// the store's ride-id order. `edit` names the one ride whose copy answers
/// edited (`ride id`, remote id, remote name, remote start stamp, duration s),
/// the rides in `missing` answer 404 and every other ride answers unchanged.
/// Answers how many reads were scripted.
fn script_cadence_reads(
    server: &FakeIntervalsServer,
    dir: &DataDir,
    edit: Option<(&str, &str, &str, &str, u32)>,
    missing: &[&str],
) -> usize {
    let store = store_in(dir);
    let mut scripted = 0;
    for state in store
        .synced_rides(SyncDestination::Intervals)
        .expect("the synced rides read")
    {
        let Some(remote_id) = state.remote_id.as_deref() else {
            continue;
        };
        if store
            .conflict(&state.ride_id, SyncDestination::Intervals)
            .expect("the conflict reads")
            .is_some()
        {
            continue;
        }
        let ride = state.ride_id.as_str();
        if let Some((edited_ride, edited_remote, name, start, duration_s)) = edit
            && edited_ride == ride
        {
            assert_eq!(
                edited_remote, remote_id,
                "the edited answer names the ride's recorded remote id"
            );
            server.script_activity(remote_id, name, start, duration_s);
        } else if missing.contains(&ride) {
            server.script_activity_missing();
        } else {
            script_unchanged_stored(server, remote_id, dir, ride);
        }
        scripted += 1;
    }
    scripted
}

/// The cadence stamp the destination's row of migration 25 holds.
fn last_checked_at(dir: &DataDir) -> Option<i64> {
    store_in(dir)
        .remote_check_last_checked_at(SyncDestination::Intervals)
        .expect("the cadence stamp reads")
}

/// The schema version the file itself records.
fn file_user_version(dir: &DataDir) -> i64 {
    let raw = Connection::open(dir.db()).expect("the raw connection opens");
    raw.query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version reads")
}

/// How many ride headers the file holds.
fn file_ride_count(dir: &DataDir) -> i64 {
    let raw = Connection::open(dir.db()).expect("the raw connection opens");
    raw.query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .expect("the ride count reads")
}

/// How many schema-history rows the file holds.
fn schema_history_rows(dir: &DataDir) -> Vec<(i64, i64, String)> {
    let raw = Connection::open(dir.db()).expect("the raw connection opens");
    let mut statement = raw
        .prepare("SELECT from_version, to_version, backup_file FROM schema_history ORDER BY id ASC")
        .expect("the schema history selects");
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            ))
        })
        .expect("the schema history rows read");
    rows.map(|row| row.expect("a schema history row")).collect()
}

/// Rewind a store to the schema before migration 28: drop what migrations
/// 28–34 created and record 27 in `user_version`, exactly the file a build
/// without migration 28 left behind (BE-70's `schema_service` rewind).
fn rewind_to_previous_version(dir: &DataDir) {
    let raw = Connection::open(dir.db()).expect("the raw connection opens");
    raw.execute_batch(
        "DROP TRIGGER ride_headers_import_provenance_insert; \
         ALTER TABLE ride_headers DROP COLUMN import_source; \
         ALTER TABLE ride_headers DROP COLUMN import_activity_id; \
         ALTER TABLE ride_headers DROP COLUMN import_format; \
         DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values; \
         DROP TABLE import_audit; DROP TABLE import_state; DROP TABLE schema_history; \
         DROP TABLE setup_state; DROP TABLE sync_field_mapping; \
         DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self; \
         PRAGMA user_version = 27;",
    )
    .expect("the store rewinds to the previous schema");
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn seed_header(ride: &str, started_at_epoch_ms: u64) -> RideHeader {
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Control, DeviceRole::Power],
    )])
    .with_free_ride()
}

fn seed_sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// One finalised free ride seeded straight into the store.
fn seed_free(store: &mut SqliteStore, ride: &str, started_at_epoch_ms: u64, power_w: u16) {
    let header = seed_header(ride, started_at_epoch_ms);
    let id = ride_id(ride);
    store.open_ride(&header).expect("open the ride");
    store
        .append(&id, &[seed_sample(1, 0, power_w)])
        .expect("append a sample");
    store
        .append_intervention(
            &id,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("end the ride");
    store.finalise(&id).expect("finalise the ride");
}

#[test]
fn the_linux_rehearsal_walks_upload_restart_conflict_repair_delete_backup_restore_starters_migrate()
{
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("main");
    let secrets = Arc::new(Mutex::new(InMemorySecrets::new()));
    let mut seen: Vec<String> = Vec::new();

    // ---------------------------------------------------------------------
    // Two rides (planned + free) with ride upload on: both upload
    // ---------------------------------------------------------------------
    let (shell1, clock1) = open_shell(&dir, SHELL_1_MS, &server.base_url(), &secrets);
    let fresh = seen!(
        seen,
        "fresh sync_status",
        shell1.sync_status().expect("sync_status answers")
    );
    assert_eq!(fresh.destination, "intervals");
    assert_eq!(fresh.credential.state, "none");
    assert_eq!(fresh.switches.switches.len(), 4);
    assert!(
        fresh.switches.switches.iter().all(|switch| !switch.enabled),
        "SYNC-16: all four switches are off at first run"
    );

    let saved = seen!(
        seen,
        "set_credential",
        shell1
            .set_credential("intervals", DUMMY_KEY)
            .expect("the key saves in the in-memory keystore")
    );
    assert_eq!(saved.credential.state, "saved");
    assert_eq!(saved.credential.last_four.as_deref(), Some("real"));
    assert_eq!(
        secrets.lock().expect("secrets lock").references(),
        vec![CREDENTIAL_REFERENCE.to_string()],
        "the keystore holds the one destination's reference"
    );
    // Two switches on (metadata + ride upload): the restored store must show
    // the same four flags, not just a single column.
    let _ = seen!(
        seen,
        "set_sync_switch metadata",
        shell1
            .set_sync_switch("metadata", true)
            .expect("metadata switches on")
    );
    let switched = seen!(
        seen,
        "set_sync_switch rideUpload",
        shell1
            .set_sync_switch("rideUpload", true)
            .expect("ride upload switches on")
    );
    assert_eq!(
        switch_pairs(&switched),
        vec![
            ("metadata".to_string(), true),
            ("plannedWorkouts".to_string(), false),
            ("templateLibrary".to_string(), false),
            ("rideUpload".to_string(), true),
        ]
    );

    let ride_a = record_and_finish(&shell1, &clock1, 3);
    let queued = seen!(
        seen,
        "queued sync_status",
        shell1.sync_status().expect("sync_status answers")
    );
    assert_eq!(queued.queue.len(), 1, "the finished ride is queued");
    assert_eq!(queued.queue[0].ride_id, ride_a);
    assert_eq!(queued.state, "queued");
    assert_eq!(server.request_count(), 0, "nothing left before the tick");

    // The tick uploads ride A (its stable external_id and the stored record's
    // FIT) and then runs the due remote-check cadence, which reads the fresh
    // remote copy once.
    let t1 = at(SHELL_1_MS);
    server.script_upload_created("i55751901");
    script_unchanged_stored(&server, "i55751901", &dir, &ride_a);
    let uploaded = seen!(
        seen,
        "uploaded sync_status",
        shell1
            .sync_tick(t1)
            .expect("the due run uploads the queued ride")
    );
    assert_eq!(uploaded.state, "synced");
    assert_eq!(uploaded.queue.len(), 0);
    assert_eq!(uploaded.last_synced_at_epoch_ms, Some(t1));
    assert_eq!(uploaded.conflict_count, 0);
    assert_eq!(
        server.request_count(),
        2,
        "one upload and the read of the due cadence"
    );
    let post_a = server
        .requests()
        .into_iter()
        .find(|request| request.method == "POST")
        .expect("the upload was captured");
    assert_eq!(post_a.path, "/api/v1/athlete/0/activities");
    assert_eq!(post_a.part_names(), vec!["file"]);
    let external_a = format!("statsbiker:{ride_a}");
    assert_eq!(post_a.external_id().as_deref(), Some(external_a.as_str()));
    post_a.assert_basic_auth(DUMMY_KEY);
    // The FIT bytes that left the client are the stored record's own export.
    let fit_path_a = dir.path().join("ride-a.fit");
    shell1
        .export_ride(&ride_a, ExportFormatDto::Fit, &fit_path_a.to_string_lossy())
        .expect("the FIT export writes");
    post_a.assert_file_part(&fs::read(&fit_path_a).expect("the FIT export reads"));

    let detail_a_uploaded = seen!(
        seen,
        "synced ride_detail A",
        shell1.ride_detail(&ride_a).expect("ride detail answers")
    );
    assert_eq!(detail_a_uploaded.sync[0].state, "synced");
    assert_eq!(detail_a_uploaded.uploads.len(), 1);
    assert_eq!(detail_a_uploaded.uploads[0].destination, "intervals");
    assert_eq!(
        detail_a_uploaded.uploads[0].remote_id.as_deref(),
        Some("i55751901")
    );
    assert_eq!(detail_a_uploaded.uploads[0].uploaded_at_epoch_ms, Some(t1));
    shell1.shutdown();
    drop(shell1);

    // ---------------------------------------------------------------------
    // Drop and reopen: the free ride finishes with ride upload on and uploads
    // ---------------------------------------------------------------------
    let (shell1b, clock1b) = open_shell(&dir, SHELL_1B_MS, &server.base_url(), &secrets);
    let reopened_for_free = seen!(
        seen,
        "reopened-before-free sync_status",
        shell1b.sync_status().expect("sync_status answers")
    );
    assert_eq!(reopened_for_free.credential.state, "saved");
    assert_eq!(reopened_for_free.queue.len(), 0);
    assert_eq!(
        server.request_count(),
        2,
        "opening the shell makes no request"
    );
    let ride_b = record_and_finish_free(&shell1b, &clock1b, 4);
    let queued_b = seen!(
        seen,
        "queued free ride sync_status",
        shell1b.sync_status().expect("sync_status answers")
    );
    assert_eq!(queued_b.queue.len(), 1, "the free ride is queued");
    assert_eq!(queued_b.queue[0].ride_id, ride_b);
    assert_eq!(queued_b.queue[0].state, "queued");
    let t2 = at(SHELL_1B_MS);
    server.script_upload_created("i55751902");
    let uploaded_b = seen!(
        seen,
        "uploaded free ride sync_status",
        shell1b
            .sync_tick(t2)
            .expect("the due run uploads the free ride")
    );
    assert_eq!(uploaded_b.state, "synced");
    assert_eq!(uploaded_b.queue.len(), 0);
    assert_eq!(uploaded_b.last_synced_at_epoch_ms, Some(t2));
    assert_eq!(uploaded_b.conflict_count, 0);
    assert_eq!(
        server.request_count(),
        3,
        "one upload; the cadence is not due thirty seconds after the last pass"
    );
    let post_b = server
        .last_request()
        .expect("the free ride's upload was captured");
    assert_eq!(post_b.method, "POST");
    assert_eq!(post_b.path, "/api/v1/athlete/0/activities");
    assert_eq!(post_b.part_names(), vec!["file"]);
    let external_b = format!("statsbiker:{ride_b}");
    assert_eq!(post_b.external_id().as_deref(), Some(external_b.as_str()));
    post_b.assert_basic_auth(DUMMY_KEY);
    let fit_path_b = dir.path().join("ride-b.fit");
    shell1b
        .export_ride(&ride_b, ExportFormatDto::Fit, &fit_path_b.to_string_lossy())
        .expect("the FIT export writes");
    post_b.assert_file_part(&fs::read(&fit_path_b).expect("the FIT export reads"));
    let detail_b_uploaded = seen!(
        seen,
        "synced ride_detail B",
        shell1b.ride_detail(&ride_b).expect("ride detail answers")
    );
    assert!(detail_b_uploaded.free_ride, "ride B is the free ride");
    assert_eq!(detail_b_uploaded.sync[0].state, "synced");
    assert_eq!(detail_b_uploaded.uploads.len(), 1);
    assert_eq!(detail_b_uploaded.uploads[0].destination, "intervals");
    assert_eq!(
        detail_b_uploaded.uploads[0].remote_id.as_deref(),
        Some("i55751902")
    );
    assert_eq!(detail_b_uploaded.uploads[0].uploaded_at_epoch_ms, Some(t2));
    shell1b.shutdown();
    drop(shell1b);

    // ---------------------------------------------------------------------
    // Drop and reopen the shell: the synced words and the upload facts
    // ---------------------------------------------------------------------
    let (shell2, _clock2) = open_shell(&dir, SHELL_2_MS, &server.base_url(), &secrets);
    let restarted = seen!(
        seen,
        "reopened sync_status",
        shell2.sync_status().expect("sync_status answers")
    );
    assert_eq!(restarted.credential.state, "saved");
    assert_eq!(restarted.queue.len(), 0);
    assert_eq!(
        server.request_count(),
        3,
        "opening the shell makes no request"
    );
    let history = seen!(
        seen,
        "reopened history",
        shell2
            .ride_history(&history_query())
            .expect("history answers")
    );
    assert_eq!(history.matched_count, 2);
    assert_eq!(history_row(&history, &ride_a).sync_state, "synced");
    assert_eq!(history_row(&history, &ride_b).sync_state, "synced");
    let detail_a = seen!(
        seen,
        "reopened ride_detail A",
        shell2.ride_detail(&ride_a).expect("ride detail answers")
    );
    assert_eq!(detail_a.sync[0].state, "synced");
    assert_eq!(detail_a.uploads.len(), 1);
    assert_eq!(detail_a.uploads[0].destination, "intervals");
    assert_eq!(detail_a.uploads[0].remote_id.as_deref(), Some("i55751901"));
    assert_eq!(detail_a.uploads[0].uploaded_at_epoch_ms, Some(t1));
    assert_eq!(
        detail_a.uploads[0].external_id,
        format!("statsbiker:{ride_a}")
    );
    let detail_b = seen!(
        seen,
        "reopened ride_detail B",
        shell2.ride_detail(&ride_b).expect("ride detail answers")
    );
    assert_eq!(detail_b.uploads[0].remote_id.as_deref(), Some("i55751902"));
    assert_eq!(detail_b.uploads[0].uploaded_at_epoch_ms, Some(t2));

    // ---------------------------------------------------------------------
    // A remote edit of ride A: conflict → keepLocal closes it
    // ---------------------------------------------------------------------
    let record_a_before = store_in(&dir)
        .read_record(&ride_id(&ride_a))
        .expect("the ride reads")
        .expect("ride A's record exists");
    let local_name = record_a_before
        .plan
        .as_ref()
        .expect("a planned ride stores its plan")
        .workout_name
        .clone();
    let remote_start = "2026-12-23T00:00:00Z";
    let edit_now = at(EDIT_MS);
    let scripted_edit_reads = script_cadence_reads(
        &server,
        &dir,
        Some((
            &ride_a,
            "i55751901",
            "Renamed in Intervals",
            remote_start,
            9_999,
        )),
        &[],
    );
    assert_eq!(scripted_edit_reads, 2, "A and B are both synced");
    let before = server.request_count();
    let edited = seen!(
        seen,
        "edit sync_tick",
        shell2.sync_tick(edit_now).expect("sync_tick answers")
    );
    assert_eq!(edited.conflict_count, 1);
    assert_eq!(
        server.request_count(),
        before + scripted_edit_reads,
        "one single-activity read per synced ride, no upload"
    );
    let conflict_a = seen!(
        seen,
        "conflict A",
        shell2
            .sync_conflict(&ride_a)
            .expect("sync_conflict answers")
    );
    assert_eq!(conflict_a.reason, "remoteEdited");
    assert_eq!(conflict_a.detected_at_epoch_ms, edit_now);
    let name_field = conflict_a
        .fields
        .iter()
        .find(|field| field.field == "name")
        .expect("the name differs");
    assert_eq!(name_field.local_value, local_name);
    assert_eq!(name_field.remote_value, "Renamed in Intervals");
    let start_field = conflict_a
        .fields
        .iter()
        .find(|field| field.field == "startTime")
        .expect("the start differs");
    assert_eq!(
        start_field.local_value,
        format_utc_stamp(
            i64::try_from(record_a_before.header.started_at_epoch_ms).expect("the start fits")
        )
    );
    assert_eq!(start_field.remote_value, remote_start);
    let duration_field = conflict_a
        .fields
        .iter()
        .find(|field| field.field == "duration")
        .expect("the duration differs");
    assert_eq!(
        duration_field.local_value,
        format_duration_hms(sb_domain::ride_export(&record_a_before).duration_ms)
    );
    assert_eq!(duration_field.remote_value, format_duration_hms(9_999_000));
    let detail_a_conflict = seen!(
        seen,
        "conflict ride_detail A",
        shell2.ride_detail(&ride_a).expect("ride detail answers")
    );
    assert_eq!(detail_a_conflict.sync[0].state, "conflict");
    let status_conflict = seen!(
        seen,
        "conflict sync_status",
        shell2.sync_status().expect("sync_status answers")
    );
    assert_eq!(status_conflict.state, "conflict");
    assert_eq!(status_conflict.conflict_count, 1);
    assert_eq!(
        store_in(&dir)
            .read_record(&ride_id(&ride_a))
            .expect("the ride reads")
            .expect("ride A's record exists"),
        record_a_before,
        "the remote check never rewrites the local record"
    );

    let requests_before = server.request_count();
    let resolved = seen!(
        seen,
        "keepLocal resolve",
        shell2
            .resolve_conflict(&ride_a, "keepLocal")
            .expect("keepLocal resolves")
    );
    assert_eq!(resolved.conflict_count, 0);
    assert_eq!(resolved.state, "synced");
    assert_eq!(
        server.request_count(),
        requests_before,
        "keepLocal never writes to the remote copy"
    );
    let detail_a_resolved = seen!(
        seen,
        "kept-local ride_detail A",
        shell2.ride_detail(&ride_a).expect("ride detail answers")
    );
    assert_eq!(detail_a_resolved.sync[0].state, "synced");
    assert_eq!(
        detail_a_resolved.uploads[0].remote_id.as_deref(),
        Some("i55751901")
    );
    {
        let store = store_in(&dir);
        let closed = store
            .conflict(&ride_id(&ride_a), SyncDestination::Intervals)
            .expect("the conflict reads")
            .expect("the conflict row stays as the record");
        assert_eq!(closed.resolution, Some(ConflictResolution::KeepLocal));
    }
    let _ = seen!(
        seen,
        "post-keepLocal sync_now",
        shell2.sync_now().expect("sync_now answers")
    );
    assert_eq!(
        server.request_count(),
        requests_before,
        "the kept-local ride makes no later request"
    );

    // ---------------------------------------------------------------------
    // A remoteMissing on ride B: only repair_ride re-uploads, new remote id
    // ---------------------------------------------------------------------
    let missing_now = at(MISSING_MS);
    let scripted_missing_reads = script_cadence_reads(&server, &dir, None, &[&ride_b]);
    assert_eq!(
        scripted_missing_reads, 1,
        "A carries a resolved conflict and is skipped; B is read and answers 404"
    );
    let before = server.request_count();
    let missing_pass = seen!(
        seen,
        "missing sync_tick",
        shell2.sync_tick(missing_now).expect("sync_tick answers")
    );
    assert_eq!(missing_pass.conflict_count, 1);
    assert_eq!(server.request_count(), before + scripted_missing_reads);
    let reads = server.requests();
    assert!(
        reads[before..]
            .iter()
            .all(|request| request.method == "GET"),
        "the cadence pass only reads"
    );
    let conflict_b = seen!(
        seen,
        "conflict B",
        shell2
            .sync_conflict(&ride_b)
            .expect("sync_conflict answers")
    );
    assert_eq!(conflict_b.reason, "remoteMissing");
    assert!(conflict_b.fields.is_empty());
    assert_eq!(conflict_b.detected_at_epoch_ms, missing_now);
    let detail_b_conflict = seen!(
        seen,
        "conflict ride_detail B",
        shell2.ride_detail(&ride_b).expect("ride detail answers")
    );
    assert_eq!(detail_b_conflict.sync[0].state, "conflict");

    // Neither a due run nor `sync_now` re-uploads the missing copy.
    let requests_before = server.request_count();
    let _ = seen!(
        seen,
        "post-missing sync_tick",
        shell2
            .sync_tick(missing_now + 1_000)
            .expect("sync_tick answers")
    );
    let _ = seen!(
        seen,
        "post-missing sync_now",
        shell2.sync_now().expect("sync_now answers")
    );
    assert_eq!(
        server.request_count(),
        requests_before,
        "a remoteMissing ride is not re-uploaded by a run"
    );

    server.script_upload_created("i55751903");
    let repaired_b = seen!(
        seen,
        "repair B after remoteMissing",
        shell2.repair_ride(&ride_b).expect("repair_ride answers")
    );
    assert_eq!(repaired_b.state, "synced");
    assert_eq!(repaired_b.conflict_count, 0);
    assert_eq!(server.request_count(), requests_before + 1);
    let request_b = server
        .last_request()
        .expect("the repair upload was captured");
    request_b.assert_external_id(&ride_b);
    request_b.assert_basic_auth(DUMMY_KEY);
    let detail_b_repaired = seen!(
        seen,
        "repaired ride_detail B",
        shell2.ride_detail(&ride_b).expect("ride detail answers")
    );
    assert_eq!(detail_b_repaired.sync[0].state, "synced");
    assert_eq!(detail_b_repaired.uploads.len(), 1);
    assert_eq!(
        detail_b_repaired.uploads[0].remote_id.as_deref(),
        Some("i55751903"),
        "the repair records the new remote id"
    );
    assert_eq!(
        detail_b_repaired.uploads[0].uploaded_at_epoch_ms,
        Some(at(SHELL_2_MS)),
        "the repair upload carries the shell clock's own instant"
    );
    {
        let store = store_in(&dir);
        let state = store
            .ride_state(&ride_id(&ride_b), SyncDestination::Intervals)
            .expect("the state reads")
            .expect("the state row exists");
        assert_eq!(state.state, SyncState::Synced);
        assert!(!state.remote_missing, "the missing flag is cleared");
    }
    shell2.shutdown();
    drop(shell2);

    // ---------------------------------------------------------------------
    // Delete a synced ride: tombstone, never re-uploaded
    // ---------------------------------------------------------------------
    let (shell3, clock3) = open_shell(&dir, SHELL_3_MS, &server.base_url(), &secrets);
    let ride_c = record_and_finish(&shell3, &clock3, 5);
    let t3 = at(SHELL_3_MS);
    server.script_upload_created("i55751904");
    let uploaded_c = seen!(
        seen,
        "upload C sync_tick",
        shell3.sync_tick(t3).expect("sync_tick answers")
    );
    assert_eq!(uploaded_c.state, "synced");
    assert_eq!(uploaded_c.queue.len(), 0);
    let detail_c = seen!(
        seen,
        "synced ride_detail C",
        shell3.ride_detail(&ride_c).expect("ride detail answers")
    );
    assert_eq!(detail_c.sync[0].state, "synced");
    assert_eq!(detail_c.uploads[0].remote_id.as_deref(), Some("i55751904"));

    let deleted = seen!(
        seen,
        "delete synced ride C",
        shell3
            .delete_ride(&ride_c, true)
            .expect("the confirmed delete writes the tombstone")
    );
    assert_eq!(deleted.ride_id, ride_c);
    assert_eq!(deleted.deleted_at_epoch_ms, t3);
    {
        let store = store_in(&dir);
        let tombstone = store
            .ride_deletion(&ride_id(&ride_c))
            .expect("the tombstone reads")
            .expect("ride C carries a tombstone");
        assert_eq!(tombstone.deleted_at_ms, SHELL_3_MS);
        assert_eq!(tombstone.reason, DeletionReason::Athlete);
        assert!(tombstone.content_hash.starts_with("fnv1a64:"));
        assert_eq!(
            store
                .read_record(&ride_id(&ride_c))
                .expect("the ride reads"),
            None,
            "the ride rows are gone with the tombstone"
        );
        assert_eq!(
            store
                .queue_row(&ride_id(&ride_c), SyncDestination::Intervals)
                .expect("the queue reads"),
            None,
            "BE-67: the working sync rows go with the tombstone"
        );
        assert_eq!(
            store
                .ride_state(&ride_id(&ride_c), SyncDestination::Intervals)
                .expect("the state reads"),
            None
        );
    }
    let history_after = seen!(
        seen,
        "post-delete history",
        shell3
            .ride_history(&history_query())
            .expect("history answers")
    );
    assert_eq!(history_after.matched_count, 2, "A and B remain");
    assert!(
        history_after.rides.iter().all(|row| row.ride_id != ride_c),
        "the deleted ride is off the history list"
    );
    let audit_c = seen!(
        seen,
        "post-delete ride C audit",
        shell3
            .sync_audit(Some(ride_c.clone()))
            .expect("sync_audit answers")
    );
    assert_eq!(
        audit_c.entries.len(),
        2,
        "BE-67: the ride's audit rows remain after the delete"
    );

    // A later tick, `sync_now`, a due run and a repair make no request for the
    // deleted ride. Both remaining synced rides carry a resolved conflict
    // record, so the due cadence pass reads nothing and the deleted ride is
    // never re-uploaded.
    let requests_before = server.request_count();
    let _ = seen!(
        seen,
        "post-delete sync_tick",
        shell3.sync_tick(t3 + 1).expect("sync_tick answers")
    );
    let _ = seen!(
        seen,
        "post-delete sync_now",
        shell3.sync_now().expect("sync_now answers")
    );
    let far = t3 + 86_400_000;
    let _ = seen!(
        seen,
        "post-delete far sync_tick",
        shell3.sync_tick(far).expect("sync_tick answers")
    );
    let refused_repair = shell3
        .repair_ride(&ride_c)
        .expect_err("a tombstoned ride is refused by repair");
    assert!(!refused_repair.retryable);
    let _ = seen!(seen, "tombstoned repair refused", refused_repair);
    let after_delete = server.requests();
    assert_eq!(
        after_delete.len(),
        requests_before,
        "a deleted synced ride makes zero later requests"
    );
    assert!(
        after_delete
            .iter()
            .all(|request| request.path != "/api/v1/activity/i55751904"),
        "the deleted ride's remote activity is never read again"
    );
    assert_eq!(
        last_checked_at(&dir),
        Some(far),
        "the due cadence pass ran and read nothing (both rides carry conflict records)"
    );

    // ---------------------------------------------------------------------
    // backup_store writes the v2 document
    // ---------------------------------------------------------------------
    let switches_before_backup = seen!(
        seen,
        "pre-backup sync_status",
        shell3.sync_status().expect("sync_status answers")
    );
    let detail_a_source = seen!(
        seen,
        "source ride_detail A",
        shell3.ride_detail(&ride_a).expect("ride detail answers")
    );
    let detail_b_source = seen!(
        seen,
        "source ride_detail B",
        shell3.ride_detail(&ride_b).expect("ride detail answers")
    );
    let samples_a = store_in(&dir)
        .read(&ride_id(&ride_a))
        .expect("ride A's samples read");
    let samples_b = store_in(&dir)
        .read(&ride_id(&ride_b))
        .expect("ride B's samples read");
    assert!(!samples_a.is_empty());
    assert!(!samples_b.is_empty());

    let backup_dir = DataDir::new("backup");
    let backup_path = backup_dir.path().join("statsbiker-backup-rehearsal.json");
    let written = seen!(
        seen,
        "backup_store",
        shell3
            .backup_store(backup_path.to_str().expect("the backup path is UTF-8"))
            .expect("the backup writes")
    );
    assert_eq!(written.ride_count, 2, "A and B are in the document");
    assert!(written.byte_count > 0);
    let bytes = fs::read(&backup_path).expect("the backup file exists");
    assert_eq!(bytes.len() as u64, written.byte_count);
    let document = seen_text!(
        seen,
        "backup document",
        String::from_utf8(bytes).expect("the backup document is UTF-8")
    );
    let parsed: serde_json::Value = serde_json::from_str(&document).expect("the backup is JSON");
    assert_eq!(parsed["format_version"], 3, "DATA-10: the v3 document");
    let rides = parsed["rides"].as_array().expect("rides is an array");
    assert_eq!(rides.len(), 2);
    let dumped_ids: Vec<&str> = rides
        .iter()
        .map(|ride| {
            ride["header"]["ride_id"]
                .as_str()
                .expect("a ride id in its header")
        })
        .collect();
    assert!(dumped_ids.contains(&ride_a.as_str()));
    assert!(dumped_ids.contains(&ride_b.as_str()));
    let dumped_switches = parsed["sync_switches"]
        .as_array()
        .expect("sync_switches is an array");
    let intervals_switches = dumped_switches
        .iter()
        .find(|row| row["destination"] == "intervals")
        .expect("the intervals row is in the dump");
    assert_eq!(intervals_switches["metadata"], true);
    assert_eq!(intervals_switches["ride_upload"], true);
    assert_eq!(intervals_switches["planned_workouts"], false);
    assert_eq!(intervals_switches["template_library"], false);
    let dumped_credentials = parsed["sync_credentials"]
        .as_array()
        .expect("sync_credentials is an array");
    assert_eq!(
        dumped_credentials.len(),
        1,
        "one credential record, never a key"
    );
    assert_eq!(dumped_credentials[0]["destination"], "intervals");
    assert_eq!(dumped_credentials[0]["secret_ref"], CREDENTIAL_REFERENCE);
    assert_eq!(dumped_credentials[0]["last_four"], "real");
    assert_eq!(dumped_credentials[0]["state"], "saved");
    assert!(
        parsed.get("schema_history").is_none(),
        "operational rows are excluded from the dump"
    );
    let audit = seen!(
        seen,
        "source sync_audit",
        shell3
            .sync_audit(None)
            .expect("sync_audit answers all rows")
    );
    // 11 rows: A 4 (queue, upload, conflict, keepLocal), B 5 (queue, upload,
    // conflict, repair, upload), C 2 (queue, upload — kept after the delete).
    assert_eq!(audit.total_count, 11, "every stage wrote its audit rows");
    for entry in &audit.entries {
        let text = format!("{entry:?}");
        assert_no_key("an audit row", &text);
        let json = serde_json::to_string(entry).expect("the audit row serialises");
        assert_no_key("an audit row json", &json);
    }
    shell3.shutdown();
    drop(shell3);

    // ---------------------------------------------------------------------
    // restore_backup into a fresh data dir: rides, summaries, samples,
    // templates, switches and the credential reference
    // ---------------------------------------------------------------------
    let restored_dir = DataDir::new("restored");
    // A fresh instance has its own keystore: the restored reference has no
    // entry, so the key is asked for again (D-V4-12).
    let fresh_secrets = Arc::new(Mutex::new(InMemorySecrets::new()));
    let (shell4, _clock4) = open_shell(
        &restored_dir,
        SHELL_4_MS,
        &server.base_url(),
        &fresh_secrets,
    );
    let report = seen!(
        seen,
        "restore_backup",
        shell4
            .restore_backup(
                backup_path.to_str().expect("the backup path is UTF-8"),
                true
            )
            .expect("the restore succeeds into the fresh directory")
    );
    assert_eq!(report.format_version, 3);
    assert_eq!(report.rides, 2);
    assert_eq!(report.templates, 5, "the five starter templates restore");
    assert!(report.settings, "the settings section restores");
    assert_eq!(report.skipped_operational, 0);
    shell4.shutdown();
    drop(shell4);

    let (shell5, clock5) = open_shell(
        &restored_dir,
        SHELL_5_MS,
        &server.base_url(),
        &fresh_secrets,
    );
    let restored_history = seen!(
        seen,
        "restored history",
        shell5
            .ride_history(&history_query())
            .expect("history answers")
    );
    assert_eq!(restored_history.matched_count, 2);
    assert_eq!(history_row(&restored_history, &ride_a).sync_state, "synced");
    assert_eq!(history_row(&restored_history, &ride_b).sync_state, "synced");
    let mut restored_ids: Vec<String> = restored_history
        .rides
        .iter()
        .map(|row| row.ride_id.clone())
        .collect();
    restored_ids.sort();
    let mut source_ids = vec![ride_a.clone(), ride_b.clone()];
    source_ids.sort();
    assert_eq!(restored_ids, source_ids, "identical ride ids");
    assert_eq!(
        seen!(
            seen,
            "restored ride_detail A",
            shell5.ride_detail(&ride_a).expect("ride detail answers")
        ),
        detail_a_source,
        "the restored summary of the planned ride is identical"
    );
    assert_eq!(
        seen!(
            seen,
            "restored ride_detail B",
            shell5.ride_detail(&ride_b).expect("ride detail answers")
        ),
        detail_b_source,
        "the restored summary of the free ride is identical"
    );
    let restored_samples_a = store_in(&restored_dir)
        .read(&ride_id(&ride_a))
        .expect("the restored samples read");
    let restored_samples_b = store_in(&restored_dir)
        .read(&ride_id(&ride_b))
        .expect("the restored samples read");
    assert_eq!(
        restored_samples_a.len(),
        samples_a.len(),
        "the planned ride's sample count is restored"
    );
    for index in [0, samples_a.len() / 2, samples_a.len() - 1] {
        assert_eq!(
            restored_samples_a[index], samples_a[index],
            "spot-checked sample {index} of the planned ride"
        );
    }
    assert_eq!(
        restored_samples_b.len(),
        samples_b.len(),
        "the free ride's sample count is restored"
    );
    for index in [0, samples_b.len() / 2, samples_b.len() - 1] {
        assert_eq!(
            restored_samples_b[index], samples_b[index],
            "spot-checked sample {index} of the free ride"
        );
    }
    assert_eq!(
        restored_dir.starter_files().len(),
        5,
        "the five starter templates are in the restored folder"
    );

    let restored_status = seen!(
        seen,
        "restored sync_status",
        shell5.sync_status().expect("sync_status answers")
    );
    assert_eq!(
        status_switch_pairs(&restored_status),
        switch_pairs(&switches_before_backup.switches),
        "the four sync switches are restored as they were"
    );
    assert_eq!(
        restored_status.credential.state, "none",
        "D-V4-12: a restored reference without its keystore entry asks for the key again"
    );
    assert!(!restored_status.credential.saved);
    assert_eq!(restored_status.credential.last_four, None);
    {
        let store = store_in(&restored_dir);
        let record = store
            .credential_record(SyncDestination::Intervals)
            .expect("the credential record reads")
            .expect("the credential reference is restored");
        assert_eq!(record.secret_ref, CREDENTIAL_REFERENCE);
        assert_eq!(record.last_four, "real");
    }
    let re_saved = seen!(
        seen,
        "restored set_credential",
        shell5
            .set_credential("intervals", DUMMY_KEY)
            .expect("the key saves again in the fresh instance's keystore")
    );
    assert_eq!(re_saved.credential.state, "saved");

    // ---------------------------------------------------------------------
    // restore_starter_workouts: the missing starter is re-added, the edit kept
    // ---------------------------------------------------------------------
    let missing_starter = "starter-sweet-spot-3x20.json";
    let edited_starter = "starter-the-long-ride.json";
    assert!(restored_dir.workouts().join(missing_starter).exists());
    fs::remove_file(restored_dir.workouts().join(missing_starter))
        .expect("one starter file is deleted");
    let edited_path = restored_dir.workouts().join(edited_starter);
    let original = fs::read_to_string(&edited_path).expect("the kept starter reads");
    let edited = format!("{original}\n");
    fs::write(&edited_path, &edited).expect("the edited copy is written");

    let starters = seen!(
        seen,
        "restore_starter_workouts",
        shell5
            .restore_starter_workouts()
            .expect("the starter restore answers")
    );
    assert_eq!(
        starters.added,
        vec!["starter-sweet-spot-3x20".to_owned()],
        "exactly the missing starter is re-added"
    );
    assert_eq!(
        starters.kept,
        vec![
            "starter-vo2max-30-15".to_owned(),
            "starter-norwegian-4x4".to_owned(),
            "starter-over-under-3x12".to_owned(),
            "starter-the-long-ride".to_owned(),
        ],
        "the four present starters stay"
    );
    assert!(restored_dir.workouts().join(missing_starter).exists());
    assert_eq!(
        fs::read_to_string(&edited_path).expect("the edited starter reads"),
        edited,
        "WKT-25: an edited copy is left byte-identical"
    );
    let again = seen!(
        seen,
        "restore_starter_workouts again",
        shell5
            .restore_starter_workouts()
            .expect("the second starter restore answers")
    );
    assert!(again.added.is_empty(), "nothing is added a second time");
    assert_eq!(again.kept.len(), 5);
    assert_eq!(restored_dir.starter_files().len(), 5);

    // ---------------------------------------------------------------------
    // With every switch off: zero requests
    // ---------------------------------------------------------------------
    let requests_before = server.request_count();
    for kind in SWITCH_KINDS {
        let _ = seen!(
            seen,
            "switch off",
            shell5
                .set_sync_switch(kind, false)
                .expect("the switch turns off")
        );
    }
    let all_off = seen!(
        seen,
        "all-off sync_status",
        shell5.sync_status().expect("sync_status answers")
    );
    assert!(
        all_off
            .switches
            .switches
            .iter()
            .all(|switch| !switch.enabled),
        "all four switches read off"
    );
    let ride_d = record_and_finish_free(&shell5, &clock5, 2);
    let queued_d = seen!(
        seen,
        "all-off queued sync_status",
        shell5.sync_status().expect("sync_status answers")
    );
    assert_eq!(
        queued_d.queue.len(),
        0,
        "SYNC-16: with ride upload off nothing is queued"
    );
    let _ = seen!(
        seen,
        "all-off sync_tick",
        shell5
            .sync_tick(at(SHELL_5_MS) + 86_400_000)
            .expect("sync_tick answers")
    );
    let _ = seen!(
        seen,
        "all-off sync_now",
        shell5.sync_now().expect("sync_now answers")
    );
    assert_eq!(
        server.request_count(),
        requests_before,
        "with every switch off the store makes zero requests"
    );
    let off_history = seen!(
        seen,
        "all-off history",
        shell5
            .ride_history(&history_query())
            .expect("history answers")
    );
    assert_eq!(
        history_row(&off_history, &ride_d).sync_state,
        "localOnly",
        "a ride recorded with the switch off reads localOnly"
    );
    shell5.shutdown();
    drop(shell5);

    // ---------------------------------------------------------------------
    // An older store opens on the new build: a pre-migration backup file,
    // one `schema_history` row, and a rollback restores the old store
    // ---------------------------------------------------------------------
    let old_dir = DataDir::new("old-store");
    {
        let mut store = store_in(&old_dir);
        seed_free(&mut store, "ride-old-a", 1_766_000_000_000, 210);
        seed_free(&mut store, "ride-old-b", 1_766_000_100_000, 230);
    }
    rewind_to_previous_version(&old_dir);
    assert_eq!(file_user_version(&old_dir), i64::from(PREVIOUS_VERSION));
    assert_eq!(file_ride_count(&old_dir), 2);
    assert!(
        !old_dir.backups().exists(),
        "no backup exists before the new build opens the older store"
    );

    let old_clock = Arc::new(ManualClock::new(OLD_STORE_MS));
    let shell6 = Shell::from_runtime(
        runtime_plain(&old_dir, Arc::clone(&old_clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens and migrates the older store");
    let schema = seen!(
        seen,
        "schema_status",
        shell6.schema_status().expect("the status reads")
    );
    assert_eq!(schema.version, CURRENT_VERSION);
    let run = schema.last_migration.expect("the upgrade is journaled");
    assert_eq!(run.from_version, PREVIOUS_VERSION);
    assert_eq!(run.to_version, CURRENT_VERSION);
    let backup = schema.backup.expect("the pre-migration backup exists");
    assert_eq!(backup.version, PREVIOUS_VERSION);
    assert_eq!(backup.rides, 2, "the backup holds both seeded rides");
    assert!(schema.rollback_available);
    assert_eq!(schema.rollback_unavailable_reason, None);
    let backup_files = old_dir.backup_files();
    assert_eq!(backup_files.len(), 1, "one pre-migration backup file");
    assert!(
        backup_files[0].starts_with(&format!("statsbiker-v{PREVIOUS_VERSION}-")),
        "the backup is named for the version the run started from: {}",
        backup_files[0]
    );
    let history_rows = schema_history_rows(&old_dir);
    assert_eq!(
        history_rows.len(),
        1,
        "PLT-09: the migration journal holds one row"
    );
    assert_eq!(history_rows[0].0, i64::from(PREVIOUS_VERSION));
    assert_eq!(history_rows[0].1, i64::from(CURRENT_VERSION));
    assert_eq!(
        history_rows[0].2, backup_files[0],
        "the journal names the backup file it wrote"
    );

    let rolled = seen!(
        seen,
        "rollback_schema",
        shell6
            .rollback_schema(true)
            .expect("the rollback restores the backup")
    );
    assert_eq!(rolled.version, PREVIOUS_VERSION);
    assert_eq!(file_user_version(&old_dir), i64::from(PREVIOUS_VERSION));
    assert_eq!(
        file_ride_count(&old_dir),
        2,
        "the rollback restores the old store with its ride count"
    );
    let after_rollback = shell6
        .schema_status()
        .expect("the status reads after the rollback");
    assert_eq!(after_rollback.version, PREVIOUS_VERSION);
    assert_eq!(
        after_rollback.last_migration, None,
        "the old schema has no schema_history table"
    );
    assert!(
        old_dir
            .entries()
            .iter()
            .all(|name| !name.starts_with('.') && !name.contains("restore")),
        "{:?}",
        old_dir.entries()
    );
    shell6.shutdown();
    drop(shell6);

    // ---------------------------------------------------------------------
    // The key never appears in any DTO JSON, audit row or the dump
    // ---------------------------------------------------------------------
    for text in &seen {
        assert_no_key("a DTO or dump", text);
    }
    assert!(!seen.is_empty());
    assert_eq!(
        server
            .requests()
            .iter()
            .filter(|request| request.method == "POST")
            .count(),
        4,
        "exactly four uploads left the client over the whole rehearsal"
    );
    drop(secrets);
    drop(fresh_secrets);
    drop(backup_dir);
    drop(dir);
    drop(restored_dir);
    drop(old_dir);
}
