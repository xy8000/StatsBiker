//! BE-75 — the offline proof at the shell boundary (PLT-05, SYNC-07, D-V4-9,
//! D-V4-15, D-V4-17): **a ride never needs a connection**.
//!
//! Three proofs over the real shell service in the default build (no trainer
//! adapter feature, so the workspace test and coverage jobs measure this
//! target):
//!
//! 1. A **fresh shell** (all four switches off, no credential) records,
//!    pauses, resumes and finishes a ride and opens the summary with a
//!    sync-port double whose `upload` **panics if called**
//!    (`sb_testkit::PanickingUpload`) and a `FakeIntervalsServer` that counts
//!    connections: zero upload calls, zero connections, zero requests,
//!    `localOnly` on the history row, `notConfigured` on the summary's `sync`
//!    row.
//! 2. With `ride upload` on and the **destination unreachable** (the fake
//!    server refuses connections) the ride is unaffected: it records, pauses,
//!    resumes, finishes and opens the summary, the ride's own word is
//!    `pending` and the summary's `sync` row is `queued`. The due run then
//!    tries the destination (a refused connection, never accepted: zero
//!    connections) and records the failed attempt with its 1-minute ladder
//!    wait — the ride record and its summary are untouched, the history word
//!    is the `failed` word of D-V4-9.
//! 3. A **history read over 200 seeded rides** makes no network call and
//!    returns the five D-V4-9 ride words (`localOnly`, `pending`, `synced`,
//!    `conflict`, `failed`, 40 each); every ride's detail carries the
//!    destination-level `sync` row for the same stored facts — the summary's
//!    `sync` row names the destination state (`Intervals.icu` and the word of
//!    D-V4-9) — with no per-row network call.
//!
//! No key material beyond the obvious dummy `test-key-not-real`; only the
//! loopback `FakeIntervalsServer` is named (never a real URL, never a socket
//! opened by the test itself).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, SyncConflictField,
    SyncConflictReason, Watt,
};
use sb_ipc::HistoryQueryDto;
use sb_ports::{
    Capabilities, RideLogPort, SyncDestination, SyncFailure, SyncQueuePort, SyncSwitchKind,
    SyncSwitchesPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeIntervalsServer, FakeTrainer, InMemorySecrets, ManualClock, PanickingUpload};

const DUMMY_KEY: &str = "test-key-not-real";
const EPOCH_MS: u64 = 1_797_444_000_000;
/// Long enough that the background tick thread never fires during a test; the
/// test advances the manual clock itself.
const SLOW_TICK: Duration = Duration::from_secs(600);
const DESTINATION: SyncDestination = SyncDestination::Intervals;

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-offline-proof-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn controllable() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    }
}

/// The runtime over the temp dir: the fake trainer emits eight 1 Hz readings
/// so a ride records samples, the upload base URL points at the loopback fake
/// server and the keystore is the testkit's in-memory double (never a real
/// one).
fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(controllable()).with_samples(8)),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(InMemorySecrets::new()),
    }
}

fn history_query() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "all".to_string(),
        workout_id: None,
        sort: "newest".to_string(),
    }
}

fn trainer_device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

/// Seed a finalised free ride straight into `store`; `power_w` makes each
/// ride's stored content distinct.
fn seed_finalised_free_ride(
    store: &mut SqliteStore,
    raw_id: &str,
    started_at_ms: u64,
    power_w: u16,
) -> RideId {
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(225),
        0,
        ControlMode::Sim,
        StartModeSource::Carried,
    )
    .with_free_ride()
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the free ride opens");
    store
        .append(&ride, &[sample(1, 0, power_w), sample(2, 1_000, power_w)])
        .expect("the samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(&ride).expect("the ride finalises");
    ride
}

/// The ride every shell proof drives: pair → choose → GO → record → pause →
/// resume (lead-in cleared by a tick) → finish. Answers the ride id and the
/// summary of the finish.
fn ride_pause_resume_finish(shell: &Shell, clock: &ManualClock) -> (String, sb_ipc::SummaryDto) {
    assert!(
        shell
            .pair_trainer(50)
            .expect("the fake trainer pairs")
            .control,
        "the fake trainer is controllable"
    );
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("the Sweet Spot starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    assert_eq!(running.state, "running");
    let ride_id = running.ride_id.clone().expect("GO opens the ride");

    assert_eq!(shell.pump(1).expect("first sample records"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample records"), 1);

    let paused = shell.pause().expect("pause steps the target down");
    assert!(paused.paused);
    assert_eq!(shell.pump(0).expect("the hold write settles"), 0);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("the paused ride keeps recording"), 1);

    let resumed = shell.resume().expect("resume restores the target");
    assert!(!resumed.paused);
    assert!(resumed.in_lead_in, "LIVE-12: the 5 s lead-in starts");
    assert_eq!(shell.pump(0).expect("the resume write settles"), 0);
    clock.advance_ms(5_000);
    let cleared = shell.tick().expect("one tick clears the lead-in");
    assert!(!cleared.in_lead_in, "LIVE-12: the tick cleared the lead-in");

    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised, "DATA-02: the ride is finalised");
    assert!(summary.duration_ms > 0, "the ride has a duration");
    (ride_id, summary)
}

#[test]
fn fresh_shell_with_every_switch_off_rides_and_summarises_with_the_upload_double_panicking() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("fresh");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let upload = PanickingUpload::new();
    // The probe shares the double's call counter; the boxed double goes into
    // the shell and panics if any upload path reaches it.
    let probe = upload.clone();
    let shell = Shell::from_runtime_with_upload(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
        Box::new(upload),
    )
    .expect("the shell opens over the store");

    // Fresh install: all four switches off, no credential, nothing configured.
    let fresh = shell.sync_status().expect("sync_status answers");
    assert_eq!(fresh.destination, "intervals");
    assert_eq!(fresh.state, "notConfigured");
    assert!(!fresh.credential.saved);
    assert_eq!(fresh.credential.state, "none");
    assert!(fresh.queue.is_empty());
    assert_eq!(fresh.switches.switches.len(), 4);
    assert!(
        fresh.switches.switches.iter().all(|row| !row.enabled),
        "SYNC-16, PLT-11: all four switches are off at first run"
    );

    // The ride: record, pause, resume and finish through the shell.
    let (ride_id, summary) = ride_pause_resume_finish(&shell, &clock);
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(summary.sync[0].destination, "Intervals.icu");
    assert_eq!(
        summary.sync[0].state, "notConfigured",
        "WKT-23, SYNC-07: a destination that was never configured shows not configured, never an error"
    );
    assert_eq!(summary.sync[0].next_attempt_at_epoch_ms, None);
    assert!(summary.uploads.is_empty());
    assert!(summary.avg_power_w.is_some(), "the ride has its stats");

    // Opening the summary again and the ride detail: the same destination row.
    let again = shell.ride_summary().expect("ride_summary answers");
    assert_eq!(again.sync, summary.sync);
    let detail = shell
        .ride_detail(&ride_id)
        .expect("ride_detail opens the finished ride");
    assert_eq!(detail.sync, summary.sync);
    assert!(detail.uploads.is_empty());

    // History: the ride's own word is localOnly (PLT-05, D-V4-9).
    let listing = shell.ride_history(&history_query()).expect("history reads");
    assert_eq!(listing.matched_count, 1);
    let row = listing
        .rides
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the finished ride is listed");
    assert_eq!(row.sync_state, "localOnly");

    // Nothing was queued, logged or attempted: the switches are off.
    let status = shell.sync_status().expect("sync_status answers");
    assert_eq!(status.state, "notConfigured");
    assert_eq!(status.queued_count, 0);
    assert!(status.queue.is_empty());
    let audit = shell.sync_audit(None).expect("the audit log reads");
    assert!(audit.entries.is_empty());
    assert_eq!(audit.total_count, 0);

    // A due pass and the one-shot seam with the switches off: the panicking
    // double is never called and no socket is opened.
    let tick = shell
        .sync_tick(i64::try_from(EPOCH_MS).expect("the epoch fits") + 30_000)
        .expect("a due pass answers");
    assert_eq!(tick.queued_count, 0);
    let refused = shell
        .upload_ride_once(&ride_id, DUMMY_KEY)
        .expect_err("ride upload off refuses the one-shot upload");
    assert!(!refused.retryable);
    assert_eq!(
        probe.call_count(),
        0,
        "PLT-05: the upload double was never called (zero sync-port calls)"
    );
    assert_eq!(
        server.connection_count(),
        0,
        "the fake server observed zero connections"
    );
    assert_eq!(
        server.request_count(),
        0,
        "the fake server observed zero requests"
    );

    shell.shutdown();

    // The ride is complete locally: the stored record carries its samples and
    // the finalisation index row exists.
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reads");
    let record = store
        .read_record(&RideId::new(&ride_id).unwrap())
        .expect("the record reads")
        .expect("the ride is stored");
    assert!(
        !record.samples.is_empty(),
        "the samples landed in the store"
    );
    assert!(
        store
            .finalisation(&RideId::new(&ride_id).unwrap())
            .expect("the finalisation index reads")
            .is_some(),
        "the ride is finalised"
    );
}

#[test]
fn with_ride_upload_on_and_the_destination_unreachable_the_ride_is_unaffected_and_pending() {
    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    // The destination is unreachable: every connection to the loopback port
    // is refused (the scripted connection refusal, D-V4-17).
    server.refuse_connections();

    let dir = DataDir::new("unreachable");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock), base_url), SLOW_TICK)
        .expect("the shell opens over the store");

    // The switch on and the obvious dummy key saved (never a real credential).
    let switches = shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let ride_upload = switches
        .switches
        .iter()
        .find(|row| row.kind == "rideUpload")
        .expect("the ride upload row exists");
    assert!(ride_upload.enabled);
    for row in &switches.switches {
        if row.kind != "rideUpload" {
            assert!(!row.enabled, "the other switches stay off");
        }
    }
    let saved = shell
        .set_credential("intervals", DUMMY_KEY)
        .expect("the dummy key saves in the in-memory keystore");
    assert_eq!(saved.credential.state, "saved");
    assert!(saved.credential.saved);

    // The ride is unaffected: record, pause, resume, finish and open.
    let (ride_id, summary) = ride_pause_resume_finish(&shell, &clock);
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(summary.sync[0].destination, "Intervals.icu");
    assert_eq!(
        summary.sync[0].state, "pending",
        "the summary carries the ride's own word while the ride waits for an \
         unreachable destination"
    );
    assert_eq!(
        summary.sync[0].next_attempt_at_epoch_ms, None,
        "a fresh queue row has no wait computed yet"
    );
    assert!(summary.uploads.is_empty());

    // The detail opens over the same ride and the history word is `pending`.
    let detail = shell
        .ride_detail(&ride_id)
        .expect("the detail of the finished ride opens");
    assert_eq!(detail.duration_ms, summary.duration_ms);
    assert_eq!(detail.avg_power_w, summary.avg_power_w);
    assert_eq!(detail.sync, summary.sync);
    let listing = shell.ride_history(&history_query()).expect("history reads");
    let row = listing
        .rides
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the ride is listed");
    assert_eq!(
        row.sync_state, "pending",
        "D-V4-9: a queued ride reads the ride's own word pending"
    );
    assert_eq!(
        server.connection_count(),
        0,
        "nothing reached the unreachable destination"
    );
    assert_eq!(server.request_count(), 0);

    // The due run tries the refused destination: the upload client is refused
    // at once (never accepted by the closed listener), the attempt is recorded
    // as failed with the 1-minute ladder step, and the ride itself is untouched.
    let now_ms = i64::try_from(EPOCH_MS).expect("the epoch fits") + 60_000;
    let status = shell.sync_tick(now_ms).expect("the due run answers");
    assert_eq!(status.queue.len(), 1);
    let queued = &status.queue[0];
    assert_eq!(queued.ride_id, ride_id);
    assert_eq!(
        queued.state, "failed",
        "D-V4-10: an unreachable destination is a failed attempt with a retry"
    );
    assert_eq!(queued.attempts, 1);
    assert_eq!(
        queued.next_attempt_at_epoch_ms,
        Some(now_ms + 60_000),
        "the first ladder step waits one minute"
    );
    assert_eq!(
        queued.http_status, None,
        "no HTTP answer reached the server: unreachable"
    );
    assert_eq!(
        server.connection_count(),
        0,
        "a refused connection is never accepted by the fake server"
    );
    assert_eq!(server.request_count(), 0);

    // The ride is still complete and unaffected; its word is now D-V4-9's
    // failed word and the summary's sync row carries the next attempt instant.
    let after = shell
        .ride_detail(&ride_id)
        .expect("the detail still opens after the refused attempt");
    assert!(after.finalised);
    assert_eq!(after.duration_ms, summary.duration_ms);
    assert_eq!(after.avg_power_w, summary.avg_power_w);
    assert_eq!(after.max_power_w, summary.max_power_w);
    assert_eq!(after.sync.len(), 1);
    assert_eq!(after.sync[0].destination, "Intervals.icu");
    assert_eq!(after.sync[0].state, "failed");
    assert_eq!(
        after.sync[0].next_attempt_at_epoch_ms,
        Some(now_ms + 60_000)
    );
    let history_after = shell.ride_history(&history_query()).expect("history reads");
    let row_after = history_after
        .rides
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the ride is still listed");
    assert_eq!(row_after.sync_state, "failed");

    shell.shutdown();
}

#[test]
fn history_over_200_seeded_rides_returns_the_five_words_and_the_detail_state_with_no_network() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("history-200");
    let upload = PanickingUpload::new();
    let probe = upload.clone();

    // Seed 200 finalised rides with the five D-V4-9 ride words, 40 each, and
    // the switch on (the projection reads localOnly while it is off, and the
    // stored state's word while it is on).
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    store
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .expect("ride upload switches on");
    // (ride, ride word on history, word on the detail's sync row) — the row
    // names the destination with the ride's own word (V17-5, 2026-12-25); the
    // destination-level `notConfigured` appears only while the destination is
    // unconfigured, and this store carries queued, synced, conflicted and
    // failed rows so it is configured.
    let mut expected: Vec<(RideId, &'static str, &'static str)> = Vec::new();
    for i in 0..200u16 {
        let id = format!("ride-offline-{i:03}");
        let started = EPOCH_MS + u64::from(i) * 1_000;
        let queued_at = i64::try_from(started).expect("the instant fits");
        let at_ms = queued_at + 5_000;
        let ride = seed_finalised_free_ride(&mut store, &id, started, 100 + i);
        let content_hash = store
            .finalisation(&ride)
            .expect("the finalisation index reads")
            .expect("the ride is finalised")
            .content_hash;
        let words = match i % 5 {
            // Never queued: no stored state row, the ride reads localOnly on
            // both the history row and the summary's sync row (V17-5).
            0 => ("localOnly", "localOnly"),
            // A queue row in the queued state: the ride reads pending.
            1 => {
                store
                    .enqueue(&ride, DESTINATION, queued_at, &content_hash)
                    .expect("the queue row writes");
                ("pending", "pending")
            }
            // Uploaded: synced on both records, with the remote id written.
            2 => {
                store
                    .enqueue(&ride, DESTINATION, queued_at, &content_hash)
                    .expect("the queue row writes");
                store
                    .mark_uploading(&ride, DESTINATION, 1, at_ms)
                    .expect("the attempt starts");
                store
                    .record_uploaded(&ride, DESTINATION, &format!("i75-{i}"), at_ms)
                    .expect("the upload records");
                ("synced", "synced")
            }
            // A detected remote edit: conflict on both records.
            3 => {
                store
                    .record_conflict(
                        &ride,
                        DESTINATION,
                        SyncConflictReason::RemoteEdited,
                        &[SyncConflictField {
                            field: "name".to_string(),
                            local_value: "Free ride".to_string(),
                            remote_value: "Renamed remotely".to_string(),
                        }],
                        at_ms,
                    )
                    .expect("the conflict records");
                ("conflict", "conflict")
            }
            // A failed row waiting for its retry: failed on both records.
            _ => {
                store
                    .enqueue(&ride, DESTINATION, queued_at, &content_hash)
                    .expect("the queue row writes");
                store
                    .mark_uploading(&ride, DESTINATION, 1, at_ms)
                    .expect("the attempt starts");
                store
                    .record_failure(
                        &ride,
                        DESTINATION,
                        &SyncFailure {
                            attempt: 1,
                            next_attempt_at_ms: Some(at_ms + 60_000),
                            http_status: Some(503),
                            error_text: Some("HTTP 503 Service Unavailable"),
                            at_ms,
                        },
                    )
                    .expect("the failure records");
                ("failed", "failed")
            }
        };
        expected.push((ride, words.0, words.1));
    }
    drop(store);

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 1_000_000));
    let shell = Shell::from_runtime_with_upload(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
        Box::new(upload),
    )
    .expect("the shell opens over the store");

    // One history read over all 200 rides: no network, the five words right.
    let listing = shell.ride_history(&history_query()).expect("history reads");
    assert_eq!(listing.matched_count, 200);
    assert_eq!(listing.rides.len(), 200);
    let mut counted: BTreeMap<String, usize> = BTreeMap::new();
    for row in &listing.rides {
        *counted.entry(row.sync_state.to_string()).or_insert(0) += 1;
    }
    let wanted: BTreeMap<String, usize> = [
        ("localOnly", 40),
        ("pending", 40),
        ("synced", 40),
        ("conflict", 40),
        ("failed", 40),
    ]
    .into_iter()
    .map(|(word, count)| (word.to_string(), count))
    .collect();
    assert_eq!(counted, wanted, "the five D-V4-9 ride words, 40 each");
    for (ride, ride_word, _) in &expected {
        let row = listing
            .rides
            .iter()
            .find(|row| row.ride_id == ride.as_str())
            .expect("every seeded ride is listed");
        assert_eq!(
            row.sync_state,
            *ride_word,
            "history word for {}",
            ride.as_str()
        );
    }
    assert_eq!(
        probe.call_count(),
        0,
        "the history read called no upload port"
    );
    assert_eq!(
        server.connection_count(),
        0,
        "the history read opened zero connections"
    );
    assert_eq!(server.request_count(), 0);

    // Every ride's detail: the summary's `sync` row names the destination and
    // the destination state of the same stored facts — with no per-row network
    // call.
    for (i, (ride, ride_word, dest_word)) in expected.iter().enumerate() {
        let detail = shell
            .ride_detail(ride.as_str())
            .expect("the detail of a seeded ride opens");
        assert_eq!(detail.ride_id, ride.as_str());
        assert_eq!(detail.sync.len(), 1, "one destination row");
        assert_eq!(detail.sync[0].destination, "Intervals.icu");
        assert_eq!(
            detail.sync[0].state,
            *dest_word,
            "detail sync row for {} (ride word {ride_word})",
            ride.as_str()
        );
        match i % 5 {
            2 => {
                assert_eq!(
                    detail.uploads.len(),
                    1,
                    "the uploaded ride names its upload"
                );
                assert_eq!(detail.uploads[0].destination, "intervals");
                assert_eq!(
                    detail.uploads[0].external_id,
                    format!("statsbiker:{}", ride.as_str())
                );
                let remote_id = format!("i75-{i}");
                assert_eq!(
                    detail.uploads[0].remote_id.as_deref(),
                    Some(remote_id.as_str())
                );
            }
            4 => assert_eq!(
                detail.sync[0].next_attempt_at_epoch_ms,
                Some(i64::try_from(EPOCH_MS + i as u64 * 1_000).expect("fits") + 5_000 + 60_000),
                "the failed row carries its next attempt instant"
            ),
            _ => {}
        }
        assert_eq!(probe.call_count(), 0, "no upload call per detail row");
        assert_eq!(server.connection_count(), 0, "no connection per detail row");
    }
    assert_eq!(server.request_count(), 0);

    shell.shutdown();
}
