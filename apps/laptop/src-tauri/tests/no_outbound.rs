//! BE-76 — no third-party call by default (PLT-11, PLT-05, NFR-22, D-V4-15,
//! D-V4-17).
//!
//! The `sim` e2e rehearsal of the strongest promise the app makes: a fresh
//! install makes **zero** network requests. The upload adapter
//! (`sb_adapter_sync::IntervalsUpload` through the shell's `Runtime`) is
//! pointed at a loopback `sb_testkit::FakeIntervalsServer` that records every
//! accepted socket (`connection_count`) and every request (`request_count`) —
//! so any request that left the shell would land on it.
//!
//! 1. **A fresh install, every switch off.** The shell opens over a fresh
//!    data directory (all four switches off, no credential, nothing queued),
//!    starts the `sb-sync` runner the way `Shell::open` does, records and
//!    finishes a planned ride through the three-tap flow and runs the sync
//!    tick (and a manual `sync_now`): zero connections, zero requests, zero
//!    queued rows, zero audit rows — the ride's own word is `localOnly` and
//!    the summary's destination row is `notConfigured`.
//! 2. **`ride upload` on and the destination refusing the connection.** The
//!    ride still records and finishes through the same three taps (no tap is
//!    added, the pre-ride check is unchanged), the summary opens, the ride's
//!    own word is `pending` and the destination row is `queued` — only the
//!    sync is affected. The due pass then tries the refused destination (a
//!    refused connection is never accepted: zero connections, zero requests)
//!    and records the failed attempt with its 1-minute ladder wait while the
//!    ride record and its summary stay untouched. No key material anywhere:
//!    the obvious dummy `test-key-not-real` is the only credential and it
//!    never appears in a DTO, an audit row or a Debug line.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a); without the
//! feature this target compiles to zero tests. The `e2e` job of `ci.yml` runs
//! it (`--test no_outbound`). The default-build counterpart of the offline
//! proof is `tests/offline_proof_service.rs` (BE-75).

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_ipc::HistoryQueryDto;
use sb_ports::{ClockPort, RideLogPort};
use sb_shell_laptop::{Runtime, Shell, wire};
use sb_testkit::{FakeIntervalsServer, InMemorySecrets, ManualClock};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
/// The manual clock's epoch: 2026-12-24, never wall time.
const EPOCH_MS: u64 = 1_797_444_000_000;
/// Long enough that the background tick thread never fires during the test:
/// the test advances the manual clock itself.
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-no-outbound-{tag}-{}-{}",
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

/// The composition root of a fresh install (`wire`) with the test's substitutes
/// on the three edges the rehearsal owns: the hand-advanced clock, the loopback
/// fake server as the upload destination (so any request that left the shell
/// would be observed) and the in-memory keystore. Everything else — the SQLite
/// store, the starter library seeded into `<data-dir>/workouts/`, the simulated
/// trainer — is the real `wire()` of the `sim` build.
fn fresh_install(dir: &DataDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    let mut runtime = wire(dir.path()).expect("the fresh install wires over a new data dir");
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    runtime.clock = clock_port;
    runtime.upload_base_url = base_url;
    runtime.secrets = Box::new(InMemorySecrets::new());
    runtime
}

fn history_query() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "all".to_string(),
        workout_id: None,
        sort: "newest".to_string(),
    }
}

/// The three taps on the sim trainer's ride: `Start workout` (the chooser
/// opens on the marked entry) → `Choose workout` → `GO`, then three 1 Hz
/// samples, `finish_ride` and the summary. Answers the ride id, the summary
/// and the number of taps taken.
fn ride_three_taps(shell: &Shell, clock: &ManualClock) -> (String, sb_ipc::SummaryDto, u32) {
    // Precondition of §8.6 (DEV-11): the remembered trainer is connected and
    // ready before the first tap — not a tap on the path.
    let paired = shell
        .pair_trainer(50)
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device_id, "sim-trainer");
    assert!(paired.control, "the simulator is a controllable trainer");

    let mut taps = 0u32;

    // Tap 1 `Start workout`: the chooser opens on the highlighted entry.
    let listing = shell.workout_library().expect("the library lists");
    taps += 1;
    assert_eq!(listing.slots.len(), 4, "WKT-27: the four slots render");
    let highlighted = listing
        .preselected_id
        .clone()
        .expect("WKT-20/24: something is always highlighted");
    assert_eq!(highlighted, "starter-vo2max-30-15");

    // Tap 2 `Choose workout`: confirm the marked entry — one tap, no scroll.
    let pre_ride = shell
        .choose_workout(&highlighted)
        .expect("the marked entry is in the library");
    taps += 1;
    assert_eq!(pre_ride.workout_id, highlighted);
    assert_eq!(pre_ride.plan.total_duration_s, 1_800, "the 30 min slot");

    // The pre-ride check between Choose and GO: the pending upload must not
    // change it (PLT-15, D-V4-15).
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(check, pre_ride);

    // Tap 3 `GO`: the session is running on the trainer.
    let running = shell
        .go(None)
        .expect("GO reaches the trainer and starts the ride");
    taps += 1;
    assert_eq!(running.state, "running");
    let ride_id = running.ride_id.clone().expect("GO opens the ride");

    assert_eq!(shell.pump(1).expect("first sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("third sample appends"), 1);
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised, "DATA-02: the ride is finalised");
    assert_eq!(summary.duration_ms, 2_000);
    (ride_id, summary, taps)
}

#[test]
fn a_fresh_install_rides_and_syncs_with_every_switch_off_and_zero_requests() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("fresh-off");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        fresh_install(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens over a fresh store");
    // `Shell::open` starts the `sb-sync` runner thread; `from_runtime` leaves
    // it to the test. Starting it here makes the fresh install the real
    // production shape (the runner wakes at boot and on every finished ride).
    shell.start_sync_runner();
    assert!(shell.sync_thread_running(), "the sb-sync runner is running");

    // Fresh install: all four switches off, no credential, nothing queued.
    let fresh = shell.sync_status().expect("sync_status answers");
    assert_eq!(fresh.destination, "intervals");
    assert_eq!(fresh.state, "notConfigured");
    assert!(!fresh.credential.saved);
    assert_eq!(fresh.credential.state, "none");
    assert_eq!(fresh.credential.last_four, None);
    assert!(fresh.queue.is_empty());
    assert_eq!(fresh.queued_count, 0);
    assert_eq!(fresh.conflict_count, 0);
    let kinds: Vec<&str> = fresh.switches.switches.iter().map(|row| row.kind).collect();
    assert_eq!(
        kinds,
        vec![
            "metadata",
            "plannedWorkouts",
            "templateLibrary",
            "rideUpload"
        ],
        "RC-10, SYNC-16: the four switches in the fixed order"
    );
    assert!(
        fresh.switches.switches.iter().all(|row| !row.enabled),
        "PLT-11, SYNC-16: all four switches are off at first run"
    );
    assert_eq!(
        server.connection_count(),
        0,
        "opening a fresh install opened no socket"
    );
    assert_eq!(server.request_count(), 0);

    // The ride: record and finish one planned ride through the three taps.
    let (ride_id, summary, taps) = ride_three_taps(&shell, &clock);
    assert_eq!(taps, 3, "NFR-31: three taps");
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(summary.sync[0].destination, "Intervals.icu");
    assert_eq!(
        summary.sync[0].state, "notConfigured",
        "SYNC-07: a destination that was never configured shows not configured"
    );
    assert_eq!(summary.sync[0].next_attempt_at_epoch_ms, None);
    assert!(summary.uploads.is_empty());
    assert!(summary.avg_power_w.is_some(), "the ride has its stats");

    // The ride's own word is `localOnly` (PLT-05, D-V4-9): nothing was queued.
    let listing = shell.ride_history(&history_query()).expect("history reads");
    assert_eq!(listing.matched_count, 1);
    let row = listing
        .rides
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the finished ride is listed");
    assert_eq!(row.sync_state, "localOnly");

    // The summary opens again and the detail opens over the same stored ride.
    let opened = shell.ride_summary().expect("ride_summary answers");
    assert_eq!(opened.sync, summary.sync);
    let detail = shell
        .ride_detail(&ride_id)
        .expect("the summary of the finished ride opens");
    assert!(detail.finalised);
    assert_eq!(detail.sync, summary.sync);
    assert!(detail.uploads.is_empty());

    // Nothing was queued, attempted or logged: the switches are off.
    let after_ride = shell.sync_status().expect("sync_status answers");
    assert_eq!(after_ride.state, "notConfigured");
    assert_eq!(after_ride.queued_count, 0);
    assert!(after_ride.queue.is_empty());
    let audit = shell.sync_audit(None).expect("the audit log reads");
    assert!(audit.entries.is_empty());
    assert_eq!(audit.total_count, 0);

    // The sync tick — and a manual run — with every switch off: the runner's
    // prelude stops before any adapter call and nothing reaches the socket.
    let epoch_ms = i64::try_from(EPOCH_MS).expect("the epoch fits");
    for now_ms in [epoch_ms + 30_000, epoch_ms + 6 * 3_600_000] {
        let tick = shell.sync_tick(now_ms).expect("a due pass answers");
        assert_eq!(tick.state, "notConfigured");
        assert_eq!(tick.queued_count, 0);
        assert!(tick.queue.is_empty());
        assert_eq!(tick.last_synced_at_epoch_ms, None);
    }
    let manual = shell.sync_now().expect("a manual run answers");
    assert_eq!(manual.state, "notConfigured");
    assert!(manual.queue.is_empty());
    let audit_after = shell.sync_audit(None).expect("the audit log reads");
    assert_eq!(audit_after.total_count, 0, "no attempt was ever recorded");

    // Give the woken runner thread a moment to do anything it might do; there
    // is nothing to do, so the counts stay at zero.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        server.connection_count(),
        0,
        "PLT-11: a fresh install with every switch off opened zero sockets"
    );
    assert_eq!(
        server.request_count(),
        0,
        "PLT-11: a fresh install with every switch off made zero requests"
    );

    shell.shutdown();
    assert!(!shell.sync_thread_running(), "shutdown joins the runner");

    // The ride is complete locally: the stored record carries its samples and
    // the finalisation index row exists.
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reads");
    let parsed = sb_domain::RideId::new(&ride_id).expect("the ride id parses");
    let record = store
        .read_record(&parsed)
        .expect("the record reads")
        .expect("the ride is stored");
    assert!(
        !record.samples.is_empty(),
        "the samples landed in the store"
    );
    assert!(
        store
            .finalisation(&parsed)
            .expect("the finalisation index reads")
            .is_some(),
        "the ride is finalised"
    );
}

#[test]
fn with_ride_upload_on_and_the_destination_refusing_the_ride_finishes_and_only_the_sync_is_pending()
{
    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    // The destination is unreachable: every connection to the loopback port is
    // refused (the scripted connection refusal, D-V4-17), so nothing leaves the
    // machine and a refused connection is never accepted by the fake server.
    server.refuse_connections();

    let dir = DataDir::new("on-unreachable");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(fresh_install(&dir, Arc::clone(&clock), base_url), SLOW_TICK)
        .expect("the shell opens over a fresh store");

    // `ride upload` on — the other three switches stay off — and the obvious
    // dummy key saved so the due pass reaches the destination.
    let switches = shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let ride_upload = switches
        .switches
        .iter()
        .find(|row| row.kind == "rideUpload")
        .expect("the rideUpload row exists");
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
    assert_eq!(
        saved.credential.last_four.as_deref(),
        Some(&DUMMY_KEY[DUMMY_KEY.len() - 4..]),
        "only the last four characters are ever reported"
    );
    let saved_json = serde_json::to_string(&saved).expect("the status serialises");
    assert!(
        !saved_json.contains(DUMMY_KEY),
        "the key never appears in the sync status: {saved_json}"
    );

    // The ride is unaffected: the three taps reach the trainer, the ride
    // records and finishes and the summary opens.
    let (ride_id, summary, taps) = ride_three_taps(&shell, &clock);
    assert_eq!(
        taps, 3,
        "PLT-15, NFR-31: the pending upload adds no tap to the three-tap path"
    );
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(summary.sync[0].destination, "Intervals.icu");
    assert_eq!(
        summary.sync[0].state, "pending",
        "SYNC-02, D-V4-9: a finished ride is queued while `ride upload` is on \
         and the summary carries the ride's own word"
    );
    assert_eq!(summary.sync[0].next_attempt_at_epoch_ms, None);
    assert!(summary.uploads.is_empty());
    assert!(summary.avg_power_w.is_some(), "the ride has its stats");

    // The ride's own word is `pending` (D-V4-9) and the summary opens.
    let listing = shell.ride_history(&history_query()).expect("history reads");
    let row = listing
        .rides
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the finished ride is listed");
    assert_eq!(
        row.sync_state, "pending",
        "D-V4-9: a queued ride reads the ride's own word pending"
    );
    let opened = shell.ride_summary().expect("ride_summary answers");
    assert_eq!(opened.sync, summary.sync);
    let detail = shell
        .ride_detail(&ride_id)
        .expect("the summary of the finished ride opens");
    assert!(detail.finalised);
    assert_eq!(detail.duration_ms, summary.duration_ms);
    assert_eq!(detail.avg_power_w, summary.avg_power_w);
    assert_eq!(detail.sync, summary.sync);
    assert!(detail.uploads.is_empty());
    assert_eq!(
        server.connection_count(),
        0,
        "the finished ride reached the unreachable destination zero times"
    );
    assert_eq!(server.request_count(), 0);

    // The sync tick tries the refused destination: the connection is refused
    // before any socket is accepted, the attempt is recorded as failed with the
    // 1-minute first ladder step, and the ride itself is untouched.
    let now_ms = i64::try_from(EPOCH_MS).expect("the epoch fits") + 60_000;
    let status = shell.sync_tick(now_ms).expect("the due pass answers");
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
        "an unreachable destination answers no HTTP status"
    );
    assert_eq!(
        server.connection_count(),
        0,
        "a refused connection is never accepted by the fake server"
    );
    assert_eq!(server.request_count(), 0);

    // Only the sync moved: the ride record, its numbers and its summary are the
    // same, the detail now carries the failed attempt's next instant, and the
    // history word follows D-V4-9's stored state.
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

    // No key material: neither the status, the audit log nor the summary
    // carries the dummy key.
    let audit = shell.sync_audit(None).expect("the audit log reads");
    assert!(
        !audit.entries.is_empty(),
        "the refused attempt wrote its audit row"
    );
    for text in [
        serde_json::to_string(&status).expect("the status serialises"),
        serde_json::to_string(&audit).expect("the audit serialises"),
        serde_json::to_string(&after).expect("the detail serialises"),
        format!("{status:?}"),
        format!("{audit:?}"),
        format!("{after:?}"),
    ] {
        assert!(
            !text.contains(DUMMY_KEY),
            "the key never appears in a DTO, an audit row or a Debug line: {text}"
        );
    }

    shell.shutdown();

    // The ride is complete locally: samples stored, ride finalised.
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reads");
    let parsed = sb_domain::RideId::new(&ride_id).expect("the ride id parses");
    let record = store
        .read_record(&parsed)
        .expect("the record reads")
        .expect("the ride is stored");
    assert!(
        !record.samples.is_empty(),
        "the samples landed in the store"
    );
    assert!(
        store
            .finalisation(&parsed)
            .expect("the finalisation index reads")
            .is_some(),
        "the ride is finalised"
    );
}
