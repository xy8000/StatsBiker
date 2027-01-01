//! The cluster device-management use cases (Cluster-Sync-MVP, CLU-01, CLU-02,
//! CLU-22, PLT-07, PLT-08, PLT-13): the script the shell commands drive.
//!
//! The use cases own no technology: identity provisioning, discovery, the
//! trust store and the service state sit behind the `sb-ports::cluster`
//! traits (`ClusterIdentityPort`, `ClusterServicePort`), so the whole
//! device-management flow runs against a fake without a network. What the use
//! cases add on top of the snapshot:
//!
//! * the pairing window arithmetic against the injected [`ClockPort`]
//!   (`validForMs` = 120 s − elapsed, `rollsInMs` = 30 s − elapsed mod 30 s)
//!   and the expiry rule (an expired session reads as no session);
//! * input validation — a pairing code is six ASCII digits; the target device
//!   must be a known nearby or paired device — answered as a loud
//!   [`AppError`], never a silent no-op;
//! * the DTO-near aggregation: each nearby row knows whether it is paired and
//!   connected and why it was refused; each paired row knows `keyPinned`,
//!   `connected` and `lastSeenAgeMs`.
//!
//! No data moves before trust: the replication of `sb-cluster` only starts on
//! a channel where `Accepted` flowed, and `unpair` is never a remote wipe —
//! it revokes local trust and stops the connection; the other device keeps
//! its store. Each paired row carries the replication view of its peer
//! (`ClusterReplicationView`, replication plan §4.6).

use sb_ports::{
    CLUSTER_PROTOCOL_VERSION, ClockPort, ClusterDiscoveryState, ClusterIdentityPort,
    ClusterPeerLink, ClusterPlatform, ClusterServicePort, ClusterSnapshot, ClusterTransportKind,
    PAIRING_CODE_VALID_MS, PAIRING_ROLL_MS, PairingOutcome, PeerAdvert, RefusalReason, RefusedPeer,
    ThisDevice, TrustedPeer, is_pairing_code, pairing_view,
};

use crate::cluster_replication::{ClusterReplicationView, peer_replication_view};
use crate::cluster_session::{ClusterRideView, ClusterSessionView, session_view};
use crate::error::AppError;

/// One discovered device as the use case aggregates it: the advert plus the
/// trust state (`paired`), the link state (`connected`, debounced by the core)
/// and the three-bar link level (CLU-19 amendment, issue 633: `0` on a row
/// that is not a live paired link) and the refusal reason when the peer has a
/// refused row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterPeerView {
    pub advert: PeerAdvert,
    pub paired: bool,
    pub connected: bool,
    pub link_level: u8,
    pub refused_reason: Option<RefusalReason>,
}

/// One paired device as the use case aggregates it. `key_pinned` is the
/// trust-list invariant: a paired row always carries a certificate pin.
/// `link_level` is the debounced three-bar level of the cluster link (0 = no
/// link, 1–3 = the CLU-04 thresholds on the link's own measurements) and
/// `cluster_state` is the row's `STATE` word (CLU-23, issue 635: `synced`,
/// `syncing`, `degraded`, `error`), derived here so the UI computes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterPairedPeerView {
    pub peer: TrustedPeer,
    pub key_pinned: bool,
    pub connected: bool,
    pub last_seen_age_ms: Option<u64>,
    pub link_level: u8,
    pub cluster_state: ClusterStateWord,
    /// The replication status of this peer (always present; a peer without
    /// any exchange reads `stale`, `0 pending`).
    pub replication: ClusterReplicationView,
}

/// The cluster state words of CLU-23 (issue 635, design comment 2026-12-30):
/// `synced`, `syncing`, `degraded`, `error` — one per paired device row and
/// one aggregate cluster word. The replication engine's own `current` /
/// `pending` / `stale` / `blocked` words never reach the screen.
///
/// The words, [`peer_cluster_state`] and [`aggregate_cluster_state`] are the
/// domain rules (`sb_domain::cluster_status`), shared with the cluster status
/// head of the Cluster screen (issue 668) so the aggregate word
/// (`clusterState`) and the settled head (`clusterStatus`) read one rule.
pub use sb_domain::cluster_status::{
    ClusterStateWord, ClusterStatus, aggregate_cluster_state, peer_cluster_state,
};

/// The running pairing session with its DTO-near window numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterPairingView {
    /// The six digits shown now (raw, without the `418 907` grouping).
    pub code: String,
    pub valid_for_ms: u64,
    pub rolls_in_ms: u64,
}

/// The full cluster state view (plan §5.5): 1:1 into `ClusterStateDto`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterStateView {
    pub this_device: ThisDevice,
    pub nearby: Vec<ClusterPeerView>,
    pub paired: Vec<ClusterPairedPeerView>,
    pub refused: Vec<RefusedPeer>,
    pub pairing: Option<ClusterPairingView>,
    /// How the last pairing attempt ended (CLU-02, issue 515): wrong code
    /// with the remaining attempts, expired, cancelled, the refusal reason or
    /// failed; `None` before the first attempt and after a new session starts.
    pub pairing_outcome: Option<PairingOutcome>,
    pub protocol_version: u16,
    pub data_version: u32,
    /// The discovery state word: `scanning` while the always-on look is
    /// younger than the core's refresh interval, `settled` when the look has
    /// not been refreshed for an interval (issue 509).
    pub discovery: ClusterDiscoveryState,
    /// CLU-23: the cluster state word — the worst of the paired rows; `None`
    /// when nothing is paired.
    pub cluster_state: Option<ClusterStateWord>,
    /// The settled cluster status head of the Cluster screen (issue 668,
    /// design comment §3.1/§3.3), never empty: the eight words
    /// `no session` … `error`, held by the service's settle latch. The head
    /// reads this word only; `cluster_state` stays for the Diagnostics cluster
    /// log.
    pub cluster_status: ClusterStatus,
    /// The session block (Cluster-Session plan §4.6): `Some` whenever the
    /// snapshot carries a session.
    pub session: Option<ClusterSessionView>,
    /// The mirrored ride read of the replicated session document (issue
    /// 695): `None` until the member is joined and a ride id exists.
    pub session_ride: Option<ClusterRideView>,
}

/// Load this device's identity, or create and persist it on first start (plan
/// §2 item 1).
pub fn ensure_identity(port: &mut dyn ClusterIdentityPort) -> Result<ThisDevice, AppError> {
    Ok(port.ensure_identity()?)
}

/// Aggregate the snapshot into the view the DTO mirrors: this device, nearby
/// (with trust and link state), paired (with `keyPinned`, `connected`,
/// `lastSeenAgeMs`), refused and the pairing session with its remaining
/// validity and time to the next roll.
pub fn cluster_state(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
) -> Result<ClusterStateView, AppError> {
    let snapshot = service.snapshot();
    Ok(build_state_view(service, &snapshot, clock))
}

/// Refresh discovery and answer the full state.
pub fn refresh_discovery(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
) -> Result<ClusterStateView, AppError> {
    service.refresh_discovery();
    cluster_state(service, clock)
}

/// Re-arm the always-on discovery look at once (the cluster page mounted or
/// its Retry) and answer the full state (`cluster_scan`, issue 509). The 1 Hz
/// `cluster_state` read renews the look only when the core's refresh interval
/// has passed.
pub fn scan_discovery(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
) -> Result<ClusterStateView, AppError> {
    service.scan_discovery();
    cluster_state(service, clock)
}

/// Start a pairing session on this device: six-digit code, valid 120 s,
/// rolling every 30 s, ten wrong codes invalidate it (CLU-02).
pub fn start_pairing(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
) -> Result<ClusterStateView, AppError> {
    let snapshot = service.start_pairing();
    Ok(build_state_view(service, &snapshot, clock))
}

/// Cancel the running pairing session (`code cancelled`).
pub fn cancel_pairing(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
) -> Result<ClusterStateView, AppError> {
    let snapshot = service.cancel_pairing();
    Ok(build_state_view(service, &snapshot, clock))
}

/// Redeem the code shown on `device_id`. The code must be six ASCII digits; a
/// wrong or expired code, a host that is not discovered any more (`host not
/// found`) or an unreachable host is not an error — the returned state
/// carries the refusal/`pairing` state with the reason (plan §5.6, CLU-02).
pub fn pair_with_code(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
    device_id: &str,
    code: &str,
) -> Result<ClusterStateView, AppError> {
    let target = device_id.trim();
    if target.is_empty() {
        return Err(AppError::InvalidPairingCode("name the device to pair with"));
    }
    let trimmed_code = code.trim();
    if !is_pairing_code(trimmed_code) {
        return Err(AppError::InvalidPairingCode("a pairing code is six digits"));
    }
    let snapshot = service.pair_with_code(target, trimmed_code);
    Ok(build_state_view(service, &snapshot, clock))
}

/// Connect to a paired device without a code (certificate pin only).
pub fn connect(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
    device_id: &str,
) -> Result<ClusterStateView, AppError> {
    let snapshot = service.snapshot();
    if !snapshot.is_paired(device_id) {
        return Err(AppError::ClusterPeerNotFound(device_id.to_string()));
    }
    let snapshot = service.connect(device_id);
    Ok(build_state_view(service, &snapshot, clock))
}

/// Close the connection to a paired device and hold it closed until `connect`
/// or a restart.
pub fn disconnect(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
    device_id: &str,
) -> Result<ClusterStateView, AppError> {
    let snapshot = service.snapshot();
    if !snapshot.is_paired(device_id) {
        return Err(AppError::ClusterPeerNotFound(device_id.to_string()));
    }
    let snapshot = service.disconnect(device_id);
    Ok(build_state_view(service, &snapshot, clock))
}

/// Remove a device from the trust list, refuse it on the open connection and
/// close it. Immediate; the other device keeps its own store (no remote wipe).
/// A device that is neither paired nor refused nor nearby is an error, so a
/// typo never looks like a successful unpair.
pub fn unpair(
    service: &dyn ClusterServicePort,
    clock: &dyn ClockPort,
    device_id: &str,
) -> Result<ClusterStateView, AppError> {
    let snapshot = service.snapshot();
    let known = snapshot.is_paired(device_id)
        || snapshot.refused_of(device_id).is_some()
        || snapshot.nearby.iter().any(|peer| peer.id == device_id);
    if !known {
        return Err(AppError::ClusterPeerNotFound(device_id.to_string()));
    }
    let snapshot = service.unpair(device_id);
    Ok(build_state_view(service, &snapshot, clock))
}

/// Build the view from a snapshot and the clock.
pub fn build_view(snapshot: &ClusterSnapshot, clock: &dyn ClockPort) -> ClusterStateView {
    let nearby = snapshot
        .nearby
        .iter()
        .map(|advert| {
            let (connected, _) = snapshot.link_of(&advert.id);
            let paired = snapshot.is_paired(&advert.id);
            let live = paired && connected;
            ClusterPeerView {
                advert: advert.clone(),
                paired,
                connected: live,
                link_level: if live {
                    snapshot.link_level_of(&advert.id)
                } else {
                    0
                },
                refused_reason: snapshot.refused_of(&advert.id).map(|row| row.reason),
            }
        })
        .collect();
    let paired = snapshot
        .paired
        .iter()
        .map(|peer| {
            let (connected, last_seen_age_ms) = snapshot.link_of(&peer.device_id);
            let replication = match snapshot.replication_of(&peer.device_id) {
                Some(state) => peer_replication_view(state),
                None => ClusterReplicationView::default(),
            };
            let cluster_state =
                peer_cluster_state(connected, replication.state, replication.pending_count);
            ClusterPairedPeerView {
                peer: peer.clone(),
                key_pinned: !peer.cert_fingerprint.trim().is_empty(),
                connected,
                last_seen_age_ms,
                link_level: snapshot.link_level_of(&peer.device_id),
                cluster_state,
                replication,
            }
        })
        .collect::<Vec<_>>();
    let cluster_state = aggregate_cluster_state(paired.iter().map(|peer| peer.cluster_state));
    let pairing =
        pairing_view(snapshot, clock).map(|(code, valid_for_ms, rolls_in_ms)| ClusterPairingView {
            code,
            valid_for_ms,
            rolls_in_ms,
        });
    let now_ms = clock.epoch_millis() as i64;
    ClusterStateView {
        this_device: snapshot.this_device.clone(),
        nearby,
        paired,
        refused: snapshot.refused.clone(),
        pairing,
        pairing_outcome: snapshot.pairing_outcome,
        protocol_version: if snapshot.protocol_version == 0 {
            CLUSTER_PROTOCOL_VERSION
        } else {
            snapshot.protocol_version
        },
        data_version: snapshot.data_version,
        discovery: snapshot.discovery,
        cluster_state,
        cluster_status: snapshot.cluster_status,
        session: snapshot
            .session
            .as_ref()
            .map(|state| session_view(state, now_ms)),
        session_ride: None,
    }
}

/// Build the view from a snapshot, the clock and the replicated session
/// document read (issue 695): the ride block is attached while the member is
/// joined and the session carries a ride id; member names resolve the host and
/// the metric publishers.
pub fn build_state_view(
    service: &dyn ClusterServicePort,
    snapshot: &ClusterSnapshot,
    clock: &dyn ClockPort,
) -> ClusterStateView {
    let mut view = build_view(snapshot, clock);
    let members: Vec<(String, String)> = snapshot
        .session
        .as_ref()
        .map(|session| {
            session
                .members
                .iter()
                .map(|member| (member.device_id.clone(), member.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    view.session_ride = service
        .session_document()
        .and_then(|read| crate::cluster_session::cluster_ride_view(&read, &members));
    view
}

/// Best-effort link class word for this device, never a guess: the snapshot's
/// own word when known, else `unknown` (CLU-01).
pub fn link_class_word(snapshot: &ClusterSnapshot) -> &'static str {
    match snapshot.this_device.transport {
        ClusterTransportKind::Wired => "wired",
        ClusterTransportKind::Wifi => "wifi",
        ClusterTransportKind::Unknown => "unknown",
    }
}

/// The platform word of this device.
pub fn platform_word(snapshot: &ClusterSnapshot) -> &'static str {
    match snapshot.this_device.platform {
        ClusterPlatform::Laptop => "laptop",
        ClusterPlatform::Phone => "phone",
    }
}

/// The short id of a device id (the `id 8f3c` form of CLU-01): the last four
/// hex characters, lowercased.
pub fn short_id(device_id: &str) -> String {
    sb_ports::short_id(device_id)
}

/// The pairing window constants the view arithmetic uses (exported so a
/// caller/test does not repeat the literals).
pub const PAIRING_VALID_FOR_MS: i64 = PAIRING_CODE_VALID_MS;
pub const PAIRING_ROLL_EVERY_MS: i64 = PAIRING_ROLL_MS;

/// Whether the snapshot still shows a live pairing session at `now_ms`
/// (helper for callers that do not hold a `ClockPort`).
pub fn pairing_is_live(snapshot: &ClusterSnapshot, now_ms: i64) -> bool {
    snapshot
        .pairing
        .as_ref()
        .map(|pairing| now_ms - pairing.issued_at_ms < PAIRING_CODE_VALID_MS)
        .unwrap_or(false)
}

/// The link entry of one device in the snapshot (helper for tests).
pub fn link_of(snapshot: &ClusterSnapshot, device_id: &str) -> ClusterPeerLink {
    let (connected, last_seen_age_ms) = snapshot.link_of(device_id);
    ClusterPeerLink {
        device_id: device_id.to_string(),
        connected,
        last_seen_age_ms,
        link_level: snapshot.link_level_of(device_id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{PairingCode, PairingFailure, short_id};
    use sb_testkit::{
        FAKE_PAIRING_CODE, FakeClock, FakeClusterIdentity, FakeClusterService, fake_this_device,
    };

    fn device() -> ThisDevice {
        fake_this_device(
            "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
            "LP-XPS 15",
            ClusterPlatform::Laptop,
        )
    }

    fn peer() -> PeerAdvert {
        PeerAdvert {
            id: "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41".to_string(),
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            proto_version: 1,
            data_version: 37,
            port: 47820,
            addresses: vec!["192.168.0.20".to_string()],
            transport: ClusterTransportKind::Wifi,
        }
    }

    #[test]
    fn identity_provisioning_comes_through_the_identity_port() {
        let mut identity = FakeClusterIdentity::new(device());
        let loaded = ensure_identity(&mut identity).unwrap();
        assert_eq!(loaded.short_id, "8f3c");
        assert_eq!(loaded.name, "LP-XPS 15");
        assert_eq!(short_id(&loaded.id), "8f3c");
    }

    #[test]
    fn the_state_aggregates_this_device_nearby_paired_refused_and_the_pairing_window() {
        let now_ms = 1_000_000;
        let service = FakeClusterService::new(device(), now_ms);
        let clock: FakeClock = service.clock();
        service.add_nearby(peer());
        service.add_paired(TrustedPeer {
            device_id: peer().id,
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".repeat(32),
            cert_pem: "-----BEGIN CERTIFICATE-----\nfoo\n-----END CERTIFICATE-----\n".to_string(),
            paired_at_ms: now_ms - 5_000,
        });
        service.set_replication_state(sb_ports::PeerReplicationState {
            device_id: peer().id,
            state: sb_ports::ReplicationState::Pending,
            pending_count: 2,
            last_converged_at_ms: Some(now_ms - 1_000),
            last_hlc: Some(sb_ports::Hlc {
                phys_ms: (now_ms - 500) as u64,
                logical: 1,
                device_id: "9c1f0b2c3d4e5f60718293a4b5c6d8f3c".to_string(),
            }),
        });
        service.add_refused(RefusedPeer {
            device_id: "ffff".to_string(),
            name: "ThinkPad".to_string(),
            platform: ClusterPlatform::Laptop,
            asked_at_ms: now_ms - 1_000,
            reason: RefusalReason::DataVersion,
        });

        let state = start_pairing(&service, &clock).unwrap();
        assert_eq!(state.this_device, device());
        assert_eq!(state.paired.len(), 1);
        assert!(state.paired[0].key_pinned);
        assert!(!state.paired[0].connected);
        assert_eq!(state.refused.len(), 1);
        assert_eq!(state.refused[0].reason, RefusalReason::DataVersion);
        assert_eq!(state.nearby.len(), 1);
        assert!(state.nearby[0].paired);
        let pairing = state.pairing.expect("pairing runs");
        assert_eq!(pairing.code, FAKE_PAIRING_CODE);
        assert_eq!(pairing.valid_for_ms, 120_000);
        assert_eq!(pairing.rolls_in_ms, 30_000);
        assert_eq!(state.protocol_version, CLUSTER_PROTOCOL_VERSION);
        assert_eq!(state.data_version, 37);
        let replication = &state.paired[0].replication;
        assert_eq!(replication.state, sb_ports::ReplicationState::Pending);
        assert_eq!(replication.pending_count, 2);
        assert_eq!(replication.last_converged_at_ms, Some(now_ms - 1_000));
        assert_eq!(
            replication
                .last_hlc
                .as_ref()
                .map(|hlc| hlc.device_short_id.as_str()),
            Some("8f3c")
        );
        assert!(service.snapshot_reads() > 0);
    }

    #[test]
    fn the_pairing_window_counts_down_and_reads_as_closed_after_120_seconds() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock = service.clock();
        start_pairing(&service, &clock).unwrap();
        clock.advance_ms(31_000);
        let state = cluster_state(&service, &clock).unwrap();
        let pairing = state.pairing.expect("still valid at 31 s");
        assert_eq!(pairing.valid_for_ms, 89_000);
        assert_eq!(pairing.rolls_in_ms, 29_000);
        clock.advance_ms(89_000);
        let state = cluster_state(&service, &clock).unwrap();
        assert!(state.pairing.is_none(), "the 120 s window closed");
    }

    #[test]
    fn a_wrong_code_ten_times_invalidates_the_session_with_the_reason() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock = service.clock();
        service.add_nearby(peer());
        start_pairing(&service, &clock).unwrap();
        let mut last = cluster_state(&service, &clock).unwrap();
        for attempt in 1..=sb_ports::PAIRING_MAX_ATTEMPTS {
            let state = pair_with_code(&service, &clock, &peer().id, "000000").unwrap();
            assert!(state.paired.is_empty(), "attempt {attempt} pairs nothing");
            if attempt < sb_ports::PAIRING_MAX_ATTEMPTS {
                assert!(state.pairing.is_some(), "attempt {attempt} keeps the code");
                assert_eq!(
                    state.pairing_outcome,
                    Some(PairingOutcome::WrongCode {
                        attempts_left: sb_ports::PAIRING_MAX_ATTEMPTS - attempt
                    }),
                    "attempt {attempt} carries the remaining attempts"
                );
            }
            last = state;
        }
        assert!(last.pairing.is_none(), "the tenth wrong code cancels");
        assert_eq!(
            last.pairing_outcome,
            Some(PairingOutcome::Cancelled),
            "CLU-02: the tenth wrong code cancels the outcome"
        );
        let refused = last
            .refused
            .iter()
            .find(|row| row.device_id == peer().id)
            .unwrap();
        assert_eq!(refused.reason, RefusalReason::CodeCancelled);
        // No pairing after the session was invalidated: the right code is
        // refused as not in the trust list.
        let state = pair_with_code(&service, &clock, &peer().id, FAKE_PAIRING_CODE).unwrap();
        assert!(state.paired.is_empty());
        assert!(
            state
                .refused
                .iter()
                .any(|row| row.reason == RefusalReason::NotInTrustList)
        );
        assert_eq!(
            state.pairing_outcome,
            Some(PairingOutcome::Refused {
                reason: RefusalReason::NotInTrustList
            })
        );
    }

    #[test]
    fn an_expired_code_is_refused_with_the_reason_and_pairs_nothing() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock = service.clock();
        service.add_nearby(peer());
        start_pairing(&service, &clock).unwrap();
        clock.advance_ms(121_000);
        let state = pair_with_code(&service, &clock, &peer().id, FAKE_PAIRING_CODE).unwrap();
        assert!(state.paired.is_empty());
        assert!(state.pairing.is_none());
        assert_eq!(state.pairing_outcome, Some(PairingOutcome::Expired));
        assert_eq!(
            state
                .refused
                .iter()
                .find(|r| r.device_id == peer().id)
                .unwrap()
                .reason,
            RefusalReason::CodeExpired
        );
    }

    #[test]
    fn a_code_pins_the_peer_and_connect_disconnect_and_unpair_change_only_local_trust() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock = service.clock();
        service.add_nearby(peer());
        start_pairing(&service, &clock).unwrap();
        let state = pair_with_code(&service, &clock, &peer().id, FAKE_PAIRING_CODE).unwrap();
        assert_eq!(state.paired.len(), 1);
        assert_eq!(
            state.pairing_outcome,
            Some(PairingOutcome::Paired),
            "CLU-02: the right code ends in the paired outcome"
        );
        assert!(state.paired[0].key_pinned);
        assert!(state.paired[0].connected);
        assert_eq!(state.paired[0].last_seen_age_ms, Some(0));
        assert!(state.nearby[0].paired && state.nearby[0].connected);

        let state = disconnect(&service, &clock, &peer().id).unwrap();
        assert!(!state.paired[0].connected);
        let state = connect(&service, &clock, &peer().id).unwrap();
        assert!(state.paired[0].connected);

        let state = unpair(&service, &clock, &peer().id).unwrap();
        assert!(state.paired.is_empty(), "unpair removes the trust row");
        assert!(!state.nearby[0].connected && !state.nearby[0].paired);
    }

    #[test]
    fn invalid_input_is_a_loud_app_error_and_never_a_silent_noop() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock = service.clock();
        assert!(matches!(
            pair_with_code(&service, &clock, &peer().id, "12345"),
            Err(AppError::InvalidPairingCode(_))
        ));
        assert!(matches!(
            pair_with_code(&service, &clock, &peer().id, "12a456"),
            Err(AppError::InvalidPairingCode(_))
        ));
        let unknown = pair_with_code(&service, &clock, "unknown", "123456")
            .expect("CLU-02: a host not nearby is a state outcome, not an error");
        assert_eq!(
            unknown.pairing_outcome,
            Some(PairingOutcome::Failed {
                reason: PairingFailure::HostNotFound
            }),
            "the service's defined host not found outcome reaches the screen"
        );
        assert!(matches!(
            connect(&service, &clock, "unknown"),
            Err(AppError::ClusterPeerNotFound(_))
        ));
        assert!(matches!(
            disconnect(&service, &clock, "unknown"),
            Err(AppError::ClusterPeerNotFound(_))
        ));
        assert!(matches!(
            unpair(&service, &clock, "unknown"),
            Err(AppError::ClusterPeerNotFound(_))
        ));
    }

    #[test]
    fn cancel_pairing_closes_the_session_and_the_words_are_the_contract_words() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock = service.clock();
        assert!(start_pairing(&service, &clock).unwrap().pairing.is_some());
        assert!(cancel_pairing(&service, &clock).unwrap().pairing.is_none());
        let snapshot = service.snapshot();
        assert_eq!(link_class_word(&snapshot), "unknown");
        assert_eq!(platform_word(&snapshot), "laptop");
        assert_eq!(link_of(&snapshot, &peer().id).device_id, peer().id);
        assert!(!pairing_is_live(&snapshot, 1_000_000));
    }

    #[test]
    fn the_view_marks_a_nearby_peer_with_a_refusal_reason_and_a_connected_paired_row() {
        let service = FakeClusterService::new(device(), 2_000_000);
        let clock = service.clock();
        let mut wired = device();
        wired.transport = ClusterTransportKind::Wired;
        let wired_snapshot = ClusterSnapshot {
            this_device: wired,
            nearby: Vec::new(),
            paired: Vec::new(),
            refused: Vec::new(),
            links: Vec::new(),
            pairing: Some(PairingCode {
                code: "418907".to_string(),
                issued_at_ms: 2_000_000,
            }),
            pairing_outcome: None,
            protocol_version: 2,
            data_version: 37,
            replication: Vec::new(),
            discovery: ClusterDiscoveryState::Settled,
            session: None,
            cluster_status: sb_domain::cluster_status::ClusterStatus::NoSession,
        };
        assert_eq!(link_class_word(&wired_snapshot), "wired");
        assert!(pairing_is_live(&wired_snapshot, 2_030_000));
        assert!(!pairing_is_live(&wired_snapshot, 2_120_000));

        service.add_nearby(peer());
        service.add_paired(TrustedPeer {
            device_id: peer().id,
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".repeat(32),
            cert_pem: "pem".to_string(),
            paired_at_ms: 1_900_000,
        });
        service.add_refused(RefusedPeer {
            device_id: peer().id,
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            asked_at_ms: 1_950_000,
            reason: RefusalReason::CodeExpired,
        });
        let view = refresh_discovery(&service, &clock).unwrap();
        assert_eq!(view.protocol_version, CLUSTER_PROTOCOL_VERSION);
        // The fake keeps its own lists; the view reflects the snapshot.
        assert_eq!(view.nearby.len(), 1);
        assert_eq!(view.paired.len(), 1);
    }

    #[test]
    fn an_empty_target_is_loud_and_wifi_phone_and_a_zero_protocol_are_handled() {
        let service = FakeClusterService::new(device(), 1_000);
        let clock = service.clock();
        let error = pair_with_code(&service, &clock, "   ", FAKE_PAIRING_CODE).unwrap_err();
        assert!(
            matches!(error, AppError::InvalidPairingCode(_)),
            "{error:?}"
        );
        let mut phone = device();
        phone.platform = ClusterPlatform::Phone;
        phone.transport = ClusterTransportKind::Wifi;
        let snapshot = ClusterSnapshot {
            this_device: phone,
            nearby: Vec::new(),
            paired: Vec::new(),
            refused: Vec::new(),
            links: Vec::new(),
            pairing: None,
            pairing_outcome: None,
            protocol_version: 0,
            data_version: 37,
            replication: Vec::new(),
            discovery: ClusterDiscoveryState::Scanning,
            session: None,
            cluster_status: sb_domain::cluster_status::ClusterStatus::NoSession,
        };
        assert_eq!(link_class_word(&snapshot), "wifi");
        assert_eq!(platform_word(&snapshot), "phone");
        let view = build_view(&snapshot, &clock);
        assert_eq!(view.protocol_version, CLUSTER_PROTOCOL_VERSION);
        assert_eq!(view.discovery, ClusterDiscoveryState::Scanning);
    }

    #[test]
    fn the_always_on_look_is_renewed_by_refresh_discovery_and_scan_discovery_rearms_at_once() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock = service.clock();
        assert_eq!(
            cluster_state(&service, &clock).unwrap().discovery,
            ClusterDiscoveryState::Scanning
        );
        clock.advance_ms(sb_ports::DISCOVERY_REFRESH_INTERVAL_MS - 1);
        assert_eq!(
            cluster_state(&service, &clock).unwrap().discovery,
            ClusterDiscoveryState::Scanning,
            "the look is still younger than the refresh interval"
        );
        clock.advance_ms(1);
        assert_eq!(
            cluster_state(&service, &clock).unwrap().discovery,
            ClusterDiscoveryState::Settled,
            "an interval without a refresh: the snapshot tells the truth"
        );
        assert_eq!(
            refresh_discovery(&service, &clock).unwrap().discovery,
            ClusterDiscoveryState::Scanning,
            "refresh_discovery renews the look once the interval has passed"
        );
        clock.advance_ms(sb_ports::DISCOVERY_REFRESH_INTERVAL_MS);
        assert_eq!(
            cluster_state(&service, &clock).unwrap().discovery,
            ClusterDiscoveryState::Settled
        );
        assert_eq!(
            scan_discovery(&service, &clock).unwrap().discovery,
            ClusterDiscoveryState::Scanning
        );
        clock.advance_ms(sb_ports::DISCOVERY_REFRESH_INTERVAL_MS - 1);
        assert_eq!(
            cluster_state(&service, &clock).unwrap().discovery,
            ClusterDiscoveryState::Scanning,
            "scan_discovery restarts the interval from now"
        );
    }

    /// CLU-02 (issue 544): a refusal beside a pairing never hides the paired
    /// row, and a refused peer — paired before or never paired — can be
    /// forgotten through the same `unpair` use case.
    #[test]
    fn clu02_a_refused_peer_is_forgettable_and_a_refusal_never_hides_a_pairing() {
        let service = FakeClusterService::new(device(), 3_000_000);
        let clock = service.clock();
        // Paired, then refused: the paired row and the refusal stand side by
        // side.
        service.add_paired(TrustedPeer {
            device_id: peer().id,
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".repeat(32),
            cert_pem: "pem".to_string(),
            paired_at_ms: 2_900_000,
        });
        service.add_refused(RefusedPeer {
            device_id: peer().id,
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            asked_at_ms: 2_950_000,
            reason: RefusalReason::NotInTrustList,
        });
        let state = cluster_state(&service, &clock).unwrap();
        assert_eq!(state.paired.len(), 1, "the pairing stays listed");
        assert_eq!(
            state.refused.len(),
            1,
            "the refusal is carried separately beside it"
        );
        assert_eq!(state.refused[0].device_id, peer().id);
        assert_eq!(state.refused[0].reason, RefusalReason::NotInTrustList);
        // One unpair forgets the peer and the refusal beside it.
        let state = unpair(&service, &clock, &peer().id).unwrap();
        assert!(state.paired.is_empty());
        assert!(state.refused.is_empty(), "the refusal goes with the peer");

        // A peer that was only ever refused is forgotten the same way.
        service.add_refused(RefusedPeer {
            device_id: "ffff".to_string(),
            name: "ThinkPad".to_string(),
            platform: ClusterPlatform::Laptop,
            asked_at_ms: 2_960_000,
            reason: RefusalReason::NotInTrustList,
        });
        assert_eq!(cluster_state(&service, &clock).unwrap().refused.len(), 1);
        let state = unpair(&service, &clock, "ffff").unwrap();
        assert!(
            state.refused.is_empty(),
            "forgetting the refused peer removes its row"
        );
        assert!(state.paired.is_empty());
    }

    /// CLU-23 (issue 635): the mapping matrix `replication.state` × link state
    /// → state word, in the design comment's order (blocked before lost).
    #[test]
    fn clu23_the_state_word_mapping_matrix_and_the_blocked_before_lost_precedence() {
        use sb_ports::ReplicationState;
        // blocked → error, even when the link is alive and even when it is gone.
        assert_eq!(
            peer_cluster_state(true, ReplicationState::Blocked, 0),
            ClusterStateWord::Error
        );
        assert_eq!(
            peer_cluster_state(false, ReplicationState::Blocked, 3),
            ClusterStateWord::Error,
            "blocked comes before the link test"
        );
        // No link → degraded, whatever the replication state says.
        for state in [
            ReplicationState::Current,
            ReplicationState::Pending,
            ReplicationState::Stale,
        ] {
            assert_eq!(
                peer_cluster_state(false, state, 0),
                ClusterStateWord::Degraded
            );
        }
        // stale → degraded while the link is live.
        assert_eq!(
            peer_cluster_state(true, ReplicationState::Stale, 0),
            ClusterStateWord::Degraded
        );
        // pending or a pending count → syncing.
        assert_eq!(
            peer_cluster_state(true, ReplicationState::Pending, 0),
            ClusterStateWord::Syncing
        );
        assert_eq!(
            peer_cluster_state(true, ReplicationState::Current, 2),
            ClusterStateWord::Syncing
        );
        // current and nothing pending with a live link → synced.
        assert_eq!(
            peer_cluster_state(true, ReplicationState::Current, 0),
            ClusterStateWord::Synced
        );
    }

    /// CLU-23: the cluster word is the worst of the paired rows; nothing
    /// paired means no cluster word.
    #[test]
    fn clu23_the_aggregate_word_takes_the_worst_and_is_null_when_nothing_is_paired() {
        use ClusterStateWord::{Degraded, Error, Synced, Syncing};
        assert_eq!(aggregate_cluster_state(Vec::new()), None);
        assert_eq!(aggregate_cluster_state([Synced]), Some(Synced));
        assert_eq!(aggregate_cluster_state([Synced, Syncing]), Some(Syncing));
        assert_eq!(
            aggregate_cluster_state([Synced, Syncing, Degraded]),
            Some(Degraded)
        );
        assert_eq!(
            aggregate_cluster_state([Degraded, Error, Syncing]),
            Some(Error)
        );
        for state in ClusterStateWord::ALL {
            assert_eq!(ClusterStateWord::parse(state.word()), Some(state));
        }
        assert_eq!(ClusterStateWord::parse("pending"), None);
        assert_eq!(ClusterStateWord::parse("Synced"), None);
    }

    /// CLU-19 amendment / CLU-23: the view carries the debounced link level
    /// (0 on a row that is not a live paired link) and the derived state word
    /// from the same snapshot; the cluster word follows the paired rows.
    #[test]
    fn clu19_the_view_carries_the_link_level_and_derived_cluster_word() {
        let clock = FakeClock::new(3_000_000);
        let mut linked = peer();
        linked.id = "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41".to_string();
        let snapshot = ClusterSnapshot {
            this_device: device(),
            nearby: vec![linked.clone()],
            paired: vec![TrustedPeer {
                device_id: linked.id.clone(),
                name: "Pixel 8".to_string(),
                platform: ClusterPlatform::Phone,
                cert_fingerprint: "ab".repeat(32),
                cert_pem: "pem".to_string(),
                paired_at_ms: 2_900_000,
            }],
            refused: Vec::new(),
            links: vec![ClusterPeerLink {
                device_id: linked.id.clone(),
                connected: true,
                last_seen_age_ms: Some(200),
                link_level: 2,
            }],
            pairing: None,
            pairing_outcome: None,
            protocol_version: CLUSTER_PROTOCOL_VERSION,
            data_version: 37,
            replication: vec![sb_ports::PeerReplicationState {
                device_id: linked.id.clone(),
                state: sb_ports::ReplicationState::Current,
                pending_count: 0,
                last_converged_at_ms: Some(2_999_000),
                last_hlc: None,
            }],
            discovery: ClusterDiscoveryState::Settled,
            session: None,
            cluster_status: sb_domain::cluster_status::ClusterStatus::NoSession,
        };
        let view = build_view(&snapshot, &clock);
        assert_eq!(view.paired[0].link_level, 2);
        assert_eq!(view.paired[0].cluster_state, ClusterStateWord::Synced);
        assert_eq!(view.cluster_state, Some(ClusterStateWord::Synced));
        assert_eq!(view.nearby[0].link_level, 2);

        // A nearby-only device has no link to show: level 0.
        let mut unpaired = snapshot.clone();
        unpaired.paired.clear();
        unpaired.replication.clear();
        let view = build_view(&unpaired, &clock);
        assert_eq!(view.nearby[0].link_level, 0);
        assert_eq!(view.cluster_state, None);
    }

    /// Issue 668 (design comment §3.3): the view carries the settled head word
    /// of the snapshot unchanged, beside the aggregate `clusterState` the
    /// Diagnostics cluster log reads — the head reads `clusterStatus` only.
    #[test]
    fn issue668_the_view_carries_the_settled_cluster_status_head() {
        let clock = FakeClock::new(3_000_000);
        let snapshot = ClusterSnapshot {
            this_device: device(),
            nearby: Vec::new(),
            paired: Vec::new(),
            refused: Vec::new(),
            links: Vec::new(),
            pairing: None,
            pairing_outcome: None,
            protocol_version: CLUSTER_PROTOCOL_VERSION,
            data_version: 37,
            replication: Vec::new(),
            discovery: ClusterDiscoveryState::Settled,
            cluster_status: ClusterStatus::Synced,
            session: None,
        };
        let view = build_view(&snapshot, &clock);
        assert_eq!(view.cluster_status, ClusterStatus::Synced);
        assert_eq!(view.cluster_status.word(), "synced");
        assert_eq!(view.cluster_state, None);
        let settled = build_view(
            &ClusterSnapshot {
                cluster_status: ClusterStatus::NoQuorum,
                ..snapshot
            },
            &clock,
        );
        assert_eq!(settled.cluster_status, ClusterStatus::NoQuorum);
        assert_eq!(settled.cluster_status.word(), "no quorum");
    }
}
