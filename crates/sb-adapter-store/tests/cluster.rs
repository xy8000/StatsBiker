//! Proves the SQLite cluster trust store (Cluster-Sync-MVP, CLU-02, CLU-22,
//! plan §5.4) against a real database file: migration 35 on a fresh store and
//! on a store at 34, `CURRENT_SCHEMA_VERSION == 35`, the one-row identity with
//! its certificate, the paired and refused rows across a reopen, the state
//! switch that keeps the certificate, no duplicates, the CHECK constraints and
//! loud corrupt-data errors.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{CURRENT_SCHEMA_VERSION, DATABASE_FILE_NAME, SqliteStore};
use sb_ports::{
    ClusterPlatform, ClusterTransportKind, ClusterTrustStorePort, PortError, RefusalReason,
    RefusedPeer, ThisDevice, TrustedPeer,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-cluster-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn db_path(dir: &TempDir) -> PathBuf {
    dir.0.join(DATABASE_FILE_NAME)
}

fn identity() -> ThisDevice {
    ThisDevice {
        id: "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c".to_string(),
        short_id: "8f3c".to_string(),
        name: "LP-XPS 15".to_string(),
        platform: ClusterPlatform::Laptop,
        transport: ClusterTransportKind::Wired,
    }
}

fn paired(device_id: &str, name: &str, paired_at_ms: i64) -> TrustedPeer {
    TrustedPeer {
        device_id: device_id.to_string(),
        name: name.to_string(),
        platform: ClusterPlatform::Phone,
        cert_fingerprint: "ab".repeat(32),
        cert_pem: "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n".to_string(),
        paired_at_ms,
    }
}

fn refused(device_id: &str, name: &str, asked_at_ms: i64, reason: RefusalReason) -> RefusedPeer {
    RefusedPeer {
        device_id: device_id.to_string(),
        name: name.to_string(),
        platform: ClusterPlatform::Laptop,
        asked_at_ms,
        reason,
    }
}

#[test]
fn migration_35_applies_on_a_fresh_store_and_on_a_store_at_34() {
    let dir = TempDir::new("mig35");
    let path = db_path(&dir);
    let store = SqliteStore::open(&path).unwrap();
    assert_eq!(CURRENT_SCHEMA_VERSION, 40);
    assert_eq!(store.self_identity().unwrap(), None);
    assert_eq!(store.certificate().unwrap(), None);
    assert!(store.peers().unwrap().is_empty());
    assert!(store.refused().unwrap().is_empty());
    drop(store);

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40, "migration 35 is recorded in user_version");
    // Rewind to a store at 34: the migration-35 tables and the migration-38
    // link state are gone.
    raw.execute_batch("DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self;")
        .unwrap();
    raw.pragma_update(None, "user_version", 34).unwrap();
    drop(raw);

    let store = SqliteStore::open(&path).unwrap();
    let version: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40, "the store migrated from 34 to 40");
    assert_eq!(store.self_identity().unwrap(), None);
}

#[test]
fn the_identity_and_certificate_persist_across_a_reopen_and_stay_a_singleton() {
    let dir = TempDir::new("identity");
    let path = db_path(&dir);
    let pem = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    let fingerprint = "cd".repeat(32);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.save_self_identity(&identity()).unwrap();
        assert_eq!(store.certificate().unwrap(), None, "no cert saved yet");
        store.save_certificate(pem, &fingerprint).unwrap();
        // A second save updates the fields in place: still one row, the
        // certificate stays.
        store
            .save_self_identity(&ThisDevice {
                name: "LP-XPS 15 (renamed)".to_string(),
                ..identity()
            })
            .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let loaded = store.self_identity().unwrap().expect("identity survives");
    assert_eq!(loaded.id, identity().id);
    assert_eq!(loaded.short_id, "8f3c");
    assert_eq!(loaded.name, "LP-XPS 15 (renamed)");
    assert_eq!(loaded.platform, ClusterPlatform::Laptop);
    assert_eq!(loaded.transport, ClusterTransportKind::Unknown);
    assert_eq!(
        store.certificate().unwrap(),
        Some((pem.to_string(), fingerprint))
    );
    let rows: i64 = Connection::open(&path)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM cluster_self", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 1, "the identity is a one-row singleton");
    let raw_has_key: i64 = Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('cluster_self') \
             WHERE name LIKE '%key%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(raw_has_key, 0, "no private key column in the store");
}

#[test]
fn paired_rows_round_trip_persist_across_reopen_and_never_duplicate() {
    let dir = TempDir::new("paired");
    let path = db_path(&dir);
    let first = paired("a41f2a3b4c5d6e7f8091a2b3c4d5e9a41", "Pixel 8", 1_000);
    let second = paired("b2c3d4e5f60718293a4b5c6d7e8f9a0b", "ThinkPad", 2_000);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.upsert_paired(&first).unwrap();
        store.upsert_paired(&second).unwrap();
        // The same device pairs again: the row updates, it does not duplicate.
        store
            .upsert_paired(&TrustedPeer {
                name: "Pixel 8 Pro".to_string(),
                paired_at_ms: 3_000,
                ..first.clone()
            })
            .unwrap();
    }
    let mut store = SqliteStore::open(&path).unwrap();
    let peers = store.peers().unwrap();
    assert_eq!(peers.len(), 2);
    assert_eq!(peers[0].device_id, second.device_id);
    assert_eq!(peers[1].device_id, first.device_id);
    assert_eq!(peers[1].name, "Pixel 8 Pro");
    assert_eq!(peers[1].paired_at_ms, 3_000);
    let rows: i64 = Connection::open(&path)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM cluster_peers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 2);

    // Unpair removes the trust row; the other peer stays.
    store.remove_peer(&first.device_id).unwrap();
    assert_eq!(store.peers().unwrap().len(), 1);
    assert_eq!(store.peers().unwrap()[0].device_id, second.device_id);
    // Removing an unknown device is a no-op.
    store.remove_peer("unknown").unwrap();
    assert_eq!(store.peers().unwrap().len(), 1);
}

#[test]
fn a_refused_row_on_a_paired_peer_never_demotes_the_pairing() {
    let dir = TempDir::new("refused");
    let path = db_path(&dir);
    let peer = paired("a41f2a3b4c5d6e7f8091a2b3c4d5e9a41", "Pixel 8", 1_000);
    let mut store = SqliteStore::open(&path).unwrap();
    store.upsert_paired(&peer).unwrap();
    store
        .upsert_refused(&refused(
            &peer.device_id,
            "Pixel 8",
            5_000,
            RefusalReason::NotInTrustList,
        ))
        .unwrap();
    // CLU-02 (issue 544): the pairing keeps its row, certificate and pin; the
    // refusal is carried beside the pairing, never as a demoted state.
    let peers = store.peers().unwrap();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].cert_fingerprint, peer.cert_fingerprint);
    assert_eq!(peers[0].cert_pem, peer.cert_pem);
    assert!(store.refused().unwrap().is_empty());
    let (pem, fingerprint, state, asked_at_ms): (
        Option<String>,
        Option<String>,
        String,
        Option<i64>,
    ) = Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT cert_pem, cert_fingerprint, state, asked_at_ms \
             FROM cluster_peers WHERE device_id = ?1",
            [&peer.device_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(pem.as_deref(), Some(peer.cert_pem.as_str()));
    assert_eq!(fingerprint.as_deref(), Some(peer.cert_fingerprint.as_str()));
    assert_eq!(state, "paired");
    assert_eq!(asked_at_ms, None);

    // The paired row persists across a reopen.
    drop(store);
    let mut store = SqliteStore::open(&path).unwrap();
    assert_eq!(store.peers().unwrap().len(), 1);
    assert!(store.refused().unwrap().is_empty());

    // Pairing again rewrites the certificate.
    let renewed = TrustedPeer {
        cert_fingerprint: "ef".repeat(32),
        cert_pem: "-----BEGIN CERTIFICATE-----\nBBBB\n-----END CERTIFICATE-----\n".to_string(),
        paired_at_ms: 9_000,
        ..peer
    };
    store.upsert_paired(&renewed).unwrap();
    assert!(store.refused().unwrap().is_empty());
    let peers = store.peers().unwrap();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].cert_fingerprint, "ef".repeat(32));
}

#[test]
fn the_ten_attempt_refusal_reason_persists_as_code_cancelled() {
    let dir = TempDir::new("cancelled");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    store
        .upsert_refused(&refused(
            "a41f",
            "Pixel 8",
            7_000,
            RefusalReason::CodeCancelled,
        ))
        .unwrap();
    drop(store);
    let store = SqliteStore::open(&path).unwrap();
    let rows = store.refused().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].reason, RefusalReason::CodeCancelled);
    // Every refusal word round-trips.
    drop(store);
    let mut store = SqliteStore::open(&path).unwrap();
    for reason in RefusalReason::ALL {
        store
            .upsert_refused(&refused("device-x", "Peer", 1_000, reason))
            .unwrap();
        assert_eq!(store.refused().unwrap()[0].reason, reason);
    }
}

#[test]
fn invalid_inputs_are_loud_store_errors_and_the_schema_check_constraints_hold() {
    let dir = TempDir::new("checks");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    assert!(matches!(
        store.save_self_identity(&ThisDevice {
            name: "   ".to_string(),
            ..identity()
        }),
        Err(PortError::Store(_))
    ));
    assert!(matches!(
        store.save_certificate("", "ab"),
        Err(PortError::Store(_))
    ));
    assert!(matches!(
        store.upsert_paired(&TrustedPeer {
            cert_fingerprint: String::new(),
            ..paired("a41f", "Pixel 8", 1_000)
        }),
        Err(PortError::Store(_))
    ));
    // A certificate cannot be saved before the identity row exists.
    assert!(store.save_certificate("PEM", "fp").is_err());
    store.save_self_identity(&identity()).unwrap();

    // Raw SQL violates the CHECK constraints: bad platform, bad state, bad
    // refused reason, a refused row without a reason.
    let raw = Connection::open(&path).unwrap();
    assert!(
        raw.execute(
            "INSERT INTO cluster_self (id, device_id, short_id, name, platform, cert_pem, fingerprint, created_at_ms) \
             VALUES (2, 'x', 'x', 'x', 'tv', 'pem', 'fp', 1)",
            [],
        )
        .is_err(),
        "a second identity row and an unknown platform are refused"
    );
    assert!(
        raw.execute(
            "INSERT INTO cluster_peers (device_id, short_id, name, platform, state) \
             VALUES ('d1', 'd1', 'n', 'laptop', 'maybe')",
            [],
        )
        .is_err(),
        "an unknown state is refused"
    );
    assert!(
        raw.execute(
            "INSERT INTO cluster_peers (device_id, short_id, name, platform, state, asked_at_ms, refused_reason) \
             VALUES ('d2', 'd2', 'n', 'laptop', 'refused', 1, 'nope')",
            [],
        )
        .is_err(),
        "an unknown refused reason is refused"
    );
    assert!(
        raw.execute(
            "INSERT INTO cluster_peers (device_id, short_id, name, platform, state) \
             VALUES ('d3', 'd3', 'n', 'laptop', 'refused')",
            [],
        )
        .is_err(),
        "a refused row needs a reason"
    );
    drop(raw);
}

#[test]
fn a_corrupt_refused_reason_is_a_loud_read_error_not_a_silent_default() {
    let dir = TempDir::new("corrupt");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    store
        .upsert_refused(&refused(
            "a41f",
            "Pixel 8",
            1_000,
            RefusalReason::CodeExpired,
        ))
        .unwrap();
    store
        .upsert_paired(&paired("b2c3", "ThinkPad", 2_000))
        .unwrap();
    drop(store);
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    raw.execute(
        "UPDATE cluster_peers SET refused_reason = 'nonsense' WHERE device_id = 'a41f'",
        [],
    )
    .unwrap();
    drop(raw);
    let store = SqliteStore::open(&path).unwrap();
    let error = store
        .refused()
        .expect_err("a corrupt reason is a loud error");
    assert!(matches!(error, PortError::Store(_)), "{error:?}");
    assert!(error.to_string().contains("refused_reason"), "{error}");

    // A paired row without its pinned certificate and a corrupt identity
    // platform are loud read errors too.
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    raw.execute(
        "UPDATE cluster_peers SET cert_pem = NULL, cert_fingerprint = NULL WHERE device_id = 'b2c3'",
        [],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO cluster_self (id, device_id, short_id, name, platform, cert_pem, fingerprint, created_at_ms) \
         VALUES (1, 'id', 'id', 'LP', 'tv', 'pem', 'fp', 1)",
        [],
    )
    .unwrap();
    drop(raw);
    let store = SqliteStore::open(&path).unwrap();
    let error = store
        .peers()
        .expect_err("a paired row without a pin is loud");
    assert!(error.to_string().contains("cert_pem"), "{error}");
    let error = store
        .self_identity()
        .expect_err("a corrupt platform is loud");
    assert!(error.to_string().contains("platform"), "{error}");
}

#[test]
fn empty_inputs_a_missing_identity_and_every_corrupt_column_are_loud_errors() {
    let dir = TempDir::new("loud");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    // A certificate without an identity row.
    let error = store
        .save_certificate("pem", "fp")
        .expect_err("no identity row yet");
    assert!(error.to_string().contains("save the identity"), "{error}");
    // Blank identity fields are refused; a blank short id is derived.
    let base_device = ThisDevice {
        id: "abcd".to_string(),
        short_id: "cd".to_string(),
        name: "LP".to_string(),
        platform: ClusterPlatform::Laptop,
        transport: ClusterTransportKind::Unknown,
    };
    let mut blank_id = base_device.clone();
    blank_id.id = "  ".to_string();
    assert!(store.save_self_identity(&blank_id).is_err());
    let mut blank_name = base_device.clone();
    blank_name.name = "   ".to_string();
    assert!(store.save_self_identity(&blank_name).is_err());
    let mut derived = base_device.clone();
    derived.short_id = String::new();
    store.save_self_identity(&derived).unwrap();
    assert_eq!(store.self_identity().unwrap().unwrap().short_id, "abcd");
    assert!(store.save_certificate(" ", "fp").is_err());
    assert!(store.save_certificate("pem", " ").is_err());
    // Blank peer inputs are refused on both upserts.
    let peer = paired("b2c3", "ThinkPad", 1_000);
    let peer_mutations: [fn(&mut TrustedPeer); 4] = [
        |p| p.device_id = " ".to_string(),
        |p| p.name = " ".to_string(),
        |p| p.cert_pem = " ".to_string(),
        |p| p.cert_fingerprint = " ".to_string(),
    ];
    for mutate in peer_mutations {
        let mut peer = peer.clone();
        mutate(&mut peer);
        assert!(store.upsert_paired(&peer).is_err());
    }
    let refused_row = refused("a41f", "Pixel 8", 1_000, RefusalReason::CodeExpired);
    let refused_mutations: [fn(&mut RefusedPeer); 2] = [
        |r| r.device_id = " ".to_string(),
        |r| r.name = " ".to_string(),
    ];
    for mutate in refused_mutations {
        let mut row = refused_row.clone();
        mutate(&mut row);
        assert!(store.upsert_refused(&row).is_err());
    }
    drop(store);

    // Every corrupt identity column is loud.
    for column in ["device_id", "short_id", "name"] {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            &format!("UPDATE cluster_self SET {column} = '' WHERE id = 1"),
            [],
        )
        .unwrap();
        let store = SqliteStore::open(&path).unwrap();
        assert!(store.self_identity().is_err(), "{column}");
        assert!(
            store
                .self_identity()
                .unwrap_err()
                .to_string()
                .contains(column),
            "{column}"
        );
        drop(raw);
        // Restore a valid identity for the next column.
        let mut store = SqliteStore::open(&path).unwrap();
        store.save_self_identity(&base_device).unwrap();
    }

    // Every corrupt paired row is loud: platform, fingerprint, paired_at_ms.
    let mut store = SqliteStore::open(&path).unwrap();
    store
        .upsert_paired(&paired("b2c3", "ThinkPad", 2_000))
        .unwrap();
    drop(store);
    for (column, value, needle) in [
        ("platform", "'tv'", "platform"),
        ("cert_fingerprint", "''", "cert_fingerprint"),
        ("paired_at_ms", "NULL", "paired_at_ms"),
    ] {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            &format!("UPDATE cluster_peers SET {column} = {value} WHERE device_id = 'b2c3'"),
            [],
        )
        .unwrap();
        drop(raw);
        let store = SqliteStore::open(&path).unwrap();
        let error = store.peers().expect_err("a corrupt paired row is loud");
        assert!(error.to_string().contains(needle), "{error}");
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .upsert_paired(&paired("b2c3", "ThinkPad", 2_000))
            .unwrap();
    }

    // Every corrupt refused row is loud: platform, reason, asked_at_ms.
    let mut store = SqliteStore::open(&path).unwrap();
    store
        .upsert_refused(&refused(
            "a41f",
            "Pixel 8",
            3_000,
            RefusalReason::DataVersion,
        ))
        .unwrap();
    drop(store);
    for (column, value, needle) in [
        ("platform", "'tv'", "platform"),
        ("refused_reason", "NULL", "refused_reason"),
        ("asked_at_ms", "NULL", "asked_at_ms"),
    ] {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            &format!("UPDATE cluster_peers SET {column} = {value} WHERE device_id = 'a41f'"),
            [],
        )
        .unwrap();
        drop(raw);
        let store = SqliteStore::open(&path).unwrap();
        let error = store.refused().expect_err("a corrupt refused row is loud");
        assert!(error.to_string().contains(needle), "{error}");
        let mut store = SqliteStore::open(&path).unwrap();
        store.remove_peer("a41f").unwrap();
        store
            .upsert_refused(&refused(
                "a41f",
                "Pixel 8",
                3_000,
                RefusalReason::DataVersion,
            ))
            .unwrap();
    }
}
