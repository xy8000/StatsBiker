//! BE-84 — the athlete-value sync over the real SQLite store, the real
//! `IntervalsUpload` client and the local fake server (SYNC-15, NFR-45).
//!
//! The acceptance criteria of the card, end to end in the default build: a
//! remote FTP arrives as a proposal and the stored FTP is unchanged until it is
//! accepted, accepting writes through the confirmed path (the settings row and
//! the athlete record) and a restart keeps it, declining changes nothing, a
//! local edit in `twoWay` pushes only the locally confirmed FTP, the direction
//! `off` (and the `metadata` switch off) makes zero requests, and the remote
//! value and the exposed zone boundaries are read off the fake destination.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{
    ValueSyncOutcome, WorkoutLibrary, set_athlete_value_direction_by_word, set_credential_for,
};
use sb_domain::{AthleteValueDirection, AthleteValueNewer, AthleteValueSource, AthleteValueWinner};
use sb_ports::{
    Secret, SecretPort, SettingsPort, SyncAthleteValuesPort, SyncDestination, SyncSwitchKind,
    SyncSwitchesPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeIntervalsServer, FakeTrainer, InMemorySecrets, ManualClock, athlete_body};

const DUMMY_KEY: &str = "intervals-test-key-not-real";
const INTERVALS: SyncDestination = SyncDestination::Intervals;
const SLOW_TICK: Duration = Duration::from_secs(600);
/// The manual clock's origin (2026-12-26T09:46:40 Z) — later than the
/// destination's `updated` instant of the value it holds.
const NOW_MS: u64 = 1_798_300_000_000;
const REMOTE_UPDATED: &str = "2026-12-26T06:00:00.000Z";
const ZONES: [u32; 5] = [150, 200, 240, 280, 320];

static NEXT: AtomicU64 = AtomicU64::new(0);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-athlete-value-{tag}-{}-{}",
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

/// A directory whose store carries the Intervals.icu switch row (`metadata` on
/// by default), the saved credential and the direction `download` (or `off`).
fn prepared_dir(tag: &str, switch_on: bool, direction: &str) -> (DataDir, InMemorySecrets) {
    let dir = DataDir::new(tag);
    let mut secrets = InMemorySecrets::new();
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        if switch_on {
            store
                .set_sync_switch(INTERVALS, SyncSwitchKind::Metadata, true)
                .expect("the Intervals switch row is written");
        }
        let key = Secret::new(DUMMY_KEY);
        set_credential_for(INTERVALS, &mut secrets, &mut store, &key, 1_000)
            .expect("the Intervals credential is saved");
        set_athlete_value_direction_by_word(&mut store, INTERVALS, direction)
            .expect("the athlete-value direction is written");
    }
    (dir, secrets)
}

fn runtime_in(dir: &DataDir, base_url: String, secrets: InMemorySecrets) -> Runtime {
    Runtime {
        clock: Arc::new(ManualClock::new(NOW_MS)),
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

fn stored_ftp(dir: &DataDir) -> (u16, bool) {
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let settings = store.load().expect("the settings load");
    (settings.ftp_w.value(), settings.ftp_is_default)
}

#[test]
fn a_remote_ftp_arrives_as_a_proposal_and_the_stored_ftp_is_unchanged_until_accepted() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = prepared_dir("proposal", true, "download");
    let shell = shell_in(&dir, &server, secrets);
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);

    let report = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(report.outcome, ValueSyncOutcome::Proposed);
    assert_eq!(report.outcome.word(), "proposed");
    let proposal = report.proposal.clone().expect("a proposal is on the table");
    assert_eq!(proposal.value.value(), 270);
    assert_eq!(proposal.source, AthleteValueSource::Intervals);
    assert_eq!(proposal.fetched_at_ms, NOW_MS as i64);
    assert_eq!(proposal.current_local.value(), 200);
    assert_eq!(report.zone_boundaries, ZONES);

    // One request: the documented athlete read with the stored key.
    assert_eq!(server.request_count(), 1);
    let request = server.last_request().expect("the read is captured");
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/api/v1/athlete/0");
    request.assert_basic_auth(DUMMY_KEY);

    // The stored FTP is unchanged until the athlete accepts.
    assert_eq!(
        stored_ftp(&dir),
        (200, true),
        "the 200 W default and its default flag are untouched by a proposal"
    );
    let state = shell.athlete_value_state().expect("the state reads");
    assert_eq!(state.direction, AthleteValueDirection::Download);
    assert_eq!(state.local_ftp_w.value(), 200);
    assert_eq!(state.record, None);
    let conflict = state.conflict.expect("the conflict statement");
    assert_eq!(conflict.local_ftp_w.value(), 200);
    assert_eq!(conflict.remote_ftp_w.value(), 270);
    assert_eq!(conflict.newer, AthleteValueNewer::Unknown);
    assert_eq!(conflict.winner, AthleteValueWinner::Local);

    // Accept: the confirmed write lands and the record names its source.
    let accepted = shell
        .accept_athlete_value_proposal()
        .expect("the proposal is accepted");
    assert_eq!(accepted.record.source, AthleteValueSource::Intervals);
    assert_eq!(accepted.record.at_ms, NOW_MS as i64);
    assert_eq!(
        stored_ftp(&dir),
        (270, false),
        "the confirmed value is stored and no longer flagged as the default"
    );
    let state = shell.athlete_value_state().expect("the state reads");
    assert_eq!(state.proposal, None);
    assert_eq!(state.conflict, None);
    assert_eq!(
        state.record.expect("the record names the value").source,
        AthleteValueSource::Intervals
    );

    // A restart keeps the confirmed value.
    drop(shell);
    let mut secrets = InMemorySecrets::new();
    secrets
        .store("statsbiker.sync.intervals", &Secret::new(DUMMY_KEY))
        .expect("the key is in the keystore again");
    let shell = shell_in(&dir, &server, secrets);
    assert_eq!(stored_ftp(&dir), (270, false));
    assert_eq!(
        shell
            .athlete_value_state()
            .expect("the state reads")
            .local_ftp_w
            .value(),
        270
    );

    // The destination still answers 270: nothing left to propose.
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    let report = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(report.outcome, ValueSyncOutcome::Unchanged);
    assert!(report.proposal.is_none());
}

#[test]
fn the_direction_off_and_the_metadata_switch_off_make_zero_requests() {
    // Direction off (the fresh-store default).
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = prepared_dir("off", true, "off");
    let shell = shell_in(&dir, &server, secrets);
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    let report = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(report.outcome, ValueSyncOutcome::Off);
    assert_eq!(server.request_count(), 0, "off makes zero requests");
    assert_eq!(stored_ftp(&dir), (200, true));

    // Direction download but the destination's metadata switch off.
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = prepared_dir("switch-off", false, "download");
    let shell = shell_in(&dir, &server, secrets);
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    let report = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(report.outcome, ValueSyncOutcome::SwitchOff);
    assert_eq!(
        server.request_count(),
        0,
        "the metadata switch gates the path"
    );
    assert_eq!(stored_ftp(&dir), (200, true));
}

#[test]
fn declining_leaves_the_stored_value_untouched_and_the_same_value_is_not_offered_again() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = prepared_dir("decline", true, "download");
    let shell = shell_in(&dir, &server, secrets);
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    shell.sync_athlete_values().expect("the run answers");

    let declined = shell
        .decline_athlete_value_proposal()
        .expect("the proposal declines");
    assert!(declined.declined);
    assert_eq!(
        stored_ftp(&dir),
        (200, true),
        "declining leaves the stored value and its default flag untouched"
    );
    let state = shell.athlete_value_state().expect("the state reads");
    assert_eq!(state.proposal, None, "a declined proposal is not offered");
    assert_eq!(state.record, None);

    // The same remote value is not offered again.
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    let again = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(again.outcome, ValueSyncOutcome::DeclinedBefore);
    assert!(again.proposal.is_none());
    assert_eq!(
        again
            .declined_before
            .expect("the declined identity")
            .value
            .value(),
        270
    );
    assert_eq!(server.request_count(), 2, "one read per run, never a push");

    // No proposal is on the table, so an accept is refused and changes nothing.
    let error = shell
        .accept_athlete_value_proposal()
        .expect_err("nothing to accept");
    assert_eq!(stored_ftp(&dir), (200, true));
    assert!(!error.message.is_empty(), "{error:?}");
}

#[test]
fn in_two_way_a_locally_confirmed_ftp_is_pushed_and_the_request_is_the_documented_put() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = prepared_dir("two-way", true, "twoWay");
    let shell = shell_in(&dir, &server, secrets);

    // The athlete confirms 250 W locally (WKT-16): the shell writes the
    // settings and the athlete record (`local`, at the clock's instant).
    shell.set_ftp(250).expect("the confirmed FTP write lands");
    assert_eq!(stored_ftp(&dir), (250, false));
    let state = shell.athlete_value_state().expect("the state reads");
    let record = state
        .record
        .expect("the athlete record names the confirmation");
    assert_eq!(record.source, AthleteValueSource::Local);
    assert_eq!(record.at_ms, NOW_MS as i64);

    // The destination still holds an older 240 W value. Three answers: the
    // run's read, the settings read the push makes before the PUT, and the
    // PUT's own answer.
    server.script_athlete(240, REMOTE_UPDATED, &ZONES);
    server.script_athlete(240, REMOTE_UPDATED, &ZONES);
    server.script_sport_settings(250, "2026-12-26T08:00:00.000Z", &ZONES);

    let report = shell.sync_athlete_values().expect("the run answers");

    assert_eq!(report.outcome, ValueSyncOutcome::Pushed);
    assert_eq!(report.outcome.word(), "pushed");
    assert_eq!(
        server.request_count(),
        3,
        "the run's read, the push's read, the PUT"
    );
    let requests = server.requests();
    assert_eq!(requests[0].method, "GET");
    assert_eq!(requests[0].path, "/api/v1/athlete/0");
    assert_eq!(requests[1].method, "GET");
    let put = &requests[2];
    assert_eq!(put.method, "PUT");
    assert_eq!(put.path, "/api/v1/athlete/0/sport-settings/Ride");
    assert_eq!(put.query_param("recalcHrZones").as_deref(), Some("false"));
    put.assert_basic_auth(DUMMY_KEY);
    let body = String::from_utf8(put.body().to_vec()).expect("the body is text");
    assert!(body.contains("\"ftp\":250"), "{body}");
    assert!(body.contains("\"indoor_ftp\":240"), "{body}");
    let record = report.record.expect("the record after the push");
    assert_eq!(record.pushed_ftp_w.expect("a pushed value").value(), 250);
    assert_eq!(record.pushed_at_ms, Some(NOW_MS as i64));

    // The settings still hold the confirmed local value.
    assert_eq!(stored_ftp(&dir), (250, false));
}

#[test]
fn a_remote_value_that_is_not_a_confirmable_ftp_is_reported_and_not_proposed() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = prepared_dir("range", true, "download");
    let shell = shell_in(&dir, &server, secrets);
    let low = athlete_body(120, REMOTE_UPDATED, &ZONES);
    server.script(sb_testkit::FakeAnswer::new(200, low));

    let report = shell.sync_athlete_values().expect("the run answers");

    assert_eq!(report.outcome, ValueSyncOutcome::OutOfRange);
    assert!(report.proposal.is_none());
    assert_eq!(stored_ftp(&dir), (200, true));
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    assert_eq!(
        store
            .athlete_value_proposal(INTERVALS)
            .expect("the proposal reads"),
        None
    );
    assert_eq!(
        store
            .athlete_value_proposal(SyncDestination::Garmin)
            .expect("the proposal reads"),
        None,
        "nothing was written for another destination"
    );
}

#[test]
fn the_direction_control_writes_the_word_refuses_an_unknown_one_and_off_keeps_what_was_imported() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = prepared_dir("direction", true, "off");
    let shell = shell_in(&dir, &server, secrets);

    // The drawn words write the direction column and read back.
    assert_eq!(
        shell
            .set_athlete_value_direction("download")
            .expect("the direction writes"),
        AthleteValueDirection::Download
    );
    assert_eq!(
        shell
            .athlete_value_state()
            .expect("the state reads")
            .direction,
        AthleteValueDirection::Download
    );
    assert_eq!(
        shell
            .set_athlete_value_direction("twoWay")
            .expect("the direction writes"),
        AthleteValueDirection::TwoWay
    );

    // An unknown word is refused and changes nothing.
    let refused = shell
        .set_athlete_value_direction("sideways")
        .expect_err("an unknown word is refused");
    assert!(!refused.retryable, "the refusal is permanent");
    assert!(
        refused.message.contains("sideways"),
        "the refusal names the word: {}",
        refused.message
    );
    assert_eq!(
        shell
            .athlete_value_state()
            .expect("the state reads")
            .direction,
        AthleteValueDirection::TwoWay
    );

    // A proposal arrives, then the direction goes off: the proposal stays and
    // the next run makes zero requests.
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    let report = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(report.outcome, ValueSyncOutcome::Proposed);
    assert_eq!(
        shell
            .set_athlete_value_direction("off")
            .expect("the direction writes"),
        AthleteValueDirection::Off
    );
    let state = shell.athlete_value_state().expect("the state reads");
    assert_eq!(state.direction, AthleteValueDirection::Off);
    assert!(
        state.proposal.is_some(),
        "turning the direction off deletes nothing"
    );
    let requests = server.request_count();
    let report = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(report.outcome, ValueSyncOutcome::Off);
    assert_eq!(server.request_count(), requests, "off makes zero requests");
}

#[test]
fn accepting_or_declining_without_a_proposal_is_refused_loudly_and_changes_nothing() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = prepared_dir("no-proposal", true, "download");
    let shell = shell_in(&dir, &server, secrets);

    let accepted = shell
        .accept_athlete_value_proposal()
        .expect_err("there is no proposal to accept");
    assert!(!accepted.retryable);
    assert!(
        accepted.message.contains("no athlete value proposal"),
        "{}",
        accepted.message
    );
    let declined = shell
        .decline_athlete_value_proposal()
        .expect_err("there is no proposal to decline");
    assert!(!declined.retryable);
    assert!(
        declined.message.contains("no athlete value proposal"),
        "{}",
        declined.message
    );

    assert_eq!(stored_ftp(&dir), (200, true));
    let state = shell.athlete_value_state().expect("the state reads");
    assert_eq!(state.record, None);
    assert_eq!(state.proposal, None);
    assert_eq!(
        server.request_count(),
        0,
        "neither call reached the network"
    );
}
