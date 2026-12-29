//! Proves the SQLite duplicate detection and merge adapter (BE-41, DATA-07,
//! Q36 = b): the shared `DuplicatesPort` contract, the insert-only
//! `ride_merges` table of migration 17, the identity-free content hash and a
//! merge that survives a reopen without touching either raw log.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{
    DuplicateEvidence, DuplicatesPort, HistoryPort, HistoryRange, HistorySort, PortError,
    RideHistoryQuery, RideLogPort, detect_duplicate_candidates,
};
use sb_testkit::duplicates_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-duplicates-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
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

#[test]
fn the_sqlite_store_passes_the_duplicates_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    duplicates_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("duplicates-contract-{next}.db"));
        SqliteStore::open(&path).expect("open fresh database")
    });
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).unwrap()
}

fn header(ride: &str, started_at_epoch_ms: u64, devices: &[&str]) -> RideHeader {
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(
        devices
            .iter()
            .map(|raw| {
                RideDevice::new(
                    DeviceId::new(*raw),
                    format!("Device {raw}"),
                    [DeviceRole::Control, DeviceRole::Power],
                )
            })
            .collect(),
    )
    .with_free_ride()
}

fn sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn seed(store: &mut SqliteStore, header: &RideHeader, samples: &[Sample], ended_at_ms: i64) {
    let ride = header.ride_id.clone();
    store.open_ride(header).unwrap();
    if !samples.is_empty() {
        store.append(&ride, samples).unwrap();
    }
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(ended_at_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .unwrap();
    store.finalise(&ride).unwrap();
}

/// BE-41, DATA-07: the content hash covers the recorded content and not the
/// ride's identity or start, so the same recording stored twice hashes equal
/// and the `sameContentHash` rule can fire at all.
#[test]
fn the_content_hash_of_the_same_content_is_equal_across_ids_and_starts() {
    let dir = TempDir::new("hash");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let start = 1_800_000_000_000u64;
    seed(
        &mut store,
        &header("ride-original", start, &["kickr"]),
        &[sample(1, 0, 200)],
        1_000,
    );
    seed(
        &mut store,
        &header("ride-re-recorded", start + 9_000, &["kickr"]),
        &[sample(1, 0, 200)],
        1_000,
    );
    seed(
        &mut store,
        &header("ride-other-power", start, &["kickr"]),
        &[sample(1, 0, 201)],
        1_000,
    );
    let hash = |raw: &str| {
        store
            .finalisation(&ride_id(raw))
            .unwrap()
            .expect("finalised")
            .content_hash
    };
    assert_eq!(
        hash("ride-original"),
        hash("ride-re-recorded"),
        "identity and start time are not part of the content hash"
    );
    assert_ne!(
        hash("ride-original"),
        hash("ride-other-power"),
        "a changed sample value changes the hash"
    );
}

/// BE-41, DATA-07: the stored evidence the detection rule compares is read
/// from the real tables (header start, device rows, raw sample count, stored
/// content hash) and the candidate names both counts.
#[test]
fn duplicate_candidates_read_the_stored_rows_and_name_both_sample_counts() {
    let dir = TempDir::new("candidates");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let start = 1_800_000_000_000u64;
    // Written in the order hr-strap, kickr; the candidate's device set is
    // sorted.
    seed(
        &mut store,
        &header("ride-a", start, &["hr-strap", "kickr"]),
        &[sample(1, 0, 200)],
        1_000,
    );
    seed(
        &mut store,
        &header("ride-b", start, &["kickr", "hr-strap"]),
        &[
            sample(1, 0, 210),
            sample(2, 1_000, 220),
            sample(3, 2_000, 230),
        ],
        3_000,
    );
    // A third ride with the same start but another device set is no candidate.
    seed(
        &mut store,
        &header("ride-c", start, &["kickr"]),
        &[sample(1, 0, 205)],
        1_000,
    );
    let candidates = store.duplicate_candidates().unwrap();
    assert_eq!(candidates.len(), 1);
    let candidate = &candidates[0];
    assert_eq!(candidate.primary_ride_id.as_str(), "ride-a");
    assert_eq!(candidate.duplicate_ride_id.as_str(), "ride-b");
    assert_eq!(candidate.reason.word(), "sameStartAndDevices");
    assert_eq!(candidate.started_at_epoch_ms, start);
    assert_eq!(
        candidate.device_ids,
        vec!["hr-strap".to_string(), "kickr".to_string()]
    );
    assert_eq!(candidate.primary_sample_count, 1);
    assert_eq!(candidate.duplicate_sample_count, 3);
    assert!(candidate.content_hash.starts_with("fnv1a64:"));
}

/// The rule itself is pure and deterministic: it prefers
/// `sameStartAndDevices` over `sameContentHash` when both hold and picks the
/// earlier ride as primary regardless of input order.
#[test]
fn the_detection_rule_prefers_the_start_and_device_reason() {
    let evidence =
        |id: &str, start: u64, hash: &str, devices: &[&str], samples: usize| DuplicateEvidence {
            ride_id: ride_id(id),
            started_at_epoch_ms: start,
            content_hash: hash.to_string(),
            device_ids: devices.iter().map(|raw| raw.to_string()).collect(),
            sample_count: samples,
        };
    // Same start, same devices and an equal hash: the start/device reason wins.
    let candidates = detect_duplicate_candidates(&[
        evidence("ride-b", 100, "h1", &["kickr"], 2),
        evidence("ride-a", 100, "h1", &["kickr"], 1),
    ]);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].primary_ride_id.as_str(), "ride-a");
    assert_eq!(candidates[0].duplicate_ride_id.as_str(), "ride-b");
    assert_eq!(
        candidates[0].reason,
        sb_ports::DuplicateReason::SameStartAndDevices
    );
    assert_eq!(candidates[0].primary_sample_count, 1);

    // Different start with an equal hash: `sameContentHash`; the earlier ride
    // (smaller start) is the primary even when it is the second entry.
    let candidates = detect_duplicate_candidates(&[
        evidence("ride-b", 200, "h1", &["kickr"], 2),
        evidence("ride-a", 150, "h1", &["kickr"], 1),
    ]);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].primary_ride_id.as_str(), "ride-a");
    assert_eq!(candidates[0].duplicate_ride_id.as_str(), "ride-b");
    assert_eq!(
        candidates[0].reason,
        sb_ports::DuplicateReason::SameContentHash
    );
    assert_eq!(candidates[0].started_at_epoch_ms, 150);
}

/// Migration 17: `ride_merges` is typed, insert-only (UPDATE and DELETE abort)
/// and its CHECK refuses a self-merge and a negative instant; a merge
/// survives a reopen and leaves both records readable.
#[test]
fn the_ride_merges_table_is_insert_only_and_survives_a_reopen() {
    let dir = TempDir::new("schema");
    let path = db_path(&dir);
    let start = 1_800_000_000_000u64;
    let primary = ride_id("ride-a");
    let duplicate = ride_id("ride-b");
    {
        let mut store = SqliteStore::open(&path).unwrap();
        seed(
            &mut store,
            &header("ride-a", start, &["kickr"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        seed(
            &mut store,
            &header("ride-b", start, &["kickr"]),
            &[sample(1, 0, 210)],
            1_000,
        );
        let merge = store.merge_rides(&primary, &duplicate, 4_242).unwrap();
        assert_eq!(merge.ride_id, duplicate);
        assert_eq!(merge.merged_into, primary);
        assert_eq!(merge.merged_at_ms, 4_242);
    }

    let reopened = SqliteStore::open(&path).unwrap();
    assert!(
        reopened.duplicate_candidates().unwrap().is_empty(),
        "the merged duplicate is not a candidate after a reopen"
    );
    let rides = reopened
        .list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap();
    assert_eq!(rides.len(), 1);
    assert_eq!(rides[0].ride_id, primary);
    assert_eq!(rides[0].merged_from, vec!["ride-b".to_string()]);
    assert_eq!(
        reopened.merged_sources(&duplicate).unwrap().merged_into,
        Some(primary.clone())
    );

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, i64::from(sb_adapter_store::CURRENT_SCHEMA_VERSION));
    let triggers: Vec<String> = raw
        .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'ride_merges' ORDER BY name")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "ride_merges_no_delete".to_string(),
            "ride_merges_no_update".to_string()
        ]
    );
    let update = raw.execute(
        "UPDATE ride_merges SET merged_at_ms = 1 WHERE ride_id = 'ride-b'",
        [],
    );
    assert!(update.is_err(), "ride_merges stays insert-only");
    let delete = raw.execute("DELETE FROM ride_merges WHERE ride_id = 'ride-b'", []);
    assert!(delete.is_err(), "ride_merges stays insert-only");
    let self_merge = raw.execute(
        "INSERT INTO ride_merges (ride_id, merged_into, merged_at_ms) \
         VALUES ('ride-a', 'ride-a', 1)",
        [],
    );
    assert!(self_merge.is_err(), "a self-merge is refused by the CHECK");
    let negative = raw.execute(
        "INSERT INTO ride_merges (ride_id, merged_into, merged_at_ms) \
         VALUES ('ride-b', 'ride-a', -1)",
        [],
    );
    assert!(negative.is_err(), "a negative merged_at_ms is refused");
}

/// A refused merge writes no row and leaves both records readable.
#[test]
fn a_refused_merge_writes_nothing() {
    let dir = TempDir::new("refused");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let start = 1_800_000_000_000u64;
    seed(
        &mut store,
        &header("ride-a", start, &["kickr"]),
        &[sample(1, 0, 200)],
        1_000,
    );
    let error = store
        .merge_rides(&ride_id("ride-a"), &ride_id("ride-missing"), 1)
        .expect_err("an unknown duplicate is refused");
    assert!(matches!(error, PortError::Store(_)));
    assert!(error.is_permanent());
    assert!(error.to_string().contains("not finalised"));
    let rides = store
        .list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap();
    assert_eq!(rides.len(), 1);
    assert!(rides[0].merged_from.is_empty());
    assert_eq!(
        store.merged_sources(&ride_id("ride-a")).unwrap(),
        sb_ports::MergedSources::default()
    );
}
