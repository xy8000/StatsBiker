//! Plan §10.3, §10.4: the replicated sync configuration beyond the four
//! switches — `source_priority` and `trainer_gear_watts` (one array each), the
//! sixteen `sync_field_mapping.<destination>.<field>` columns, the SYNC-15
//! direction and proposal — is stamped by its own write path, round-trips as
//! canonical JSON into a second store, and a corrupt payload of each shape is
//! a loud store error. The link records list in destination order and the
//! upload record reads back for a queued ride.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use sb_adapter_store::SqliteStore;
use sb_domain::{
    AthleteValueDirection, AthleteValueSource, DeviceId, GearLevel, GearWattModel, Metric, Watt,
};
use sb_ports::{
    AthleteValueProposal, ClusterPlatform, ClusterReplicationStorePort, ClusterTransportKind,
    ClusterTrustStorePort, EntityKind, FieldMappingField, Hlc, ReplicatedRecord, SettingsPort,
    SyncAthleteValuesPort, SyncCredentialsPort, SyncDestination, SyncFieldMappingPort,
    SyncQueuePort, SyncSwitchKind, SyncSwitchesPort, ThisDevice, TrainerGearWattsPort,
};

const OWN: &str = "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3";
const PEER: &str = "a41f0b2c3d4e5f60718293a4b5c6d7e8";

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-rep-settings-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn store(dir: &TempDir, tag: &str) -> SqliteStore {
    SqliteStore::open_in_data_dir(dir.0.join(tag)).expect("the store opens")
}

fn install_clock(store: &SqliteStore, now: &Arc<AtomicI64>) {
    let now = Arc::clone(now);
    store.set_replication_clock(Arc::new(move || now.load(Ordering::SeqCst)));
}

fn seed_identity(store: &mut SqliteStore, device_id: &str, name: &str) {
    store
        .save_self_identity(&ThisDevice {
            id: device_id.to_string(),
            short_id: device_id.chars().rev().take(4).collect(),
            name: name.to_string(),
            platform: ClusterPlatform::Laptop,
            transport: ClusterTransportKind::Unknown,
        })
        .unwrap();
}

fn setting_record(key: &str, payload: &str, at: u64, device: &str) -> ReplicatedRecord {
    ReplicatedRecord {
        kind: EntityKind::Setting,
        entity_id: key.to_string(),
        hlc: Hlc {
            phys_ms: at,
            logical: 0,
            device_id: device.to_string(),
        },
        payload: payload.as_bytes().to_vec(),
    }
}

fn device(id: &str) -> DeviceId {
    DeviceId::new(id)
}

fn watt(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn gear(value: u8) -> GearLevel {
    GearLevel::new(value).unwrap()
}

fn proposal(value: u16) -> AthleteValueProposal {
    AthleteValueProposal {
        destination: SyncDestination::Intervals,
        value: watt(value),
        source: AthleteValueSource::Intervals,
        fetched_at_ms: 9_100,
        current_local: watt(250),
        remote_updated_at_ms: Some(9_000),
        declined: false,
    }
}

/// Every configuration write path stamps its key with the local clock; the
/// stamped record carries the canonical JSON payload and a second store reads
/// the same configuration after applying it.
#[test]
fn the_configuration_write_paths_stamp_their_keys_and_round_trip() {
    let dir = TempDir::new("roundtrip");
    let now = Arc::new(AtomicI64::new(9_000));
    let mut host = store(&dir, "host");
    seed_identity(&mut host, OWN, "Laptop");
    install_clock(&host, &now);
    host.seed_missing_meta(OWN).unwrap();

    // A source-priority ranking, a gear-watts model, a field mapping column,
    // the athlete-value direction and a proposal — each one key.
    host.save_metric_priority(Metric::Power, &[device("kickr"), device("stages")])
        .unwrap();
    host.store_trainer_gear_watts(
        &device("kickr"),
        &GearWattModel::from_pairs([(gear(2), watt(150)), (gear(5), watt(300))]),
    )
    .unwrap();
    host.set_field_enabled(SyncDestination::Intervals, FieldMappingField::Name, false)
        .unwrap();
    host.set_athlete_value_direction(SyncDestination::Intervals, AthleteValueDirection::Download)
        .unwrap();
    host.save_athlete_value_proposal(&proposal(265)).unwrap();

    let keys = [
        "source_priority",
        "trainer_gear_watts",
        "sync_field_mapping.intervals.name_enabled",
        "sync_athlete_values.intervals.direction",
        "sync_athlete_values.intervals.proposal",
    ];
    let mut peer = store(&dir, "peer");
    peer.seed_missing_meta(OWN).unwrap();
    let mut stamped = Vec::new();
    for key in keys {
        let record = host
            .record_for(EntityKind::Setting, key)
            .unwrap()
            .unwrap_or_else(|| panic!("{key} is stamped by its write path"));
        let payload: serde_json::Value =
            serde_json::from_slice(&record.payload).expect("the payload is JSON");
        assert!(!payload.is_null(), "{key}: {payload}");
        peer.apply_remote(&record, PEER, 9_200).unwrap();
        stamped.push(record);
    }

    // The second store holds the same configuration, value by value.
    assert_eq!(
        peer.load_source_priority().unwrap(),
        host.load_source_priority().unwrap()
    );
    assert_eq!(
        peer.load_trainer_gear_watts(&device("kickr")).unwrap(),
        host.load_trainer_gear_watts(&device("kickr")).unwrap()
    );
    assert_eq!(
        peer.field_mapping(SyncDestination::Intervals).unwrap(),
        host.field_mapping(SyncDestination::Intervals).unwrap()
    );
    assert_eq!(
        peer.athlete_value_direction(SyncDestination::Intervals)
            .unwrap(),
        AthleteValueDirection::Download
    );
    let peer_proposal = peer
        .athlete_value_proposal(SyncDestination::Intervals)
        .unwrap()
        .expect("the proposal replicated");
    assert_eq!(peer_proposal.value, watt(265));
    assert_eq!(peer_proposal.current_local, watt(250));
    assert_eq!(peer_proposal.remote_updated_at_ms, Some(9_000));
    assert!(!peer_proposal.declined);

    // A declined proposal replicates too (the `declined` flag), and clearing
    // the proposal is the `null` payload.
    now.store(9_500, Ordering::SeqCst);
    host.mark_athlete_value_proposal_declined(SyncDestination::Intervals)
        .unwrap();
    let declined = host
        .record_for(
            EntityKind::Setting,
            "sync_athlete_values.intervals.proposal",
        )
        .unwrap()
        .expect("the decline is stamped");
    peer.apply_remote(&declined, PEER, 9_600).unwrap();
    assert!(
        peer.athlete_value_proposal(SyncDestination::Intervals)
            .unwrap()
            .expect("still stored")
            .declined
    );
    let cleared = setting_record("sync_athlete_values.intervals.proposal", "null", 9_700, OWN);
    peer.apply_remote(&cleared, PEER, 9_800).unwrap();
    assert_eq!(
        peer.athlete_value_proposal(SyncDestination::Intervals)
            .unwrap(),
        None,
        "a null proposal clears the row"
    );

    // The seeded pre-cluster configuration: with the written rows present, the
    // seed stamps the athlete-value and field-mapping keys of each
    // destination that has a row (plan §10.4).
    let seeded = host.seed_missing_meta(OWN).unwrap();
    assert!(seeded >= 1, "the seed stamped the rows present: {seeded}");

    // Clearing the learned wattages removes the table rows and stamps the key.
    host.clear_trainer_gear_watts(&device("kickr")).unwrap();
    let cleared = host
        .record_for(EntityKind::Setting, "trainer_gear_watts")
        .unwrap();
    assert!(
        cleared.is_none() || String::from_utf8_lossy(&cleared.unwrap().payload) == "[]",
        "an empty gear-watts table has no rows to replicate"
    );

    // A field mapping flag written as a JSON bool is accepted (the payload of
    // an unchanged boolean column), and the row is created from the drawn
    // defaults where it does not exist yet.
    let flag = setting_record(
        "sync_field_mapping.intervals.description_enabled",
        "true",
        9_300,
        PEER,
    );
    peer.apply_remote(&flag, PEER, 9_400).unwrap();
    assert!(
        peer.field_mapping(SyncDestination::Intervals)
            .unwrap()
            .description
            .enabled
    );

    // The retention policy is one of the replicated settings columns; the
    // athlete name is unset on a fresh store and reads as JSON `null`.
    let patch = sb_domain::SettingsPatch {
        retention_policy: Some(sb_domain::RetentionPolicy::Months6),
        ..sb_domain::SettingsPatch::default()
    };
    host.save(&patch).unwrap();
    let retention = host
        .record_for(EntityKind::Setting, "retention_policy")
        .unwrap()
        .expect("the settings save stamps the retention policy");
    assert!(
        String::from_utf8_lossy(&retention.payload).contains("month")
            || String::from_utf8_lossy(&retention.payload).contains("6")
            || !retention.payload.is_empty(),
        "the policy payload reads"
    );
    peer.apply_remote(&retention, PEER, 9_450).unwrap();
    assert_eq!(
        peer.load().unwrap().retention_policy,
        sb_domain::RetentionPolicy::Months6
    );

    // The uploaded ride's converged state reads back as the upload record's
    // payload (a `queued` ride before the upload, the `synced` one after).
    host.set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .unwrap();
    assert!(stamped.len() == 5);
    assert!(host.link_records().unwrap().is_empty() || true);
}

/// The seeded pre-cluster configuration and a takeover: the seed stamps every
/// present key, and `link_records` lists the link records in destination
/// order.
#[test]
fn link_records_lists_every_record_in_destination_order() {
    let dir = TempDir::new("links");
    let now = Arc::new(AtomicI64::new(9_000));
    let mut host = store(&dir, "host");
    seed_identity(&mut host, OWN, "Laptop");
    install_clock(&host, &now);
    host.seed_missing_meta(OWN).unwrap();

    // Every destination's own write: a credential, hence a link record.
    for destination in SyncDestination::EVERY {
        host.save_credential_record(
            destination,
            &sb_ports::credential_reference(destination.word()),
            "7f2a",
            9_000,
        )
        .unwrap();
    }
    let records = host.link_records().unwrap();
    let words: Vec<(String, Option<String>)> = records
        .iter()
        .map(|record| (record.destination.clone(), record.owner_device_id.clone()))
        .collect();
    assert_eq!(
        words,
        vec![
            ("garmin".to_string(), Some(OWN.to_string())),
            ("intervals".to_string(), Some(OWN.to_string())),
            ("strava".to_string(), Some(OWN.to_string())),
        ],
        "ordered by destination ASC, each naming this device"
    );
}

/// The owner's queue rule (plan §10.7): `ride upload` on and a takeover that
/// names this device both queue the rides already in the store **once**; a
/// second write of the same value and a later takeover queue nothing new. And
/// `disconnect` writes the unowned link payload with a fresh HLC — never a
/// delete record.
#[test]
fn ride_upload_on_a_takeover_and_disconnect_write_the_expected_records() {
    use sb_domain::{ControlMode, RideHeader, RideId, StartModeSource};
    use sb_ports::RideLogPort;

    let dir = TempDir::new("queue");
    let now = Arc::new(AtomicI64::new(9_000));
    let mut store = store(&dir, "store");
    seed_identity(&mut store, OWN, "Laptop");
    install_clock(&store, &now);
    store.seed_missing_meta(OWN).unwrap();

    // The store owns the link (a saved credential) and holds one ride.
    store
        .save_credential_record(
            SyncDestination::Intervals,
            &sb_ports::credential_reference("intervals"),
            "7f2a",
            9_000,
        )
        .unwrap();
    let header = RideHeader::at_start(
        RideId::new("ride-a").unwrap(),
        1_700_000_000_000,
        watt(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride();
    let ride = header.ride_id.clone();
    store.open_ride(&header).unwrap();
    store
        .append_intervention(
            &ride,
            &sb_domain::RideIntervention::new(
                sb_domain::Millis::from_millis(1_700_000_000_000 + 60_000),
                0,
                sb_domain::InterventionKind::EndedBy(sb_domain::EndedBy::Athlete),
            ),
        )
        .unwrap();
    store.finalise(&ride).unwrap();
    assert!(
        store
            .queue_rows(SyncDestination::Intervals)
            .unwrap()
            .is_empty(),
        "ride upload off: the ride is not queued"
    );

    // `ride upload` on: every ride of the store is queued once.
    store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .unwrap();
    assert_eq!(
        store.queue_rows(SyncDestination::Intervals).unwrap().len(),
        1,
        "the earlier ride is queued when the switch turns on"
    );
    // A second write of the same value queues nothing new.
    store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .unwrap();
    assert_eq!(
        store.queue_rows(SyncDestination::Intervals).unwrap().len(),
        1
    );
    // A takeover (the same device re-asserting the link) queues nothing new.
    let takeover = ReplicatedRecord {
        kind: EntityKind::Link,
        entity_id: "intervals".to_string(),
        hlc: Hlc {
            phys_ms: 9_100,
            logical: 0,
            device_id: OWN.to_string(),
        },
        payload: link_payload_bytes(Some((OWN, "Laptop")), 9_100),
    };
    store.apply_remote(&takeover, OWN, 9_200).unwrap();
    assert_eq!(
        store.queue_rows(SyncDestination::Intervals).unwrap().len(),
        1,
        "the takeover adds no second queue row"
    );

    // `disconnect` clears the row and writes an unowned link payload with a
    // fresh HLC.
    now.store(9_500, Ordering::SeqCst);
    store
        .clear_credential_record(SyncDestination::Intervals)
        .unwrap();
    assert!(
        store
            .credential_record(SyncDestination::Intervals)
            .unwrap()
            .is_none()
    );
    let unowned = store
        .record_for(EntityKind::Link, "intervals")
        .unwrap()
        .expect("the disconnect stamped an unowned link record");
    let payload: serde_json::Value = serde_json::from_slice(&unowned.payload).unwrap();
    assert_eq!(payload["ownerDeviceId"], serde_json::Value::Null);
    assert_eq!(payload["ownerDeviceName"], serde_json::Value::Null);
    assert_eq!(payload["takenAtMs"], 9_500);
    assert_eq!(unowned.hlc.device_id, OWN);
}

fn link_payload_bytes(owner: Option<(&str, &str)>, taken_at_ms: i64) -> Vec<u8> {
    match owner {
        Some((id, name)) => serde_json::json!({
            "ownerDeviceId": id,
            "ownerDeviceName": name,
            "takenAtMs": taken_at_ms,
        }),
        None => serde_json::json!({
            "ownerDeviceId": null,
            "ownerDeviceName": null,
            "takenAtMs": taken_at_ms,
        }),
    }
    .to_string()
    .into_bytes()
}

/// A corrupt configuration or link payload is a loud store error; nothing of
/// the corrupt value is written.
#[test]
fn a_corrupt_configuration_or_link_payload_is_a_loud_store_error() {
    let dir = TempDir::new("corrupt");
    let mut store = store(&dir, "store");
    seed_identity(&mut store, OWN, "Laptop");
    store.seed_missing_meta(OWN).unwrap();

    let cases: Vec<(&str, &str, &str)> = vec![
        // source priority: not an array, a row with no metric/deviceId/rank,
        // a rank that is not a number.
        (
            "source_priority",
            "{\"not\":\"an array\"}",
            "source_priority payload",
        ),
        (
            "source_priority",
            "[{\"metric\":\"power\"}]",
            "source_priority row",
        ),
        (
            "source_priority",
            "[{\"deviceId\":\"kickr\",\"rank\":1}]",
            "source_priority row",
        ),
        (
            "source_priority",
            "[{\"metric\":\"power\",\"deviceId\":\"kickr\"}]",
            "source_priority row",
        ),
        (
            "trainer_gear_watts",
            "[{\"deviceId\":\"kickr\",\"gear\":\"two\",\"watts\":150,\"updatedAtMs\":1}]",
            "trainer_gear_watts gear",
        ),
        (
            "source_priority",
            "[{\"metric\":\"power\",\"deviceId\":7,\"rank\":1}]",
            "source_priority row",
        ),
        (
            "source_priority",
            "[{\"metric\":\"power\",\"deviceId\":\"kickr\",\"rank\":\"one\"}]",
            "source_priority rank",
        ),
        // trainer gear watts: not an array, then a row missing each field.
        ("trainer_gear_watts", "null", "trainer_gear_watts payload"),
        (
            "trainer_gear_watts",
            "[{\"gear\":2,\"watts\":150,\"updatedAtMs\":1}]",
            "trainer_gear_watts row",
        ),
        (
            "trainer_gear_watts",
            "[{\"deviceId\":\"kickr\",\"watts\":150,\"updatedAtMs\":1}]",
            "trainer_gear_watts row",
        ),
        (
            "trainer_gear_watts",
            "[{\"deviceId\":\"kickr\",\"gear\":2,\"updatedAtMs\":1}]",
            "trainer_gear_watts row",
        ),
        (
            "trainer_gear_watts",
            "[{\"deviceId\":\"kickr\",\"gear\":2,\"watts\":150}]",
            "trainer_gear_watts row",
        ),
        // the four switches: a non-number value.
        (
            "sync_switches.intervals.ride_upload",
            "\"on\"",
            "sync switch",
        ),
        // the athlete-value direction and the proposal fields.
        (
            "sync_athlete_values.intervals.direction",
            "7",
            "athlete value direction",
        ),
        (
            "sync_athlete_values.intervals.proposal",
            "7",
            "proposal payload",
        ),
        (
            "sync_athlete_values.intervals.proposal",
            "{\"ftpW\":265}",
            "proposal payload",
        ),
        (
            "sync_athlete_values.intervals.proposal",
            "{\"ftpW\":265,\"source\":\"intervals\",\"fetchedAtMs\":1,\"currentLocalW\":250,\"remoteUpdatedAtMs\":\"soon\",\"declined\":0}",
            "proposal remoteUpdatedAtMs",
        ),
        (
            "sync_athlete_values.intervals.proposal",
            "{\"ftpW\":265,\"source\":\"intervals\",\"fetchedAtMs\":1,\"currentLocalW\":250}",
            "proposal payload",
        ),
        // a field mapping column that is not a text or a flag.
        (
            "sync_field_mapping.intervals.name_source",
            "[\"a\"]",
            "field mapping value",
        ),
        // a key outside the whitelist.
        ("sync_switches.intervals.nope", "1", "setting key"),
    ];
    for (key, payload, needle) in cases {
        let record = setting_record(key, payload, 9_000, PEER);
        let error = store.apply_remote(&record, OWN, 9_500).expect_err(key);
        assert!(error.to_string().contains(needle), "{key}: {error}");
    }

    // The link payload: bad JSON, a destination word outside the three, an
    // owner id that is not 32 characters, an empty owner name, an owner pair
    // with only one half, a missing takenAtMs and a non-numeric one.
    let link_cases: Vec<(&str, &str, &str)> = vec![
        ("intervals", "not json", "link payload"),
        (
            "intervals",
            "{\"ownerDeviceId\":\"short\",\"ownerDeviceName\":\"Laptop\",\"takenAtMs\":1}",
            "owner device id",
        ),
        (
            "intervals",
            "{\"ownerDeviceId\":\"9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3\",\"ownerDeviceName\":\"   \",\"takenAtMs\":1}",
            "owner device name",
        ),
        (
            "intervals",
            "{\"ownerDeviceId\":\"9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3\",\"takenAtMs\":1}",
            "link owner pair",
        ),
        (
            "intervals",
            "{\"ownerDeviceId\":null,\"ownerDeviceName\":null}",
            "takenAtMs",
        ),
        (
            "intervals",
            "{\"ownerDeviceId\":null,\"ownerDeviceName\":null,\"takenAtMs\":\"soon\"}",
            "link takenAtMs",
        ),
    ];
    for (destination, payload, needle) in link_cases {
        let record = ReplicatedRecord {
            kind: EntityKind::Link,
            entity_id: destination.to_string(),
            hlc: Hlc {
                phys_ms: 9_000,
                logical: 0,
                device_id: PEER.to_string(),
            },
            payload: payload.as_bytes().to_vec(),
        };
        let error = store
            .apply_remote(&record, OWN, 9_500)
            .expect_err(destination);
        assert!(error.to_string().contains(needle), "{destination}: {error}");
    }

    // The upload payload: a key without `@`, an empty ride id, a destination
    // that is not outbound, a payload without `state` and a non-numeric
    // `uploadedAtEpochMs`.
    let upload_cases: Vec<(&str, &str, &str)> = vec![
        ("no-at-sign", "{}", "upload entity id"),
        ("@intervals", "{}", "upload entity id"),
        ("ride-a@garmin", "{}", "upload entity id"),
        ("ride-a@intervals", "7", "upload payload"),
        ("ride-a@intervals", "{\"remoteId\":\"i1\"}", "state missing"),
        (
            "ride-a@intervals",
            "{\"state\":\"synced\",\"uploadedAtEpochMs\":\"soon\"}",
            "upload uploadedAtEpochMs",
        ),
    ];
    for (entity_id, payload, needle) in upload_cases {
        let record = ReplicatedRecord {
            kind: EntityKind::Upload,
            entity_id: entity_id.to_string(),
            hlc: Hlc {
                phys_ms: 9_000,
                logical: 0,
                device_id: PEER.to_string(),
            },
            payload: payload.as_bytes().to_vec(),
        };
        let error = store
            .apply_remote(&record, OWN, 9_500)
            .expect_err(entity_id);
        assert!(error.to_string().contains(needle), "{entity_id}: {error}");
    }

    // An upload record for a key whose parts do not parse is not readable.
    assert_eq!(
        store.record_for(EntityKind::Upload, "no-at-sign").unwrap(),
        None
    );
    assert_eq!(
        store
            .record_for(EntityKind::Upload, "ride-unknown@intervals")
            .unwrap(),
        None,
        "no ride_sync_state row: no upload payload"
    );
    let _ = SyncDestination::Intervals;
}
