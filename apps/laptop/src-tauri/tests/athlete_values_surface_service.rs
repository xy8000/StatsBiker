//! UI-49 — the shell surface behind the ATHLETE VALUES control, the proposal
//! dialog and the Garmin Connect destination tile (SYNC-15, SYNC-10, NFR-45;
//! BE-84, BE-83):
//!
//! * `sync_status()` carries the athlete-value read (`athleteValues`) and the
//!   Garmin Connect record (`garminImport`), both from the stored records —
//!   the direction of the ATHLETE VALUES control, the athlete record, the
//!   proposal and the conflict statement, and the pull-only destination's state
//!   word, last run and counts;
//! * the direction command's composition (`Shell::set_athlete_value_direction`
//!   then `Shell::athlete_values`) writes the word and answers the read after
//!   it; an unknown word is refused non-retryably and writes nothing;
//! * the athlete-value run (`Shell::sync_athlete_values` +
//!   `Shell::athlete_values`) turns a remote FTP into a proposal and leaves the
//!   stored FTP unchanged; the stored FTP is written only by an accept, and a
//!   decline leaves it untouched — the dialog's two commands;
//! * the Garmin record reads the stored credential record and the append-only
//!   import audit log: `notConfigured` on a fresh store, `synced` with the
//!   saved credential and a completed run, `failed` for a refused credential.
//!
//! Default build (no trainer adapter): a temp store, the testkit's
//! `FakeTrainer`, `InMemorySecrets` and the loopback `FakeIntervalsServer`.
//! No wall clock (`ManualClock`), no non-loopback socket, no real credential
//! (`test-token-not-real`, §2.3 item 12).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{ValueSyncOutcome, WorkoutLibrary, set_credential_for};
use sb_domain::{IMPORT_DUPLICATE_SAME_ID, RideId};
use sb_ipc::athlete_value_run_dto;
use sb_ports::{
    ImportAuditEntry, ImportAuditOutcome, ImportAuditPort, Secret, SyncActor, SyncDestination,
    SyncSwitchKind, SyncSwitchesPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeIntervalsServer, FakeTrainer, InMemorySecrets, ManualClock};

const DUMMY_KEY: &str = "test-token-not-real";
const INTERVALS: SyncDestination = SyncDestination::Intervals;
const GARMIN: SyncDestination = SyncDestination::Garmin;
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
            "sb-ui-49-athlete-values-{tag}-{}-{}",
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

/// The stored FTP and its default flag, read straight from the store.
fn stored_ftp(dir: &DataDir) -> (u16, bool) {
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let settings = sb_ports::SettingsPort::load(&store).expect("the settings load");
    (settings.ftp_w.value(), settings.ftp_is_default)
}

/// A directory with the Intervals.icu credential saved in the keystore.
fn with_intervals_credential(tag: &str) -> (DataDir, InMemorySecrets) {
    let dir = DataDir::new(tag);
    let mut secrets = InMemorySecrets::new();
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        set_credential_for(
            INTERVALS,
            &mut secrets,
            &mut store,
            &Secret::new(DUMMY_KEY),
            1_000,
        )
        .expect("the Intervals credential saves");
    }
    (dir, secrets)
}

#[test]
fn a_fresh_store_reads_the_direction_off_and_garmin_not_configured() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("fresh");
    let shell = shell_in(&dir, &server, InMemorySecrets::new());

    let status = shell.sync_status().expect("sync_status answers");
    let values = status
        .athlete_values
        .as_ref()
        .expect("the status carries the athlete-value read");
    assert_eq!(values.destination, "intervals");
    assert_eq!(values.direction, "off", "SYNC-15: off by default");
    assert!(!values.switch_on, "the metadata switch is off at first run");
    assert_eq!(values.local_ftp_w, 200, "the 200 W default");
    assert!(values.record.is_none(), "the default has no athlete record");
    assert!(values.proposal.is_none(), "nothing is proposed yet");
    assert!(values.conflict.is_none());

    let garmin = status
        .garmin_import
        .as_ref()
        .expect("the status carries the Garmin record");
    assert_eq!(garmin.destination, "garmin");
    assert_eq!(garmin.state, "notConfigured");
    assert_eq!(garmin.last_run_at_epoch_ms, None);
    assert_eq!(garmin.imported_count, 0);
    assert_eq!(garmin.duplicate_count, 0);
    assert_eq!(garmin.unparsable_count, 0);
    assert_eq!(garmin.failed_count, 0);
    assert_eq!(server.request_count(), 0, "reads make zero requests");

    let json = serde_json::to_string(&status).expect("the status serialises");
    assert!(!json.contains(DUMMY_KEY), "never a key: {json}");
}

#[test]
fn the_direction_control_writes_the_word_and_the_read_after_it_carries_the_switch() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = with_intervals_credential("direction");
    let shell = shell_in(&dir, &server, secrets);

    // The direction command's composition: write the word, answer the read
    // after it (`set_athlete_value_direction` then `athlete_values`).
    shell
        .set_athlete_value_direction("download")
        .expect("download writes");
    let after = shell.athlete_values().expect("the read answers");
    assert_eq!(after.direction, "download");
    assert!(
        !after.switch_on,
        "the direction alone does not write the switch"
    );

    // Opening the destination's `metadata` switch is the second half of the
    // control (SYNC-16: metadata sync carries the athlete values; D-V4-8: the
    // switch gates the path): the read follows it.
    let switches = shell
        .set_sync_switch("metadata", true)
        .expect("the metadata switch writes");
    assert!(
        switches
            .switches
            .iter()
            .any(|row| row.kind == "metadata" && row.enabled)
    );
    let shown = shell.athlete_values().expect("the read answers");
    assert_eq!(shown.direction, "download");
    assert!(shown.switch_on);

    // The status read carries the same record, and the direction survives a
    // restart (the store, not the screen, holds it).
    let status = shell.sync_status().expect("sync_status answers");
    assert_eq!(
        status
            .athlete_values
            .as_ref()
            .expect("the athlete-value read")
            .direction,
        "download"
    );
    drop(shell);
    let reopened = shell_in(&dir, &server, InMemorySecrets::new());
    assert_eq!(
        reopened
            .athlete_values()
            .expect("the read answers")
            .direction,
        "download",
        "the direction is the stored record"
    );

    // `twoWay` is the third word; `off` returns the direction to off and
    // deletes nothing.
    assert_eq!(
        reopened
            .set_athlete_value_direction("twoWay")
            .expect("twoWay writes"),
        sb_ports::AthleteValueDirection::TwoWay
    );
    assert_eq!(
        reopened
            .set_athlete_value_direction("off")
            .expect("off writes"),
        sb_ports::AthleteValueDirection::Off
    );
    let off = reopened.athlete_values().expect("the read answers");
    assert_eq!(off.direction, "off");
    assert_eq!(off.local_ftp_w, 200);

    // An unknown direction word is refused non-retryably and writes nothing.
    let refused = reopened
        .set_athlete_value_direction("sideways")
        .expect_err("an unknown word is refused");
    assert!(!refused.retryable);
    assert_eq!(
        reopened
            .athlete_values()
            .expect("the read answers")
            .direction,
        "off"
    );
    assert_eq!(server.request_count(), 0, "no command above made a request");
}

#[test]
fn the_run_proposes_accept_writes_the_stored_ftp_and_decline_keeps_it() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = with_intervals_credential("proposal");
    let shell = shell_in(&dir, &server, secrets);
    shell
        .set_athlete_value_direction("download")
        .expect("download writes");
    shell
        .set_sync_switch("metadata", true)
        .expect("the metadata switch writes");

    // The one read of the run: Intervals.icu holds 270 W.
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    let report = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(report.outcome, ValueSyncOutcome::Proposed);
    // The run command's composition: the report plus the read after it.
    let run = athlete_value_run_dto(&report, shell.athlete_values().expect("the read answers"));
    assert_eq!(run.outcome, "proposed");
    assert!(run.error_text.is_none());
    let values = &run.values;
    assert_eq!(values.direction, "download");
    assert_eq!(values.local_ftp_w, 200);
    assert!(values.record.is_none(), "the 200 W default has no record");
    let proposal = values.proposal.as_ref().expect("the proposal on the table");
    assert_eq!(proposal.value_w, 270);
    assert_eq!(proposal.source, "intervals");
    assert_eq!(proposal.destination, "intervals");
    assert_eq!(proposal.fetched_at_epoch_ms, NOW_MS as i64);
    assert_eq!(proposal.current_local_w, 200);
    let conflict = values.conflict.as_ref().expect("the conflict statement");
    assert_eq!(conflict.local_ftp_w, 200);
    assert_eq!(conflict.local_source, "default");
    assert!(conflict.local_at_epoch_ms.is_none());
    assert_eq!(conflict.remote_ftp_w, 270);
    assert_eq!(
        conflict.winner, "local",
        "NFR-45: local stays until accepted"
    );
    assert_eq!(
        stored_ftp(&dir),
        (200, true),
        "a proposal never writes the stored FTP"
    );
    assert_eq!(server.request_count(), 1, "one athlete read");

    // Accept — the dialog's primary: an ordinary confirmed FTP write. The
    // stored FTP is 270 W, no longer the default, and the read names the
    // source and instant of the value the app holds.
    shell
        .accept_athlete_value_proposal()
        .expect("the proposal is accepted");
    let accepted = shell.athlete_values().expect("the read answers");
    assert_eq!(accepted.local_ftp_w, 270);
    assert_eq!(accepted.direction, "download");
    assert!(accepted.proposal.is_none(), "the proposal is cleared");
    assert!(accepted.conflict.is_none());
    let record = accepted.record.as_ref().expect("the athlete record");
    assert_eq!(record.ftp_w, 270);
    assert_eq!(record.source, "intervals");
    assert_eq!(record.at_epoch_ms, NOW_MS as i64);
    assert_eq!(stored_ftp(&dir), (270, false));

    // The status read carries the accepted record too.
    let status = shell.sync_status().expect("sync_status answers");
    let shown = status
        .athlete_values
        .as_ref()
        .expect("the athlete-value read");
    assert_eq!(shown.local_ftp_w, 270);
    assert_eq!(
        shown.record.as_ref().expect("the athlete record").source,
        "intervals"
    );
    let json = serde_json::to_string(&status).expect("the status serialises");
    assert!(!json.contains(DUMMY_KEY), "never a key: {json}");
}

#[test]
fn declining_the_proposal_leaves_the_stored_ftp_untouched() {
    let server = FakeIntervalsServer::start();
    let (dir, secrets) = with_intervals_credential("decline");
    let shell = shell_in(&dir, &server, secrets);
    shell
        .set_athlete_value_direction("download")
        .expect("download writes");
    shell
        .set_sync_switch("metadata", true)
        .expect("the metadata switch writes");
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    let report = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(report.outcome, ValueSyncOutcome::Proposed);

    // Decline — the dialog's secondary: the stored FTP and the record stay as
    // they were and the proposal is no longer offered.
    shell
        .decline_athlete_value_proposal()
        .expect("the proposal is declined");
    let declined = shell.athlete_values().expect("the read answers");
    assert_eq!(declined.local_ftp_w, 200);
    assert!(declined.record.is_none());
    assert!(
        declined.proposal.is_none(),
        "a declined proposal is not offered"
    );
    assert!(declined.conflict.is_none());
    assert_eq!(stored_ftp(&dir), (200, true), "declining changes nothing");

    // The next run finds the same remote value declined before — no second
    // proposal, no write.
    server.script_athlete(270, REMOTE_UPDATED, &ZONES);
    let again = shell.sync_athlete_values().expect("the run answers");
    assert_eq!(again.outcome, ValueSyncOutcome::DeclinedBefore);
    let values = shell.athlete_values().expect("the read answers");
    assert!(values.proposal.is_none());
    assert_eq!(stored_ftp(&dir), (200, true));
}

#[test]
fn the_garmin_record_reads_the_credential_and_the_import_audit_log() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("garmin");
    let now_ms = NOW_MS as i64;
    let mut secrets = InMemorySecrets::new();
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        set_credential_for(
            GARMIN,
            &mut secrets,
            &mut store,
            &Secret::new(DUMMY_KEY),
            1_000,
        )
        .expect("the Garmin credential saves");
        store
            .set_sync_switch(GARMIN, SyncSwitchKind::Metadata, true)
            .expect("the Garmin switch writes");
        for (activity, outcome, ride, detail) in [
            (
                "a-1",
                ImportAuditOutcome::Imported,
                Some("import-garmin-a-1"),
                None,
            ),
            (
                "a-2",
                ImportAuditOutcome::Imported,
                Some("import-garmin-a-2"),
                None,
            ),
            (
                "a-3",
                ImportAuditOutcome::Duplicate,
                Some("import-garmin-a-1"),
                Some(IMPORT_DUPLICATE_SAME_ID),
            ),
        ] {
            let entry = ImportAuditEntry {
                at_ms: now_ms,
                destination: GARMIN,
                activity_id: activity.to_string(),
                started_at_epoch_ms: Some(1_767_000_000_000),
                ride_id: ride.map(|id| RideId::new(id).expect("a valid ride id")),
                event: sb_domain::IMPORT_EVENT_ACTIVITY.to_string(),
                outcome,
                detail: detail.map(str::to_string),
                actor: SyncActor::Automatic,
            };
            store
                .append_import_audit(&entry)
                .expect("the import audit row appends");
        }
    }
    let shell = shell_in(&dir, &server, secrets);
    let status = shell.sync_status().expect("sync_status answers");
    let garmin = status
        .garmin_import
        .as_ref()
        .expect("the status carries the Garmin record");
    assert_eq!(garmin.destination, "garmin");
    assert_eq!(garmin.state, "synced");
    assert_eq!(garmin.last_run_at_epoch_ms, Some(now_ms));
    assert_eq!(garmin.imported_count, 2);
    assert_eq!(garmin.duplicate_count, 1);
    assert_eq!(garmin.unparsable_count, 0);
    assert_eq!(garmin.failed_count, 0);

    // A refused Garmin credential reads `failed` — the same record the tile
    // and its queue row print.
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        sb_ports::SyncCredentialsPort::mark_rejected(&mut store, GARMIN)
            .expect("the Garmin credential is marked rejected");
    }
    let rejected = shell.sync_status().expect("sync_status answers");
    assert_eq!(
        rejected
            .garmin_import
            .as_ref()
            .expect("the Garmin record")
            .state,
        "failed"
    );
    // The Intervals.icu rows of the same status are untouched by the Garmin
    // credential.
    assert_eq!(
        rejected
            .destinations
            .iter()
            .find(|row| row.destination == "intervals")
            .expect("the Intervals.icu row")
            .state,
        "notConfigured"
    );
    assert_eq!(server.request_count(), 0, "the reads make zero requests");
}
