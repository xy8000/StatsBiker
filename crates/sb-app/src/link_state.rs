//! The cluster link ownership use cases (CLU-20, CLU-21, SYNC-15, SYNC-16,
//! PLT-05; `docs/planning/cluster-sync-plan.md` §10.5–§10.8).
//!
//! One destination's credential is held by exactly one device — the link
//! record names it (`cluster_link_state`, `entity_kind = 'link'`). This module
//! is the use-case layer over that record:
//!
//! * [`link_view`] — what the sync screen reads per destination: the owner
//!   device (id and name), whether the link points at a paired peer of this
//!   device (`Connected through cluster`), whether this device owns it and
//!   whether it may therefore offer `Connect on this device` (plan §10.3).
//! * [`link_owner_or_refuse`] — the gate before every request to a destination
//!   (plan §10.6 point 3, §10.7): the record must name this device **and** the
//!   credential record must exist. A refusal means: no request, the runner of
//!   that destination ends.
//! * [`reconcile_link_ownership`] — the start-up reconcile (plan §10.6 point 4,
//!   §10.8): the pre-cluster credential is seeded as this device's own link
//!   record first, then every destination whose link names another device or
//!   nobody is released — keystore key first, then the credential row, then
//!   the queue rows. Idempotent; the path for the offline takeover, the
//!   crash between commit and key deletion and the restored backup copy.
//!
//! Nothing here names an adapter or a secret value: the store and the
//! keystore are ports.

use sb_ports::{
    ClusterReplicationStorePort, ClusterTrustStorePort, LinkRecord, PortError, SecretPort,
    SyncCredentialsPort, SyncDestination, credential_reference,
};

use crate::error::AppError;

/// The link state of one destination as the sync screen reads it (plan §10.3,
/// `SyncLinkDto`): the owner device the link record names, whether that is a
/// paired peer of this device, whether this device owns the link and whether
/// it may offer `Connect on this device`.
///
/// `owner_device_id` and `owner_device_name` are both `None` while no record
/// exists or the record is unowned (`disconnect` wrote that payload).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncLinkView {
    /// The owner device id the record names; `None` while unowned.
    pub owner_device_id: Option<String>,
    /// The owner device name the record names; `None` while unowned.
    pub owner_device_name: Option<String>,
    /// The record names a **paired** peer of this device that is not this
    /// device — `Connected through cluster · <Device name>`.
    pub connected_through_cluster: bool,
    /// The record names this device: it holds the key and runs the requests.
    pub owned_here: bool,
    /// This device may take the link over (`!ownedHere`): `Connect on this
    /// device`.
    pub can_connect_here: bool,
}

impl SyncLinkView {
    /// No link record (or an unowned one): nothing is connected through the
    /// cluster and this device may connect.
    pub fn unowned() -> Self {
        Self {
            owner_device_id: None,
            owner_device_name: None,
            connected_through_cluster: false,
            owned_here: false,
            can_connect_here: true,
        }
    }
}

/// The link state of `destination` as the screen sees it (plan §10.3).
///
/// A record that names this device is `ownedHere` and offers no
/// `Connect on this device`; one that names a paired peer of this device is
/// `connectedThroughCluster`; one that names a device this store does not pair
/// with is named by id and name but reads neither — the trust list, not the
/// link record, decides what this device may talk to (CLU-22, PLT-08).
pub fn link_view(
    destination: SyncDestination,
    links: &dyn ClusterReplicationStorePort,
    trust: &dyn ClusterTrustStorePort,
) -> Result<SyncLinkView, AppError> {
    let record = links.link_record(destination.word())?;
    link_view_of(record.as_ref(), trust)
}

/// [`link_view`] over an already read record.
fn link_view_of(
    record: Option<&LinkRecord>,
    trust: &dyn ClusterTrustStorePort,
) -> Result<SyncLinkView, AppError> {
    let Some(record) = record else {
        return Ok(SyncLinkView::unowned());
    };
    let own = trust.self_identity()?.map(|device| device.id);
    let owner = record.owner_device_id.as_deref();
    let owned_here = owner.is_some() && owner == own.as_deref();
    let connected_through_cluster = match owner {
        Some(owner) if !owned_here => trust.peers()?.iter().any(|peer| peer.device_id == owner),
        _ => false,
    };
    Ok(SyncLinkView {
        owner_device_id: record.owner_device_id.clone(),
        owner_device_name: record.owner_device_name.clone(),
        connected_through_cluster,
        owned_here,
        can_connect_here: !owned_here,
    })
}

/// The gate before every request to `destination` (plan §10.6 point 3,
/// §10.7): may this device talk to the destination right now?
///
/// A store that never joined a cluster (`own_device_id` is `None`) holds no
/// link record at all — the pre-cluster rule stands and this device may talk
/// to the destination. In a cluster the stored link record must name this
/// device **and** the destination's credential record must exist: an owner
/// without its credential record sends nothing, and a record naming another
/// device (or nobody) sends nothing either — the call answers `false` and the
/// caller makes zero requests and ends that destination's runner.
pub fn link_owner_or_refuse(
    destination: SyncDestination,
    own_device_id: Option<&str>,
    links: &dyn ClusterReplicationStorePort,
    records: &dyn SyncCredentialsPort,
) -> Result<bool, AppError> {
    let Some(own) = own_device_id else {
        return Ok(true);
    };
    let owned = links
        .link_record(destination.word())?
        .is_some_and(|record| record.owned_by(own));
    if !owned {
        return Ok(false);
    }
    Ok(records.credential_record(destination)?.is_some())
}

/// What one [`reconcile_link_ownership`] run did (plan §10.6 point 4, §10.8).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkReconcileReport {
    /// The meta rows the seed stamped — the pre-cluster records, and the link
    /// record of every stored `saved` credential (plan §10.4).
    pub seeded: u32,
    /// The destinations released in this run: the keystore entry was deleted
    /// and the credential and queue rows were cleared. The release is
    /// idempotent, so a destination that held nothing is listed too.
    pub released: Vec<String>,
}

/// The start-up reconcile of the link ownership (plan §10.6 point 4, §10.8),
/// run once per start after the device identity exists and before the sync
/// runner's first tick, and after every applied `link` record.
///
/// **Seed first (plan §10.4):** a store that saved a credential before this
/// slice carries no link record yet; the seed writes the record naming this
/// device as the owner — the pre-cluster uploader is the first owner — so an
/// upgrade never drops the athlete's key.
///
/// **Then release** every destination whose link record does not name
/// `own_device_id` (another device, unowned, or no record at all — the
/// restored backup copy of §10.8) while a credential row or a keystore entry
/// still exists: the keystore entry is deleted **first**
/// (`SecretPort::delete`, idempotent, a missing keystore counts as no stored
/// key), then the credential row and the queue rows
/// (`ClusterReplicationStorePort::release_link_destination`). A keystore that
/// is available and refuses the delete aborts the reconcile loudly — never a
/// silent "carry on" (plan §10.6 point 2). Every ride, `ride_sync_state` row,
/// audit row and setting stays.
pub fn reconcile_link_ownership(
    own_device_id: &str,
    store: &mut dyn ClusterReplicationStorePort,
    secrets: &mut dyn SecretPort,
) -> Result<LinkReconcileReport, AppError> {
    let seeded = store.seed_missing_meta(own_device_id)?;
    let with_rows = store.links_to_release(own_device_id)?;
    let mut released = Vec::new();
    for destination in SyncDestination::EVERY {
        let owned = store
            .link_record(destination.word())?
            .is_some_and(|record| record.owned_by(own_device_id));
        if owned {
            continue;
        }
        let reference = credential_reference(destination.word());
        let has_key = match secrets.read(&reference) {
            Ok(Some(_)) => true,
            Ok(None) => false,
            // No keystore on this build: no key is stored there and none can
            // be deleted; the database half still clears (Q41 = a, the same
            // rule `disconnect` follows).
            Err(PortError::SecretUnavailable) => false,
            Err(error) => return Err(AppError::Port(error)),
        };
        let has_row = with_rows.iter().any(|word| word == destination.word());
        if !has_key && !has_row {
            continue;
        }
        // Plan §10.6 point 4: key first, then the credential row, then the
        // queue rows.
        if has_key {
            match secrets.delete(&reference) {
                Ok(()) => {}
                Err(PortError::SecretUnavailable) => {}
                Err(error) => return Err(AppError::Port(error)),
            }
        }
        store.release_link_destination(destination.word())?;
        released.push(destination.word().to_string());
    }
    Ok(LinkReconcileReport { seeded, released })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{ClusterPlatform, ClusterTransportKind, ThisDevice, TrustedPeer};
    use sb_testkit::{InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets};

    fn device(id: &str, name: &str) -> ThisDevice {
        ThisDevice {
            id: id.to_string(),
            short_id: id.chars().rev().take(4).collect(),
            name: name.to_string(),
            platform: ClusterPlatform::Laptop,
            transport: ClusterTransportKind::Unknown,
        }
    }

    fn peer(id: &str, name: &str) -> TrustedPeer {
        TrustedPeer {
            device_id: id.to_string(),
            name: name.to_string(),
            platform: ClusterPlatform::Laptop,
            cert_fingerprint: "aa".repeat(32),
            cert_pem: "-----BEGIN CERTIFICATE-----".to_string(),
            paired_at_ms: 1,
        }
    }

    const OWN: &str = "9c1f0b2c3d4e5f60718293a4b5c6d8f3";
    const OTHER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn a_link_record_naming_a_paired_peer_reads_connected_through_cluster() {
        let links = InMemoryClusterReplication::new();
        let mut trust = InMemoryClusterTrust::new();
        trust.save_self_identity(&device(OWN, "Laptop")).unwrap();
        trust.upsert_paired(&peer(OTHER, "Pixel")).unwrap();
        links.put_link_record(&LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some(OTHER.to_string()),
            owner_device_name: Some("Pixel".to_string()),
            taken_at_ms: 5,
        });
        let view = link_view(SyncDestination::Intervals, &links, &trust).unwrap();
        assert_eq!(view.owner_device_id.as_deref(), Some(OTHER));
        assert_eq!(view.owner_device_name.as_deref(), Some("Pixel"));
        assert!(view.connected_through_cluster);
        assert!(!view.owned_here);
        assert!(view.can_connect_here);
        // A record naming this device is owned here and offers no connect.
        links.put_link_record(&LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some(OWN.to_string()),
            owner_device_name: Some("Laptop".to_string()),
            taken_at_ms: 6,
        });
        let view = link_view(SyncDestination::Intervals, &links, &trust).unwrap();
        assert!(view.owned_here);
        assert!(!view.connected_through_cluster);
        assert!(!view.can_connect_here);
        // No record at all, and an unowned record: nothing connected, connect
        // offered.
        let empty = link_view(SyncDestination::Strava, &links, &trust).unwrap();
        assert_eq!(empty, SyncLinkView::unowned());
        assert!(empty.owner_device_id.is_none());
        assert!(empty.can_connect_here);
        links.put_link_record(&LinkRecord {
            destination: "strava".to_string(),
            owner_device_id: None,
            owner_device_name: None,
            taken_at_ms: 7,
        });
        let unowned = link_view(SyncDestination::Strava, &links, &trust).unwrap();
        assert_eq!(unowned, SyncLinkView::unowned());
    }

    #[test]
    fn a_record_naming_a_device_that_is_not_paired_is_not_connected_through_the_cluster() {
        let links = InMemoryClusterReplication::new();
        let mut trust = InMemoryClusterTrust::new();
        trust.save_self_identity(&device(OWN, "Laptop")).unwrap();
        links.put_link_record(&LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some(OTHER.to_string()),
            owner_device_name: Some("Stranger".to_string()),
            taken_at_ms: 5,
        });
        let view = link_view(SyncDestination::Intervals, &links, &trust).unwrap();
        assert_eq!(view.owner_device_id.as_deref(), Some(OTHER));
        assert!(!view.connected_through_cluster);
        assert!(!view.owned_here);
        assert!(view.can_connect_here);
        // A store with no identity yet: the record names a device that is not
        // this one — not owned here, not connected through the cluster.
        let fresh = InMemoryClusterTrust::new();
        let view = link_view(SyncDestination::Intervals, &links, &fresh).unwrap();
        assert!(!view.owned_here);
        assert!(!view.connected_through_cluster);
        assert!(view.can_connect_here);
    }

    #[test]
    fn the_gate_lets_an_unclustered_store_through_and_refuses_a_foreign_or_missing_record() {
        let links = InMemoryClusterReplication::new();
        let mut records = sb_testkit::InMemorySyncCredentials::new();
        // No cluster identity at all: the pre-cluster rule — allowed.
        assert!(link_owner_or_refuse(SyncDestination::Intervals, None, &links, &records).unwrap());
        // A cluster identity, no link record: refused.
        assert!(
            !link_owner_or_refuse(SyncDestination::Intervals, Some(OWN), &links, &records).unwrap()
        );
        // A record naming another device: refused even with a credential row.
        links.put_link_record(&LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some(OTHER.to_string()),
            owner_device_name: Some("Pixel".to_string()),
            taken_at_ms: 5,
        });
        records
            .save_credential_record(
                SyncDestination::Intervals,
                "statsbiker.sync.intervals",
                "7f2a",
                10,
            )
            .unwrap();
        assert!(
            !link_owner_or_refuse(SyncDestination::Intervals, Some(OWN), &links, &records).unwrap()
        );
        // A record naming this device but no credential row: refused.
        links.put_link_record(&LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some(OWN.to_string()),
            owner_device_name: Some("Laptop".to_string()),
            taken_at_ms: 6,
        });
        let empty = sb_testkit::InMemorySyncCredentials::new();
        assert!(
            !link_owner_or_refuse(SyncDestination::Intervals, Some(OWN), &links, &empty).unwrap()
        );
        // Owner record **and** credential row: allowed.
        assert!(
            link_owner_or_refuse(SyncDestination::Intervals, Some(OWN), &links, &records).unwrap()
        );
    }

    #[test]
    fn reconcile_seeds_the_own_link_first_and_releases_a_foreign_one_key_first() {
        let mut store = InMemoryClusterReplication::new();
        let mut secrets = InMemorySecrets::new();
        secrets
            .store(
                "statsbiker.sync.intervals",
                &sb_ports::Secret::new("test-key-not-real"),
            )
            .unwrap();
        store.set_credential_row("intervals");
        // A store with the credential but no link record yet: the seed writes
        // this device's own link record, so nothing is released.
        let report = reconcile_link_ownership(OWN, &mut store, &mut secrets).unwrap();
        assert!(report.seeded >= 1, "the own link record is seeded");
        assert!(!report.released.contains(&"intervals".to_string()));
        assert!(secrets.deletions().is_empty());
        assert_eq!(
            store
                .link_record("intervals")
                .unwrap()
                .unwrap()
                .owner_device_id,
            Some(OWN.to_string())
        );
        // A record naming another device: the key is deleted before the row
        // and the queue row go.
        store.put_link_record(&LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some(OTHER.to_string()),
            owner_device_name: Some("Pixel".to_string()),
            taken_at_ms: 5,
        });
        store.set_queue_row("intervals");
        let report = reconcile_link_ownership(OWN, &mut store, &mut secrets).unwrap();
        assert_eq!(report.released, vec!["intervals".to_string()]);
        assert_eq!(
            secrets.deletions(),
            vec!["statsbiker.sync.intervals".to_string()],
            "the key is deleted before the credential row"
        );
        assert!(!store.has_credential_row("intervals"));
        assert!(!store.has_queue_row("intervals"));
        assert!(
            !secrets
                .references()
                .contains(&"statsbiker.sync.intervals".to_string())
        );
        // Idempotent: a second run finds nothing left to release.
        let again = reconcile_link_ownership(OWN, &mut store, &mut secrets).unwrap();
        assert_eq!(again.seeded, 0);
        assert!(again.released.is_empty());
        assert_eq!(
            secrets.deletions(),
            vec!["statsbiker.sync.intervals".to_string()],
            "no second delete: the key was already gone"
        );
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Read {
        /// The one Intervals key is stored; the other destinations hold none.
        Key,
        None,
        /// No keystore at all.
        Unavailable,
        Broken,
    }

    #[derive(Clone, Copy)]
    enum Delete {
        Ok,
        /// No keystore at all: nothing to delete.
        Unavailable,
        Broken,
    }

    struct TestKeystore {
        read: Read,
        delete: Delete,
    }

    impl TestKeystore {
        fn new(read: Read, delete: Delete) -> Self {
            Self { read, delete }
        }
    }

    impl SecretPort for TestKeystore {
        fn availability(&self) -> sb_ports::KeystoreAvailability {
            sb_ports::KeystoreAvailability::Available
        }
        fn store(&mut self, _reference: &str, _secret: &sb_ports::Secret) -> Result<(), PortError> {
            Ok(())
        }
        fn read(&self, reference: &str) -> Result<Option<sb_ports::Secret>, PortError> {
            match self.read {
                Read::Key => Ok((reference == "statsbiker.sync.intervals")
                    .then(|| sb_ports::Secret::new(reference))),
                Read::None => Ok(None),
                Read::Unavailable => Err(PortError::SecretUnavailable),
                Read::Broken => Err(PortError::Store("the keystore is unreadable".to_string())),
            }
        }
        fn delete(&mut self, _reference: &str) -> Result<(), PortError> {
            match self.delete {
                Delete::Ok => Ok(()),
                Delete::Unavailable => Err(PortError::SecretUnavailable),
                Delete::Broken => Err(PortError::Store(
                    "the keystore refused the delete".to_string(),
                )),
            }
        }
    }

    fn store_with_foreign_intervals() -> InMemoryClusterReplication {
        let store = InMemoryClusterReplication::new();
        store.set_credential_row("intervals");
        store.put_link_record(&LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some(OTHER.to_string()),
            owner_device_name: Some("Pixel".to_string()),
            taken_at_ms: 5,
        });
        store
    }

    #[test]
    fn a_refused_keystore_delete_aborts_the_reconcile_loudly() {
        // `SecretUnavailable` on the read and on the delete: no keystore, no
        // stored key — the release still clears the database half.
        let mut store = store_with_foreign_intervals();
        let mut secrets = TestKeystore::new(Read::Unavailable, Delete::Broken);
        let report = reconcile_link_ownership(OWN, &mut store, &mut secrets).unwrap();
        assert_eq!(report.released, vec!["intervals".to_string()]);
        assert!(!store.has_credential_row("intervals"));

        // A keystore that is there and refuses: loud, and the row stays.
        let mut store = store_with_foreign_intervals();
        let mut secrets = TestKeystore::new(Read::Key, Delete::Unavailable);
        let report = reconcile_link_ownership(OWN, &mut store, &mut secrets).unwrap();
        assert_eq!(report.released, vec!["intervals".to_string()]);
        assert!(!store.has_credential_row("intervals"));

        let mut store = store_with_foreign_intervals();
        let mut secrets = TestKeystore::new(Read::Key, Delete::Broken);
        let error = reconcile_link_ownership(OWN, &mut store, &mut secrets).unwrap_err();
        assert!(error.to_string().contains("refused the delete"), "{error}");
        // The row is still there: never a silent "carry on".
        assert!(store.has_credential_row("intervals"));
    }

    #[test]
    fn a_store_with_nothing_stored_releases_nothing() {
        // A store with a cluster identity and no credential, no key and no
        // link record: the reconcile seeds nothing and releases nothing.
        let mut store = InMemoryClusterReplication::new();
        let mut secrets = InMemorySecrets::new();
        let report = reconcile_link_ownership(OWN, &mut store, &mut secrets).unwrap();
        assert_eq!(report.seeded, 0);
        assert!(report.released.is_empty());
        assert!(secrets.deletions().is_empty());
        // A keystore that cannot be read is loud, never a silent release.
        let error = reconcile_link_ownership(
            OWN,
            &mut store,
            &mut TestKeystore::new(Read::Broken, Delete::Ok),
        )
        .unwrap_err();
        assert!(error.to_string().contains("unreadable"), "{error}");
        // A keystore that holds nothing: nothing to release either.
        let report = reconcile_link_ownership(
            OWN,
            &mut store,
            &mut TestKeystore::new(Read::None, Delete::Ok),
        )
        .unwrap();
        assert!(report.released.is_empty());
        // The double's own trait surface answers the way the real keystore does.
        let mut keystore = TestKeystore::new(Read::None, Delete::Ok);
        assert_eq!(
            keystore.availability(),
            sb_ports::KeystoreAvailability::Available
        );
        keystore
            .store(
                "statsbiker.sync.intervals",
                &sb_ports::Secret::new("test-key-not-real"),
            )
            .unwrap();
        keystore
            .delete("statsbiker.sync.intervals")
            .expect("Delete::Ok answers");
    }
}
