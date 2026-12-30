//! V17-5 (Operator finding 5, 2026-12-25; WKT-23, SYNC-07, SYNC-01, BE-62):
//! the ride's sync row on its summary — the destination's word for the ride.
//!
//! An old ride finished before Intervals.icu was set up has no stored upload
//! state. While the destination is unconfigured the row reads the
//! destination-level `notConfigured` (`Not configured`, dsn-07: a destination
//! that was never configured shows as not configured, never as an error);
//! once the destination is configured the row reads the ride's own word, from
//! the same derivation the History list uses (`projected_ride_sync_word`), so
//! an old ride never shows `Not configured` after the key was saved and the
//! two views of one ride never disagree.
//!
//! The doubles are the testkit's: `InMemorySyncSwitches`, `InMemorySyncQueue`,
//! `InMemorySyncCredentials`, `InMemorySecrets` and `InMemoryLog` — no
//! network, no adapter, no wall clock. The key is a placeholder, never a real
//! credential.

use sb_app::{CREDENTIAL_REFERENCE, ride_summary_sync_state, set_credential};
use sb_domain::{RideId, SyncState, projected_ride_sync_word};
use sb_ports::{Secret, SyncDestination, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort};
use sb_testkit::{
    InMemoryClusterReplication, InMemoryClusterTrust, InMemoryLog, InMemorySecrets,
    InMemorySyncCredentials, InMemorySyncQueue, InMemorySyncSwitches,
};

const DESTINATION: SyncDestination = SyncDestination::Intervals;
const PLACEHOLDER_KEY: &str = "test-key-not-real";
const RIDE: &str = "ride-1797444000000";
const QUEUED_AT_MS: i64 = 1_797_444_010_000;
const SAVED_AT_MS: i64 = 1_797_445_000_000;

/// The sync doubles of one ride's summary read.
struct Fixture {
    switches: InMemorySyncSwitches,
    queue: InMemorySyncQueue,
    records: InMemorySyncCredentials,
    secrets: InMemorySecrets,
    log: InMemoryLog,
    links: InMemoryClusterReplication,
    trust: InMemoryClusterTrust,
}

impl Fixture {
    fn new() -> Self {
        Self {
            switches: InMemorySyncSwitches::new(),
            queue: InMemorySyncQueue::new(),
            records: InMemorySyncCredentials::new(),
            secrets: InMemorySecrets::new(),
            log: InMemoryLog::default(),
            links: InMemoryClusterReplication::new(),
            trust: InMemoryClusterTrust::new(),
        }
    }

    /// Set up Intervals.icu: the key saved and the `ride upload` switch on.
    fn configured(mut self) -> Self {
        set_credential(
            &mut self.secrets,
            &mut self.records,
            &Secret::new(PLACEHOLDER_KEY),
            SAVED_AT_MS,
        )
        .expect("the key is saved");
        self.switches
            .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
            .expect("ride upload on");
        self
    }

    /// Switch `ride upload` off and leave the saved key in place.
    fn upload_off(mut self) -> Self {
        self.switches
            .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, false)
            .expect("ride upload off");
        self
    }

    /// Queue the ride, as the earlier-rides upload does: one queue row and
    /// the per-ride state row `queued`.
    fn enqueue(&mut self) {
        let ride = RideId::new(RIDE).unwrap();
        self.queue
            .enqueue(&ride, DESTINATION, QUEUED_AT_MS, "hash-0001")
            .expect("the ride is queued");
    }

    /// The stored per-ride state row of the ride, when one exists.
    fn stored_state(&self) -> Option<SyncState> {
        self.queue
            .ride_state(&RideId::new(RIDE).unwrap(), DESTINATION)
            .expect("the state row reads")
            .map(|record| record.state)
    }

    /// The summary row's state word for a ride whose stored state is `state`.
    fn summary_state(&self, state: Option<SyncState>) -> &'static str {
        ride_summary_sync_state(
            sb_app::SyncStatusPorts {
                switches: &self.switches,
                queue: &self.queue,
                records: &self.records,
                secrets: &self.secrets,
                log: &self.log,
                links: &self.links,
                trust: &self.trust,
            },
            state,
        )
        .expect("the ride's summary state reads")
    }
}

#[test]
fn an_unconfigured_destination_keeps_the_destination_word_not_configured() {
    let fixture = Fixture::new();
    // The old ride finished before any key was saved: no stored upload state.
    assert_eq!(fixture.summary_state(None), "notConfigured");
    assert_eq!(fixture.summary_state(None), sb_app::NOT_CONFIGURED_STATE);
}

#[test]
fn a_configured_destination_never_reads_not_configured_for_a_ride_without_an_upload_record() {
    let fixture = Fixture::new().configured();
    assert_eq!(
        fixture.secrets.references(),
        vec![CREDENTIAL_REFERENCE.to_string()],
        "the key is saved under the one reference"
    );

    let word = fixture.summary_state(None);
    assert_ne!(
        word, "notConfigured",
        "an old ride is not `Not configured` once the key is saved"
    );
    assert_eq!(
        word, "localOnly",
        "a ride with no stored upload state has never been queued"
    );
    // The History list's derivation for the same ride answers the same word.
    assert_eq!(
        word,
        projected_ride_sync_word(true, None).word(),
        "summary and History agree about the same ride"
    );
}

#[test]
fn a_ride_queued_after_the_earlier_rides_upload_reads_pending() {
    let mut fixture = Fixture::new().configured();
    fixture.enqueue();

    assert_eq!(fixture.stored_state(), Some(SyncState::Queued));
    assert_eq!(fixture.summary_state(fixture.stored_state()), "pending");
    assert_ne!(
        fixture.summary_state(fixture.stored_state()),
        "notConfigured"
    );
}

#[test]
fn a_ride_with_a_stored_state_keeps_its_ride_word() {
    let fixture = Fixture::new().configured();
    for (state, word) in [
        (SyncState::Queued, "pending"),
        (SyncState::Uploading, "pending"),
        (SyncState::Synced, "synced"),
        (SyncState::Conflict, "conflict"),
        (SyncState::Failed, "failed"),
    ] {
        assert_eq!(fixture.summary_state(Some(state)), word, "{state:?}");
        assert_eq!(
            fixture.summary_state(Some(state)),
            projected_ride_sync_word(true, Some(state)).word(),
            "{state:?} matches the History derivation"
        );
    }
}

#[test]
fn with_ride_upload_off_the_ride_stays_local_only_while_the_key_is_saved() {
    let mut fixture = Fixture::new().configured().upload_off();
    // The stored rows are kept (Q51 = a) but the ride projects `localOnly`.
    fixture.enqueue();
    assert_eq!(fixture.summary_state(fixture.stored_state()), "localOnly");
    assert_eq!(fixture.summary_state(Some(SyncState::Synced)), "localOnly");
    assert_ne!(
        fixture.summary_state(Some(SyncState::Synced)),
        "notConfigured"
    );
}
