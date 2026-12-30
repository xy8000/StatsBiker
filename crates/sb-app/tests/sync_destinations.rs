//! UI-48 — the destination list of the sync status view (SYNC-11, SYNC-12;
//! DSN-07 2026-12-12 `DESTINATIONS`): `sync_status` answers one row per
//! outbound destination in the contract's order — Intervals.icu first, then
//! Strava — each from its own stored records:
//!
//! * a Strava row is `synced` with the upload id BE-80 recorded as the remote
//!   id and the ride it belongs to (the `upload … · ride …` identity line);
//! * the Intervals.icu row never takes the Strava upload — the audit log is
//!   one table for both destinations, so its upload instant is filtered by
//!   destination;
//! * the newest upload of a destination is the ride with the greatest upload
//!   instant (ties broken by the smaller ride id), and a destination that has
//!   uploaded nothing carries no identity;
//! * the legacy single-destination fields of the view stay the Intervals.icu
//!   read.
//!
//! The doubles are the testkit's: `InMemorySecrets`, `InMemorySyncCredentials`,
//! `InMemorySyncSwitches`, `InMemorySyncQueue` and `InMemoryLog` — no network,
//! no adapter, no wall clock.

use sb_app::sync_status;
use sb_domain::{RideId, SyncState};
use sb_ports::{
    Secret, SecretPort, SyncActor, SyncAuditEntry, SyncCredentialsPort, SyncDestination as Dest,
    SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
};
use sb_testkit::{
    InMemoryClusterReplication, InMemoryClusterTrust, InMemoryLog, InMemorySecrets,
    InMemorySyncCredentials, InMemorySyncQueue, InMemorySyncSwitches,
};

const STRAVA: Dest = Dest::Strava;
const INTERVALS: Dest = Dest::Intervals;
const DUMMY_KEY: &str = "test-key-not-real";

fn uploaded_row(ride: &RideId, destination: Dest, at_ms: i64, outcome: &str) -> SyncAuditEntry {
    SyncAuditEntry {
        ride_id: Some(ride.clone()),
        at_ms,
        destination,
        category: "rideUpload".to_string(),
        event: "upload".to_string(),
        outcome: outcome.to_string(),
        http_status: Some(201),
        error_text: None,
        actor: SyncActor::Automatic,
    }
}

#[test]
fn the_destination_list_reads_each_destination_from_its_own_records() {
    let mut switches = InMemorySyncSwitches::new();
    let mut queue = InMemorySyncQueue::new();
    let mut records = InMemorySyncCredentials::new();
    let mut secrets = InMemorySecrets::new();
    let log = InMemoryLog::default();

    // Strava: a saved key, ride upload on, one ride queued and uploaded.
    let ride = RideId::new("ride-8f3c2a1b").unwrap();
    records
        .save_credential_record(STRAVA, "statsbiker.sync.strava", "7f2a", 1_000)
        .expect("the Strava credential record saves");
    secrets
        .store("statsbiker.sync.strava", &Secret::new(DUMMY_KEY))
        .expect("the Strava key stores in the double keystore");
    switches
        .set_sync_switch(STRAVA, SyncSwitchKind::RideUpload, true)
        .expect("the Strava switch writes");
    queue
        .enqueue(&ride, STRAVA, 1_000, "fnv1a64:aaaa")
        .expect("the Strava ride queues");
    queue
        .record_uploaded(&ride, STRAVA, "2847193642", 5_000)
        .expect("the Strava upload records");
    queue
        .audit_append(&uploaded_row(&ride, STRAVA, 5_000, "uploaded"))
        .expect("the Strava audit row appends");

    let status = sync_status(sb_app::SyncStatusPorts {
        switches: &switches,
        queue: &queue,
        records: &records,
        secrets: &secrets,
        log: &log,
        links: &InMemoryClusterReplication::new(),
        trust: &InMemoryClusterTrust::new(),
    })
    .expect("status reads");
    let words: Vec<&str> = status
        .destinations
        .iter()
        .map(|row| row.destination)
        .collect();
    assert_eq!(words, ["intervals", "strava"], "the contract order");

    let intervals = &status.destinations[0];
    assert_eq!(intervals.state, "notConfigured");
    assert_eq!(
        intervals.last_synced_at_epoch_ms, None,
        "a Strava audit row is not the Intervals.icu upload instant"
    );
    assert_eq!(intervals.queued_count, 0);
    assert_eq!(intervals.remote_id, None);
    assert_eq!(intervals.ride_id, None);
    assert_eq!(
        intervals.credential,
        sb_app::CredentialView::none(),
        "a Strava key is not the Intervals.icu credential"
    );

    let strava = &status.destinations[1];
    assert_eq!(strava.state, "synced");
    assert_eq!(strava.last_synced_at_epoch_ms, Some(5_000));
    assert_eq!(strava.queued_count, 0);
    assert_eq!(strava.remote_id.as_deref(), Some("2847193642"));
    assert_eq!(strava.ride_id.as_deref(), Some("ride-8f3c2a1b"));
    assert_eq!(
        strava.credential.state,
        sb_domain::SyncCredentialState::Saved
    );
    assert_eq!(strava.credential.last_four.as_deref(), Some("7f2a"));

    // The primary destination's own fields stay the Intervals.icu read.
    assert_eq!(status.destination, "intervals");
    assert_eq!(status.state, "notConfigured");
    assert_eq!(status.last_synced_at_epoch_ms, None);
    assert_eq!(status.queued_count, 0);
    assert!(status.queue.is_empty());
}

#[test]
fn the_newest_upload_identifies_the_row_and_a_fresh_destination_has_none() {
    let switches = InMemorySyncSwitches::new();
    let mut queue = InMemorySyncQueue::new();
    let records = InMemorySyncCredentials::new();
    let secrets = InMemorySecrets::new();
    let log = InMemoryLog::default();

    // Nothing uploaded yet: both rows carry no identity and read `notConfigured`.
    let fresh = sync_status(sb_app::SyncStatusPorts {
        switches: &switches,
        queue: &queue,
        records: &records,
        secrets: &secrets,
        log: &log,
        links: &InMemoryClusterReplication::new(),
        trust: &InMemoryClusterTrust::new(),
    })
    .expect("status reads");
    assert_eq!(fresh.destinations.len(), 2);
    for row in &fresh.destinations {
        assert_eq!(row.state, "notConfigured");
        assert_eq!(row.remote_id, None);
        assert_eq!(row.ride_id, None);
        assert_eq!(row.last_synced_at_epoch_ms, None);
    }

    // Two Strava uploads: the newer instant wins the identity line, and the
    // `alreadySynced` outcome counts as a successful upload instant too.
    let older = RideId::new("ride-a").unwrap();
    let newer = RideId::new("ride-b").unwrap();
    queue
        .enqueue(&older, STRAVA, 1_000, "fnv1a64:aaaa")
        .expect("queues");
    queue
        .record_uploaded(&older, STRAVA, "2847193600", 5_000)
        .expect("records");
    queue
        .enqueue(&newer, STRAVA, 2_000, "fnv1a64:bbbb")
        .expect("queues");
    queue
        .record_uploaded(&newer, STRAVA, "2847193642", 6_000)
        .expect("records");
    queue
        .audit_append(&uploaded_row(&older, STRAVA, 5_000, "uploaded"))
        .expect("appends");
    queue
        .audit_append(&uploaded_row(&newer, STRAVA, 6_000, "alreadySynced"))
        .expect("appends");

    // One Intervals.icu conflict-free queued ride: its row reads `queued` and
    // its own count.
    let waiting = RideId::new("ride-c").unwrap();
    queue
        .enqueue(&waiting, INTERVALS, 3_000, "fnv1a64:cccc")
        .expect("queues");

    let status = sync_status(sb_app::SyncStatusPorts {
        switches: &switches,
        queue: &queue,
        records: &records,
        secrets: &secrets,
        log: &log,
        links: &InMemoryClusterReplication::new(),
        trust: &InMemoryClusterTrust::new(),
    })
    .expect("status reads");
    let intervals = &status.destinations[0];
    assert_eq!(intervals.state, "queued");
    assert_eq!(intervals.queued_count, 1);
    assert_eq!(intervals.remote_id, None);
    assert_eq!(intervals.ride_id, None);

    let strava = &status.destinations[1];
    assert_eq!(strava.state, "synced");
    assert_eq!(
        strava.remote_id.as_deref(),
        Some("2847193642"),
        "the newest upload is the row's identity"
    );
    assert_eq!(strava.ride_id.as_deref(), Some("ride-b"));
    assert_eq!(strava.last_synced_at_epoch_ms, Some(6_000));
    assert_eq!(strava.queued_count, 0);

    // The primary view reads the Intervals.icu facts of the same pass.
    assert_eq!(status.state, "queued");
    assert_eq!(status.queued_count, 1);
    assert_eq!(status.last_synced_at_epoch_ms, None);
    assert_eq!(status.queue.len(), 1);
    assert_eq!(
        status.queue[0].state,
        SyncState::Queued.word(),
        "the queue row keeps the D-V4-9 word"
    );
}
