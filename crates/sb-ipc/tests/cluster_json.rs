//! Golden-JSON and mapping tests of the cluster contract (plan §5.5, §6.1):
//! field names, null cases, the contract words and the round trip through
//! `serde_json`.

use sb_app::{
    ClusterDiscoveryState, ClusterHlcView, ClusterPairedPeerView, ClusterPairingView,
    ClusterPeerView, ClusterPlatform, ClusterReplicationView, ClusterRideMetricsView,
    ClusterRideSampleView, ClusterRideView, ClusterSessionLeaseView, ClusterSessionMemberView,
    ClusterSessionNoticeView, ClusterSessionPermitView, ClusterSessionQuorumView,
    ClusterSessionView, ClusterStateView, ClusterStateWord, ClusterStatus, ClusterTransportKind,
    NoticeSeverity, PairingFailure, PairingOutcome, PeerAdvert, PeripheralCapability,
    PeripheralState, RefusalReason, RefusedPeer, ReplicationState, SessionMemberRole,
    SessionNoticeKind, ThisDevice, TrustedPeer,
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
            link_level: 0,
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
        cluster_state: None,
        cluster_status: ClusterStatus::NoSession,
        session: None,
        session_ride: None,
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
            "linkLevel": 0,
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
        "discovery": "settled",
        "clusterState": null,
        "clusterStatus": "no session",
        "session": null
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
        link_level: 0,
        cluster_state: ClusterStateWord::Degraded,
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
            "lastHlc": null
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
        link_level: 3,
        cluster_state: ClusterStateWord::Synced,
        replication: ClusterReplicationView {
            state: ReplicationState::Current,
            pending_count: 0,
            last_converged_at_ms: Some(1_798_342_697_318),
            last_hlc: Some(ClusterHlcView {
                phys_ms: 1_798_342_697_318,
                logical: 0,
                device_short_id: "8f3c".to_string(),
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
            "lastHlc": {"physMs": 1_798_342_697_318i64, "logical": 0, "deviceShortId": "8f3c"}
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

/// The session block with every field filled — the exact golden of
/// Cluster-Session plan §4.6 (the session contract of CS-03).
fn session_view_with_everything() -> ClusterSessionView {
    ClusterSessionView {
        session_id: "b41c0d5e6f7a8b9c0d1e2f3a4b5c6d7e".to_string(),
        ride_id: Some("8f3c2a1b4d5e6f708192a3b4c5d6e7f8".to_string()),
        role: SessionMemberRole::Main,
        fence: 7,
        quorum: ClusterSessionQuorumView {
            members: 3,
            quorum: 2,
            held: true,
            pair: false,
        },
        members: vec![
            ClusterSessionMemberView {
                device_id: "9c1f4a2b7d8e3f6051a2b3c4d5e6f708".to_string(),
                name: "LP-XPS 15".to_string(),
                platform: ClusterPlatform::Laptop,
                role: SessionMemberRole::Main,
                presence: sb_domain::Presence::Current,
                transport: ClusterTransportKind::Wired,
                owns: vec!["trainer".to_string()],
                display_only: false,
            },
            ClusterSessionMemberView {
                device_id: "a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string(),
                name: "Pixel 8".to_string(),
                platform: ClusterPlatform::Phone,
                role: SessionMemberRole::Mirrored,
                presence: sb_domain::Presence::Current,
                transport: ClusterTransportKind::Wifi,
                owns: vec!["heart_rate".to_string()],
                display_only: false,
            },
        ],
        leases: vec![ClusterSessionLeaseView {
            peripheral_id: "fenix-hrm-pro".to_string(),
            name: "HR strap B".to_string(),
            kind: "heart_rate".to_string(),
            owner_device_id: "a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string(),
            owner_device_name: "Pixel 8".to_string(),
            capability: PeripheralCapability::Control,
            score: 3,
            rssi_dbm: Some(-52),
            rtt_p95_ms: Some(18),
            loss_permille: Some(2),
            active_permit: Some(ClusterSessionPermitView {
                holder_device_id: "a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string(),
                fence: 7,
                expires_in_ms: 2_100,
            }),
            state: PeripheralState::Permit,
            via_device_id: Some("a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string()),
            via_device_name: Some("Pixel 8".to_string()),
            received_age_ms: Some(420),
        }],
        reconnecting: false,
        record_only: false,
        known: vec![sb_app::ClusterSessionKnownView {
            device_id: "tacx-neo-2t".to_string(),
            name: "Tacx NEO 2T".to_string(),
            role: "control".to_string(),
            priority: None,
            remembered_by_device_id: "9c1f4a2b7d8e3f6051a2b3c4d5e6f708".to_string(),
            remembered_by_device_name: "LP-XPS 15".to_string(),
        }],
        notice: Some(ClusterSessionNoticeView {
            kind: SessionNoticeKind::RoleChange,
            severity: NoticeSeverity::Info,
            at_ms: 1_798_342_697_000,
        }),
    }
}

#[test]
fn the_golden_session_block_uses_the_exact_camel_case_fields_and_words() {
    let mut view = view_with_pairing();
    view.session = Some(session_view_with_everything());
    let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
    let expected = serde_json::json!({
        "sessionId": "b41c0d5e6f7a8b9c0d1e2f3a4b5c6d7e",
        "rideId": "8f3c2a1b4d5e6f708192a3b4c5d6e7f8",
        "role": "main",
        "fence": 7,
        "quorum": {"members": 3, "quorum": 2, "held": true, "pair": false},
        "members": [
            {
                "deviceId": "9c1f4a2b7d8e3f6051a2b3c4d5e6f708",
                "name": "LP-XPS 15",
                "platform": "laptop",
                "role": "main",
                "presence": "current",
                "transport": "wired",
                "owns": ["trainer"],
                "displayOnly": false
            },
            {
                "deviceId": "a41f0b2c3d4e5f60718293a4b5c6d7e8",
                "name": "Pixel 8",
                "platform": "phone",
                "role": "mirrored",
                "presence": "current",
                "transport": "wifi",
                "owns": ["heart_rate"],
                "displayOnly": false
            }
        ],
        "leases": [{
            "peripheralId": "fenix-hrm-pro",
            "name": "HR strap B",
            "kind": "heart_rate",
            "ownerDeviceId": "a41f0b2c3d4e5f60718293a4b5c6d7e8",
            "ownerDeviceName": "Pixel 8",
            "capability": "control",
            "score": 3,
            "rssiDbm": -52,
            "rttP95Ms": 18,
            "lossPermille": 2,
            "activePermit": {
                "holderDeviceId": "a41f0b2c3d4e5f60718293a4b5c6d7e8",
                "fence": 7,
                "expiresInMs": 2100
            },
            "state": "permit",
            "viaDeviceId": "a41f0b2c3d4e5f60718293a4b5c6d7e8",
            "viaDeviceName": "Pixel 8",
            "receivedAgeMs": 420
        }],
        "reconnecting": false,
        "recordOnly": false,
        "known": [{
            "deviceId": "tacx-neo-2t",
            "name": "Tacx NEO 2T",
            "role": "control",
            "priority": null,
            "rememberedByDeviceId": "9c1f4a2b7d8e3f6051a2b3c4d5e6f708",
            "rememberedByDeviceName": "LP-XPS 15"
        }],
        "notice": {
            "kind": "role_change",
            "severity": "info",
            "atMs": 1_798_342_697_000i64
        },
        "ride": null
    });
    assert_eq!(json["session"], expected);
    // NFR-55: the internal weight and the reach never reach the contract.
    let text = serde_json::to_string(&cluster_state_dto(&view)).unwrap();
    assert!(!text.contains("weight"), "{text}");
    assert!(!text.contains("reach"), "{text}");
}

#[test]
fn an_empty_session_block_serialises_nulls_and_the_pair_rule_quorum() {
    let mut view = view_with_pairing();
    let mut session = session_view_with_everything();
    session.role = SessionMemberRole::Mirrored;
    session.ride_id = None;
    session.quorum = ClusterSessionQuorumView {
        members: 2,
        quorum: 1,
        held: true,
        pair: true,
    };
    session.leases[0].active_permit = None;
    session.leases[0].state = PeripheralState::Permit;
    session.leases[0].capability = PeripheralCapability::Read;
    session.leases[0].rssi_dbm = None;
    session.leases[0].rtt_p95_ms = None;
    session.leases[0].loss_permille = None;
    session.leases[0].via_device_id = None;
    session.leases[0].via_device_name = None;
    session.leases[0].received_age_ms = None;
    session.members[1].role = SessionMemberRole::DisplayOnly;
    session.members[1].display_only = true;
    session.members[1].owns.clear();
    session.notice = None;
    session.reconnecting = true;
    view.session = Some(session);
    let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
    let session = &json["session"];
    assert_eq!(session["rideId"], serde_json::Value::Null);
    assert_eq!(session["notice"], serde_json::Value::Null);
    assert_eq!(session["role"], serde_json::json!("mirrored"));
    assert_eq!(
        session["quorum"],
        serde_json::json!({"members": 2, "quorum": 1, "held": true, "pair": true})
    );
    assert_eq!(
        session["members"][1]["role"],
        serde_json::json!("displayOnly")
    );
    assert_eq!(
        session["members"][1]["displayOnly"],
        serde_json::json!(true)
    );
    assert_eq!(session["reconnecting"], serde_json::json!(true));
    assert_eq!(
        session["leases"][0]["activePermit"],
        serde_json::Value::Null
    );
    assert_eq!(
        session["leases"][0]["capability"],
        serde_json::json!("read")
    );
    assert_eq!(session["leases"][0]["rssiDbm"], serde_json::Value::Null);
    assert_eq!(session["leases"][0]["viaDeviceId"], serde_json::Value::Null);
    assert_eq!(
        session["leases"][0]["receivedAgeMs"],
        serde_json::Value::Null
    );
}

#[test]
fn the_lease_state_words_and_notice_severity_words_are_the_contract_words() {
    for (state, word) in [
        (PeripheralState::Permit, "permit"),
        (PeripheralState::Lost, "lost"),
        (PeripheralState::Halted, "halted"),
        (PeripheralState::Stale, "stale"),
    ] {
        assert_eq!(state.word(), word);
        let mut view = view_with_pairing();
        let mut session = session_view_with_everything();
        session.leases[0].state = state;
        view.session = Some(session);
        let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
        assert_eq!(
            json["session"]["leases"][0]["state"],
            serde_json::json!(word)
        );
    }
    for (severity, word) in [
        (NoticeSeverity::Info, "info"),
        (NoticeSeverity::Warning, "warning"),
    ] {
        assert_eq!(severity.word(), word);
        let mut view = view_with_pairing();
        let mut session = session_view_with_everything();
        session.notice = Some(ClusterSessionNoticeView {
            kind: SessionNoticeKind::QuorumLoss,
            severity,
            at_ms: 1,
        });
        view.session = Some(session);
        let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
        assert_eq!(
            json["session"]["notice"]["severity"],
            serde_json::json!(word)
        );
        assert_eq!(
            json["session"]["notice"]["kind"],
            serde_json::json!("quorum_loss")
        );
    }
}

/// CLU-19 amendment / CLU-23 (issue 633, issue 635): the new fields of the
/// cluster DTO — `linkLevel` (0–3) on the nearby and the paired row,
/// `clusterState` on the paired row and the aggregate cluster word — survive
/// the JSON round trip with the exact camelCase names and state words.
#[test]
fn clu19_the_link_level_and_cluster_state_fields_round_trip_the_json_contract() {
    let mut view = view_with_pairing();
    view.nearby[0].paired = true;
    view.nearby[0].connected = true;
    view.nearby[0].link_level = 2;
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
        link_level: 2,
        cluster_state: ClusterStateWord::Syncing,
        replication: ClusterReplicationView {
            state: ReplicationState::Pending,
            pending_count: 2,
            last_converged_at_ms: None,
            last_hlc: None,
        },
    }];
    view.cluster_state = Some(ClusterStateWord::Syncing);
    let dto = cluster_state_dto(&view);
    assert_eq!(dto.cluster_state.as_deref(), Some("syncing"));
    assert_eq!(dto.paired[0].link_level, 2);
    assert_eq!(dto.paired[0].cluster_state, "syncing");
    assert_eq!(dto.nearby[0].link_level, 2);
    let text = serde_json::to_string(&dto).unwrap();
    let reparsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(reparsed["clusterState"], serde_json::json!("syncing"));
    assert_eq!(reparsed["paired"][0]["linkLevel"], serde_json::json!(2));
    assert_eq!(
        reparsed["paired"][0]["clusterState"],
        serde_json::json!("syncing")
    );
    assert_eq!(reparsed["nearby"][0]["linkLevel"], serde_json::json!(2));
    // Every contract word reaches the wire unchanged; an unknown one never
    // parses back into a state.
    for (state, word) in [
        (ClusterStateWord::Synced, "synced"),
        (ClusterStateWord::Syncing, "syncing"),
        (ClusterStateWord::Degraded, "degraded"),
        (ClusterStateWord::Error, "error"),
    ] {
        let mut variant = view.clone();
        variant.cluster_state = Some(state);
        let json = serde_json::to_value(cluster_state_dto(&variant)).unwrap();
        assert_eq!(json["clusterState"], serde_json::json!(word));
        assert_eq!(ClusterStateWord::parse(word), Some(state));
    }
    assert_eq!(ClusterStateWord::parse("current"), None);
}

/// Issue 668 (design comment §3.1/§3.3, NFR-53): `clusterStatus` is the one
/// word of the big cluster status head — never null, exactly the eight words,
/// and independent of the aggregate `clusterState` the Diagnostics cluster log
/// reads.
#[test]
fn nfr53_the_cluster_status_head_words_round_trip_the_json_contract() {
    let words = [
        "no session",
        "joining",
        "reconnecting",
        "no quorum",
        "synced",
        "syncing",
        "degraded",
        "error",
    ];
    for (status, word) in ClusterStatus::ALL.into_iter().zip(words) {
        assert_eq!(status.word(), word);
        assert_eq!(ClusterStatus::parse(word), Some(status));
        let mut view = view_with_pairing();
        view.cluster_status = status;
        let dto = cluster_state_dto(&view);
        assert_eq!(dto.cluster_status, word);
        let json = serde_json::to_value(&dto).unwrap();
        assert_eq!(json["clusterStatus"], serde_json::json!(word));
        assert!(
            !json["clusterStatus"].is_null(),
            "the head word is never null ({word})"
        );
    }
    assert_eq!(ClusterStatus::parse(""), None);
    assert_eq!(ClusterStatus::parse("connected"), None);
    // The head reads `clusterStatus` only: the aggregate `clusterState` may be
    // worse while the settled head still prints its own word.
    let mut view = view_with_pairing();
    view.cluster_state = Some(ClusterStateWord::Degraded);
    view.cluster_status = ClusterStatus::Synced;
    let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
    assert_eq!(json["clusterState"], serde_json::json!("degraded"));
    assert_eq!(json["clusterStatus"], serde_json::json!("synced"));
}

#[test]
fn the_golden_ride_block_carries_the_mirrored_workout_read() {
    let plan_json = serde_json::json!({
        "workoutId": "golden-ride",
        "name": "Golden ride",
        "repeatCount": 2,
        "blocks": [
            {"index": 0, "label": "Warm-up", "kind": "warmup", "durationS": 300,
             "target": {"kind": "power", "value": {"kind": "percentFtp", "percent": 50}},
             "cadenceRpm": null},
            {"index": 1, "label": "Work", "kind": "work", "durationS": 60,
             "target": {"kind": "power", "value": {"kind": "percentFtp", "percent": 100}},
             "cadenceRpm": 90}
        ],
        "totalDurationS": 360,
        "totalWorkKj": 50,
        "checksum": "fnv1a64:8b8e988d64ed365f"
    })
    .to_string();
    let mut desired = std::collections::BTreeMap::new();
    desired.insert("watts".to_string(), "200".to_string());
    desired.insert("mode".to_string(), "erg".to_string());
    desired.insert("scale".to_string(), "100".to_string());
    desired.insert("gear".to_string(), "null".to_string());
    let mut view = view_with_pairing();
    view.session = Some(session_view_with_everything());
    view.session_ride = Some(ClusterRideView {
        ride_id: "8f3c2a1b4d5e6f708192a3b4c5d6e7f8".to_string(),
        phase: "running".to_string(),
        host_device_id: "9c1f4a2b7d8e3f6051a2b3c4d5e6f708".to_string(),
        host_device_name: Some("LP-XPS 15".to_string()),
        plan_json: Some(plan_json),
        block_index: Some(1),
        block_label: Some("Sweet Spot".to_string()),
        repeat_index: None,
        started_at_ms: Some(1_766_200_000_000),
        elapsed_ms: 900_000,
        remaining_ms: 480_000,
        block_remaining_ms: 151_000,
        free_ride: false,
        target_w: Some(200),
        control_mode: "erg".to_string(),
        scale_percent: 100,
        ftp_w: 200,
        start_scale_percent: 100,
        effective_ftp_w: 200,
        can_scale_up: true,
        can_scale_down: true,
        gear_level: None,
        desired,
        metrics: ClusterRideMetricsView {
            power_w: Some(210),
            power_age_ms: Some(900),
            heart_rate_bpm: Some(142),
            heart_rate_age_ms: Some(1_100),
            cadence_rpm: Some(88),
            cadence_age_ms: Some(900),
            power_via: None,
            heart_rate_via: Some("Pixel 8".to_string()),
        },
        graph: vec![ClusterRideSampleView {
            t_ms: -119_000,
            power_w: Some(205),
            heart_rate_bpm: Some(140),
        }],
        seq: 412,
        tick: 412,
        now_ms: Some(1_798_342_997_000),
    });
    let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
    let ride = &json["session"]["ride"];
    assert_eq!(ride["rideId"], "8f3c2a1b4d5e6f708192a3b4c5d6e7f8");
    assert_eq!(ride["phase"], "running");
    assert_eq!(ride["hostDeviceId"], "9c1f4a2b7d8e3f6051a2b3c4d5e6f708");
    assert_eq!(ride["hostDeviceName"], "LP-XPS 15");
    assert_eq!(ride["workoutId"], "golden-ride");
    assert_eq!(ride["name"], "Golden ride");
    assert_eq!(ride["plan"]["workoutId"], "golden-ride");
    assert_eq!(
        ride["repeat"],
        serde_json::json!({"count": 2, "min": 1, "max": 99})
    );
    assert_eq!(ride["blockIndex"], 1);
    assert_eq!(ride["blockCount"], 2);
    assert_eq!(ride["elapsedMs"], 900_000);
    assert_eq!(ride["remainingMs"], 480_000);
    assert_eq!(ride["blockRemainingMs"], 151_000);
    assert_eq!(ride["targetW"], 200);
    assert_eq!(ride["controlMode"], "erg");
    assert_eq!(ride["freeTargetMinW"], 25);
    assert_eq!(ride["desired"]["watts"], 200);
    assert_eq!(ride["desired"]["mode"], "erg");
    assert_eq!(ride["desired"]["scale"], "100");
    assert_eq!(ride["desired"]["gear"], serde_json::Value::Null);
    assert_eq!(ride["metrics"]["powerW"], 210);
    assert_eq!(ride["metrics"]["powerAgeMs"], 900);
    assert_eq!(ride["metrics"]["heartRateBpm"], 142);
    assert_eq!(ride["metrics"]["heartRateVia"], "Pixel 8");
    assert_eq!(ride["graph"][0]["tMs"], -119_000);
    assert_eq!(ride["graph"][0]["powerW"], 205);
    assert_eq!(ride["seq"], 412);
    assert_eq!(ride["nowMs"], 1_798_342_997_000i64);
    // No ride read: the block is `null`, never an empty object.
    view.session_ride = None;
    let json = serde_json::to_value(cluster_state_dto(&view)).unwrap();
    assert_eq!(json["session"]["ride"], serde_json::Value::Null);
}
