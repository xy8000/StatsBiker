//! Golden-JSON and mapping tests of the cluster contract (plan §5.5, §6.1):
//! field names, null cases, the contract words and the round trip through
//! `serde_json`.

use sb_app::{
    ClusterDiscoveryState, ClusterHlcView, ClusterPairedPeerView, ClusterPairingView,
    ClusterPeerView, ClusterPlatform, ClusterReplacedValueView, ClusterReplicationView,
    ClusterStateView, ClusterTransportKind, PairingFailure, PairingOutcome, PeerAdvert,
    RefusalReason, RefusedPeer, ReplicationState, ThisDevice, TrustedPeer,
};
use sb_ipc::cluster_state_dto;

fn view_with_pairing() -> ClusterStateView {
    ClusterStateView {
        this_device: ThisDevice {
            id: "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c".to_string(),
            short_id: "8f3c".to_string(),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            transport: ClusterTransportKind::Wired,
        },
        nearby: vec![ClusterPeerView {
            advert: PeerAdvert {
                id: "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41".to_string(),
                name: "Pixel 8".to_string(),
                platform: ClusterPlatform::Phone,
                proto_version: 2,
                data_version: 36,
                port: 47820,
                addresses: vec!["192.168.0.20".to_string()],
                transport: ClusterTransportKind::Wifi,
            },
            paired: false,
            connected: false,
            refused_reason: None,
        }],
        paired: Vec::new(),
        refused: vec![RefusedPeer {
            device_id: "b2c3d4e5f60718293a4b5c6d7e8f9a0b".to_string(),
            name: "ThinkPad".to_string(),
            platform: ClusterPlatform::Laptop,
            asked_at_ms: 1_798_340_000_000,
            reason: RefusalReason::NotInTrustList,
        }],
        pairing: Some(ClusterPairingView {
            code: "418907".to_string(),
            valid_for_ms: 84_000,
            rolls_in_ms: 12_000,
        }),
        pairing_outcome: None,
        protocol_version: 2,
        data_version: 36,
        discovery: ClusterDiscoveryState::Settled,
    }
}

#[test]
fn the_golden_json_uses_the_exact_camel_case_field_names_and_words() {
    let dto = cluster_state_dto(&view_with_pairing());
    let json = serde_json::to_value(&dto).unwrap();
    let expected = serde_json::json!({
        "thisDevice": {
            "id": "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
            "shortId": "8f3c",
            "name": "LP-XPS 15",
            "platform": "laptop",
            "transport": "wired"
        },
        "nearby": [{
            "deviceId": "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41",
            "shortId": "9a41",
            "name": "Pixel 8",
            "platform": "phone",
            "transport": "wifi",
            "paired": false,
            "connected": false,
            "refusedReason": null
        }],
        "paired": [],
        "refused": [{
            "deviceId": "b2c3d4e5f60718293a4b5c6d7e8f9a0b",
            "name": "ThinkPad",
            "platform": "laptop",
            "askedAtMs": 1_798_340_000_000i64,
            "reason": "not in the trust list"
        }],
        "pairing": {"code": "418907", "validForMs": 84_000, "rollsInMs": 12_000},
        "pairingOutcome": null,
        "protocolVersion": 2,
        "dataVersion": 36,
        "discovery": "settled"
    });
    assert_eq!(json, expected);
    // And the serialised form parses back as the same JSON object (keys and
    // values survive a text round trip).
    let text = serde_json::to_string(&dto).unwrap();
    let reparsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(reparsed, expected);
}

#[test]
fn the_discovery_words_are_the_contract_words_and_unknown_words_do_not_parse() {
    for (state, word) in [
        (ClusterDiscoveryState::Scanning, "scanning"),
        (ClusterDiscoveryState::Settled, "settled"),
    ] {
        assert_eq!(state.word(), word);
        assert_eq!(ClusterDiscoveryState::parse(word), Some(state));
        let mut view = view_with_pairing();
        view.discovery = state;
        let dto = cluster_state_dto(&view);
        assert_eq!(dto.discovery, word);
        let json = serde_json::to_value(&dto).unwrap();
        assert_eq!(json["discovery"], serde_json::json!(word));
    }
    assert_eq!(ClusterDiscoveryState::parse("ready"), None);
    assert_eq!(ClusterDiscoveryState::parse("Scanning"), None);
}

#[test]
fn pairing_and_unknown_values_serialise_as_null() {
    let mut view = view_with_pairing();
    view.pairing = None;
    view.paired = vec![ClusterPairedPeerView {
        peer: TrustedPeer {
            device_id: "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41".to_string(),
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".repeat(32),
            cert_pem: "-----BEGIN CERTIFICATE-----\nhidden\n-----END CERTIFICATE-----\n"
                .to_string(),
            paired_at_ms: 1_798_342_697_000,
        },
        key_pinned: true,
        connected: true,
        last_seen_age_ms: None,
        replication: ClusterReplicationView::default(),
    }];
    let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
    assert_eq!(json["pairing"], serde_json::Value::Null);
    assert_eq!(json["paired"][0]["keyPinned"], serde_json::json!(true));
    assert_eq!(json["paired"][0]["connected"], serde_json::json!(true));
    assert_eq!(json["paired"][0]["lastSeenAgeMs"], serde_json::Value::Null);
    // The replication object is always present; its optional fields are null.
    assert_eq!(
        json["paired"][0]["replication"],
        serde_json::json!({
            "state": "stale",
            "pendingCount": 0,
            "lastConvergedAtMs": null,
            "lastHlc": null,
            "lastReplaced": null
        })
    );
    assert_eq!(
        json["paired"][0]["pairedAtMs"],
        serde_json::json!(1_798_342_697_000i64)
    );
    assert_eq!(json["nearby"][0]["refusedReason"], serde_json::Value::Null);
    // The certificate PEM and fingerprint never cross the IPC contract.
    let text = serde_json::to_string(&cluster_state_dto(&view)).unwrap();
    assert!(!text.contains("cert_fingerprint"));
    assert!(!text.contains("certFingerprint"));
    assert!(!text.contains("BEGIN CERTIFICATE"));
}

/// The replication block of one paired peer with every field filled — the
/// exact golden of replication plan §4.6.
#[test]
fn a_filled_replication_object_serialises_the_documented_camel_case_fields() {
    let mut view = view_with_pairing();
    view.paired = vec![ClusterPairedPeerView {
        peer: TrustedPeer {
            device_id: "a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string(),
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".repeat(32),
            cert_pem: "pem".to_string(),
            paired_at_ms: 1_798_342_697_000,
        },
        key_pinned: true,
        connected: true,
        last_seen_age_ms: Some(400),
        replication: ClusterReplicationView {
            state: ReplicationState::Current,
            pending_count: 0,
            last_converged_at_ms: Some(1_798_342_697_318),
            last_hlc: Some(ClusterHlcView {
                phys_ms: 1_798_342_697_318,
                logical: 0,
                device_short_id: "8f3c".to_string(),
            }),
            last_replaced: Some(ClusterReplacedValueView {
                key: "ftp".to_string(),
                old_value: "285".to_string(),
                new_value: "292".to_string(),
                from_device_id: "a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string(),
                from_device_name: "Pixel 8".to_string(),
                at_ms: 1_798_342_697_000,
            }),
        },
    }];
    let dto = cluster_state_dto(&view);
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(
        json["paired"][0]["replication"],
        serde_json::json!({
            "state": "current",
            "pendingCount": 0,
            "lastConvergedAtMs": 1_798_342_697_318i64,
            "lastHlc": {"physMs": 1_798_342_697_318i64, "logical": 0, "deviceShortId": "8f3c"},
            "lastReplaced": {
                "key": "ftp",
                "oldValue": "285",
                "newValue": "292",
                "fromDeviceId": "a41f0b2c3d4e5f60718293a4b5c6d7e8",
                "fromDeviceName": "Pixel 8",
                "atMs": 1_798_342_697_000i64
            }
        })
    );
    // Every state word is the contract word.
    for (state, word) in [
        (ReplicationState::Current, "current"),
        (ReplicationState::Pending, "pending"),
        (ReplicationState::Stale, "stale"),
        (ReplicationState::Blocked, "blocked"),
    ] {
        let mut variant = view.clone();
        variant.paired[0].replication.state = state;
        variant.paired[0].replication.pending_count = 3;
        let dto = cluster_state_dto(&variant);
        assert_eq!(dto.paired[0].replication.state, word);
        assert_eq!(dto.paired[0].replication.pending_count, 3);
    }
}

#[test]
fn the_pairing_outcome_carries_the_state_attempts_and_the_refusal_reason() {
    // CLU-02 (issue 515): wrong code with the remaining attempts, expired,
    // cancelled, refused with its reason, paired and failed are contract
    // states — the UI reads them instead of matching a message.
    let cases = [
        (PairingOutcome::Paired, "paired", None, None),
        (
            PairingOutcome::WrongCode { attempts_left: 4 },
            "wrong code",
            Some(4),
            None,
        ),
        (PairingOutcome::Expired, "expired", None, None),
        (PairingOutcome::Cancelled, "cancelled", None, None),
        (
            PairingOutcome::Refused {
                reason: RefusalReason::DataVersion,
            },
            "refused",
            None,
            Some("data version"),
        ),
        (
            PairingOutcome::Failed {
                reason: PairingFailure::Unknown,
            },
            "failed",
            None,
            Some("unknown"),
        ),
    ];
    for (outcome, state, attempts_left, reason) in cases {
        let mut view = view_with_pairing();
        view.pairing_outcome = Some(outcome);
        let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
        let expected = serde_json::json!({
            "state": state,
            "attemptsLeft": match attempts_left {
                Some(left) => serde_json::json!(left),
                None => serde_json::Value::Null,
            },
            "reason": match reason {
                Some(word) => serde_json::json!(word),
                None => serde_json::Value::Null,
            },
        });
        assert_eq!(json["pairingOutcome"], expected, "{outcome:?}");
    }
    // CLU-02 (issue 542): every failure reason word of the core vocabulary is
    // the `reason` of a `failed` outcome in the contract JSON.
    for failure in PairingFailure::ALL {
        let mut view = view_with_pairing();
        view.pairing_outcome = Some(PairingOutcome::Failed { reason: failure });
        let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
        assert_eq!(
            json["pairingOutcome"],
            serde_json::json!({
                "state": "failed",
                "attemptsLeft": null,
                "reason": failure.word(),
            }),
            "{failure:?}"
        );
    }
}

#[test]
fn every_refusal_reason_maps_to_its_contract_word() {
    for reason in RefusalReason::ALL {
        let mut view = view_with_pairing();
        view.refused[0].reason = reason;
        view.nearby[0].refused_reason = Some(reason);
        let dto = cluster_state_dto(&view);
        assert_eq!(dto.refused[0].reason, reason.word());
        assert_eq!(dto.nearby[0].refused_reason.as_deref(), Some(reason.word()));
    }
    assert_eq!(
        RefusalReason::NotInTrustList.word(),
        "not in the trust list"
    );
    assert_eq!(RefusalReason::ProtocolVersion.word(), "protocol version");
    assert_eq!(RefusalReason::DataVersion.word(), "data version");
    assert_eq!(RefusalReason::CodeExpired.word(), "code expired");
    assert_eq!(RefusalReason::CodeCancelled.word(), "code cancelled");
}

#[test]
fn the_transport_and_platform_words_are_the_contract_words() {
    assert_eq!(ClusterTransportKind::Wired.word(), "wired");
    assert_eq!(ClusterTransportKind::Wifi.word(), "wifi");
    assert_eq!(ClusterTransportKind::Unknown.word(), "unknown");
    assert_eq!(ClusterPlatform::Laptop.word(), "laptop");
    assert_eq!(ClusterPlatform::Phone.word(), "phone");
    assert_eq!(
        ClusterPlatform::parse("phone"),
        Some(ClusterPlatform::Phone)
    );
    assert_eq!(ClusterPlatform::parse("tv"), None);
}
