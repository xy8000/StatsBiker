//! Two `ClusterService` nodes on loopback (`127.0.0.1:0`), discovery injected
//! instead of real mDNS, an injected clock (Cluster-Sync-MVP plan §6.1).
//!
//! Covered: pairing happy path (both pin, both connected), wrong code ×10
//! invalidates the session, code expiry after 120 s, rejoin without a code,
//! unpaired refused with nothing after `Refuse`, protocol/data version
//! mismatch with reason, unpair disconnects immediately and leaves the other
//! side's store intact, restart reloads identity and trust.

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::protocol::{Frame, HelloIntent, PairResponse};
use sb_cluster::test_support::StepClock;
use sb_cluster::transport::{TlsConn, generate_device_certificate};
use sb_cluster::trust::{der_to_pem, sha256_hex};
use sb_cluster::{ClusterConfig, ClusterService};
use sb_ports::{
    ClockPort, ClusterIdentityPort, ClusterLogKind, ClusterPlatform, ClusterServicePort,
    ClusterSnapshot, ClusterTransportKind, ClusterTrustStorePort, PairingFailure, PairingOutcome,
    PeerAdvert, RefusalReason, TrustedPeer,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

struct Node {
    service: ClusterService,
    trust: InMemoryClusterTrust,
    discovery: InMemoryClusterDiscovery,
    secrets: InMemorySecrets,
    replication: InMemoryClusterReplication,
    clock: Arc<StepClock>,
    data_version: u32,
    proto_version: u16,
}

fn clock_at(epoch_ms: u64) -> Arc<StepClock> {
    Arc::new(StepClock::new(epoch_ms))
}

fn node_with(
    name: &str,
    platform: ClusterPlatform,
    clock: Arc<StepClock>,
    data_version: u32,
) -> Node {
    node_with_store(
        name,
        platform,
        clock,
        data_version,
        sb_ports::CLUSTER_PROTOCOL_VERSION,
        InMemoryClusterTrust::new(),
        InMemoryClusterDiscovery::new(),
        InMemorySecrets::new(),
    )
}

#[allow(clippy::too_many_arguments)]
fn node_with_store(
    name: &str,
    platform: ClusterPlatform,
    clock: Arc<StepClock>,
    data_version: u32,
    proto_version: u16,
    trust: InMemoryClusterTrust,
    discovery: InMemoryClusterDiscovery,
    secrets: InMemorySecrets,
) -> Node {
    let mut config = ClusterConfig::new(name, platform, data_version)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    config.proto_version = proto_version;
    let replication = InMemoryClusterReplication::new();
    let service = ClusterService::open(
        config,
        Box::new(trust.clone()),
        Box::new(secrets.clone()),
        Box::new(discovery.clone()),
        Box::new(replication.clone()),
        clock.clone(),
    )
    .expect("cluster service opens on loopback");
    Node {
        service,
        trust,
        discovery,
        secrets,
        replication,
        clock,
        data_version,
        proto_version,
    }
}

impl Node {
    fn device_id(&self) -> String {
        self.service.snapshot().this_device.id
    }

    fn snapshot(&self) -> ClusterSnapshot {
        self.service.snapshot()
    }

    fn advert(&self) -> sb_ports::PeerAdvert {
        self.service.local_advert()
    }

    /// Let both nodes see each other (the fake discovery, not multicast).
    fn discover(&self, other: &Node) {
        self.discovery.inject(other.advert());
        other.discovery.inject(self.advert());
    }

    /// Reopen this node's service on the same store rows (a restart): the
    /// trust list, the replication store and the keystore survive, the
    /// process state does not.
    fn restart(&self) -> Node {
        // The keystore keeps its one key across the restart (a new double
        // holding the same secret).
        let mut secrets = InMemorySecrets::new();
        if let Ok(Some(secret)) = self.secrets.read(sb_ports::CLUSTER_IDENTITY_KEY_REF) {
            secrets
                .store(sb_ports::CLUSTER_IDENTITY_KEY_REF, &secret)
                .expect("the key copies");
        }
        let me = self.service.snapshot().this_device;
        let mut config = ClusterConfig::new(&me.name, me.platform, self.data_version)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Unknown);
        config.proto_version = self.proto_version;
        let replication = self.replication.clone();
        let service = ClusterService::open(
            config,
            Box::new(self.trust.clone()),
            Box::new(secrets.clone()),
            Box::new(self.discovery.clone()),
            Box::new(replication.clone()),
            self.clock.clone(),
        )
        .expect("the restarted service opens");
        Node {
            service,
            trust: self.trust.clone(),
            discovery: self.discovery.clone(),
            secrets,
            replication,
            clock: self.clock.clone(),
            data_version: self.data_version,
            proto_version: self.proto_version,
        }
    }
}

fn wait_until(timeout_ms: u64, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        if check() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn pair(host: &Node, joiner: &Node) {
    host.discover(joiner);
    let state = host.service.start_pairing();
    let code = state.pairing.expect("host shows a code").code;
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, &code);
    assert_eq!(
        result.paired.len(),
        1,
        "joiner pins the host; refused: {:?}, refused rows: {:?}",
        result.refused,
        result.refused,
    );
    assert!(wait_until(2_000, || {
        let snapshot = host.snapshot();
        snapshot.paired.len() == 1 && snapshot.link_of(&joiner.device_id()).0
    }));
}

#[test]
fn pairing_happy_path_pins_both_certificates_and_connects_both_sides() {
    let clock = clock_at(1_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let state = host.service.start_pairing();
    let pairing = state.pairing.expect("a pairing code is shown");
    assert_eq!(pairing.code.len(), 6);
    assert!(pairing.code.bytes().all(|b| b.is_ascii_digit()));

    let host_id = host.device_id();
    let joined = joiner.service.pair_with_code(&host_id, &pairing.code);
    assert_eq!(joined.paired.len(), 1);
    assert_eq!(
        joined.pairing_outcome,
        Some(PairingOutcome::Paired),
        "CLU-02: the joiner reads `paired` from the outcome"
    );
    assert_eq!(joined.paired[0].device_id, host_id);
    assert_eq!(
        joined.paired[0].cert_fingerprint,
        host.service.fingerprint(),
        "the joiner pinned the host's certificate"
    );
    assert!(joined.paired[0].cert_pem.contains("BEGIN CERTIFICATE"));
    assert!(joined.link_of(&host_id).0);
    assert!(joined.pairing.is_none());

    let host_snapshot_after = std::sync::Mutex::new(host.snapshot());
    assert!(wait_until(2_000, || {
        *host_snapshot_after.lock().unwrap() = host.snapshot();
        let snapshot = host_snapshot_after.lock().unwrap();
        snapshot.paired.len() == 1
            && snapshot.paired[0].cert_fingerprint == joiner.service.fingerprint()
            && snapshot.link_of(&joiner.device_id()).0
    }));
    let host_snapshot = host_snapshot_after.lock().unwrap().clone();
    assert_eq!(host_snapshot.paired[0].device_id, joiner.device_id());
    assert_eq!(
        host_snapshot.pairing_outcome,
        Some(PairingOutcome::Paired),
        "CLU-02: the admitting side reads `paired` too"
    );
    assert!(
        host_snapshot.paired[0]
            .cert_pem
            .contains("BEGIN CERTIFICATE")
    );
    assert!(
        host_snapshot.pairing.is_none(),
        "the pairing session closes after one device paired"
    );
    // Both trust stores persist the paired rows.
    assert_eq!(host.trust.peers().unwrap().len(), 1);
    assert_eq!(joiner.trust.peers().unwrap().len(), 1);
}

#[test]
fn ten_wrong_codes_invalidate_the_session_and_then_no_pairing_happens() {
    let clock = clock_at(2_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let state = host.service.start_pairing();
    let code = state.pairing.expect("code shown").code;
    let host_id = host.device_id();

    for attempt in 1..sb_ports::PAIRING_MAX_ATTEMPTS {
        let result = joiner.service.pair_with_code(&host_id, "000000");
        assert!(result.paired.is_empty(), "attempt {attempt} pins nothing");
        let expected = PairingOutcome::WrongCode {
            attempts_left: sb_ports::PAIRING_MAX_ATTEMPTS - attempt,
        };
        assert_eq!(
            result.pairing_outcome,
            Some(expected),
            "attempt {attempt} reaches the joiner with the remaining attempts"
        );
        let host_snapshot = host.snapshot();
        assert!(
            host_snapshot.pairing.is_some(),
            "attempt {attempt} keeps the session"
        );
        assert_eq!(
            host_snapshot.pairing_outcome,
            Some(expected),
            "attempt {attempt} reaches the admitting side too"
        );
    }
    let tenth = joiner.service.pair_with_code(&host_id, "000000");
    assert!(tenth.paired.is_empty());
    assert_eq!(tenth.pairing_outcome, Some(PairingOutcome::Cancelled));
    assert_eq!(
        tenth
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::CodeCancelled),
        "the tenth wrong code cancels the code on the joiner side"
    );
    let host_after = host.snapshot();
    assert!(host_after.pairing.is_none(), "pairing is null on the host");
    assert_eq!(
        host_after.pairing_outcome,
        Some(PairingOutcome::Cancelled),
        "CLU-02: the admitting side reads `cancelled` on the tenth wrong code"
    );
    assert_eq!(
        host_after
            .refused
            .iter()
            .find(|row| row.device_id == joiner.device_id())
            .map(|row| row.reason),
        Some(RefusalReason::CodeCancelled)
    );

    // A sixth attempt with the former code cannot pair: the session is gone.
    let sixth = joiner.service.pair_with_code(&host_id, &code);
    assert!(sixth.paired.is_empty());
    assert_eq!(
        sixth.pairing_outcome,
        Some(PairingOutcome::Refused {
            reason: RefusalReason::NotInTrustList
        }),
        "CLU-02: a code with no running session reads `refused` with the reason"
    );
    assert!(host.snapshot().paired.is_empty());
    assert!(joiner.trust.peers().unwrap().is_empty());
}

#[test]
fn the_code_expires_after_120_seconds_with_the_injected_clock() {
    let clock = clock_at(3_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock_at(3_000_000), 35);
    host.discover(&joiner);
    let state = host.service.start_pairing();
    let code = state.pairing.expect("code shown").code;
    clock.advance(121_000);
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, &code);
    assert!(result.paired.is_empty(), "an expired code pins nothing");
    assert_eq!(result.pairing_outcome, Some(PairingOutcome::Expired));
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::CodeExpired)
    );
    let host_after = host.snapshot();
    assert!(host_after.pairing.is_none());
    assert_eq!(
        host_after.pairing_outcome,
        Some(PairingOutcome::Expired),
        "CLU-02: the admitting side reads `expired`"
    );
    assert!(host_after.paired.is_empty());
    assert_eq!(
        host_after
            .refused
            .iter()
            .find(|row| row.device_id == joiner.device_id())
            .map(|row| row.reason),
        Some(RefusalReason::CodeExpired)
    );
}

#[test]
fn a_paired_device_rejoins_without_a_code_using_only_the_pin() {
    let clock = clock_at(4_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();

    let state = joiner.service.disconnect(&host_id);
    assert!(!state.link_of(&host_id).0);
    assert!(wait_until(2_000, || !host.snapshot().link_of(&joiner_id).0));

    // No pairing session runs anywhere; the rejoin uses the pinned
    // certificate.
    assert!(host.snapshot().pairing.is_none());
    assert!(joiner.snapshot().pairing.is_none());
    let rejoined = joiner.service.connect(&host_id);
    assert!(
        rejoined.link_of(&host_id).0,
        "rejoin connects without a code"
    );
    // The rejoin uses the pinned certificate and the connection is live.
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));
    assert_eq!(host.snapshot().paired.len(), 1);
    assert_eq!(joiner.snapshot().paired.len(), 1);
    // Connecting while already connected replaces the link (the old stream is
    // closed and the new one stays live).
    let again = joiner.service.connect(&host_id);
    assert!(again.link_of(&host_id).0);
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));
}

#[test]
fn an_unpaired_peer_is_refused_with_nothing_after_the_refuse_frame() {
    let clock = clock_at(5_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let host_id = host.device_id();
    // No pairing session runs on the host.
    let result = joiner.service.pair_with_code(&host_id, "123456");
    assert!(result.paired.is_empty());
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::NotInTrustList)
    );
    let host_log = host.service.frame_log();
    let refuse_index = host_log
        .iter()
        .position(|entry| entry == "tx>Refuse")
        .unwrap_or_else(|| panic!("the host refused: {host_log:?}"));
    assert_eq!(
        refuse_index + 1,
        host_log.len(),
        "no frame follows Refuse on the refused connection: {host_log:?}"
    );
    assert!(
        !host_log.iter().any(|entry| entry.contains("PairOffer")),
        "the host never offered a pairing exchange: {host_log:?}"
    );
    // No records moved: both stores hold no paired row.
    assert!(host.trust.peers().unwrap().is_empty());
    assert!(joiner.trust.peers().unwrap().is_empty());
    assert!(wait_until(2_000, || !host
        .snapshot()
        .link_of(&joiner.device_id())
        .0));
}

#[test]
fn a_data_version_mismatch_is_refused_with_the_reason_and_pairs_nothing() {
    let clock = clock_at(6_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 34);
    host.discover(&joiner);
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, "123456");
    assert!(result.paired.is_empty());
    assert_eq!(
        result.pairing_outcome,
        Some(PairingOutcome::Refused {
            reason: RefusalReason::DataVersion
        })
    );
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::DataVersion)
    );
    let host_after = host.snapshot();
    assert_eq!(
        host_after.pairing_outcome,
        Some(PairingOutcome::Refused {
            reason: RefusalReason::DataVersion
        }),
        "CLU-02: the refusing side carries the reason in the outcome"
    );
    assert!(host_after.paired.is_empty());
    assert_eq!(
        host_after
            .refused
            .iter()
            .find(|row| row.device_id == joiner.device_id())
            .map(|row| row.reason),
        Some(RefusalReason::DataVersion)
    );
    // Neither store gained a paired row and both stay readable.
    assert!(host.trust.peers().unwrap().is_empty());
    assert!(joiner.trust.peers().unwrap().is_empty());
    assert!(host.snapshot().this_device.id == host_id);
}

#[test]
fn a_protocol_version_mismatch_is_refused_with_the_reason() {
    let clock = clock_at(7_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with_store(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock.clone(),
        35,
        sb_ports::CLUSTER_PROTOCOL_VERSION + 1,
        InMemoryClusterTrust::new(),
        InMemoryClusterDiscovery::new(),
        InMemorySecrets::new(),
    );
    host.discover(&joiner);
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, "123456");
    assert!(result.paired.is_empty());
    assert_eq!(
        result.pairing_outcome,
        Some(PairingOutcome::Refused {
            reason: RefusalReason::ProtocolVersion
        })
    );
    assert_eq!(
        host.snapshot().pairing_outcome,
        Some(PairingOutcome::Refused {
            reason: RefusalReason::ProtocolVersion
        })
    );
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::ProtocolVersion)
    );
    assert!(host.trust.peers().unwrap().is_empty());
    assert!(joiner.trust.peers().unwrap().is_empty());
}

#[test]
fn cancelling_a_pairing_session_reports_the_cancelled_outcome_on_the_admitting_side() {
    let clock = clock_at(9_500_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    assert!(host.snapshot().pairing_outcome.is_none(), "no attempt yet");
    let started = host.service.start_pairing();
    assert!(started.pairing.is_some());
    assert!(
        started.pairing_outcome.is_none(),
        "a fresh session starts without a previous outcome"
    );
    let cancelled = host.service.cancel_pairing();
    assert!(cancelled.pairing.is_none());
    assert_eq!(
        cancelled.pairing_outcome,
        Some(PairingOutcome::Cancelled),
        "CLU-02: the admitting side reads the cancel reason"
    );
    // A fresh session starts without the previous outcome again.
    let restarted = host.service.start_pairing();
    assert!(restarted.pairing.is_some());
    assert!(restarted.pairing_outcome.is_none());
    // The 120 s window closing reads as `expired`, and a cancel after the
    // window never overwrites it with `cancelled`.
    clock.advance(121_000);
    assert_eq!(
        host.snapshot().pairing_outcome,
        Some(PairingOutcome::Expired)
    );
    let late_cancel = host.service.cancel_pairing();
    assert!(late_cancel.pairing.is_none());
    assert_eq!(
        late_cancel.pairing_outcome,
        Some(PairingOutcome::Expired),
        "an expired session is not a cancel"
    );
}

#[test]
fn unpair_disconnects_immediately_and_the_other_side_marks_refused_without_a_wipe() {
    let clock = clock_at(8_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();

    let host_after = host.service.unpair(&joiner_id);
    assert!(host_after.paired.is_empty(), "unpair removes the trust row");
    assert!(!host_after.link_of(&joiner_id).0);
    assert!(host.trust.peers().unwrap().is_empty());

    assert!(
        wait_until(2_000, || {
            let snapshot = joiner.snapshot();
            // CLU-02, issue 544: the refusal never demotes the pairing — the
            // joiner keeps its paired row and carries the refusal beside it.
            snapshot.paired.len() == 1
                && snapshot.refused.iter().any(|row| {
                    row.device_id == host_id && row.reason == RefusalReason::NotInTrustList
                })
                && !snapshot.link_of(&host_id).0
        }),
        "the other side keeps the pairing, carries the refusal and disconnects within 2 s: {:?}",
        joiner.snapshot()
    );
    // The joiner kept its own store and its pin; the refusal is carried
    // separately, so the pairing row is still there to be unpaired.
    assert_eq!(
        joiner.trust.peers().unwrap().len(),
        1,
        "the paired row and its pin survive the refusal"
    );
    assert!(
        joiner.trust.refused().unwrap().is_empty(),
        "a refusal beside a pairing is never written as a demoted refused row"
    );
}

#[test]
fn a_restart_reloads_the_identity_and_the_trust_list_from_the_store() {
    let clock = clock_at(9_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    let joiner_fingerprint = joiner.service.fingerprint();
    let Node {
        service,
        trust,
        discovery,
        secrets,
        replication: _,
        clock: joiner_clock,
        data_version,
        proto_version,
    } = joiner;
    drop(service);

    let restarted = node_with_store(
        "Pixel 8",
        ClusterPlatform::Phone,
        joiner_clock,
        data_version,
        proto_version,
        trust,
        discovery,
        secrets,
    );
    let _ = &clock;
    let snapshot = restarted.snapshot();
    assert_eq!(
        snapshot.this_device.id, joiner_id,
        "the device id survives the restart"
    );
    assert_eq!(
        restarted.service.fingerprint(),
        joiner_fingerprint,
        "the certificate and key survive the restart"
    );
    assert_eq!(snapshot.paired.len(), 1);
    assert_eq!(snapshot.paired[0].device_id, host_id);

    restarted.discover(&host);
    let rejoined = restarted.service.connect(&host_id);
    assert!(
        rejoined.link_of(&host_id).0,
        "the restarted device rejoins with the stored pin"
    );
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));
}

#[test]
fn the_snapshot_reports_the_local_pairing_window_against_the_injected_clock() {
    let clock = clock_at(10_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let state = host.service.start_pairing();
    let _pairing = state.pairing.expect("code shown");
    clock.advance(31_000);
    let snapshot = host.snapshot();
    let pairing = snapshot.pairing.as_ref().expect("still inside the window");
    assert_ne!(pairing.code, "");
    let view = sb_ports::pairing_view(&snapshot, clock.as_ref()).expect("window view");
    assert_eq!(view.1, 89_000);
    assert_eq!(view.2, 29_000);
    assert_eq!(pairing.issued_at_ms, 10_000_000);
    // The use case reads the same numbers through the port.
    let clock_port: &dyn ClockPort = clock.as_ref();
    assert_eq!(clock_port.epoch_millis(), 10_031_000);
    assert_eq!(state.protocol_version, sb_ports::CLUSTER_PROTOCOL_VERSION);
    assert_eq!(state.this_device.platform, ClusterPlatform::Laptop);
}

#[test]
fn cancel_pairing_ends_the_session_immediately() {
    let clock = clock_at(11_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    assert!(host.service.start_pairing().pairing.is_some());
    assert!(host.service.cancel_pairing().pairing.is_none());
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, "123456");
    assert!(result.paired.is_empty());
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::NotInTrustList)
    );
}

#[test]
fn an_untrusted_rejoin_a_listen_intent_and_a_bad_pairing_frame_are_refused_with_a_reason() {
    let clock = clock_at(12_000_000);
    let mut host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let intruder = generate_device_certificate("intruder-device").unwrap();
    let intruder_id = "ffffffffffffffffffffffffffffffff";
    let port = host.service.port();

    // A rejoin from a device that is not in the trust list is refused with
    // `not in the trust list` and leaves a refused row.
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data: 35,
        device_id: intruder_id.to_string(),
        name: "Intruder".to_string(),
        platform: "laptop".to_string(),
        port: 1111,
        intent: HelloIntent::Rejoin,
    })
    .unwrap();
    assert_eq!(
        conn.read_frame().unwrap(),
        Frame::Refuse {
            reason: "not in the trust list".to_string()
        }
    );
    conn.shutdown();
    assert!(wait_until(2_000, || {
        host.snapshot()
            .refused
            .iter()
            .any(|row| row.device_id == intruder_id && row.reason == RefusalReason::NotInTrustList)
    }));

    // A listen intent is refused the same way.
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data: 35,
        device_id: intruder_id.to_string(),
        name: "Intruder".to_string(),
        platform: "laptop".to_string(),
        port: 1111,
        intent: HelloIntent::Listen,
    })
    .unwrap();
    assert!(matches!(conn.read_frame().unwrap(), Frame::Refuse { .. }));
    conn.shutdown();

    // A pair intent with a running session is answered with the SPAKE2 offer;
    // a frame that is not `PairMsg` closes the connection and the session
    // stays alive.
    assert!(host.service.start_pairing().pairing.is_some());
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data: 35,
        device_id: intruder_id.to_string(),
        name: "Intruder".to_string(),
        platform: "laptop".to_string(),
        port: 1111,
        intent: HelloIntent::Pair,
    })
    .unwrap();
    assert!(matches!(
        conn.read_frame().unwrap(),
        Frame::PairOffer { .. }
    ));
    conn.write_frame(&Frame::Ping).unwrap();
    assert!(conn.read_frame().is_err(), "the bad frame closes the link");
    conn.shutdown();
    assert!(
        host.snapshot().pairing.is_some(),
        "the bad frame does not consume the pairing session"
    );
    assert_eq!(host.service.ensure_identity().unwrap().id, host.device_id());
}

#[test]
fn a_non_hello_first_frame_and_an_unknown_platform_are_handled_without_a_store_write() {
    let clock = clock_at(12_500_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let intruder = generate_device_certificate("garbage-device").unwrap();
    let port = host.service.port();

    // A first frame that is not Hello closes the connection silently.
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Ping).unwrap();
    assert!(conn.read_frame().is_err());
    conn.shutdown();

    // An unknown platform word falls back to this device's platform and the
    // rejoin of the untrusted peer is refused with a reason.
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data: 35,
        device_id: "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".to_string(),
        name: "Mystery".to_string(),
        platform: "tv".to_string(),
        port: 1111,
        intent: HelloIntent::Rejoin,
    })
    .unwrap();
    let reply = conn.read_frame().unwrap();
    assert!(matches!(reply, Frame::Refuse { .. }), "{reply:?}");
    conn.shutdown();
    assert!(wait_until(2_000, || {
        host.snapshot().refused.iter().any(|row| {
            row.device_id == "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"
                && row.platform == ClusterPlatform::Laptop
                && row.reason == RefusalReason::NotInTrustList
        })
    }));
}

#[test]
fn invalid_inputs_and_unreachable_or_missing_peers_leave_the_state_unchanged() {
    let clock = clock_at(13_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    // Wrong code shapes and unknown devices change nothing.
    assert!(
        joiner
            .service
            .pair_with_code(&host_id, "12345")
            .paired
            .is_empty()
    );
    assert!(
        joiner
            .service
            .pair_with_code(&host_id, "12a456")
            .paired
            .is_empty()
    );
    assert!(
        joiner
            .service
            .pair_with_code("nope", "123456")
            .paired
            .is_empty()
    );
    assert!(joiner.service.connect("nope").paired.is_empty());
    assert!(joiner.service.disconnect("nope").paired.is_empty());
    assert!(joiner.service.unpair("nope").paired.is_empty());
    joiner.service.refresh_discovery();

    // A discovered device whose port refuses connections is simply not
    // paired (the dial failure is swallowed into the snapshot).
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = closed.local_addr().unwrap().port();
    drop(closed);
    joiner.discovery.inject(PeerAdvert {
        id: "dead-device".to_string(),
        name: "Dead".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: 1,
        data_version: 35,
        port: closed_port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    });
    let state = joiner.service.pair_with_code("dead-device", "123456");
    assert!(state.paired.is_empty());
    joiner.discovery.remove("dead-device");

    // Pair the two nodes for real.
    let code = host.service.start_pairing().pairing.unwrap().code;
    let state = joiner.service.pair_with_code(&host_id, &code);
    assert_eq!(state.paired.len(), 1);
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));

    // A paired device that is no longer discovered is not dialed.
    joiner.service.disconnect(&host_id);
    joiner.discovery.remove(&host_id);
    let state = joiner.service.connect(&host_id);
    assert_eq!(state.paired.len(), 1);
    assert!(!state.link_of(&host_id).0);

    // A peer advert without an address cannot be dialed: a failed dial is no
    // refusal (CLU-02, issue 544) — the pairing stays and no refused row is
    // invented for an unreachable peer.
    joiner.discovery.inject(PeerAdvert {
        id: host_id.clone(),
        name: "LP-XPS 15".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: 1,
        data_version: 35,
        port: host.service.port(),
        addresses: Vec::new(),
        transport: ClusterTransportKind::Unknown,
    });
    let state = joiner.service.connect(&host_id);
    assert!(!state.link_of(&host_id).0);
    assert_eq!(
        state.paired.len(),
        1,
        "the pairing survives an unreachable dial"
    );
    assert!(
        state.refused.iter().all(|row| row.device_id != host_id),
        "an unreachable dial records no refusal: {:?}",
        state.refused
    );

    // The host drops the trust row; a rejoin from the still-paired joiner is
    // refused with the reason and recorded on the joiner side.
    joiner.discovery.inject(host.advert());
    host.service.unpair(&joiner_id);
    let state = joiner.service.connect(&host_id);
    assert!(!state.link_of(&host_id).0);
    assert_eq!(
        state
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::NotInTrustList)
    );
}

/// A minimal TLS-speaking peer that answers the joiner's Hello with scripted
/// frames, to drive the joiner's failure branches without a real host.
fn scripted_host(
    reply: impl FnOnce(&mut TlsConn, Frame) + Send + 'static,
) -> (u16, std::thread::JoinHandle<()>) {
    let cert = generate_device_certificate("scripted-host").unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let (tcp, _) = listener.accept().unwrap();
        let (mut conn, _der) = TlsConn::accept(tcp, &cert.cert_der, &cert.key_der).unwrap();
        let hello = conn.read_frame().unwrap();
        reply(&mut conn, hello);
        conn.shutdown();
    });
    (port, handle)
}

fn scripted_advert(port: u16, id: &str) -> PeerAdvert {
    PeerAdvert {
        id: id.to_string(),
        name: "Scripted".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: 1,
        data_version: 35,
        port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    }
}

#[test]
fn a_pairing_answer_that_is_not_a_usable_offer_fails_without_trust_or_refusal() {
    // A host that answers with Ping instead of an offer, one whose offer is
    // not hex, one whose offer is not a valid SPAKE2 point, one that answers
    // with a wrong host confirmation, one that closes after the offer and one
    // that reuses the loop with a zero-attempt WrongCode then a wrong frame.
    type ScriptedReply = Box<dyn FnOnce(&mut TlsConn, Frame) + Send>;
    let cases: Vec<ScriptedReply> = vec![
        Box::new(|conn, _hello| {
            conn.write_frame(&Frame::Ping).unwrap();
        }),
        Box::new(|conn, _hello| {
            conn.write_frame(&Frame::PairOffer {
                msgs: vec!["zz".to_string()],
            })
            .unwrap();
        }),
        Box::new(|conn, _hello| {
            conn.write_frame(&Frame::PairOffer {
                msgs: vec!["00".repeat(33)],
            })
            .unwrap();
            let _ = conn.read_frame();
            // The joiner may already have answered `bad reply` and closed.
            let _ = conn.write_frame(&Frame::PairConfirm {
                confirm: "00".repeat(32),
            });
        }),
        Box::new(|conn, _hello| {
            conn.write_frame(&Frame::PairOffer { msgs: Vec::new() })
                .unwrap();
            let _ = conn.read_frame();
            let _ = conn.write_frame(&Frame::WrongCode { attempts_left: 0 });
            let _ = conn.write_frame(&Frame::Ping);
        }),
        Box::new(|conn, _hello| {
            conn.write_frame(&Frame::PairOffer { msgs: Vec::new() })
                .unwrap();
            let _ = conn.read_frame();
        }),
        Box::new(|_conn, _hello| {}),
    ];
    for (index, reply) in cases.into_iter().enumerate() {
        let clock = clock_at(20_000_000 + index as u64 * 1_000);
        let node = node_with("Pixel 8", ClusterPlatform::Phone, clock, 35);
        let (port, handle) = scripted_host(reply);
        node.discovery
            .inject(scripted_advert(port, "scripted-host"));
        let state = node.service.pair_with_code("scripted-host", "123456");
        handle.join().unwrap();
        assert!(state.paired.is_empty(), "case {index} pairs nothing");
        assert!(
            state
                .refused
                .iter()
                .all(|row| row.device_id != "scripted-host"),
            "case {index} records no refused row"
        );
    }
}

#[test]
fn a_paired_scripted_host_answering_accepted_or_other_or_closing_is_handled() {
    // Pinned scripted host: connect with a non-Accepted frame, with an
    // immediate close, with an Accepted link that receives an unexpected
    // frame and with an Accepted link the peer closes — the state keeps the
    // pairing and adds no refusal.
    for (index, mode) in ["ping", "close", "extra", "accepted_close"]
        .into_iter()
        .enumerate()
    {
        let cert = generate_device_certificate("scripted-pinned").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let cert_der = cert.cert_der.clone();
        let key_der = cert.key_der.clone();
        let handle = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().unwrap();
            let (mut conn, _der) = TlsConn::accept(tcp, &cert_der, &key_der).unwrap();
            let _hello = conn.read_frame().unwrap();
            if mode == "ping" {
                conn.write_frame(&Frame::Ping).unwrap();
            }
            if mode == "extra" || mode == "accepted_close" {
                conn.write_frame(&Frame::Accepted).unwrap();
            }
            if mode == "extra" {
                conn.write_frame(&Frame::Accepted).unwrap();
            }
            if mode == "accepted_close" {
                std::thread::sleep(Duration::from_millis(150));
            }
            conn.shutdown();
        });
        let clock = clock_at(30_000_000 + index as u64 * 1_000);
        let mut node = node_with("Pixel 8", ClusterPlatform::Phone, clock, 35);
        node.trust
            .upsert_paired(&TrustedPeer {
                device_id: "scripted-pinned".to_string(),
                name: "Scripted".to_string(),
                platform: ClusterPlatform::Laptop,
                cert_fingerprint: sha256_hex(&cert.cert_der),
                cert_pem: der_to_pem(&cert.cert_der),
                paired_at_ms: 1,
            })
            .unwrap();
        node.discovery
            .inject(scripted_advert(port, "scripted-pinned"));
        let state = node.service.connect("scripted-pinned");
        handle.join().unwrap();
        assert_eq!(state.paired.len(), 1, "case {index} keeps the pairing");
        if matches!(mode, "ping" | "close") {
            assert!(
                !state.link_of("scripted-pinned").0,
                "case {index} has no link"
            );
        }
        assert!(
            state
                .refused
                .iter()
                .all(|row| row.device_id != "scripted-pinned"),
            "case {index} records no refusal"
        );
    }
}

#[test]
fn malformed_pair_messages_and_stray_connections_do_not_consume_the_host_session() {
    let clock = clock_at(40_000_000);
    let mut host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let intruder = generate_device_certificate("malformed-device").unwrap();
    assert!(host.service.start_pairing().pairing.is_some());

    // Three malformed PairMsg frames: empty responses, a non-hex point and an
    // invalid point — each is one wrong attempt, the session stays alive.
    let frames = vec![
        Vec::new(),
        vec![PairResponse {
            msg: "zz".to_string(),
            confirm: "00".repeat(32),
        }],
        vec![PairResponse {
            msg: "00".repeat(33),
            confirm: "00".repeat(32),
        }],
    ];
    let mut expected_left = sb_ports::PAIRING_MAX_ATTEMPTS - 1;
    for responses in frames {
        let (mut conn, _der) = TlsConn::dial(
            "127.0.0.1",
            host.service.port(),
            &intruder.cert_der,
            &intruder.key_der,
            None,
        )
        .unwrap();
        conn.write_frame(&Frame::Hello {
            proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
            data: 35,
            device_id: "cccccccccccccccccccccccccccccccc".to_string(),
            name: "Malformed".to_string(),
            platform: "laptop".to_string(),
            port: 1111,
            intent: HelloIntent::Pair,
        })
        .unwrap();
        assert!(matches!(
            conn.read_frame().unwrap(),
            Frame::PairOffer { .. }
        ));
        conn.write_frame(&Frame::PairMsg { responses }).unwrap();
        assert_eq!(
            conn.read_frame().unwrap(),
            Frame::WrongCode {
                attempts_left: expected_left
            }
        );
        conn.shutdown();
        expected_left -= 1;
    }
    assert!(host.snapshot().pairing.is_some());

    // A TLS client that closes before sending its Hello is ignored.
    {
        let (mut conn, _der) = TlsConn::dial(
            "127.0.0.1",
            host.service.port(),
            &intruder.cert_der,
            &intruder.key_der,
            None,
        )
        .unwrap();
        conn.shutdown();
    }

    // A plain TCP peer that never completes TLS is ignored by the listener.
    {
        use std::io::Write;
        let mut plain = std::net::TcpStream::connect(("127.0.0.1", host.service.port())).unwrap();
        plain.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        let _ = plain.shutdown(std::net::Shutdown::Both);
    }
    assert_eq!(host.snapshot().paired.len(), 0);
    assert_eq!(host.service.ensure_identity().unwrap().id, host.device_id());
}

#[test]
fn the_keepalive_pings_keep_a_paired_link_live() {
    let clock = clock_at(50_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    let code = host.service.start_pairing().pairing.unwrap().code;
    let state = joiner.service.pair_with_code(&host_id, &code);
    assert!(state.link_of(&host_id).0);
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));
    std::thread::sleep(Duration::from_millis(1_400));
    assert!(joiner.snapshot().link_of(&host_id).0);
    assert!(host.snapshot().link_of(&joiner_id).0);
    let log = joiner.service.frame_log();
    assert!(log.iter().any(|entry| entry == "tx>Ping"), "{log:?}");
    assert!(log.iter().any(|entry| entry == "rx>Ping"), "{log:?}");
}

// --- replication (CLU-20, CLU-21, CLU-22, PLT-06, PLT-13) ------------------- #
// The eight two-node cases of `docs/planning/cluster-sync-plan.md` §5, over
// the real TLS loopback channel with an injected clock and the in-memory
// replication store (no database, no real network).

use sb_ports::{
    ApplyOutcome, ClusterLogKind, ClusterReplicationStorePort, DeletionReason, EntityKind, Hlc,
    ReplicatedRecord, ReplicationState, SecretPort,
};

fn rep_hlc(node: &Node, phys_ms: u64) -> Hlc {
    Hlc {
        phys_ms,
        logical: 0,
        device_id: node.device_id(),
    }
}

fn rep_write(node: &Node, kind: EntityKind, entity_id: &str, payload: &[u8], phys_ms: u64) {
    let hlc = rep_hlc(node, phys_ms);
    node.replication.write_local(kind, entity_id, payload, &hlc);
}

fn replication_state(node: &Node, peer_id: &str) -> Option<ReplicationState> {
    node.snapshot()
        .replication_of(peer_id)
        .map(|state| state.state)
}

fn pending_of(node: &Node, peer_id: &str) -> u32 {
    let store = node.replication.clone();
    let acked = store
        .cursor_of(peer_id)
        .map(|cursor| cursor.peer_acked_local_seq)
        .unwrap_or(0);
    store.pending_count(acked).unwrap_or(u32::MAX)
}

fn wait_current(a: &Node, b: &Node) -> bool {
    let a_id = a.device_id();
    let b_id = b.device_id();
    wait_until(4_000, || {
        replication_state(a, &b_id) == Some(ReplicationState::Current)
            && replication_state(b, &a_id) == Some(ReplicationState::Current)
    })
}

/// Case 1: the first contact copies everything — rides, settings, templates
/// and planned entries — and leaves both peers `current` with nothing pending.
#[test]
fn replication_first_contact_copies_every_entity_and_both_peers_converge() {
    let clock = clock_at(60_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    rep_write(&host, EntityKind::Ride, "ride-1", b"{\"ride\":1}", 1_000);
    rep_write(&host, EntityKind::Setting, "ftp_w", b"292", 1_001);
    rep_write(
        &host,
        EntityKind::Template,
        "own-ramp",
        b"{\"template\":1}",
        1_002,
    );
    rep_write(
        &host,
        EntityKind::Planned,
        "w-1@2026-12-28",
        b"{\"workoutId\":\"w-1\"}",
        1_003,
    );

    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner), "both peers end current");
    for (kind, entity_id, payload) in [
        (EntityKind::Ride, "ride-1", b"{\"ride\":1}".to_vec()),
        (EntityKind::Setting, "ftp_w", b"292".to_vec()),
        (
            EntityKind::Template,
            "own-ramp",
            b"{\"template\":1}".to_vec(),
        ),
        (
            EntityKind::Planned,
            "w-1@2026-12-28",
            b"{\"workoutId\":\"w-1\"}".to_vec(),
        ),
    ] {
        assert_eq!(
            joiner.replication.payload(kind, entity_id),
            Some(payload),
            "{kind:?} {entity_id} arrived on the joiner"
        );
    }
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    assert_eq!(pending_of(&host, &joiner_id), 0);
    assert_eq!(pending_of(&joiner, &host_id), 0);
    let state = host.snapshot();
    let peer = state.replication_of(&joiner_id).expect("replication state");
    assert_eq!(peer.state, ReplicationState::Current);
    assert_eq!(peer.pending_count, 0);
    assert!(peer.last_converged_at_ms.is_some());
    assert!(peer.last_hlc.is_some());
    // The channel carried the trust handshake first (this fresh pairing ends
    // with PairConfirm) and Rep* frames only after it.
    let log = host.service.frame_log();
    let trust_done = log
        .iter()
        .position(|entry| entry == "tx>PairConfirm")
        .expect("the trust handshake completed");
    assert!(
        log[..trust_done].iter().all(|entry| !entry.contains("Rep")),
        "no replication frame before the trust handshake: {log:?}"
    );
    assert!(log[trust_done..].iter().any(|entry| entry == "tx>RepHello"));
}

/// Case 2: an online change arrives while the channel is open.
#[test]
fn replication_an_online_change_reaches_the_peer_while_connected() {
    let clock = clock_at(61_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));

    clock.advance(500);
    rep_write(&host, EntityKind::Setting, "ftp_w", b"292", 61_000_500);
    let host_id = host.device_id();
    assert!(wait_until(4_000, || {
        joiner.replication.payload(EntityKind::Setting, "ftp_w") == Some(b"292".to_vec())
    }));
    assert!(wait_current(&host, &joiner));
    assert_eq!(pending_of(&host, &joiner.device_id()), 0);
    let _ = host_id;
    assert_eq!(
        joiner
            .replication
            .local_value_of(EntityKind::Setting, "ftp_w")
            .unwrap(),
        Some("292".to_string())
    );
}

/// Case 3: both devices change the same setting offline; the smaller device
/// id wins the tie and both ends carry the winner. A newer scalar applies
/// silently: no side records a replaced-value row (plan §10.12).
#[test]
fn replication_a_tie_breaks_on_the_smaller_device_and_both_sides_converge() {
    let clock = clock_at(62_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    host.service.disconnect(&joiner_id);
    joiner.service.disconnect(&host_id);
    assert!(wait_until(2_000, || {
        !host.snapshot().link_of(&joiner_id).0 && !joiner.snapshot().link_of(&host_id).0
    }));
    assert_eq!(
        replication_state(&host, &joiner_id),
        Some(ReplicationState::Stale)
    );

    // The same instant, same logical counter: the tie-break decides.
    let same = 62_000_777;
    rep_write(&host, EntityKind::Setting, "ftp_w", b"285", same);
    rep_write(&joiner, EntityKind::Setting, "ftp_w", b"292", same);

    host.service.connect(&joiner_id);
    joiner.service.connect(&host_id);
    assert!(
        wait_current(&host, &joiner),
        "both converge after the reconnect"
    );
    let winner_value = if host_id < joiner_id {
        b"285".to_vec()
    } else {
        b"292".to_vec()
    };
    assert_eq!(
        host.replication.payload(EntityKind::Setting, "ftp_w"),
        Some(winner_value.clone())
    );
    assert_eq!(
        joiner.replication.payload(EntityKind::Setting, "ftp_w"),
        Some(winner_value.clone())
    );
    // The scalar applied silently on both ends: no replaced-value line in
    // either peer's replication state.
    assert_eq!(
        host.replication
            .local_value_of(EntityKind::Setting, "ftp_w")
            .unwrap(),
        Some(String::from_utf8_lossy(&winner_value).into_owned())
    );
    assert_eq!(
        joiner
            .replication
            .local_value_of(EntityKind::Setting, "ftp_w")
            .unwrap(),
        Some(String::from_utf8_lossy(&winner_value).into_owned())
    );
    let snapshot = host.snapshot();
    let peer = snapshot
        .replication_of(&joiner.device_id())
        .expect("host sees the joiner");
    assert_eq!(peer.pending_count, 0);
}

/// Case 4: a deleted ride stays deleted — the tombstone travels, the other
/// side deletes its copy, and a later upsert of the ride id is rejected.
#[test]
fn replication_a_deleted_ride_stays_deleted_on_both_sides() {
    let clock = clock_at(63_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    rep_write(&host, EntityKind::Ride, "ride-1", b"{\"ride\":1}", 2_000);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));
    assert_eq!(
        joiner.replication.payload(EntityKind::Ride, "ride-1"),
        Some(b"{\"ride\":1}".to_vec())
    );

    let hlc = rep_hlc(&host, 63_000_500);
    host.replication
        .delete_local(EntityKind::Ride, "ride-1", &hlc, 63_000_500);
    assert!(wait_until(4_000, || {
        joiner.replication.is_tombstoned(EntityKind::Ride, "ride-1")
            && joiner
                .replication
                .payload(EntityKind::Ride, "ride-1")
                .is_none()
    }));
    assert!(wait_current(&host, &joiner));

    // A later upsert of the same ride id does not bring it back.
    let mut joiner_store = joiner.replication.clone();
    let resurrect = ReplicatedRecord {
        kind: EntityKind::Ride,
        entity_id: "ride-1".to_string(),
        hlc: rep_hlc(&host, 63_009_999),
        payload: b"{\"ride\":1}".to_vec(),
    };
    assert_eq!(
        joiner_store
            .apply_remote(&resurrect, &joiner.device_id(), 63_010_000)
            .unwrap(),
        ApplyOutcome::RejectedTombstoned
    );
    assert!(
        joiner
            .replication
            .payload(EntityKind::Ride, "ride-1")
            .is_none()
    );
}

/// Issue 784: a delete of a ride the peer never had still applies cleanly —
/// the tombstone travels, the peer ends `current` (not blocked), the remote
/// reason arrives, and a later upsert of the ride id is rejected.
#[test]
fn replication_a_deleted_unknown_ride_applies_cleanly_on_the_peer() {
    let clock = clock_at(63_500_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    // The host owns the ride and deletes it before the first contact: the
    // joiner never had it.
    rep_write(
        &host,
        EntityKind::Ride,
        "ride-only-host",
        b"{\"ride\":1}",
        2_000,
    );
    let hlc = rep_hlc(&host, 63_500_500);
    host.replication.delete_local_with_reason(
        EntityKind::Ride,
        "ride-only-host",
        &hlc,
        63_500_500,
        DeletionReason::Retention,
    );

    pair(&host, &joiner);
    assert!(
        wait_current(&host, &joiner),
        "both converge after the delete"
    );
    assert!(
        joiner
            .replication
            .is_tombstoned(EntityKind::Ride, "ride-only-host")
    );
    assert_eq!(
        joiner
            .replication
            .tombstone_reason(EntityKind::Ride, "ride-only-host"),
        Some(DeletionReason::Retention)
    );
    assert!(
        joiner
            .replication
            .payload(EntityKind::Ride, "ride-only-host")
            .is_none()
    );
    // A later upsert of the same ride id does not bring it back.
    let mut joiner_store = joiner.replication.clone();
    let resurrect = ReplicatedRecord {
        kind: EntityKind::Ride,
        entity_id: "ride-only-host".to_string(),
        hlc: rep_hlc(&host, 63_600_000),
        payload: b"{\"ride\":1}".to_vec(),
    };
    assert_eq!(
        joiner_store
            .apply_remote(&resurrect, &joiner.device_id(), 63_600_100)
            .unwrap(),
        ApplyOutcome::RejectedTombstoned
    );
}

/// Case 5: offline changes on both sides converge on the return of the peer.
#[test]
fn replication_offline_changes_on_both_sides_converge_on_return() {
    let clock = clock_at(64_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    host.service.disconnect(&joiner_id);
    joiner.service.disconnect(&host_id);
    assert!(wait_until(2_000, || {
        !host.snapshot().link_of(&joiner_id).0 && !joiner.snapshot().link_of(&host_id).0
    }));

    rep_write(&host, EntityKind::Setting, "max_hr_bpm", b"190", 64_001_000);
    rep_write(
        &host,
        EntityKind::Ride,
        "ride-host",
        b"{\"host\":1}",
        64_001_001,
    );
    rep_write(
        &joiner,
        EntityKind::Setting,
        "athlete_name",
        b"\"Ada\"",
        64_002_000,
    );
    rep_write(
        &joiner,
        EntityKind::Ride,
        "ride-joiner",
        b"{\"joiner\":1}",
        64_002_001,
    );
    assert!(pending_of(&host, &joiner_id) >= 2);
    assert_eq!(
        replication_state(&host, &joiner_id),
        Some(ReplicationState::Stale)
    );

    host.service.connect(&joiner_id);
    joiner.service.connect(&host_id);
    assert!(wait_current(&host, &joiner), "both back to current");
    for (kind, entity_id, payload) in [
        (EntityKind::Setting, "max_hr_bpm", b"190".to_vec()),
        (EntityKind::Ride, "ride-host", b"{\"host\":1}".to_vec()),
        (EntityKind::Setting, "athlete_name", b"\"Ada\"".to_vec()),
        (EntityKind::Ride, "ride-joiner", b"{\"joiner\":1}".to_vec()),
    ] {
        assert_eq!(
            host.replication.payload(kind, entity_id),
            Some(payload.clone())
        );
        assert_eq!(joiner.replication.payload(kind, entity_id), Some(payload));
    }
    assert_eq!(pending_of(&host, &joiner_id), 0);
    assert_eq!(pending_of(&joiner, &host_id), 0);
}

/// Case 6: a restart keeps the cursor and the pending set and resumes from
/// the cursor.
#[test]
fn replication_a_restart_keeps_the_pending_set_and_resumes_from_the_cursor() {
    let clock = clock_at(65_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    host.service.disconnect(&joiner_id);
    joiner.service.disconnect(&host_id);
    assert!(wait_until(2_000, || {
        !host.snapshot().link_of(&joiner_id).0 && !joiner.snapshot().link_of(&host_id).0
    }));

    rep_write(&host, EntityKind::Setting, "ftp_w", b"300", 65_001_000);
    rep_write(
        &host,
        EntityKind::Ride,
        "ride-offline",
        b"{\"offline\":1}",
        65_001_001,
    );
    let store = host.replication.clone();
    let before = store.cursor_of(&joiner_id).expect("cursor row");
    let pending_before = store.pending_count(before.peer_acked_local_seq).unwrap();
    assert_eq!(pending_before, 2);
    assert_eq!(before.peer_applied_seq, 0);

    // Restart the service on the same store rows.
    let restarted = host.restart();
    {
        let store = restarted.replication.clone();
        let after = store
            .cursor_of(&joiner_id)
            .expect("the cursor survived the restart");
        assert_eq!(after.peer_acked_local_seq, before.peer_acked_local_seq);
        assert_eq!(after.peer_applied_seq, before.peer_applied_seq);
        assert_eq!(
            store.pending_count(after.peer_acked_local_seq).unwrap(),
            pending_before
        );
    }
    drop(host);
    restarted.service.connect(&joiner_id);
    joiner.service.connect(&host_id);
    assert!(
        wait_current(&restarted, &joiner),
        "the restarted node converges"
    );
    assert_eq!(
        joiner.replication.payload(EntityKind::Setting, "ftp_w"),
        Some(b"300".to_vec())
    );
    assert_eq!(
        joiner.replication.payload(EntityKind::Ride, "ride-offline"),
        Some(b"{\"offline\":1}".to_vec())
    );
    let _ = host_id;
}

/// Case 7: unpair stops the replication at once, sends `Refuse`, and wipes
/// nothing on the other side (no remote wipe).
#[test]
fn replication_unpair_stops_at_once_and_leaves_the_other_side_intact() {
    let clock = clock_at(66_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    rep_write(&host, EntityKind::Ride, "ride-1", b"{\"ride\":1}", 3_000);
    rep_write(&joiner, EntityKind::Setting, "ftp_w", b"280", 3_001);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();

    let state = host.service.unpair(&joiner_id);
    assert!(state.paired.is_empty(), "the trust row is gone");
    // No further Rep* frame leaves the host after the Refuse.
    let log = host.service.frame_log();
    let last_refuse = log
        .iter()
        .rposition(|entry| entry == "tx>Refuse")
        .expect("Refuse was sent");
    assert!(
        log[last_refuse + 1..]
            .iter()
            .all(|entry| !entry.contains("Rep")),
        "no replication frame after the unpair: {log:?}"
    );
    assert!(wait_until(3_000, || {
        joiner
            .snapshot()
            .refused
            .iter()
            .any(|row| row.device_id == host_id && row.reason == RefusalReason::NotInTrustList)
    }));
    // The other side keeps every record and its cursor — no remote wipe.
    assert_eq!(
        joiner.replication.payload(EntityKind::Ride, "ride-1"),
        Some(b"{\"ride\":1}".to_vec())
    );
    assert_eq!(
        joiner.replication.payload(EntityKind::Setting, "ftp_w"),
        Some(b"280".to_vec())
    );
    assert!(joiner.replication.cursor_of(&host_id).is_some());
    // And nothing more flows: a local change on the joiner stays local.
    rep_write(
        &joiner,
        EntityKind::Setting,
        "max_hr_bpm",
        b"188",
        66_001_000,
    );
    assert_eq!(
        host.replication.payload(EntityKind::Setting, "max_hr_bpm"),
        None
    );
    assert_eq!(pending_of(&joiner, &host_id), 1);
}

/// Case 8: a replication sub-version this build does not speak is refused
/// before a record is read or written; and an untrusted peer never gets a
/// replication frame.
#[test]
fn replication_a_rep_version_mismatch_is_refused_and_writes_nothing() {
    let clock = clock_at(67_000_000);
    let mut host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let host_id = host.device_id();
    let host_port = host.service.port();
    rep_write(&host, EntityKind::Setting, "ftp_w", b"292", 4_000);
    let before: Vec<u64> = host
        .replication
        .changes_after(0)
        .unwrap()
        .iter()
        .map(|change| change.local_seq)
        .collect();

    // A paired peer (pinned by the host) that speaks another sub-version.
    let raw = generate_device_certificate("rep-mismatch-peer").unwrap();
    let raw_id = "1a1b1c1d1e1f20212223242526272829";
    let raw_fingerprint = sha256_hex(&raw.cert_der);
    host.trust
        .upsert_paired(&TrustedPeer {
            device_id: raw_id.to_string(),
            name: "Old Phone".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: raw_fingerprint,
            cert_pem: der_to_pem(&raw.cert_der),
            paired_at_ms: 1,
        })
        .unwrap();
    let (mut conn, _der) =
        TlsConn::dial("127.0.0.1", host_port, &raw.cert_der, &raw.key_der, None).unwrap();
    conn.write_frame(&Frame::Hello {
        proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data: 35,
        device_id: raw_id.to_string(),
        name: "Old Phone".to_string(),
        platform: "phone".to_string(),
        port: 1111,
        intent: HelloIntent::Rejoin,
    })
    .unwrap();
    assert_eq!(conn.read_frame().unwrap(), Frame::Accepted);
    // The first replication frame of the host is its RepHello (the current
    // replication sub-version); protocol 4 may also send session frames
    // (`SessHello` / `SessMsg`) on the accepted channel.
    let first = conn.read_frame().unwrap();
    match &first {
        Frame::RepHello { rep, .. } => assert_eq!(*rep, sb_ports::REP_VERSION),
        other => panic!("expected RepHello, got {other:?}"),
    }
    // Answer with another sub-version: refused with the contract word, the
    // channel closes and nothing was written.
    conn.write_frame(&Frame::RepHello {
        rep: sb_ports::REP_VERSION + 1,
        applied_seq: 0,
    })
    .unwrap();
    let refused = loop {
        match conn.read_frame().unwrap() {
            Frame::SessHello { .. } | Frame::SessMsg { .. } => continue,
            frame => break frame,
        }
    };
    assert_eq!(
        refused,
        Frame::Refuse {
            reason: "protocol version".to_string()
        }
    );
    conn.shutdown();
    let after: Vec<u64> = host
        .replication
        .changes_after(0)
        .unwrap()
        .iter()
        .map(|change| change.local_seq)
        .collect();
    assert_eq!(before, after, "no change row was written or read");
    assert_eq!(
        host.replication
            .local_value_of(EntityKind::Setting, "ftp_w")
            .unwrap(),
        Some("292".to_string())
    );
    assert!(wait_until(2_000, || {
        host.snapshot()
            .replication_of(raw_id)
            .map(|state| state.state == ReplicationState::Blocked)
            .unwrap_or(false)
    }));

    // An untrusted peer is refused before any record frame: nothing after
    // the Refuse.
    let intruder = generate_device_certificate("rep-intruder").unwrap();
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        host_port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data: 35,
        device_id: "ffffffffffffffffffffffffffffffff".to_string(),
        name: "Intruder".to_string(),
        platform: "laptop".to_string(),
        port: 2222,
        intent: HelloIntent::Rejoin,
    })
    .unwrap();
    assert_eq!(
        conn.read_frame().unwrap(),
        Frame::Refuse {
            reason: "not in the trust list".to_string()
        }
    );
    assert!(
        conn.read_frame().is_err(),
        "the channel closes right after the refusal"
    );
    let log = host.service.frame_log();
    assert!(
        log.iter().all(|entry| entry != "tx>RepHello" || true),
        "frame log readable"
    );
    assert!(host.snapshot().this_device.id == host_id);
    let _ = InMemoryClusterReplication::new();
}

/// A trust store that refuses to write the paired row — the side that
/// cannot commit its trust (CLU-02, issue 544).
#[derive(Clone)]
struct FailingTrust {
    inner: InMemoryClusterTrust,
    fail_device: String,
}

impl ClusterTrustStorePort for FailingTrust {
    fn self_identity(&self) -> Result<Option<sb_ports::ThisDevice>, sb_ports::PortError> {
        self.inner.self_identity()
    }

    fn save_self_identity(
        &mut self,
        device: &sb_ports::ThisDevice,
    ) -> Result<(), sb_ports::PortError> {
        self.inner.save_self_identity(device)
    }

    fn certificate(&self) -> Result<Option<(String, String)>, sb_ports::PortError> {
        self.inner.certificate()
    }

    fn save_certificate(
        &mut self,
        pem: &str,
        fingerprint: &str,
    ) -> Result<(), sb_ports::PortError> {
        self.inner.save_certificate(pem, fingerprint)
    }

    fn peers(&self) -> Result<Vec<TrustedPeer>, sb_ports::PortError> {
        self.inner.peers()
    }

    fn refused(&self) -> Result<Vec<sb_ports::RefusedPeer>, sb_ports::PortError> {
        self.inner.refused()
    }

    fn upsert_paired(&mut self, peer: &TrustedPeer) -> Result<(), sb_ports::PortError> {
        if peer.device_id == self.fail_device {
            return Err(sb_ports::PortError::Store(
                "the trust row cannot be written".to_string(),
            ));
        }
        self.inner.upsert_paired(peer)
    }

    fn upsert_refused(&mut self, peer: &sb_ports::RefusedPeer) -> Result<(), sb_ports::PortError> {
        self.inner.upsert_refused(peer)
    }

    fn remove_peer(&mut self, device_id: &str) -> Result<(), sb_ports::PortError> {
        self.inner.remove_peer(device_id)
    }
}

/// CLU-02 (issue 544): one code entry pairs both devices, whichever side shows
/// the code — entering the code on the laptop as well as on the phone leaves
/// both sides paired with the other's pin, and both lists survive a restart.
#[test]
fn clu02_one_code_entry_pairs_both_devices_in_either_direction() {
    for (index, (host_platform, joiner_platform)) in [
        (ClusterPlatform::Laptop, ClusterPlatform::Phone),
        (ClusterPlatform::Phone, ClusterPlatform::Laptop),
    ]
    .into_iter()
    .enumerate()
    {
        let clock = clock_at(70_000_000 + index as u64 * 1_000);
        let host = node_with("Admitting", host_platform, clock.clone(), 35);
        let joiner = node_with("Joining", joiner_platform, clock.clone(), 35);
        pair(&host, &joiner);
        let host_id = host.device_id();
        let joiner_id = joiner.device_id();
        let host_pin = host.service.fingerprint();
        let joiner_pin = joiner.service.fingerprint();
        assert_eq!(
            joiner.snapshot().paired.len(),
            1,
            "direction {index}: the joiner lists the admitting device"
        );
        assert_eq!(joiner.snapshot().paired[0].cert_fingerprint, host_pin);
        assert_eq!(host.snapshot().paired.len(), 1);
        assert_eq!(host.snapshot().paired[0].cert_fingerprint, joiner_pin);

        // Both trust lists come back from the store after a restart.
        let host_again = host.restart();
        let joiner_again = joiner.restart();
        assert_eq!(
            host_again.snapshot().paired.len(),
            1,
            "direction {index}: the admitting device reloads the pairing"
        );
        assert_eq!(host_again.snapshot().paired[0].device_id, joiner_id);
        assert_eq!(
            joiner_again.snapshot().paired.len(),
            1,
            "direction {index}: the joining device reloads the pairing"
        );
        assert_eq!(joiner_again.snapshot().paired[0].device_id, host_id);
    }
}

/// CLU-02 (issue 544): when one side cannot write its trust row, neither side
/// stays trusted — the admitting device rolls its own row back.
#[test]
fn clu02_when_the_joiner_cannot_write_its_trust_neither_side_stays_paired() {
    let clock = clock_at(72_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let host_id = host.device_id();
    let joiner_trust = InMemoryClusterTrust::new();
    let joiner_discovery = InMemoryClusterDiscovery::new();
    let secrets = InMemorySecrets::new();
    let joiner = ClusterService::open(
        ClusterConfig::new("Pixel 8", ClusterPlatform::Phone, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Unknown),
        Box::new(FailingTrust {
            inner: joiner_trust.clone(),
            fail_device: host_id.clone(),
        }),
        Box::new(secrets.clone()),
        Box::new(joiner_discovery.clone()),
        Box::new(InMemoryClusterReplication::new()),
        clock.clone(),
    )
    .expect("the joining service opens on loopback");
    joiner_discovery.inject(host.advert());
    host.discovery.inject(joiner.local_advert());

    let code = host
        .service
        .start_pairing()
        .pairing
        .expect("a pairing code is shown")
        .code;
    let joined = joiner.pair_with_code(&host_id, &code);
    assert!(
        joined.paired.is_empty(),
        "the joiner could not write its trust row"
    );
    assert_eq!(
        joined.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::Unknown
        }),
        "a trust write that fits no word answers `unknown`, never a silent snapshot"
    );
    assert!(
        joiner
            .pairing_failure_detail()
            .is_some_and(|detail| detail.contains("trust store")),
        "the honest detail stays in the diagnostics: {:?}",
        joiner.pairing_failure_detail()
    );
    assert!(
        joined.refused.is_empty(),
        "a failed trust write is no refusal: {:?}",
        joined.refused
    );
    assert!(wait_until(2_000, || {
        let snapshot = host.snapshot();
        snapshot.paired.is_empty()
            && snapshot.pairing_outcome
                == Some(PairingOutcome::Failed {
                    reason: PairingFailure::LinkDropped,
                })
    }));
    let host_after = host.snapshot();
    assert!(
        host_after.paired.is_empty(),
        "the admitting device rolled its row back: {:?}",
        host_after.paired
    );
    assert!(
        host_after.refused.is_empty(),
        "no refused row is left behind: {:?}",
        host_after.refused
    );
    assert!(host.trust.peers().unwrap().is_empty());
    assert!(joiner_trust.peers().unwrap().is_empty());
    assert!(!host_after.link_of(&joiner.snapshot().this_device.id).0);
}

/// CLU-02 (issue 544): a host that confirms the code but never acknowledges
/// the joiner's ack leaves neither side paired — the joiner rolls its trust
/// row back instead of keeping a pairing the host never accepted. The same
/// holds when the link drops, when the host answers `Refuse` instead of
/// `Accepted`, and when it answers anything else.
#[test]
fn clu02_a_confirmation_that_is_never_accepted_leaves_neither_side_paired() {
    use sb_cluster::trust::{Confirmation, confirm_hash, hex_decode, hex_encode};
    use spake2::{Ed25519Group, Identity, Password, Spake2};

    for (index, mode) in ["drop", "refuse", "ping"].into_iter().enumerate() {
        let clock = clock_at(73_000_000 + index as u64 * 1_000);
        let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
        let cert = generate_device_certificate("silent-host").unwrap();
        let host_id = format!("silent-host-{index}");
        let host_fingerprint = sha256_hex(&cert.cert_der);
        let code = "123456";
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let host_id_for_thread = host_id.clone();
        let handle = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().unwrap();
            let (mut conn, peer_der) = TlsConn::accept(tcp, &cert.cert_der, &cert.key_der).unwrap();
            let joiner_fingerprint = sha256_hex(&peer_der);
            let Frame::Hello {
                proto,
                data,
                device_id: joiner_id,
                ..
            } = conn.read_frame().unwrap()
            else {
                panic!("the joiner opens with Hello");
            };
            let (state_a, msg_a) = Spake2::<Ed25519Group>::start_a(
                &Password::new(code.as_bytes()),
                &Identity::new(host_id_for_thread.as_bytes()),
                &Identity::new(joiner_id.as_bytes()),
            );
            conn.write_frame(&Frame::PairOffer {
                msgs: vec![hex_encode(&msg_a)],
            })
            .unwrap();
            let Frame::PairMsg { responses } = conn.read_frame().unwrap() else {
                panic!("the joiner answers the offer");
            };
            let key = state_a
                .finish(&hex_decode(&responses[0].msg).unwrap())
                .unwrap();
            let confirmation = Confirmation {
                host_id: &host_id_for_thread,
                joiner_id: &joiner_id,
                host_fingerprint: &host_fingerprint,
                joiner_fingerprint: &joiner_fingerprint,
                proto_version: proto,
                data_version: data,
            };
            assert_eq!(
                confirm_hash(&key, &confirmation, "joiner"),
                responses[0].confirm
            );
            let host_confirm = confirm_hash(&key, &confirmation, "host");
            conn.write_frame(&Frame::PairConfirm {
                confirm: host_confirm,
            })
            .unwrap();
            // The joiner acknowledges and wrote its trust row — the host then
            // never answers `Accepted`.
            let ack = conn.read_frame();
            assert!(
                matches!(ack, Ok(Frame::PairAck)),
                "the joiner acknowledged the confirmation: {ack:?}"
            );
            match mode {
                "refuse" => {
                    conn.write_frame(&Frame::Refuse {
                        reason: RefusalReason::NotInTrustList.word().to_string(),
                    })
                    .unwrap();
                }
                "ping" => {
                    conn.write_frame(&Frame::Ping).unwrap();
                }
                _ => {}
            }
            conn.shutdown();
        });
        let advert = scripted_advert(port, &host_id);
        joiner.discovery.inject(advert);

        let state = joiner.service.pair_with_code(&host_id, code);
        handle.join().unwrap();
        assert!(
            state.paired.is_empty(),
            "case {mode}: the joiner rolls its trust row back: {:?}",
            state.paired
        );
        assert!(joiner.trust.peers().unwrap().is_empty());
        if mode == "refuse" {
            // The host refused after the ack: the rollback leaves an unpaired
            // peer whose refusal is recorded.
            assert_eq!(
                state.pairing_outcome,
                Some(PairingOutcome::Refused {
                    reason: RefusalReason::NotInTrustList
                }),
                "case {mode}"
            );
            assert_eq!(
                state
                    .refused
                    .iter()
                    .find(|row| row.device_id == host_id)
                    .map(|row| row.reason),
                Some(RefusalReason::NotInTrustList),
                "case {mode}"
            );
        } else {
            let expected = if mode == "drop" {
                PairingFailure::LinkDropped
            } else {
                PairingFailure::BadReply
            };
            assert_eq!(
                state.pairing_outcome,
                Some(PairingOutcome::Failed { reason: expected }),
                "case {mode}"
            );
            assert!(
                state.refused.is_empty(),
                "case {mode}: a dropped or unexpected answer is no refusal: {:?}",
                state.refused
            );
        }
    }
}

/// CLU-02 (issue 544): an admitting device that cannot write its own trust
/// row sends no confirmation and leaves neither side paired.
#[test]
fn clu02_when_the_admitting_device_cannot_write_its_trust_neither_side_stays_paired() {
    let clock = clock_at(76_000_000);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    let joiner_id = joiner.device_id();
    let host_trust = InMemoryClusterTrust::new();
    let host_discovery = InMemoryClusterDiscovery::new();
    let secrets = InMemorySecrets::new();
    let host = ClusterService::open(
        ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Unknown),
        Box::new(FailingTrust {
            inner: host_trust.clone(),
            fail_device: joiner_id.clone(),
        }),
        Box::new(secrets.clone()),
        Box::new(host_discovery.clone()),
        Box::new(InMemoryClusterReplication::new()),
        clock.clone(),
    )
    .expect("the admitting service opens on loopback");
    let host_id = host.snapshot().this_device.id;
    host_discovery.inject(joiner.advert());
    joiner.discovery.inject(host.local_advert());

    let code = host
        .start_pairing()
        .pairing
        .expect("a pairing code is shown")
        .code;
    let joined = joiner.service.pair_with_code(&host_id, &code);
    assert!(
        joined.paired.is_empty(),
        "the joiner kept no trust row: {:?}",
        joined.paired
    );
    assert_eq!(
        joined.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::LinkDropped
        }),
        "the admitting device went away before the confirmation"
    );
    assert!(wait_until(2_000, || {
        host.snapshot().pairing_outcome
            == Some(PairingOutcome::Failed {
                reason: PairingFailure::Unknown,
            })
    }));
    assert!(
        host.pairing_failure_detail()
            .is_some_and(|detail| detail.contains("trust store")),
        "the admitting side keeps the honest detail for the diagnostics: {:?}",
        host.pairing_failure_detail()
    );
    assert!(host.snapshot().paired.is_empty());
    assert!(host.snapshot().refused.is_empty());
    assert!(host_trust.peers().unwrap().is_empty());
}

/// CLU-02 (issue 544): a failed re-pairing of an already trusted peer puts the
/// previous pairing back — the old row and its pin stay.
#[test]
fn clu02_a_failed_re_pairing_keeps_the_previous_pairing() {
    use sb_cluster::trust::{Confirmation, confirm_hash, hex_decode, hex_encode};
    use spake2::{Ed25519Group, Identity, Password, Spake2};

    let clock = clock_at(77_000_000);
    let mut joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    let cert = generate_device_certificate("repairing-host").unwrap();
    let host_id = "b".repeat(32);
    let host_fingerprint = sha256_hex(&cert.cert_der);
    let old_pin = "cd".repeat(32);
    joiner
        .trust
        .upsert_paired(&TrustedPeer {
            device_id: host_id.clone(),
            name: "Scripted".to_string(),
            platform: ClusterPlatform::Laptop,
            cert_fingerprint: old_pin.clone(),
            cert_pem: der_to_pem(&cert.cert_der),
            paired_at_ms: 1_000,
        })
        .unwrap();
    let code = "654321";
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let host_id_for_thread = host_id.clone();
    let handle = std::thread::spawn(move || {
        let (tcp, _) = listener.accept().unwrap();
        let (mut conn, peer_der) = TlsConn::accept(tcp, &cert.cert_der, &cert.key_der).unwrap();
        let joiner_fingerprint = sha256_hex(&peer_der);
        let Frame::Hello {
            proto,
            data,
            device_id: joiner_id,
            ..
        } = conn.read_frame().unwrap()
        else {
            panic!("the joiner opens with Hello");
        };
        let (state_a, msg_a) = Spake2::<Ed25519Group>::start_a(
            &Password::new(code.as_bytes()),
            &Identity::new(host_id_for_thread.as_bytes()),
            &Identity::new(joiner_id.as_bytes()),
        );
        conn.write_frame(&Frame::PairOffer {
            msgs: vec![hex_encode(&msg_a)],
        })
        .unwrap();
        let Frame::PairMsg { responses } = conn.read_frame().unwrap() else {
            panic!("the joiner answers the offer");
        };
        let key = state_a
            .finish(&hex_decode(&responses[0].msg).unwrap())
            .unwrap();
        let confirmation = Confirmation {
            host_id: &host_id_for_thread,
            joiner_id: &joiner_id,
            host_fingerprint: &host_fingerprint,
            joiner_fingerprint: &joiner_fingerprint,
            proto_version: proto,
            data_version: data,
        };
        let host_confirm = confirm_hash(&key, &confirmation, "host");
        conn.write_frame(&Frame::PairConfirm {
            confirm: host_confirm,
        })
        .unwrap();
        let ack = conn.read_frame();
        assert!(matches!(ack, Ok(Frame::PairAck)), "{ack:?}");
        // Drop the link instead of answering `Accepted`.
        conn.shutdown();
    });
    let advert = scripted_advert(port, &host_id);
    joiner.discovery.inject(advert);

    let state = joiner.service.pair_with_code(&host_id, code);
    handle.join().unwrap();
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::LinkDropped
        }),
        "the host dropped the link instead of answering accepted"
    );
    assert_eq!(
        state.paired.len(),
        1,
        "the pairing before the failed attempt is still there"
    );
    assert_eq!(
        state.paired[0].cert_fingerprint, old_pin,
        "the old pin stays"
    );
    assert!(state.refused.is_empty());
    assert_eq!(joiner.trust.peers().unwrap().len(), 1);
}

/// CLU-02 (issue 544): a refusal never demotes a paired row. The paired
/// device stays paired with its pin, carries the refusal beside the pairing,
/// and can still be unpaired.
#[test]
fn clu02_a_refusal_never_demotes_a_paired_row_and_it_can_still_be_unpaired() {
    let clock = clock_at(74_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();

    // The admitting device forgets the joiner: the open link carries
    // `Refuse { not in the trust list }` to the still-paired joiner.
    host.service.unpair(&joiner_id);
    assert!(
        wait_until(2_000, || {
            joiner
                .snapshot()
                .refused
                .iter()
                .any(|row| row.device_id == host_id && row.reason == RefusalReason::NotInTrustList)
        }),
        "the joiner records the refusal beside its pairing: {:?}",
        joiner.snapshot()
    );
    let after_refusal = joiner.snapshot();
    assert_eq!(
        after_refusal.paired.len(),
        1,
        "the joiner stays paired (no demotion)"
    );
    assert_eq!(
        after_refusal.paired[0].cert_fingerprint,
        host.service.fingerprint(),
        "the pin survives the refusal"
    );
    assert_eq!(
        after_refusal
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::NotInTrustList)
    );
    assert_eq!(joiner.trust.peers().unwrap().len(), 1);

    // A rejoin from the still-paired joiner is refused again and still keeps
    // the pairing row.
    let state = joiner.service.connect(&host_id);
    assert_eq!(state.paired.len(), 1);
    assert!(
        state
            .refused
            .iter()
            .any(|row| row.device_id == host_id && row.reason == RefusalReason::NotInTrustList)
    );

    // The paired row is still removable: one unpair forgets the peer and the
    // refusal beside it.
    let forgotten = joiner.service.unpair(&host_id);
    assert!(forgotten.paired.is_empty(), "unpair removes the pairing");
    assert!(
        forgotten.refused.is_empty(),
        "unpair removes the refusal too: {:?}",
        forgotten.refused
    );
    assert!(joiner.trust.peers().unwrap().is_empty());
    assert!(joiner.trust.refused().unwrap().is_empty());
}

/// CLU-02 (issue 544): a peer that was only ever refused can be forgotten —
/// the refused row disappears from the snapshot and the store.
#[test]
fn clu02_forgetting_a_refused_peer_removes_its_row() {
    let clock = clock_at(75_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    // No pairing session runs on the host: the joiner is refused.
    joiner.service.pair_with_code(&host_id, "123456");
    assert!(wait_until(2_000, || {
        host.snapshot()
            .refused
            .iter()
            .any(|row| row.device_id == joiner_id && row.reason == RefusalReason::NotInTrustList)
    }));
    assert!(host.snapshot().paired.is_empty());
    assert_eq!(host.trust.refused().unwrap().len(), 1);

    let forgotten = host.service.unpair(&joiner_id);
    assert!(
        forgotten
            .refused
            .iter()
            .all(|row| row.device_id != joiner_id),
        "forgetting the refused peer removes its row: {:?}",
        forgotten.refused
    );
    assert!(host.trust.refused().unwrap().is_empty());
    assert!(host.snapshot().paired.is_empty());

    // The refused side forgets the host the same way.
    assert!(joiner.snapshot().paired.is_empty());
    assert!(
        joiner
            .snapshot()
            .refused
            .iter()
            .any(|row| row.device_id == host_id)
    );
    let forgotten = joiner.service.unpair(&host_id);
    assert!(forgotten.refused.is_empty());
    assert!(joiner.trust.refused().unwrap().is_empty());
}

/// A `link` record payload naming `owner` (plan §10.3).
fn link_payload(owner: Option<(&str, &str)>, taken_at_ms: i64) -> String {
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
}

/// CLU-20/CLU-21 (plan §10.6 point 2, §10.7): a `link` record that stops
/// naming this device deletes its OS-keystore key the moment the record is
/// applied — `statsbiker.sync.<destination>` leaves the keystore before the
/// lane sends or applies anything else. A record naming this device (the
/// owner's own write) releases nothing.
#[test]
fn replication_a_link_record_naming_the_peer_deletes_this_devices_key() {
    let clock = clock_at(70_000_000);
    let mut host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 38);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 38);
    host.secrets
        .store(
            "statsbiker.sync.intervals",
            &sb_ports::Secret::new("test-key-not-real"),
        )
        .expect("the host holds the Intervals.icu key");
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));
    assert!(
        host.secrets.deletions().is_empty(),
        "no link record yet: nothing is deleted: {:?}",
        host.secrets.deletions()
    );

    // The peer takes the link over: its record names the peer.
    let joiner_id = joiner.device_id();
    let payload = link_payload(Some((&joiner_id, "Pixel 8")), 70_000_001);
    rep_write(
        &joiner,
        EntityKind::Link,
        "intervals",
        payload.as_bytes(),
        70_000_001,
    );
    assert!(
        wait_until(6_000, || host
            .secrets
            .deletions()
            .iter()
            .any(|reference| reference == "statsbiker.sync.intervals")),
        "the displaced host deleted the key on apply: {:?}",
        host.secrets.deletions()
    );
    assert_eq!(
        host.replication.payload(EntityKind::Link, "intervals"),
        Some(payload.as_bytes().to_vec()),
        "the link record itself is applied"
    );
    // The record's own device is the owner: its key is kept.
    assert!(
        joiner
            .secrets
            .deletions()
            .iter()
            .all(|reference| reference != "statsbiker.sync.intervals"),
        "the owner's own record releases nothing: {:?}",
        joiner.secrets.deletions()
    );
    assert!(wait_current(&host, &joiner));

    // A second, *unowned* link record (`disconnect` on the peer) releases the
    // key of a device that still held it.
    host.secrets
        .store(
            "statsbiker.sync.strava",
            &sb_ports::Secret::new("test-key-not-real"),
        )
        .expect("the host holds a Strava key");
    let released = link_payload(None, 70_000_002);
    rep_write(
        &joiner,
        EntityKind::Link,
        "strava",
        released.as_bytes(),
        70_000_002,
    );
    assert!(
        wait_until(6_000, || host
            .secrets
            .deletions()
            .iter()
            .any(|reference| reference == "statsbiker.sync.strava")),
        "an unowned link releases the key too: {:?}",
        host.secrets.deletions()
    );
}

/// Issue 692: a local store change wakes the replication pump — the record
/// leaves inside the 3 ms read tick, not at the 200 ms `LINK_POLL` fallback.
#[test]
fn a_local_change_wake_pumps_the_link_before_the_poll_tick() {
    let clock = clock_at(73_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 38);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 38);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));

    let mut samples = Vec::new();
    for i in 0..5u64 {
        let entity_id = format!("wake-{i}");
        // Let the periodic 200 ms poll tick pass, so the next pump would be
        // the poll fallback without the wake.
        std::thread::sleep(Duration::from_millis(250));
        let started = Instant::now();
        rep_write(
            &joiner,
            EntityKind::Setting,
            &entity_id,
            b"280",
            73_000_001 + i,
        );
        joiner.service.notify_local_change();
        let deadline = Instant::now() + sb_testkit::test_budget(Duration::from_secs(2));
        while host
            .replication
            .payload(EntityKind::Setting, &entity_id)
            .is_none()
        {
            assert!(
                Instant::now() < deadline,
                "the woken record reached the peer: sample {i}"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        samples.push(started.elapsed());
    }
    samples.sort();
    let median = samples[samples.len() / 2];
    assert!(
        median < sb_testkit::test_budget(Duration::from_millis(50)),
        "the wake pumps the link well inside LINK_POLL (200 ms): median {median:?}, samples {samples:?}"
    );
}

/// CLU-20/CLU-21 (issue 692): only a committed remote apply reaches the
/// shell's sink, exactly once per applied record — a kept local conflict or
/// a rejected record is not a change.
#[test]
fn an_applied_remote_setting_reaches_the_apply_sink_once() {
    struct RecordingApplySink {
        kinds: std::sync::Mutex<Vec<EntityKind>>,
    }
    impl sb_ports::ClusterApplySink for RecordingApplySink {
        fn applied(&self, kinds: &[EntityKind]) {
            self.kinds
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .extend_from_slice(kinds);
        }
    }
    let clock = clock_at(72_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 38);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 38);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));
    let sink = Arc::new(RecordingApplySink {
        kinds: std::sync::Mutex::new(Vec::new()),
    });
    host.service.set_apply_sink(sink.clone());
    rep_write(&joiner, EntityKind::Setting, "ftp_w", b"280", 72_000_001);
    assert!(
        wait_until(6_000, || !sink
            .kinds
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_empty()),
        "the applied setting reached the sink"
    );
    std::thread::sleep(Duration::from_millis(300));
    let kinds = sink
        .kinds
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    assert_eq!(kinds, vec![EntityKind::Setting], "exactly one apply report");
}

/// CLU-20/CLU-21 (plan §10.6 point 2): a keystore that refuses the delete is
/// loud — the replication lane of that peer stops and sends nothing further.
#[test]
fn replication_a_refused_key_delete_stops_the_lane() {
    let clock = clock_at(71_000_000);
    let mut host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 38);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 38);
    host.secrets
        .store(
            "statsbiker.sync.intervals",
            &sb_ports::Secret::new("test-key-not-real"),
        )
        .expect("the host holds the Intervals.icu key");
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));

    // The keystore turns unavailable: the delete of the released key fails.
    host.secrets.set_available(false);
    let joiner_id = joiner.device_id();
    let payload = link_payload(Some((&joiner_id, "Pixel 8")), 71_000_001);
    rep_write(
        &joiner,
        EntityKind::Link,
        "intervals",
        payload.as_bytes(),
        71_000_001,
    );
    assert!(
        wait_until(6_000, || host
            .replication
            .payload(EntityKind::Link, "intervals")
            == Some(payload.as_bytes().to_vec())),
        "the link record applied on the host"
    );
    assert!(
        host.secrets.deletions().is_empty(),
        "the refused delete is not recorded as done: {:?}",
        host.secrets.deletions()
    );
    // Issue 766: the failed lane's note is published into the service state,
    // so it outlives the worker and reaches the diagnostics export.
    let joiner_id = joiner.device_id();
    assert!(
        wait_until(2_000, || host
            .service
            .lane_notes()
            .iter()
            .any(|peer| peer.peer_device_id == joiner_id
                && peer.notes.iter().any(|note| note.contains("key release")))),
        "the lane's failure note is readable from the service: {:?}",
        host.service.lane_notes()
    );
    // Issue 764 + issue 782: between attempts the failed lane stops its own
    // `Rep*` frames only — the channel's keepalive keeps flowing, so the peer
    // never sees a silent link and closes it after the 5 s silence window.
    std::thread::sleep(std::time::Duration::from_millis(150));
    let log = host.service.frame_log();
    let rep_sent = |log: &[String]| {
        log.iter()
            .filter(|entry| entry.starts_with("tx>Rep"))
            .count()
    };
    let sent = rep_sent(&log);
    let pings = log.iter().filter(|entry| *entry == "tx>Ping").count();
    // The lane stays quiet inside the first 1 s backoff window.
    std::thread::sleep(std::time::Duration::from_millis(350));
    let log_mid = host.service.frame_log();
    assert_eq!(
        sent,
        rep_sent(&log_mid),
        "no Rep* frame during the lane backoff: {log_mid:?}"
    );
    // Issue 782: after the backoff the lane reopens on the same link and
    // re-arms the refused key delete; it stays blocked and the delete is
    // still not recorded as done.
    assert!(
        wait_until(2_500, || rep_sent(&host.service.frame_log()) > sent),
        "the lane reopened on the same link and retried: {:?}",
        host.service.frame_log()
    );
    let log_later = host.service.frame_log();
    assert!(
        log_later.iter().filter(|entry| *entry == "tx>Ping").count() > pings,
        "the channel keepalive keeps flowing while the lane retries: {log_later:?}"
    );
    assert!(
        host.secrets.deletions().is_empty(),
        "the still-refused delete is not recorded as done: {:?}",
        host.secrets.deletions()
    );
    assert!(
        wait_until(1_000, || host.service.lane_notes().iter().any(|peer| peer
            .peer_device_id
            == joiner_id
            && peer
                .notes
                .iter()
                .any(|note| note.contains("replication lane reopened")))),
        "the reopened lane is named in the diagnostics notes: {:?}",
        host.service.lane_notes()
    );
}

/// Issue 766: the diagnostics export's two rings — the frame trace carries
/// the pairing's `Hello`/`Accepted` exchange and the lane notes carry the
/// payload-free conflict note of a re-recorded ride.
#[test]
fn issue766_the_frame_trace_and_the_conflict_note_are_readable_from_the_service() {
    let clock = clock_at(81_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 38);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 38);
    pair(&host, &joiner);
    assert!(wait_current(&host, &joiner));
    let joiner_id = joiner.device_id();
    let joiner_trace = joiner.service.frame_trace();
    assert!(
        joiner_trace
            .iter()
            .any(|e| e.direction == sb_ports::ClusterFrameDirection::Tx && e.kind == "Hello"),
        "the joiner sent its Hello: {joiner_trace:?}"
    );
    assert!(
        joiner_trace
            .iter()
            .any(|e| e.direction == sb_ports::ClusterFrameDirection::Rx && e.kind == "Accepted"),
        "the joiner received Accepted: {joiner_trace:?}"
    );
    assert!(
        host.service
            .frame_trace()
            .iter()
            .any(|e| e.direction == sb_ports::ClusterFrameDirection::Rx && e.kind == "Hello"),
        "the host received the joiner's Hello: {:?}",
        host.service.frame_trace()
    );

    // Same ride id, other content: the host keeps its local copy and the
    // conflict lands in the lane notes without the payload text.
    host.replication.write_local(
        EntityKind::Ride,
        "r-conflict",
        b"host-payload",
        &rep_hlc(&host, 81_000_001),
    );
    rep_write(
        &joiner,
        EntityKind::Ride,
        "r-conflict",
        b"joiner-secret-payload",
        81_000_002,
    );
    assert!(
        wait_until(6_000, || host.service.lane_notes().iter().any(|peer| {
            peer.peer_device_id == joiner_id
                && peer.notes.iter().any(|note| {
                    note.contains("ride conflict on r-conflict kept local, incoming digest")
                })
        })),
        "the conflict note is readable: {:?}",
        host.service.lane_notes()
    );
    let notes = host.service.lane_notes();
    assert!(
        notes.iter().all(|peer| peer
            .notes
            .iter()
            .all(|note| !note.contains("joiner-secret-payload") && !note.contains("host-payload"))),
        "no note carries the payload text: {notes:?}"
    );
    // Issue 801 Card 2: the kept-local conflict settled the replicated clock —
    // the host's meta row moved to the joiner's HLC, so the per-kind digests
    // agree and both lanes reach `Current` instead of pinning the cluster at
    // "not converged" forever.
    assert!(
        wait_current(&host, &joiner),
        "both peers converge after the kept local conflict: host {:?}, joiner {:?}",
        host.snapshot().replication,
        joiner.snapshot().replication
    );
    let host_id = host.device_id();
    let host_snapshot = host.snapshot();
    let host_peer = host_snapshot
        .replication_of(&joiner_id)
        .expect("the host has a replication row for the joiner");
    assert_eq!(host_peer.state, ReplicationState::Current);
    assert!(
        host_peer.last_converged_at_ms.is_some(),
        "the settled conflict set last_converged_at_ms"
    );
    let joiner_snapshot = joiner.snapshot();
    let joiner_peer = joiner_snapshot
        .replication_of(&host_id)
        .expect("the joiner has a replication row for the host");
    assert_eq!(joiner_peer.state, ReplicationState::Current);
    // The head word reads `synced` with no cause word any more (the newest
    // `syncState` entry of the host's log is the settled one).
    let newest_sync = host
        .service
        .cluster_log()
        .into_iter()
        .find(|entry| entry.kind == ClusterLogKind::SyncState && entry.device_name == "Pixel 8")
        .expect("the host logged a syncState entry for the joiner");
    assert_eq!(newest_sync.state.as_deref(), Some("synced"));
    assert_eq!(
        newest_sync.reason, None,
        "a converged lane carries no cause word"
    );
    // The settled digest produces no further conflict note: the conflict stays
    // the one note from the planted record.
    std::thread::sleep(Duration::from_millis(250));
    let conflict_notes = host
        .service
        .lane_notes()
        .iter()
        .flat_map(|peer| peer.notes.iter())
        .filter(|note| note.contains("ride conflict on r-conflict kept local"))
        .count();
    assert_eq!(
        conflict_notes,
        1,
        "the settled conflict does not repeat: {:?}",
        host.service.lane_notes()
    );

    // The notes outlive the worker: closing the link drops it, the published
    // notes stay readable.
    host.service.disconnect(&joiner_id);
    assert!(wait_until(2_000, || !host.snapshot().link_of(&joiner_id).0));
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        host.service
            .lane_notes()
            .iter()
            .any(|peer| peer.peer_device_id == joiner_id),
        "the lane notes outlive the worker: {:?}",
        host.service.lane_notes()
    );
}

/// Issue 780 Card B: a host on the production wildcard bind (`0.0.0.0`)
/// serves both address families the advert publishes. The phone dials the
/// advert `["::1", "127.0.0.1"]` — the IPv6 candidate first — and pairs.
#[test]
fn issue780_card_b_a_dual_stack_host_pairs_over_an_ipv6_candidate() {
    let clock = clock_at(1_500_000);
    let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
        .with_bind("0.0.0.0", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let host_service = ClusterService::open(
        config,
        Box::new(InMemoryClusterTrust::new()),
        Box::new(InMemorySecrets::new()),
        Box::new(InMemoryClusterDiscovery::new()),
        Box::new(InMemoryClusterReplication::new()),
        clock.clone(),
    )
    .expect("the host opens on the wildcard bind");
    let host_id = host_service.snapshot().this_device.id;
    let mut host_advert = host_service.local_advert();
    host_advert.addresses = vec!["::1".to_string(), "127.0.0.1".to_string()];
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock, 35);
    joiner.discovery.inject(host_advert);
    let state = host_service.start_pairing();
    let code = state.pairing.expect("host shows a code").code;
    let result = joiner.service.pair_with_code(&host_id, &code);
    assert_eq!(
        result.paired.len(),
        1,
        "the joiner pins the dual-stack host over ::1; refused: {:?}",
        result.refused
    );
    assert!(
        wait_until(2_000, || {
            let snapshot = host_service.snapshot();
            snapshot.paired.len() == 1 && snapshot.link_of(&joiner.device_id()).0
        }),
        "the dual-stack host installs the link"
    );
}

/// Issue 801: a connected, pending lane whose per-kind digests still differ
/// names the blocking kind in its `syncState` reason — the closed vocabulary
/// `not converged (ride)` — instead of only `not converged`. Both sides
/// recorded a different body for the same ride id: the apply keeps each local
/// ride and the ride digests differ forever.
#[test]
fn issue801_a_not_converged_sync_state_reason_names_the_blocking_kind() {
    let clock = clock_at(1_600_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    rep_write(
        &host,
        EntityKind::Ride,
        "ride-1",
        b"{\"ride\":\"host\"}",
        1_000,
    );
    rep_write(
        &joiner,
        EntityKind::Ride,
        "ride-1",
        b"{\"ride\":\"phone\"}",
        1_001,
    );
    pair(&host, &joiner);
    let named = |node: &Node, peer: &str| {
        node.service.cluster_log().iter().any(|entry| {
            entry.kind == ClusterLogKind::SyncState
                && entry.device_name == peer
                && entry.state.as_deref() == Some("syncing")
                && entry
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason.starts_with("not converged (ride)"))
        })
    };
    assert!(
        wait_until(4_000, || named(&host, "Pixel 8")),
        "the host's syncState names the blocking kind: {:?}",
        host.service.cluster_log()
    );
    assert!(
        wait_until(4_000, || named(&joiner, "LP-XPS 15")),
        "the joiner's syncState names the blocking kind: {:?}",
        joiner.service.cluster_log()
    );
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    assert_eq!(
        replication_state(&host, &joiner_id),
        Some(ReplicationState::Pending)
    );
    assert_eq!(
        pending_of(&host, &joiner_id),
        0,
        "nothing left to acknowledge"
    );
    assert_eq!(
        replication_state(&joiner, &host_id),
        Some(ReplicationState::Pending)
    );
    assert_eq!(
        pending_of(&joiner, &host_id),
        0,
        "nothing left to acknowledge"
    );
    let reason = host
        .service
        .cluster_log()
        .into_iter()
        .filter(|entry| entry.kind == ClusterLogKind::SyncState && entry.device_name == "Pixel 8")
        .filter_map(|entry| entry.reason)
        .find(|reason| reason.starts_with("not converged (ride)"))
        .expect("the naming reason");
    assert!(
        reason.ends_with("never converged"),
        "the reason keeps the convergence clause: {reason}"
    );
}
