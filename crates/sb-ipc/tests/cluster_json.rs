//! Golden-JSON and mapping tests of the cluster contract (plan §5.5, §6.1):
//! field names, null cases, the contract words and the round trip through
//! `serde_json`.

use sb_app::{
    ClusterPairedPeerView, ClusterPairingView, ClusterPeerView, ClusterPlatform, ClusterStateView,
    ClusterTransportKind, PeerAdvert, RefusalReason, RefusedPeer, ThisDevice, TrustedPeer,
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
                proto_version: 1,
                data_version: 35,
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
        protocol_version: 1,
        data_version: 35,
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
        "protocolVersion": 1,
        "dataVersion": 35
    });
    assert_eq!(json, expected);
    // And the serialised form parses back as the same JSON object (keys and
    // values survive a text round trip).
    let text = serde_json::to_string(&dto).unwrap();
    let reparsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(reparsed, expected);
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
    }];
    let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
    assert_eq!(json["pairing"], serde_json::Value::Null);
    assert_eq!(json["paired"][0]["keyPinned"], serde_json::json!(true));
    assert_eq!(json["paired"][0]["connected"], serde_json::json!(true));
    assert_eq!(json["paired"][0]["lastSeenAgeMs"], serde_json::Value::Null);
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
